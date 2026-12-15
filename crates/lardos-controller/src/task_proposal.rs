//! Inert task proposal vocabulary for a manually controlled fixture.
//! No model loading, network, tool calls, commands, or task execution.
use crate::application_store::valid_text;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaskProposal {
    pub title: String,
    pub acceptance: String,
    pub priority: i64,
}

impl TaskProposal {
    pub(crate) fn valid(&self) -> bool {
        valid_text(&self.title, 200)
            && valid_text(&self.acceptance, 4000)
            && (0..=100).contains(&self.priority)
    }
}

/// A display-only copy of the controller's pending proposal.
/// Approval refers to the exact copy, not a mutable task description.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingProposal {
    pub(crate) id: u64,
    pub(crate) project: i64,
    pub(crate) proposal: TaskProposal,
    pub(crate) expires_at: u64,
    pub(crate) session_id: Vec<u8>,
}

impl PendingProposal {
    pub fn id(&self) -> u64 {
        self.id
    }

    pub fn project(&self) -> i64 {
        self.project
    }

    pub fn proposal(&self) -> &TaskProposal {
        &self.proposal
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProposalHistoryEntry {
    pub id: i64,
    pub project: i64,
    pub proposal: TaskProposal,
    pub state: String,
    pub task_id: Option<i64>,
}
