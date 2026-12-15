//! Public boundary of the isolated native synthetic application candidate.
#![forbid(unsafe_code)]

mod application_controller;
mod application_store;
mod task_proposal;

pub use application_controller::{ApplicationController, ControllerError, DraftReview, FixtureStatus, Result, ReviewStage};
pub use application_store::{
    Assignment, AttemptState, HistoryEntry, MemoryKind, MemoryRecord, Outcome, Project, StoreError,
    Task, Worker,
};
pub use lardos_core::{authorization::MockRole, lifecycle::Mode};

pub use task_proposal::{PendingProposal, ProposalHistoryEntry, TaskProposal};
