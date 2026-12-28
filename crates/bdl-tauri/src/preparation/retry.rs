//! Keep failed list entries available for explicit retry in the original account session.
use super::{
    AppState, BdlError, CommandResult, DateTime, DocumentTreeDirectory, DownloadOptions,
    DuplicateTaskPolicy, ErrorCode, FetchCancelToken, HashSet, NormalizedGroup,
    NormalizedSourceTree, PartId, PreparationFailure, PreparationInput, PreparationJob,
    PreparationStatus, Utc, persist, register_attempt,
};

// Authentication and proxy state belong to the current resolver client, not the retry plan.
pub(super) struct RetryPlan {
    tree: NormalizedSourceTree,
    options: DownloadOptions,
    account_revision: u64,
    document_tree: Option<DocumentTreeDirectory>,
    scheduled_at: Option<DateTime<Utc>>,
    speed_limit: Option<u64>,
    policy: DuplicateTaskPolicy,
}

impl RetryPlan {
    pub(super) fn capture(input: &PreparationInput, failures: &[PreparationFailure]) -> Self {
        let ids: HashSet<_> = failures
            .iter()
            .map(|failure| failure.part_id.as_str())
            .collect();
        let mut position = 0;
        let mut groups = Vec::new();
        for group in &input.tree.groups {
            let mut items = Vec::new();
            for item in &group.items {
                position += 1;
                if item
                    .parts
                    .iter()
                    .any(|part| ids.contains(part.id.0.as_str()))
                {
                    let mut item = item.clone();
                    if item.nfo_metadata.index == 0 {
                        item.nfo_metadata.index = position;
                    }
                    items.push(item);
                }
            }
            if !items.is_empty() {
                groups.push(NormalizedGroup {
                    section_count: group.section_count,
                    section_cover_url: group.section_cover_url.clone(),
                    id: group.id.clone(),
                    kind: group.kind.clone(),
                    title: group.title.clone(),
                    page: group.page.clone(),
                    items,
                });
            }
        }
        Self {
            tree: NormalizedSourceTree {
                source: input.tree.source.clone(),
                groups,
            },
            options: input.options.clone(),
            account_revision: input.context.account_revision,
            document_tree: input.document_tree.clone(),
            scheduled_at: input.scheduled_at,
            speed_limit: input.speed_limit,
            policy: input.policy,
        }
    }
}

pub(super) fn register_retry(
    state: &AppState,
    id: &str,
    part_id: Option<&str>,
    lease: &str,
) -> CommandResult<(PreparationJob, PreparationInput, FetchCancelToken)> {
    // Client creation can read credentials. Do it outside the preparation lock.
    let context = state.preparation_context(id.to_owned())?;
    register_attempt(state, lease, |entries| {
        let unavailable = || {
            BdlError::classified(
                ErrorCode::QueueTransitionBlocked,
                "该条目当前无法重试，请返回来源重新选择。",
            )
        };
        let entry = entries
            .get_mut(id)
            .filter(|entry| entry.can_retry())
            .ok_or_else(unavailable)?;
        let retry = entry
            .retry
            .as_ref()
            .filter(|plan| plan.account_revision == context.account_revision)
            .ok_or_else(unavailable)?;
        state.check_account_revision(retry.account_revision)?;
        let selected: Vec<_> = entry
            .job
            .failures
            .iter()
            .filter(|failure| part_id.is_none_or(|id| failure.part_id == id))
            .map(|failure| PartId(failure.part_id.clone()))
            .collect();
        if selected.is_empty() {
            return Err(unavailable().into());
        }
        let mut job = entry.job.clone();
        job.error = None;
        job.duplicates.clear();
        job.processed = job.total.saturating_sub(selected.len());
        job.status = PreparationStatus::Queued;
        persist(state, &job)?;
        let input = PreparationInput {
            tree: retry.tree.clone(),
            selected,
            context,
            options: retry.options.clone(),
            document_tree: retry.document_tree.clone(),
            scheduled_at: retry.scheduled_at,
            speed_limit: retry.speed_limit,
            policy: retry.policy,
        };
        entry.job = job;
        entry.token = FetchCancelToken::new();
        Ok((entry.job.clone(), input, entry.token.clone()))
    })
}
