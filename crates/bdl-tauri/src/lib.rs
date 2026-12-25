pub mod commands;
mod diagnostic_export;
mod diagnostic_files;
mod download_resolution;
pub mod events;
mod file_removal;
mod media_finalize;
pub mod media_mux;
pub mod mobile_storage;
mod parse_control;
mod parse_owned;
mod parse_pacing;
mod parse_session;
pub mod preparation;
mod queue_coordinator;
pub mod queue_view;
mod queue_worker;
mod runtime_environment;
pub mod secure_store;
pub mod state;
pub mod task_execution;
mod task_failure;
mod workflow_execution;

pub fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}
