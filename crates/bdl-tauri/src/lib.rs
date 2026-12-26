mod command_error;
pub mod commands;
mod diagnostic_export;
mod diagnostic_files;
mod download_executor;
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
mod selection;
pub mod state;
pub mod task_execution;
mod task_failure;
mod task_slots;
mod transfer_events;
mod workflow_execution;

pub fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}
