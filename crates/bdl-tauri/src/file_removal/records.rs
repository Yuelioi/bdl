//! Remove records in one durable edit. Finished files are never deletion
//! candidates here. Explicit file deletion uses a separate approved plan.
use super::{
    PartPaths, Plan, RemovalGuard, absolute, add_local, delete_file, error, lock_error,
    path_identity, removal_timeout, validate_ancestors,
};
use crate::state::AppState;
use bdl_core::{BdlError, BdlResult, public_error::ErrorCode, queue::TaskStatus};
use std::{
    collections::{HashMap, HashSet},
    fs,
    io::ErrorKind,
    path::Path,
};

pub(crate) enum RemovalSelection<'a> {
    Requested(&'a [String]),
    Completed,
}

#[derive(Default)]
pub(crate) struct RemovalResult {
    pub removed: Vec<String>,
    pub failed: Vec<(String, BdlError)>,
}

impl RemovalResult {
    fn single(mut self) -> BdlResult<bool> {
        match self.failed.pop() {
            Some((_, failure))
                if failure.public_condition().code == ErrorCode::QueueTaskMissing =>
            {
                Ok(false)
            }
            Some((_, failure)) => Err(failure),
            None => Ok(!self.removed.is_empty()),
        }
    }
}

/// An invalid path may still name another task's file. Compare all claims
/// without granting permission to delete. Deletion always validates the
/// original path, its ancestors and the file stamp separately.
fn claim_key(path: &Path) -> BdlResult<String> {
    Ok(path_identity(std::path::absolute(path)?))
}

/// A remaining row permanently protects all its paths. Within this batch a
/// checkpoint may be released only by its last successful owner.
#[derive(Default)]
struct RecordClaims {
    protected: HashSet<String>,
    owners: HashMap<String, usize>,
}

struct RecordPaths {
    id: String,
    parts: Vec<PartPaths>,
}

impl RecordPaths {
    fn capture(state: &AppState, ids: &[String]) -> BdlResult<Vec<Self>> {
        let queue = state.queue.lock()?;
        ids.iter()
            .map(|id| {
                let task = queue
                    .get_task(id)
                    .ok_or_else(|| error("待清理任务不存在。"))?;
                let parts = task
                    .file_parts()
                    .filter(|p| p.media_selection.deferred.is_none())
                    .map(PartPaths::from_task)
                    .collect();
                Ok(Self {
                    id: id.clone(),
                    parts,
                })
            })
            .collect()
    }
}

impl RecordClaims {
    fn collect(state: &AppState, selected: &mut [RecordPaths]) -> BdlResult<Self> {
        let mut claims = Self::default();
        for row in &mut *selected {
            let mut own = HashSet::new();
            for part in &mut row.parts {
                // Drop only known-absent names in the common directory. The
                // directory itself is still checked even for an empty list.
                part.temporary.retain(|path| {
                    path.parent() != part.output.parent()
                        || !matches!(fs::symlink_metadata(path), Err(e) if e.kind() == ErrorKind::NotFound)
                });
                for path in &part.temporary {
                    own.insert(claim_key(path)?);
                }
            }
            for identity in own {
                *claims.owners.entry(identity).or_default() += 1;
            }
        }
        // A finished download normally leaves no checkpoints. With nothing
        // to unlink there is no reason to enumerate other tasks' files.
        if claims.owners.is_empty() {
            return Ok(claims);
        }
        for part in selected.iter().flat_map(|row| &row.parts) {
            for path in part.files.iter().chain(&part.unexpected) {
                claims.protected.insert(claim_key(path)?);
            }
        }
        let selected_ids = selected.iter().map(|row| &row.id).collect::<HashSet<_>>();
        let other_paths = state
            .queue
            .lock()?
            .iter()
            .filter(|task| !selected_ids.contains(&task.id))
            .flat_map(|task| task.file_parts())
            .flat_map(|part| PartPaths::from_task(part).into_paths())
            .collect::<Vec<_>>();
        for path in other_paths {
            let key = claim_key(&path)?;
            if claims.owners.contains_key(&key) {
                claims.protected.insert(key);
            }
        }
        Ok(claims)
    }
}

fn remove_temporary_files(parts: &[PartPaths], claims: &mut RecordClaims) -> BdlResult<()> {
    let mut plan = Plan::default();
    let mut seen = HashSet::new();
    for part in parts {
        part.validate()?;
        let parent = part
            .output
            .parent()
            .ok_or_else(|| error("任务没有有效输出目录。"))?;
        validate_ancestors(&absolute(parent)?)?;
        for path in &part.temporary {
            add_local(
                &mut plan,
                path,
                |key| claims.protected.contains(key) || claims.owners.get(key) != Some(&1),
                &mut seen,
            )?;
        }
    }
    for file in &plan.files {
        delete_file(file)?;
    }
    // A validation or deletion failure above leaves every shared claim intact.
    for key in seen {
        if let Some(owners) = claims.owners.get_mut(&key)
            && *owners > 1
        {
            *owners -= 1;
        }
    }
    Ok(())
}

impl AppState {
    pub(crate) async fn stop_and_remove_task(&self, id: &str) -> BdlResult<bool> {
        let ids = [id.to_owned()];
        self.remove_task_records(RemovalSelection::Requested(&ids))
            .await
            .map_err(|failure| self.record_cleanup_failure("remove_task", &ids, failure))?
            .single()
    }

    pub(crate) fn remove_idle_task(&self, id: &str) -> BdlResult<bool> {
        let guard = {
            let mut queue = self.queue.lock()?;
            if queue.get_task(id).is_none() {
                return Ok(false);
            }
            if self
                .queue
                .cancellations
                .lock()
                .map_err(|_| lock_error())?
                .contains_key(id)
            {
                return Err(error("任务仍在执行，不能移除记录。"));
            }
            self.claim_removals(&mut queue, &[id.to_owned()])?
        };
        self.remove_claimed_records(&guard, &HashSet::new(), RemovalResult::default())?
            .single()
    }

    fn select_records(
        &self,
        selection: RemovalSelection<'_>,
        result: &mut RemovalResult,
    ) -> BdlResult<Option<RemovalGuard<'_>>> {
        let mut queue = self.queue.lock()?;
        let mut ids = Vec::new();
        let removing = self.queue.removals.lock().map_err(|_| lock_error())?;
        match selection {
            RemovalSelection::Completed => {
                // Selection and reservation share the lock with retry. A
                // row already restarted by the user must survive clear.
                ids.extend(
                    queue
                        .iter()
                        .filter(|t| t.status == TaskStatus::Completed && !removing.contains(&t.id))
                        .map(|t| t.id.clone()),
                );
            }
            RemovalSelection::Requested(requested) => {
                let mut seen = HashSet::new();
                for id in requested.iter().filter(|id| seen.insert(*id)) {
                    let failure = if queue.get_task(id).is_none() {
                        Some(BdlError::classified(
                            ErrorCode::QueueTaskMissing,
                            "任务不存在，请刷新列表。",
                        ))
                    } else if removing.contains(id) {
                        Some(BdlError::classified(
                            ErrorCode::QueueCleanupInProgress,
                            "任务正在清理，请勿重复操作。",
                        ))
                    } else {
                        None
                    };
                    if let Some(error) = failure {
                        result.failed.push((id.clone(), error));
                    } else {
                        ids.push(id.clone());
                    }
                }
            }
        }
        drop(removing);
        if ids.is_empty() {
            return Ok(None);
        }
        self.claim_removals(&mut queue, &ids).map(Some)
    }

    pub(crate) async fn remove_task_records(
        &self,
        selection: RemovalSelection<'_>,
    ) -> BdlResult<RemovalResult> {
        let mut result = RemovalResult::default();
        let Some(guard) = self.select_records(selection, &mut result)? else {
            return Ok(result);
        };
        // All attempts were signalled at once. Bound the whole wait, including
        // a selection with multiple slow exports, by one deadline.
        let pending = self.pending_removals(&guard.ids).await?;
        self.remove_claimed_records(&guard, &pending, result)
    }

    fn remove_claimed_records(
        &self,
        guard: &RemovalGuard<'_>,
        pending: &HashSet<String>,
        mut result: RemovalResult,
    ) -> BdlResult<RemovalResult> {
        let mut ready = Vec::with_capacity(guard.ids.len());
        let mut fail = |id: &String, failure| {
            let error =
                self.record_cleanup_failure("remove_task", std::slice::from_ref(id), failure);
            result.failed.push((id.clone(), error));
        };
        for id in &guard.ids {
            if pending.contains(id) {
                fail(id, removal_timeout());
            } else if let Err(error) = self.clean_completed_export(id, None) {
                fail(id, error);
            } else {
                ready.push(id.clone());
            }
        }
        let mut selected = RecordPaths::capture(self, &ready)?;
        let mut claims = RecordClaims::collect(self, &mut selected)?;
        for RecordPaths { id, parts } in selected {
            match remove_temporary_files(&parts, &mut claims) {
                Ok(()) => result.removed.push(id),
                Err(error) => fail(&id, error),
            }
        }
        let mut queue = self.queue.lock()?;
        self.persist_task_removals(&mut queue, &result.removed)?;
        Ok(result)
    }
}
