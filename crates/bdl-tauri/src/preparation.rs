use bdl_core::public_error::ErrorCode;
use std::collections::{HashMap, HashSet};
use std::sync::Mutex;

use bdl_core::fetcher::FetchCancelToken;
use bdl_core::ids::PartId;
use bdl_core::model::{NormalizedGroup, NormalizedItem, NormalizedSourceTree};
use bdl_core::naming::DuplicateNamingStrategy;
use bdl_core::planner::{DownloadOptions, plan_queue_selection};
use bdl_core::queue::{
    DownloadExportTarget, DownloadTask, DuplicateTaskPolicy, portable_relative_path,
};
use bdl_core::settings::DocumentTreeDirectory;
use bdl_core::storage::PreparationWrite;
use bdl_core::{BdlError, BdlResult};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};
use tokio::sync::{Semaphore, SemaphorePermit, watch};

use crate::command_error::{CommandError, CommandResult};
use crate::download_resolution::SelectionPreparation;
use crate::parse_owned::PreparationContext;
use crate::selection::{
    BackgroundEnqueueResult, DuplicateTaskMatch, PreparationFailure, SelectionCreateTasksRequest,
    SelectionCreateTasksResult,
};
use crate::state::{AppState, DuplicateTaskEnqueueResult};

mod retry;
use retry::{RetryPlan, register_retry};

fn preparation_blocking_codes() -> &'static [ErrorCode] {
    static CODES: std::sync::OnceLock<Vec<ErrorCode>> = std::sync::OnceLock::new();
    CODES.get_or_init(|| {
        serde_json::from_str(include_str!("preparation-blocking-codes.json"))
            .expect("valid preparation error codes")
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PreparationStatus {
    Queued,
    Preparing,
    Paused,
    AwaitingConfirmation,
    Completed,
    Failed,
    Cancelled,
    Interrupted,
}

impl PreparationStatus {
    pub fn active(self) -> bool {
        matches!(
            self,
            Self::Queued | Self::Preparing | Self::Paused | Self::AwaitingConfirmation
        )
    }
    fn name(self) -> &'static str {
        match self {
            Self::Queued => "queued",
            Self::Preparing => "preparing",
            Self::Paused => "paused",
            Self::AwaitingConfirmation => "awaiting_confirmation",
            Self::Completed => "completed",
            Self::Failed => "failed",
            Self::Cancelled => "cancelled",
            Self::Interrupted => "interrupted",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PreparationJob {
    pub id: String,
    pub title: String,
    pub source_id: String,
    pub input: String,
    pub origin: String,
    pub status: PreparationStatus,
    pub processed: usize,
    pub total: usize,
    pub created: usize,
    pub created_task_ids: Option<Vec<String>>,
    pub skipped_existing: usize,
    pub duplicates: Vec<DuplicateTaskMatch>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub failures: Vec<PreparationFailure>,
    // This capability is derived from the live entry, never restored from disk.
    #[serde(skip_deserializing, skip_serializing_if = "std::ops::Not::not")]
    pub can_retry: bool,
    pub error: Option<CommandError>,
    pub created_at: String,
}

impl PreparationJob {
    fn mark_failed(&mut self, error: CommandError, requested_parts: usize) {
        // The resolver records the failing target. The full selection could
        // displace the original error from a bounded diagnostic.
        let context = format!(
            "[stage=task_preparation] job_id={} origin={} source_id={} input={} requested_parts={requested_parts} processed={}/{}",
            self.id, self.origin, self.source_id, self.input, self.processed, self.total
        );
        self.status = PreparationStatus::Failed;
        self.error = Some(error.with_context(&context));
    }
}

pub(crate) struct PreparationInput {
    pub tree: NormalizedSourceTree,
    pub selected: Vec<PartId>,
    pub options: DownloadOptions,
    pub context: PreparationContext,
    pub document_tree: Option<DocumentTreeDirectory>,
    pub scheduled_at: Option<DateTime<Utc>>,
    pub speed_limit: Option<u64>,
    pub policy: DuplicateTaskPolicy,
}

struct PendingPlan {
    tasks: Vec<DownloadTask>,
    strategy: bdl_core::naming::DuplicateNamingStrategy,
    account_revision: u64,
    recovered: HashSet<String>,
}

// Failure removal is part of the queue transaction. If preparation is blocked
// or a duplicate still needs confirmation, the old failure remains actionable.
struct PreparationStep {
    processed: usize,
    recovered: HashSet<String>,
}

struct Entry {
    job: PreparationJob,
    token: FetchCancelToken,
    pause: watch::Sender<bool>,
    plan: Option<PendingPlan>,
    retry: Option<Box<RetryPlan>>,
}

impl Entry {
    fn can_retry(&self) -> bool {
        self.retry.is_some()
            && !self.job.failures.is_empty()
            && matches!(
                self.job.status,
                PreparationStatus::Completed | PreparationStatus::Failed
            )
    }
}

pub(crate) struct PreparationRegistry {
    // Capacity checks must serialize with insertion; readers of the list
    // must remain independent of the native service startup.
    registration: Mutex<()>,
    entries: Mutex<HashMap<String, Entry>>,
    gate: Semaphore,
}

impl Default for PreparationRegistry {
    fn default() -> Self {
        Self {
            registration: Mutex::new(()),
            entries: Mutex::new(HashMap::new()),
            gate: Semaphore::new(1),
        }
    }
}

impl PreparationRegistry {
    pub(crate) fn restore(storage: &mut bdl_core::storage::TaskStorage) -> BdlResult<Self> {
        let registry = Self::default();
        for value in storage.preparation_records()? {
            let mut job: PreparationJob = serde_json::from_value(value)?;
            if job.status.active() {
                for batch in storage.preparation_batches(&job.id)? {
                    job.processed = batch.processed;
                    job.skipped_existing = batch.skipped_existing;
                    job.created += batch.task_ids.len();
                    job.created_task_ids
                        .get_or_insert_with(Vec::new)
                        .extend(batch.task_ids);
                }
                job.status = PreparationStatus::Interrupted;
                job.duplicates.clear();
                job.error = Some(CommandError {
                    problem: Some(Box::new(ErrorCode::QueuePreparationInterrupted.into())),
                    code: "preparation_interrupted".into(),
                    message: "上次任务准备因应用退出而中断，请重新提交。".into(),
                    detail: Some(format!("[stage=preparation_recovery] job_id={}", job.id)),
                });
                storage.save_preparation_record(
                    &job.id,
                    job.status.name(),
                    &serde_json::to_value(&job)?,
                )?;
            }
            registry.entries.lock().unwrap().insert(
                job.id.clone(),
                Entry {
                    job,
                    token: FetchCancelToken::new(),
                    pause: watch::channel(false).0,
                    plan: None,
                    retry: None,
                },
            );
        }
        Ok(registry)
    }
}

fn persist(state: &AppState, job: &PreparationJob) -> BdlResult<()> {
    state
        .storage
        .lock()
        .map_err(|_| BdlError::classified(ErrorCode::PlatformFailed, "任务准备记录不可用。"))?
        .save_preparation_record(&job.id, job.status.name(), &serde_json::to_value(job)?)
}

pub(crate) fn build_input(
    state: &AppState,
    request: SelectionCreateTasksRequest,
    mut tree: NormalizedSourceTree,
    id: String,
) -> CommandResult<PreparationInput> {
    if tree.source.id.0 != request.source_id {
        return Err(BdlError::classified(
            ErrorCode::QueueSelectionChanged,
            "提交的来源与所选内容不一致，请重新选择。",
        )
        .into());
    }
    let settings = state.settings()?;
    let document_tree = if request.download_workflow.is_some() {
        request.document_tree_output.clone()
    } else {
        request
            .document_tree_output
            .clone()
            .or_else(|| settings.document_tree_output.clone())
    };
    let work_dir = document_tree
        .as_ref()
        .map(|_| state.data_dir().join("downloads/work").join(&id));
    let options =
        crate::selection::download_options_from_request(&request, &settings, work_dir.clone())?;
    let requested = request
        .part_ids
        .iter()
        .cloned()
        .map(PartId)
        .collect::<Vec<_>>();
    let mut selected = crate::parse_session::normalize_selected_part_ids(&tree, &requested);
    if tree.source.kind.queues_whole_posts() || tree.source.kind.prepares_list_parts() {
        selected = crate::parse_session::selected_posts(&tree, &selected)
            .into_iter()
            .map(|(_, id)| id.clone())
            .collect();
    }
    let selected_ids: HashSet<_> = selected.iter().collect();
    // Empty position slots preserve {index}/episode numbering without retaining other videos.
    for item in tree.groups.iter_mut().flat_map(|group| &mut group.items) {
        if !item
            .parts
            .iter()
            .any(|part| selected_ids.contains(&part.id))
        {
            item.parts.clear();
            item.id.0.clear();
            item.title.clear();
            item.nfo_metadata = Default::default();
            item.owner_name = None;
            item.owner_mid = None;
            item.cover_url = None;
            item.duration_seconds = None;
            item.publish_date = None;
        }
    }
    if selected.is_empty() {
        return Err(
            BdlError::classified(ErrorCode::QueueSelectionMissing, "请选择要下载的内容。").into(),
        );
    }
    let scheduled_at =
        crate::selection::parse_future_schedule(request.scheduled_at.as_deref(), Utc::now())?;
    let speed_limit = crate::selection::parse_speed_limit(request.speed_limit_bytes_per_second)?;
    Ok(PreparationInput {
        tree,
        selected,
        options,
        context: state.preparation_context(id)?,
        document_tree,
        scheduled_at,
        speed_limit,
        policy: request.duplicate_policy,
    })
}

pub(crate) struct PlannedSelection {
    pub tasks: Vec<DownloadTask>,
    pub skipped: usize,
    pub unavailable: Vec<PreparationFailure>,
}

pub(crate) enum SelectionReport<'a, 'registry> {
    Job(&'a mut PreparationTurn<'registry>),
    Immediate(&'a mut Vec<PreparationFailure>),
}

pub(crate) async fn plan_input(
    state: &AppState,
    input: &PreparationInput,
    progress: Option<&mut PreparationTurn<'_>>,
) -> CommandResult<PlannedSelection> {
    let mut unavailable = Vec::new();
    let report = match progress {
        Some(turn) => Some(SelectionReport::Job(turn)),
        None if input.selected.len() > 1 => Some(SelectionReport::Immediate(&mut unavailable)),
        None => None,
    };
    let (tasks, skipped) =
        plan_selection(state, input.tree.clone(), &input.selected, input, 0, report).await?;
    Ok(PlannedSelection {
        tasks,
        skipped,
        unavailable,
    })
}

pub(crate) async fn plan_selection(
    state: &AppState,
    tree: NormalizedSourceTree,
    selected: &[PartId],
    input: &PreparationInput,
    item_index_offset: usize,
    progress: Option<SelectionReport<'_, '_>>,
) -> BdlResult<(Vec<DownloadTask>, usize)> {
    let (selected, mode) = if tree.source.kind.prepares_list_parts() {
        (
            crate::parse_session::expand_selected_posts(&tree, selected),
            SelectionPreparation::PostDetails,
        )
    } else {
        (selected.to_vec(), SelectionPreparation::Enqueue)
    };
    let prepared = state
        .prepare_selection_owned(
            tree,
            &selected,
            &input.options,
            &input.context,
            mode,
            progress,
        )
        .await?;
    let mut tasks = plan_queue_selection(
        &prepared.tree,
        &prepared.part_ids,
        &prepared.prepared_for_enqueue,
        &input.options,
        input.document_tree.as_ref(),
        item_index_offset,
    )?;
    let skipped = if prepared.tree.source.kind.queues_whole_posts() {
        0
    } else {
        prepared.part_ids.len().saturating_sub(tasks.len())
    };
    for task in &mut tasks {
        task.scheduled_at = input.scheduled_at;
        task.speed_limit_bytes_per_second = input.speed_limit;
        if task.media_selection.deferred.is_none() {
            set_document_tree_target(task, &input.options, input.document_tree.as_ref())?;
        }
    }
    Ok((tasks, skipped))
}

type ItemLocation<'a> = (usize, &'a NormalizedGroup, &'a NormalizedItem);

fn item_locations(tree: &NormalizedSourceTree) -> HashMap<&PartId, ItemLocation<'_>> {
    let mut locations = HashMap::new();
    let items = tree
        .groups
        .iter()
        .flat_map(|group| group.items.iter().map(move |item| (group, item)));
    for (index, (group, item)) in items.enumerate() {
        for part in &item.parts {
            locations.entry(&part.id).or_insert((index, group, item));
        }
    }
    locations
}

async fn plan_item(
    state: &AppState,
    input: &PreparationInput,
    locations: &HashMap<&PartId, ItemLocation<'_>>,
    selected: &[PartId],
    offset: usize,
) -> BdlResult<(Vec<DownloadTask>, usize)> {
    let &(index, group, item) = selected
        .first()
        .and_then(|id| locations.get(id))
        .ok_or_else(|| {
            BdlError::classified(
                ErrorCode::QueueSelectionChanged,
                "这项内容已不在列表中，请重新加载。",
            )
        })?;
    let tree = NormalizedSourceTree {
        source: input.tree.source.clone(),
        groups: vec![NormalizedGroup {
            section_count: None,
            section_cover_url: None,
            id: group.id.clone(),
            kind: group.kind.clone(),
            title: group.title.clone(),
            page: None,
            items: vec![item.clone()],
        }],
    };
    plan_selection(
        state,
        tree,
        selected,
        input,
        index.saturating_add(offset),
        None,
    )
    .await
}

pub(crate) async fn plan_background_batch(
    state: &AppState,
    input: &PreparationInput,
    part_ids: Vec<String>,
    item_index_offset: usize,
) -> BdlResult<(Vec<DownloadTask>, BackgroundEnqueueResult)> {
    if input.tree.source.kind.queues_whole_posts() {
        let (tasks, skipped) = plan_selection(
            state,
            input.tree.clone(),
            &input.selected,
            input,
            item_index_offset,
            None,
        )
        .await?;
        return Ok((
            tasks,
            BackgroundEnqueueResult {
                skipped,
                processed_part_ids: part_ids,
                ..Default::default()
            },
        ));
    }
    let locations = item_locations(&input.tree);
    let mut tasks = Vec::new();
    let mut planned_ids = HashSet::new();
    let mut result = BackgroundEnqueueResult::default();
    for part_id in part_ids {
        let id = PartId(part_id.clone());
        let selected = if locations.contains_key(&id) {
            vec![id]
        } else {
            crate::parse_session::normalize_selected_part_ids(&input.tree, &[id])
        };
        let planned = plan_item(state, input, &locations, &selected, item_index_offset).await;
        match planned {
            Ok((planned, skipped)) => {
                result.skipped += skipped;
                for task in planned {
                    if planned_ids.insert(task.id.clone()) {
                        tasks.push(task);
                    } else {
                        result.skipped += 1;
                    }
                }
            }
            Err(error) => {
                let blocked = preparation_blocking_codes().contains(&error.public_condition().code);
                let command_error = crate::events::journal_runtime_error(
                    state,
                    "selection_enqueue_batch",
                    CommandError::from(error).with_context(&format!(
                        "[stage=enqueue_batch] operation_id={} part_id={part_id}",
                        input.context.operation_id
                    )),
                )
                .await;
                if blocked {
                    result.blocked = Some(command_error);
                    break;
                }
                let title = selected
                    .first()
                    .and_then(|id| {
                        let (_, _, item) = locations.get(id)?;
                        item.parts.iter().find(|part| part.id == *id)
                    })
                    .map_or(part_id.as_str(), |part| part.title.as_str());
                result.failures.push(PreparationFailure {
                    part_id: part_id.clone(),
                    title: bdl_core::account::redact_sensitive(title),
                    error: command_error,
                });
            }
        }
        result.processed_part_ids.push(part_id);
    }
    Ok((tasks, result))
}

pub(crate) async fn materialize_queued_download(
    state: &AppState,
    queued: &DownloadTask,
    token: &FetchCancelToken,
) -> BdlResult<Option<DownloadTask>> {
    let mut queued = queued.clone();
    let deferred = queued
        .media_selection
        .deferred
        .as_ref()
        .expect("deferred task");
    let mut context = state.preparation_context(uuid::Uuid::new_v4().to_string())?;
    context.cooldown = crate::parse_pacing::CooldownBehavior::Wait;
    if deferred.whole_post {
        let details = state
            .prepare_selection_owned(
                deferred.source_tree(),
                std::slice::from_ref(deferred.part_id()),
                &deferred.options,
                &context,
                SelectionPreparation::PostDetails,
                None,
            )
            .await?;
        let parts = deferred.post_parts(&details.tree);
        state.check_account_revision(context.account_revision)?;
        let Some(staged) = state.stage_post_parts(&queued, parts, token)? else {
            return Ok(None);
        };
        queued = staged;
    }
    let mut deferred = queued
        .media_selection
        .deferred
        .as_deref()
        .expect("deferred task")
        .clone();
    if queued.is_copy() {
        deferred.options.duplicate_naming_strategy = DuplicateNamingStrategy::AppendSuffix;
    }
    let prepared = state
        .prepare_selection_owned(
            deferred.source_tree(),
            std::slice::from_ref(deferred.part_id()),
            &deferred.options,
            &context,
            SelectionPreparation::Refresh,
            None,
        )
        .await?;
    let mut reserved = queued
        .media_selection
        .post
        .iter()
        .flat_map(|post| &post.finished)
        .flat_map(DownloadTask::file_paths)
        .collect();
    let mut planned = deferred.plan_with_reservations(&prepared.tree, &mut reserved)?;
    if let Some(task) = &mut planned {
        set_document_tree_target(task, &deferred.options, deferred.document_tree.as_ref())?;
    }
    state.check_account_revision(context.account_revision)?;
    state.commit_queued_download(
        &queued,
        planned,
        deferred.options.duplicate_naming_strategy,
        token,
    )
}

fn set_document_tree_target(
    task: &mut DownloadTask,
    options: &DownloadOptions,
    directory: Option<&DocumentTreeDirectory>,
) -> BdlResult<()> {
    if let Some(directory) = directory {
        let relative = task
            .output_path
            .strip_prefix(&options.output_dir)
            .map_err(|_| {
                BdlError::classified(
                    ErrorCode::FileUnsafePath,
                    "Android 工作路径超出应用私有目录。",
                )
            })?;
        task.export_target = Some(DownloadExportTarget::DocumentTree {
            tree_uri: directory.tree_uri.clone(),
            relative_path: portable_relative_path(relative)?,
            duplicate_naming_strategy: options.duplicate_naming_strategy,
            document_uri: None,
        });
    }
    Ok(())
}

pub(crate) fn commit(
    state: &AppState,
    tasks: Vec<DownloadTask>,
    skipped: usize,
    policy: DuplicateTaskPolicy,
    strategy: bdl_core::naming::DuplicateNamingStrategy,
) -> CommandResult<SelectionCreateTasksResult> {
    let outcome = state.enqueue_tasks_with_duplicate_policy(tasks, policy, strategy)?;
    Ok(selection_result(outcome, skipped))
}

fn selection_result(
    outcome: DuplicateTaskEnqueueResult,
    skipped: usize,
) -> SelectionCreateTasksResult {
    SelectionCreateTasksResult {
        created: outcome.inserted,
        unavailable: Vec::new(),
        skipped_existing: skipped + outcome.skipped_existing,
        duplicates: outcome
            .duplicates
            .into_iter()
            .map(duplicate_match)
            .collect(),
        requires_confirmation: outcome.requires_confirmation,
    }
}

fn duplicate_match(duplicate: crate::state::DuplicateTaskMatch) -> DuplicateTaskMatch {
    DuplicateTaskMatch {
        proposed_task_id: duplicate.proposed_task_id,
        title: duplicate.title,
        existing_task_id: duplicate.existing_task_id,
        existing_status: duplicate.existing_status,
    }
}

fn commit_prepared_job(
    state: &AppState,
    job: &mut PreparationJob,
    tasks: Vec<DownloadTask>,
    skipped: usize,
    policy: DuplicateTaskPolicy,
    strategy: DuplicateNamingStrategy,
    step: &PreparationStep,
) -> CommandResult<SelectionCreateTasksResult> {
    let processed = step.processed;
    let confirming = job.status == PreparationStatus::AwaitingConfirmation;
    let previous_skipped = job.skipped_existing;
    let skipped_total = |outcome: &DuplicateTaskEnqueueResult| {
        previous_skipped
            + skipped
            + outcome.skipped_existing
            + if policy == DuplicateTaskPolicy::Skip {
                outcome.duplicates.len()
            } else {
                0
            }
    };
    let apply = |updated: &mut PreparationJob, outcome: &DuplicateTaskEnqueueResult| {
        if !outcome.requires_confirmation && !step.recovered.is_empty() {
            updated
                .failures
                .retain(|failure| !step.recovered.contains(&failure.part_id));
        }
        updated.created += outcome.inserted.len();
        updated
            .created_task_ids
            .get_or_insert_with(Vec::new)
            .extend(outcome.inserted.iter().map(|task| task.id.clone()));
        updated.skipped_existing = skipped_total(outcome);
        if confirming {
            updated.duplicates.clear();
        } else {
            updated
                .duplicates
                .extend(outcome.duplicates.iter().cloned().map(duplicate_match));
        }
        updated.processed = processed;
        updated.status = if processed < updated.total {
            PreparationStatus::Preparing
        } else if policy == DuplicateTaskPolicy::Ask && !updated.duplicates.is_empty() {
            PreparationStatus::AwaitingConfirmation
        } else {
            PreparationStatus::Completed
        };
        updated.error = None;
    };
    let outcome = state.enqueue_prepared_tasks(tasks, policy, strategy, &job.id, |outcome| {
        if processed < job.total && step.recovered.is_empty() {
            return Ok(PreparationWrite::Batch {
                processed,
                skipped_existing: skipped_total(outcome),
            });
        }
        let mut snapshot = job.clone();
        apply(&mut snapshot, outcome);
        Ok(PreparationWrite::Snapshot {
            status: snapshot.status.name(),
            record: serde_json::to_value(&snapshot)?,
        })
    })?;
    apply(job, &outcome);
    Ok(selection_result(outcome, skipped))
}

fn save_failure(state: &AppState, job: &mut PreparationJob) {
    if let Err(error) = persist(state, job) {
        let primary = job.error.take().expect("preparation failure has a cause");
        job.error = Some(primary.with_context(&format!(
            "[stage=preparation_failure_record] job_id={} {}",
            job.id,
            CommandError::from(error).diagnostic_message(),
        )));
    }
}

pub(crate) async fn publish(
    app: &AppHandle,
    state: &AppState,
    result: &SelectionCreateTasksResult,
) {
    if !result.created.is_empty() {
        if let Err(error) = crate::events::emit(
            app,
            crate::events::QUEUE_TASKS_ADDED,
            &result
                .created
                .iter()
                .map(crate::queue_view::QueueTaskSnapshot::from)
                .collect::<Vec<_>>(),
        ) {
            crate::events::report_runtime_error(app, state, "publish_prepared_task", error).await;
        }
        // Claim download protection before the preparation lease is released.
        // Queue workers also recheck the queue under this same lock on exit.
        if let Err(error) = state.sync_download_activity() {
            crate::events::report_runtime_error(app, state, "handoff_prepared_tasks", error.into())
                .await;
        }
        crate::queue_worker::start(app);
    }
}

pub(crate) fn register(
    state: &AppState,
    input: &PreparationInput,
    origin: String,
) -> CommandResult<(PreparationJob, FetchCancelToken)> {
    let job = PreparationJob {
        id: input.context.operation_id.clone(),
        title: input.tree.source.title.clone(),
        source_id: input.tree.source.id.0.clone(),
        input: bdl_core::account::redact_sensitive(&input.tree.source.input),
        origin: bdl_core::account::redact_sensitive(&origin),
        status: PreparationStatus::Queued,
        processed: 0,
        total: input.selected.len(),
        created: 0,
        created_task_ids: None,
        skipped_existing: 0,
        duplicates: vec![],
        failures: vec![],
        can_retry: false,
        error: None,
        created_at: Utc::now().to_rfc3339(),
    };
    register_job(state, job)
}

fn register_job(
    state: &AppState,
    job: PreparationJob,
) -> CommandResult<(PreparationJob, FetchCancelToken)> {
    let token = FetchCancelToken::new();
    register_attempt(state, &job.id, |entries| {
        persist(state, &job)?;
        entries.insert(
            job.id.clone(),
            Entry {
                job: job.clone(),
                token: token.clone(),
                pause: watch::channel(false).0,
                plan: None,
                retry: None,
            },
        );
        Ok(())
    })?;
    Ok((job, token))
}

fn register_attempt<T>(
    state: &AppState,
    lease: &str,
    register: impl FnOnce(&mut HashMap<String, Entry>) -> CommandResult<T>,
) -> CommandResult<T> {
    let _registration = state
        .preparations
        .registration
        .lock()
        .map_err(|_| BdlError::classified(ErrorCode::PlatformFailed, "无法登记准备任务。"))?;
    {
        let entries = state.preparations.entries.lock().unwrap();
        if entries
            .values()
            .filter(|entry| entry.job.status.active())
            .count()
            >= 20
        {
            return Err(BdlError::classified(
                ErrorCode::QueuePreparationFull,
                "已有20批任务正在准备，请稍后再提交。",
            )
            .into());
        }
    }
    let execution = state.task_execution();
    execution.set_preparation_active(lease, true)?;
    let result = register(&mut state.preparations.entries.lock().unwrap());
    result.map_err(|mut error| {
        if let Err(release) = execution.set_preparation_active(lease, false) {
            error = error.with_context(&format!("[stage=release_preparation] {release}"));
        }
        error
    })
}

#[tauri::command]
pub async fn selection_submit_tasks(
    app: AppHandle,
    state: tauri::State<'_, AppState>,
    request: SelectionCreateTasksRequest,
    snapshot: NormalizedSourceTree,
    origin: String,
) -> CommandResult<PreparationJob> {
    let id = uuid::Uuid::new_v4().to_string();
    let input = build_input(&state, request, snapshot, id.clone())?;
    let (job, token) = register(&state, &input, origin)?;
    spawn_preparation(app, input, token, id);
    Ok(job)
}

fn spawn_preparation(
    app: AppHandle,
    input: PreparationInput,
    token: FetchCancelToken,
    lease: String,
) {
    let id = input.context.operation_id.clone();
    let requested_parts = input.selected.len();
    tauri::async_runtime::spawn(async move {
        let state = app.state::<AppState>();
        let handle = &app;
        let shared = state.inner();
        let result = run(shared, input, token, |outcome| async move {
            publish(handle, shared, &outcome).await;
        })
        .await;
        if let Err(error) = result
            && let Some(error) = fail_attempt(&state, &id, error, requested_parts)
        {
            crate::events::report_runtime_error(&app, &state, "task_preparation", error).await;
        }
        if let Err(error) = state.task_execution().set_preparation_active(&lease, false) {
            crate::events::report_runtime_error(
                &app,
                &state,
                "stop_preparation_execution",
                error.into(),
            )
            .await;
        }
    });
}

fn fail_attempt(
    state: &AppState,
    id: &str,
    error: CommandError,
    requested_parts: usize,
) -> Option<CommandError> {
    let mut entries = state.preparations.entries.lock().unwrap();
    let entry = entries
        .get_mut(id)
        .filter(|entry| entry.job.status.active())?;
    entry.job.mark_failed(error, requested_parts);
    entry.plan = None;
    save_failure(state, &mut entry.job);
    entry.job.error.clone()
}

// A paused batch yields its slot between items while keeping the hydrated tree.
pub(crate) struct PreparationTurn<'a> {
    checkpoint_every: usize,
    batch: bool,
    processed_before: usize,
    retrying: bool,
    recovered: HashSet<String>,
    registry: &'a PreparationRegistry,
    id: &'a str,
    pause: watch::Receiver<bool>,
    permit: Option<SemaphorePermit<'a>>,
}

impl SelectionReport<'_, '_> {
    pub(crate) async fn record_unavailable(
        &mut self,
        state: &AppState,
        tree: &NormalizedSourceTree,
        part_id: &PartId,
        error: BdlError,
    ) -> BdlResult<()> {
        // A generic upstream failure can be account-wide. Only a definitive
        // video-view response is safe to remove from a submitted list.
        if error.public_condition().code != ErrorCode::ParseVideoUnavailable
            || matches!(self, Self::Job(turn) if !turn.batch)
        {
            return Err(error);
        }
        let title = crate::parse_session::find_part(tree, part_id)
            .map_or(part_id.0.as_str(), |part| part.title.as_str());
        let (command, error) = match self {
            Self::Job(turn) => (
                "task_preparation",
                CommandError::from(error).with_context(&format!(
                    "[stage=task_preparation] job_id={} part_id={}",
                    turn.id, part_id.0
                )),
            ),
            Self::Immediate(_) => ("selection_create_tasks", CommandError::from(error)),
        };
        let failure = PreparationFailure {
            part_id: part_id.0.clone(),
            title: bdl_core::account::redact_sensitive(title),
            error: crate::events::journal_runtime_error(state, command, error).await,
        };
        match self {
            Self::Job(turn) => turn.record_failure(failure).await,
            Self::Immediate(failures) => {
                failures.push(failure);
                Ok(())
            }
        }
    }
}

impl PreparationTurn<'_> {
    fn step(&mut self, processed: usize) -> PreparationStep {
        PreparationStep {
            processed: self.processed_before + processed,
            recovered: std::mem::take(&mut self.recovered),
        }
    }

    async fn record_failure(&mut self, failure: PreparationFailure) -> BdlResult<()> {
        self.recovered.remove(&failure.part_id);
        self.with_entry(|entry| {
            if entry.retry.is_some()
                && let Some(previous) = entry
                    .job
                    .failures
                    .iter_mut()
                    .find(|prior| prior.part_id == failure.part_id)
            {
                *previous = failure;
            } else {
                entry.job.failures.push(failure);
            }
            Ok(())
        })
        .await
    }

    pub(crate) async fn progress(
        &mut self,
        state: &AppState,
        processed: usize,
        total: usize,
    ) -> BdlResult<()> {
        let checkpoint_every = self.checkpoint_every;
        let starting = processed == 0;
        let processed = self.processed_before + processed;
        let total = self.processed_before + total;
        self.with_entry(|entry| {
            entry.job.status = PreparationStatus::Preparing;
            entry.job.processed = processed;
            entry.job.total = total.max(entry.job.total);
            if starting || (processed < total && processed.is_multiple_of(checkpoint_every)) {
                persist(state, &entry.job)?;
            }
            Ok(())
        })
        .await
    }

    async fn with_entry<T, E: From<BdlError>>(
        &mut self,
        action: impl FnOnce(&mut Entry) -> Result<T, E>,
    ) -> Result<T, E> {
        let interrupted =
            || BdlError::classified(ErrorCode::QueuePreparationInterrupted, "准备任务已结束。");
        loop {
            if *self.pause.borrow() {
                self.permit.take();
                self.pause
                    .wait_for(|paused| !*paused)
                    .await
                    .map_err(|_| interrupted())?;
            }
            if self.permit.is_none() {
                self.permit = Some(
                    self.registry
                        .gate
                        .acquire()
                        .await
                        .map_err(|_| interrupted())?,
                );
            }
            let mut entries = self.registry.entries.lock().unwrap();
            let entry = entries.get_mut(self.id).ok_or_else(interrupted)?;
            match entry.job.status {
                PreparationStatus::Paused => continue,
                PreparationStatus::Queued | PreparationStatus::Preparing => return action(entry),
                _ => return Err(interrupted().into()),
            }
        }
    }
}

fn commit_selection(
    state: &AppState,
    entry: &mut Entry,
    input: &PreparationInput,
    tasks: Vec<DownloadTask>,
    skipped: usize,
    step: PreparationStep,
) -> CommandResult<SelectionCreateTasksResult> {
    let account_revision = input.context.account_revision;
    state.check_account_revision(account_revision)?;
    let strategy = input.options.duplicate_naming_strategy;
    let result = commit_prepared_job(
        state,
        &mut entry.job,
        tasks.clone(),
        skipped,
        input.policy,
        strategy,
        &step,
    )?;
    // Hold only videos that need a decision. Confirm them together after the last video.
    if result.requires_confirmation {
        let plan = entry.plan.get_or_insert_with(|| PendingPlan {
            tasks: Vec::new(),
            strategy,
            account_revision,
            recovered: HashSet::new(),
        });
        plan.tasks.extend(tasks);
        plan.recovered.extend(step.recovered);
    }
    if entry.job.processed == entry.job.total {
        entry.retry = (!entry.job.failures.is_empty())
            .then(|| Box::new(RetryPlan::capture(input, &entry.job.failures)));
    }
    Ok(result)
}

#[tauri::command]
pub async fn preparation_retry(
    app: AppHandle,
    state: tauri::State<'_, AppState>,
    job_id: String,
    part_id: Option<String>,
) -> CommandResult<PreparationJob> {
    // A previous run may still be publishing the last queue update.
    let lease = uuid::Uuid::new_v4().to_string();
    let (job, input, token) = register_retry(&state, &job_id, part_id.as_deref(), &lease)?;
    spawn_preparation(app, input, token, lease);
    Ok(job)
}

pub(crate) async fn run<F: Future<Output = ()>>(
    state: &AppState,
    input: PreparationInput,
    token: FetchCancelToken,
    publish_batch: impl Fn(SelectionCreateTasksResult) -> F,
) -> CommandResult<()> {
    let id = input.context.operation_id.clone();
    let (pause, total, retrying) = {
        let entries = state.preparations.entries.lock().unwrap();
        let Some(entry) = entries.get(&id) else {
            return Ok(());
        };
        (
            entry.pause.subscribe(),
            entry.job.total,
            entry.retry.is_some(),
        )
    };
    let checkpoint_every = input
        .tree
        .groups
        .iter()
        .filter_map(|group| group.page.as_ref())
        .find(|page| page.page_size > 0)
        .map_or(20, |page| page.page_size as usize);
    let processed_before = total.saturating_sub(input.selected.len());
    let mut turn = PreparationTurn {
        batch: total > 1,
        processed_before,
        retrying,
        recovered: HashSet::new(),
        registry: &state.preparations,
        id: &id,
        pause,
        permit: None,
        checkpoint_every,
    };
    if input.tree.source.kind.prepares_list_parts() {
        let locations = item_locations(&input.tree);
        for (index, id) in input.selected.iter().enumerate() {
            let work = async {
                // Each item already checkpoints its progress in the enqueue transaction.
                if index == 0 {
                    turn.progress(state, 0, input.selected.len()).await?;
                } else {
                    turn.with_entry(|_| Ok::<_, BdlError>(())).await?;
                }
                let (tasks, skipped) =
                    match plan_item(state, &input, &locations, std::slice::from_ref(id), 0).await {
                        Ok(planned) => {
                            if turn.retrying {
                                turn.recovered.insert(id.0.clone());
                            }
                            planned
                        }
                        Err(error) => {
                            SelectionReport::Job(&mut turn)
                                .record_unavailable(state, &input.tree, id, error)
                                .await?;
                            if index + 1 < input.selected.len() {
                                turn.progress(state, index + 1, input.selected.len())
                                    .await?;
                                return Ok::<_, CommandError>(None);
                            }
                            (Vec::new(), 0)
                        }
                    };
                let step = turn.step(index + 1);
                turn.with_entry(|entry| {
                    commit_selection(state, entry, &input, tasks, skipped, step)
                })
                .await
                .map(Some)
            };
            let result = tokio::select! {
                biased;
                _ = token.cancelled() => return Ok(()),
                result = work => result?,
            };
            // Once committed, the queue must be notified even if the remaining preparation is stopped.
            if let Some(result) = result {
                publish_batch(result).await;
            }
        }
    } else {
        let work = async {
            turn.with_entry(|_| Ok::<_, BdlError>(())).await?;
            if turn.retrying {
                turn.recovered
                    .extend(input.selected.iter().map(|id| id.0.clone()));
            }
            let planned = plan_input(state, &input, Some(&mut turn)).await?;
            let step = turn.step(input.selected.len());
            turn.with_entry(|entry| {
                commit_selection(state, entry, &input, planned.tasks, planned.skipped, step)
            })
            .await
        };
        let result = tokio::select! {
            biased;
            _ = token.cancelled() => return Ok(()),
            result = work => result?,
        };
        publish_batch(result).await;
    }
    Ok(())
}

#[tauri::command]
pub fn preparation_list(state: tauri::State<'_, AppState>) -> Vec<PreparationJob> {
    state.preparation_jobs()
}

#[tauri::command]
pub fn preparation_cancel(state: tauri::State<'_, AppState>, job_id: String) -> CommandResult<()> {
    state.cancel_preparation(&job_id)
}

#[tauri::command]
pub fn preparation_set_paused(
    state: tauri::State<'_, AppState>,
    job_id: String,
    paused: bool,
) -> CommandResult<()> {
    state.set_preparation_paused(&job_id, paused)
}

impl AppState {
    pub(crate) fn set_preparation_paused(&self, id: &str, paused: bool) -> CommandResult<()> {
        let mut entries = self.preparations.entries.lock().unwrap();
        let Some(entry) = entries.get_mut(id) else {
            return Ok(());
        };
        let status = match (entry.job.status, paused) {
            (PreparationStatus::Queued | PreparationStatus::Preparing, true) => {
                PreparationStatus::Paused
            }
            (PreparationStatus::Paused, false) => PreparationStatus::Queued,
            _ => return Ok(()),
        };
        let mut updated = entry.job.clone();
        updated.status = status;
        persist(self, &updated)?;
        entry.job = updated;
        entry.pause.send_replace(paused);
        Ok(())
    }

    pub(crate) fn preparation_jobs(&self) -> Vec<PreparationJob> {
        let mut entries = self.preparations.entries.lock().unwrap();
        let mut terminal = entries
            .values()
            .filter(|entry| !entry.job.status.active())
            .map(|entry| (entry.job.created_at.clone(), entry.job.id.clone()))
            .collect::<Vec<_>>();
        terminal.sort_by(|left, right| right.0.cmp(&left.0));
        for (_, id) in terminal.into_iter().skip(100) {
            entries.remove(&id);
        }
        let mut jobs = entries
            .values()
            .map(|entry| {
                let mut job = entry.job.clone();
                job.can_retry = entry.can_retry();
                if let Some(plan) = &entry.plan {
                    job.failures
                        .retain(|failure| !plan.recovered.contains(&failure.part_id));
                }
                job
            })
            .collect::<Vec<_>>();
        jobs.sort_by(|left, right| right.created_at.cmp(&left.created_at));
        jobs
    }
    pub(crate) fn cancel_preparation(&self, id: &str) -> CommandResult<()> {
        let mut entries = self.preparations.entries.lock().unwrap();
        if let Some(entry) = entries
            .get_mut(id)
            .filter(|entry| entry.job.status.active())
        {
            let mut updated = entry.job.clone();
            updated.status = PreparationStatus::Cancelled;
            persist(self, &updated)?;
            entry.job = updated;
            entry.plan = None;
            entry.retry = None;
            entry.token.cancel();
            self.cancel_parse(id, crate::parse_control::CancelReason::StopRequested);
        }
        Ok(())
    }
    pub(crate) fn cancel_account_preparations(&self) {
        let mut entries = self.preparations.entries.lock().unwrap();
        for entry in entries.values_mut() {
            entry.retry = None;
            if !entry.job.status.active() {
                continue;
            }
            entry.token.cancel();
            self.cancel_parse(
                &entry.job.id,
                crate::parse_control::CancelReason::AccountChanged,
            );
            entry.plan = None;
            entry.job.status = PreparationStatus::Failed;
            entry.job.error = Some(CommandError {
                problem: Some(Box::new(ErrorCode::AccountChanged.into())),
                code: "account_changed".into(),
                message: "账号已变化，任务准备已停止，请重新提交。".into(),
                detail: Some(format!(
                    "job_id={} cancel_reason=account_changed",
                    entry.job.id
                )),
            });
            save_failure(self, &mut entry.job);
        }
    }
}

#[tauri::command]
pub async fn preparation_confirm(
    app: AppHandle,
    state: tauri::State<'_, AppState>,
    job_id: String,
    policy: DuplicateTaskPolicy,
) -> CommandResult<()> {
    if matches!(policy, DuplicateTaskPolicy::Ask) {
        return Err(BdlError::classified(
            ErrorCode::QueueDuplicatePolicy,
            "请选择重复任务处理方式。",
        )
        .into());
    }
    let result = confirm_prepared(&state, &job_id, policy)?;
    publish(&app, &state, &result).await;
    Ok(())
}

pub(crate) fn confirm_prepared(
    state: &AppState,
    job_id: &str,
    policy: DuplicateTaskPolicy,
) -> CommandResult<SelectionCreateTasksResult> {
    let mut entries = state.preparations.entries.lock().unwrap();
    let entry = entries
        .get_mut(job_id)
        .ok_or_else(|| BdlError::classified(ErrorCode::QueueTaskMissing, "未找到准备任务。"))?;
    let plan = entry.plan.as_ref().ok_or_else(|| {
        BdlError::classified(ErrorCode::QueueTransitionBlocked, "该任务当前无需确认。")
    })?;
    if entry.job.status != PreparationStatus::AwaitingConfirmation {
        return Err(BdlError::classified(
            ErrorCode::QueueTransitionBlocked,
            "请等待任务准备完成。",
        )
        .into());
    }
    state.check_account_revision(plan.account_revision)?;
    let step = PreparationStep {
        processed: entry.job.total,
        recovered: plan.recovered.clone(),
    };
    let result = commit_prepared_job(
        state,
        &mut entry.job,
        plan.tasks.clone(),
        0,
        policy,
        plan.strategy,
        &step,
    )?;
    entry.plan = None;
    if entry.job.failures.is_empty() {
        entry.retry = None;
    }
    Ok(result)
}

#[tauri::command]
pub fn preparation_dismiss(state: tauri::State<'_, AppState>, job_id: String) -> CommandResult<()> {
    let mut entries = state.preparations.entries.lock().unwrap();
    if entries
        .get(&job_id)
        .is_some_and(|entry| entry.job.status.active())
    {
        return Err(
            BdlError::classified(ErrorCode::QueueTransitionBlocked, "请先停止任务准备。").into(),
        );
    }
    state
        .storage
        .lock()
        .unwrap()
        .delete_preparation_record(&job_id)?;
    entries.remove(&job_id);
    Ok(())
}

#[cfg(test)]
mod batch_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::task_execution::{
        NotificationPermissionState, TaskExecutionBackend, TaskExecutionBackendImpl,
    };
    use std::sync::{Arc, OnceLock, Weak};

    fn queued_job() -> PreparationJob {
        PreparationJob {
            id: "job".into(),
            source_id: "fixture".into(),
            title: "fixture".into(),
            input: String::new(),
            origin: String::new(),
            created_at: Utc::now().to_rfc3339(),
            status: PreparationStatus::Queued,
            processed: 0,
            total: 1,
            created: 0,
            created_task_ids: None,
            skipped_existing: 0,
            duplicates: vec![],
            failures: vec![],
            can_retry: false,
            error: None,
        }
    }

    #[tokio::test]
    async fn failed_video_keeps_its_cause_and_progress_after_reopening() {
        let dir = tempfile::tempdir().unwrap();
        drop(bdl_core::storage::TaskStorage::open(dir.path().join("tasks.sqlite")).unwrap());
        let open = || {
            AppState::new_with_secure_store(
                dir.path(),
                dir.path().join("downloads"),
                crate::secure_store::SecureStore::in_memory(),
            )
            .unwrap()
        };
        let mut job = PreparationJob {
            origin: "library".into(),
            processed: 2,
            total: 5_000,
            ..queued_job()
        };
        {
            let state = open();
            let operation = state.parse_control.begin(&job.id, "prepare_selection");
            operation.target("part_id=blocked item=3/5000".into());
            let error = operation
                .run(async {
                    Err::<(), _>(BdlError::classified(
                        ErrorCode::ParseVideoUnavailable,
                        "video view returned code=62002: 稿件不可见",
                    ))
                })
                .await
                .unwrap_err();
            job.mark_failed(error.into(), 5_000);
            save_failure(&state, &mut job);
        }
        let restored = open().preparation_jobs().pop().unwrap();
        assert_eq!(restored.status, PreparationStatus::Failed);
        assert_eq!(
            (restored.processed, restored.total, restored.created),
            (2, 5_000, 0)
        );
        assert_eq!(restored.error, job.error);
        let error = restored.error.unwrap();
        assert_eq!(
            error.problem.unwrap().condition.code,
            ErrorCode::ParseVideoUnavailable
        );
        let detail = error.detail.unwrap();
        assert!(detail.contains("part_id=blocked"));
        assert!(detail.contains("code=62002"));
        assert!(detail.contains("requested_parts=5000"));
        assert!(detail.contains("processed=2/5000"));
    }

    struct Probe {
        state: Arc<OnceLock<Weak<AppState>>>,
        calls: Arc<Mutex<Vec<bool>>>,
    }

    impl TaskExecutionBackendImpl for Probe {
        fn set_active(&self, active: bool) -> BdlResult<()> {
            let state = self.state.get().unwrap().upgrade().unwrap();
            assert!(state.queue.tasks.try_lock().is_ok());
            assert!(state.queue.cancellations.try_lock().is_ok());
            assert!(state.preparations.entries.try_lock().is_ok());
            assert!(state.storage.try_lock().is_ok());
            self.calls.lock().unwrap().push(active);
            Ok(())
        }
        fn sync_scheduled_wakeups(&self, _: &[i64]) -> BdlResult<()> {
            Ok(())
        }
        fn notification_permission_state(&self) -> BdlResult<NotificationPermissionState> {
            Ok(NotificationPermissionState::Unsupported)
        }
        fn request_notification_permission(&self) -> BdlResult<NotificationPermissionState> {
            self.notification_permission_state()
        }
    }

    #[test]
    fn native_activity_keeps_other_owners_alive_and_releases_data_locks() {
        let dir = tempfile::tempdir().unwrap();
        let shared = Arc::new(OnceLock::new());
        let calls = Arc::new(Mutex::new(Vec::new()));
        let execution = TaskExecutionBackend::from_impl(Probe {
            state: shared.clone(),
            calls: calls.clone(),
        });
        drop(bdl_core::storage::TaskStorage::open(dir.path().join("tasks.sqlite")).unwrap());
        let state = Arc::new(
            AppState::new_with_platform_backends(
                dir.path(),
                dir.path().join("downloads"),
                crate::secure_store::SecureStore::in_memory(),
                crate::mobile_storage::MobileStorage::unsupported(),
                crate::media_mux::MediaMuxBackend::unsupported(),
                execution.clone(),
            )
            .unwrap(),
        );
        shared.set(Arc::downgrade(&state)).unwrap();
        register_job(&state, queued_job()).unwrap();
        assert!(!state.sync_download_activity().unwrap());
        state.register_task_cancel_token("download").unwrap();
        assert!(state.sync_download_activity().unwrap());
        execution.set_preparation_active("job", false).unwrap();
        state.clear_task_cancel_token("download").unwrap();
        assert!(!state.sync_download_activity().unwrap());
        assert_eq!(*calls.lock().unwrap(), [true, true, true, true, false]);
    }
}
