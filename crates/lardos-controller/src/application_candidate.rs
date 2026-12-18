//! Public boundary of the isolated native synthetic application candidate.
#![forbid(unsafe_code)]

mod application_controller;
mod fixture_disk;
mod application_store;
mod task_proposal;
pub mod repository_knowledge;
mod repository_inventory;
mod repository_source_index;
mod repository_summaries;
mod repository_retrieval;
mod repository_invalidation;

use lardos_controller::repository_reader;
pub use lardos_controller::local_projects;
pub use lardos_controller::repository_sync;
pub use lardos_controller::tool_proposal;

pub use fixture_disk::DisposableFixture;
pub use application_controller::{ApplicationController, ControllerError, DraftReview, FixtureRepositoryTicket, FixtureStatus, Result, ReviewStage};
pub use application_store::{
    Assignment, AttemptState, HistoryEntry, MemoryKind, MemoryRecord, Outcome, Project, StoreError,
    Task, Worker,
};
pub use lardos_core::{authorization::MockRole, lifecycle::Mode};

pub use task_proposal::{PendingProposal, ProposalHistoryEntry, TaskProposal};
