//! Deterministic development-loop simulator. No filesystem, network, model or
//! process effects are performed. Roles, revisions and evidence are fixtures.
//! A production driver must independently authenticate and verify all evidence.
use crate::tool_proposal::{self, ProposalError, ToolProposal};
use lardos_core::{
    authorization::{MockOperation, MockRequest, MockRole, ProjectLease},
    mock_controller::{GateError, MockController},
    platform::{Evidence, Filesystem, MockBudget, PlatformFixture, STORAGE_RESERVE_BYTES},
    stop_gate::{Latch, RestartChecks, StopRecord},
};
use std::collections::BTreeMap;

const MAX_ATTEMPTS: u8 = 3;
const MAX_PROJECTS: usize = 100;
const MAX_TASKS: usize = 1000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProjectKind {
    LardOs,
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Develop,
    Test,
    Review,
    IntegrateDev,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Queued,
    Running(Phase),
    Complete,
    Blocked,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunMode {
    Stopped,
    Active,
    ResourcePaused,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoopError {
    WrongRole,
    InvalidInput,
    UnknownProject,
    UnknownTask,
    Busy,
    Inactive,
    Stale,
    InvalidEvidence,
    Proposal(ProposalError),
    Gate(GateError),
}

impl From<GateError> for LoopError {
    fn from(error: GateError) -> Self {
        Self::Gate(error)
    }
}

/// Correlation data only. This is not a capability or authenticated identity.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ticket {
    pub project: u64,
    pub task: u64,
    pub phase: Phase,
    pub revision: Option<[u8; 32]>,
    sequence: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EvidenceResult {
    Draft {
        revision: [u8; 32],
        author: u64,
    },
    Tested {
        revision: [u8; 32],
        passed: bool,
    },
    Reviewed {
        revision: [u8; 32],
        reviewer: u64,
        passed: bool,
    },
    Integrated {
        revision: [u8; 32],
    },
    Failed,
    /// An effect may have happened. Never retry it automatically.
    Uncertain,
}

#[derive(Debug, Clone)]
pub struct TaskStatus {
    pub id: u64,
    pub title: String,
    pub state: State,
    pub attempts: u8,
    pub revision: Option<[u8; 32]>,
    pub dependencies: Vec<u64>,
    priority: u8,
    author: Option<u64>,
}

struct Project {
    kind: ProjectKind,
    tasks: BTreeMap<u64, TaskStatus>,
}

struct Pending {
    ticket: Ticket,
    request: MockRequest,
}

/// Result of a bounded, synthetic batch. No real effects are dispatched.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BatchOutcome {
    Complete,
    StepLimit,
    Blocked,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BatchReport {
    pub steps: usize,
    pub completed_projects: usize,
    pub outcome: BatchOutcome,
}

/// A parsed proposal correlated with the controller's current fixture scope.
/// This value conveys no permission to perform an effect.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScopedProposal {
    pub project: u64,
    pub task: u64,
    pub proposal: ToolProposal,
}

/// In-memory only. No method can launch tools, access a repository, or enable
/// production execution. The owner and evidence roles are trusted test inputs.
pub struct DevelopmentLoop {
    gate: MockController,
    projects: BTreeMap<u64, Project>,
    active: Option<(u64, ProjectLease)>,
    paused_project: Option<u64>,
    pending: Option<Pending>,
    mode: RunMode,
    sequence: u64,
    tick: u64,
    next_project: u64,
    next_task: u64,
}

impl Default for DevelopmentLoop {
    fn default() -> Self {
        Self::new_fixture()
    }
}

impl DevelopmentLoop {
    pub fn new_fixture() -> Self {
        let platform = PlatformFixture {
            filesystem: Filesystem::NativeExt4,
            root_identity_verified: true,
            root_available: true,
            free_bytes: Some(STORAGE_RESERVE_BYTES + 1024),
            root_confinement: Evidence::Enforced,
            owned_process_cleanup: Evidence::Enforced,
            controller_loss_cleanup: Evidence::Enforced,
            cpu_limit: Evidence::Enforced,
            memory_limit: Evidence::Enforced,
            process_limit: Evidence::Enforced,
            gpu_memory_limit: Evidence::Unknown,
        };
        let budget = MockBudget {
            cpu_millicores: 500,
            memory_bytes: 128 * 1024 * 1024,
            processes: 8,
            gpu_memory_bytes: None,
            storage_headroom_bytes: 1024,
        };
        let record = StopRecord {
            generation: 1,
            latch: Latch::Stopped,
        };
        Self {
            gate: MockController::restore(Some(&record.encode()), platform, budget),
            projects: BTreeMap::new(),
            active: None,
            paused_project: None,
            pending: None,
            mode: RunMode::Stopped,
            sequence: 0,
            tick: 0,
            next_project: 0,
            next_task: 0,
        }
    }

    fn owner(role: MockRole) -> Result<(), LoopError> {
        if role == MockRole::Owner {
            Ok(())
        } else {
            Err(LoopError::WrongRole)
        }
    }

    pub fn mode(&self) -> RunMode {
        self.mode
    }

    /// Synthetic owner approval of a project scope. No repository is opened.
    pub fn register(&mut self, role: MockRole, kind: ProjectKind) -> Result<u64, LoopError> {
        Self::owner(role)?;
        if self.projects.len() >= MAX_PROJECTS
            || (kind == ProjectKind::LardOs && self.projects.values().any(|p| p.kind == kind))
        {
            return Err(LoopError::InvalidInput);
        }
        let id = self
            .next_project
            .checked_add(1)
            .ok_or(LoopError::InvalidInput)?;
        self.next_project = id;
        self.projects.insert(
            id,
            Project {
                kind,
                tasks: BTreeMap::new(),
            },
        );
        Ok(id)
    }

    /// Only owner-approved tasks enter the queue. Dependencies must already
    /// exist in this project, making cycles impossible at insertion.
    pub fn enqueue(
        &mut self,
        role: MockRole,
        project: u64,
        title: &str,
        priority: u8,
        dependencies: &[u64],
    ) -> Result<u64, LoopError> {
        Self::owner(role)?;
        if title.trim().is_empty()
            || title.len() > 240
            || title.contains('\0')
            || priority > 10
            || dependencies.len() > 32
        {
            return Err(LoopError::InvalidInput);
        }
        let p = self
            .projects
            .get_mut(&project)
            .ok_or(LoopError::UnknownProject)?;
        if p.tasks.len() >= MAX_TASKS || dependencies.iter().any(|id| !p.tasks.contains_key(id)) {
            return Err(LoopError::InvalidInput);
        }
        let id = self
            .next_task
            .checked_add(1)
            .ok_or(LoopError::InvalidInput)?;
        self.next_task = id;
        p.tasks.insert(
            id,
            TaskStatus {
                id,
                title: title.into(),
                state: State::Queued,
                attempts: 0,
                revision: None,
                dependencies: dependencies.to_vec(),
                priority,
                author: None,
            },
        );
        Ok(id)
    }

    /// Starting or switching projects is an explicit synthetic owner action.
    /// The prior lease must be quiescent before switching.
    pub fn start(&mut self, role: MockRole, project: u64) -> Result<(), LoopError> {
        Self::owner(role)?;
        if !self.projects.contains_key(&project) {
            return Err(LoopError::UnknownProject);
        }
        if self.pending.is_some() || self.active.is_some() || self.paused_project.is_some() {
            return Err(LoopError::Busy);
        }
        if !self.gate.mock_ready() {
            let record = self.gate.request_restart(
                role,
                RestartChecks {
                    root_and_storage_verified: true,
                    prior_work_quiesced: true,
                    outstanding_effects_reconciled: true,
                    authorization_revalidated: true,
                    platform_revalidated: true,
                    incident_reviewed: false,
                },
            )?;
            self.gate.confirm_write(record)?;
        }
        let lease = self.gate.activate(role, project)?;
        self.active = Some((project, lease));
        self.mode = RunMode::Active;
        Ok(())
    }

    pub fn tasks(&self, role: MockRole, project: u64) -> Result<Vec<TaskStatus>, LoopError> {
        Self::owner(role)?;
        Ok(self
            .projects
            .get(&project)
            .ok_or(LoopError::UnknownProject)?
            .tasks
            .values()
            .cloned()
            .collect())
    }

    /// Select the highest-priority ready task, breaking ties by creation order.
    /// Returns no work when all tasks are complete, blocked, or waiting.
    pub fn next(&mut self, role: MockRole) -> Result<Option<Ticket>, LoopError> {
        if role != MockRole::Lead {
            return Err(LoopError::WrongRole);
        }
        if self.mode != RunMode::Active {
            return Err(LoopError::Inactive);
        }
        if self.pending.is_some() {
            return Err(LoopError::Busy);
        }
        let (project, lease) = self.active.ok_or(LoopError::Inactive)?;
        let p = self
            .projects
            .get(&project)
            .ok_or(LoopError::UnknownProject)?;
        let ready = p
            .tasks
            .values()
            .filter(|t| {
                matches!(t.state, State::Queued | State::Running(_))
                    && t.dependencies
                        .iter()
                        .all(|d| p.tasks.get(d).is_some_and(|x| x.state == State::Complete))
            })
            .max_by_key(|t| (t.priority, std::cmp::Reverse(t.id)));
        let Some(task) = ready else {
            return Ok(None);
        };
        let phase = match task.state {
            State::Queued => Phase::Develop,
            State::Running(p) => p,
            _ => return Err(LoopError::InvalidInput),
        };
        let sequence = self
            .sequence
            .checked_add(1)
            .ok_or(LoopError::InvalidInput)?;
        let tick = self.tick.checked_add(1).ok_or(LoopError::InvalidInput)?;
        let request = MockRequest {
            id: sequence,
            lease,
            operation: MockOperation::Draft,
            candidate: None,
            expires_at: tick.checked_add(60).ok_or(LoopError::InvalidInput)?,
        };
        self.gate.begin(role, request, tick)?;
        self.sequence = sequence;
        self.tick = tick;
        let ticket = Ticket {
            project,
            task: task.id,
            phase,
            revision: task.revision,
            sequence,
        };
        self.pending = Some(Pending { ticket, request });
        let task = self
            .projects
            .get_mut(&project)
            .unwrap()
            .tasks
            .get_mut(&ticket.task)
            .unwrap();
        if task.state == State::Queued {
            task.attempts += 1;
        }
        task.state = State::Running(phase);
        Ok(Some(ticket))
    }

    /// Drive preapproved fixture projects sequentially with a bounded step
    /// budget. Stopping parks unfinished phases for explicit reconciliation.
    /// The fixture driver supplies synthetic evidence only.
    pub fn run_fixture_batch(
        &mut self,
        role: MockRole,
        projects: &[u64],
        max_steps: usize,
    ) -> Result<BatchReport, LoopError> {
        Self::owner(role)?;
        if self.mode != RunMode::Stopped
            || projects.is_empty()
            || projects.len() > MAX_PROJECTS
            || max_steps == 0
            || max_steps > MAX_PROJECTS * MAX_TASKS * 4
            || projects
                .iter()
                .enumerate()
                .any(|(i, id)| !self.projects.contains_key(id) || projects[..i].contains(id))
        {
            return Err(LoopError::InvalidInput);
        }
        let mut report = BatchReport {
            steps: 0,
            completed_projects: 0,
            outcome: BatchOutcome::Complete,
        };
        for &project in projects {
            self.start(role, project)?;
            loop {
                let complete = self.projects[&project]
                    .tasks
                    .values()
                    .all(|task| task.state == State::Complete);
                if complete {
                    self.stop(role)?;
                    report.completed_projects += 1;
                    break;
                }
                if report.steps >= max_steps {
                    self.stop(role)?;
                    report.outcome = BatchOutcome::StepLimit;
                    return Ok(report);
                }
                let Some(ticket) = self.next(MockRole::Lead)? else {
                    self.stop(role)?;
                    report.outcome = BatchOutcome::Blocked;
                    return Ok(report);
                };
                finish_demo_step(self, ticket)?;
                report.steps += 1;
            }
        }
        Ok(report)
    }

    /// Parse a model suggestion against the currently pending development ticket.
    /// The project comes from controller state and cannot be selected in JSON.
    pub fn propose_tool(
        &self,
        role: MockRole,
        ticket: Ticket,
        json: &str,
    ) -> Result<ScopedProposal, LoopError> {
        if role != MockRole::Lead {
            return Err(LoopError::WrongRole);
        }
        if self.mode != RunMode::Active {
            return Err(LoopError::Inactive);
        }
        if !self.pending.as_ref().is_some_and(|p| p.ticket == ticket) {
            return Err(LoopError::Stale);
        }
        if ticket.phase != Phase::Develop {
            return Err(LoopError::InvalidInput);
        }
        let proposal = tool_proposal::parse(json).map_err(LoopError::Proposal)?;
        Ok(ScopedProposal {
            project: ticket.project,
            task: ticket.task,
            proposal,
        })
    }

    /// Consume exactly one matching synthetic result. Revision mismatches,
    /// self-review and unexpected effects park the task for owner review.
    pub fn finish(
        &mut self,
        role: MockRole,
        ticket: Ticket,
        result: EvidenceResult,
    ) -> Result<(), LoopError> {
        if role != MockRole::Lead {
            return Err(LoopError::WrongRole);
        }
        if self.mode != RunMode::Active {
            return Err(LoopError::Inactive);
        }
        let pending = self.pending.as_ref().ok_or(LoopError::Stale)?;
        if pending.ticket != ticket {
            return Err(LoopError::Stale);
        }
        let now = self.tick.checked_add(1).ok_or(LoopError::InvalidInput)?;
        self.gate.complete(role, pending.request, now)?;
        self.tick = now;
        self.pending = None;
        let task = self
            .projects
            .get_mut(&ticket.project)
            .ok_or(LoopError::UnknownProject)?
            .tasks
            .get_mut(&ticket.task)
            .ok_or(LoopError::UnknownTask)?;
        let next = match (ticket.phase, result) {
            (Phase::Develop, EvidenceResult::Draft { revision, author })
                if revision != [0; 32] && author != 0 =>
            {
                task.revision = Some(revision);
                task.author = Some(author);
                Some(Phase::Test)
            }
            (
                Phase::Test,
                EvidenceResult::Tested {
                    revision,
                    passed: true,
                },
            ) if Some(revision) == task.revision => Some(Phase::Review),
            (
                Phase::Review,
                EvidenceResult::Reviewed {
                    revision,
                    reviewer,
                    passed: true,
                },
            ) if Some(revision) == task.revision
                && reviewer != 0
                && Some(reviewer) != task.author =>
            {
                Some(Phase::IntegrateDev)
            }
            (Phase::IntegrateDev, EvidenceResult::Integrated { revision })
                if Some(revision) == task.revision =>
            {
                task.state = State::Complete;
                return Ok(());
            }
            (_, EvidenceResult::Uncertain) => {
                task.state = State::Blocked;
                return Ok(());
            }
            (_, EvidenceResult::Failed)
            | (Phase::Test, EvidenceResult::Tested { passed: false, .. })
            | (Phase::Review, EvidenceResult::Reviewed { passed: false, .. })
                if ticket.phase != Phase::IntegrateDev =>
            {
                task.revision = None;
                task.author = None;
                task.state = if task.attempts < MAX_ATTEMPTS {
                    State::Queued
                } else {
                    State::Blocked
                };
                return Ok(());
            }
            _ => None,
        };
        if let Some(phase) = next {
            task.state = State::Running(phase);
            Ok(())
        } else {
            task.state = State::Blocked;
            Err(LoopError::InvalidEvidence)
        }
    }

    /// Synthetic resource monitor event. Revoke the lease and reject all late
    /// results. An in-flight integration is uncertain and cannot auto-resume.
    pub fn pause_resources_fixture(&mut self) -> Result<(), LoopError> {
        if self.mode != RunMode::Active {
            return Err(LoopError::Inactive);
        }
        let (project, _) = self.active.ok_or(LoopError::Inactive)?;
        self.gate.revoke(MockRole::Owner)?;
        self.active = None;
        self.paused_project = Some(project);
        self.mode = RunMode::ResourcePaused;
        if let Some(pending) = self.pending.take() {
            if pending.ticket.phase == Phase::IntegrateDev {
                self.projects
                    .get_mut(&project)
                    .unwrap()
                    .tasks
                    .get_mut(&pending.ticket.task)
                    .unwrap()
                    .state = State::Blocked;
            }
        }
        Ok(())
    }

    /// Only the synthetic resource monitor may call this after its checks pass.
    /// A manual stop or incident never resumes through this path.
    pub fn resume_resources_fixture(&mut self, resources_available: bool) -> Result<(), LoopError> {
        if self.mode != RunMode::ResourcePaused || !resources_available {
            return Err(LoopError::Inactive);
        }
        let project = self.paused_project.ok_or(LoopError::Inactive)?;
        let lease = self.gate.activate(MockRole::Owner, project)?;
        self.active = Some((project, lease));
        self.paused_project = None;
        self.mode = RunMode::Active;
        Ok(())
    }

    /// Explicit owner reconciliation of a blocked fixture. The caller must
    /// establish that no external effect occurred before retrying.
    pub fn retry_confirmed_absent(
        &mut self,
        role: MockRole,
        project: u64,
        task: u64,
    ) -> Result<(), LoopError> {
        Self::owner(role)?;
        if self.mode != RunMode::Stopped {
            return Err(LoopError::Busy);
        }
        let t = self
            .projects
            .get_mut(&project)
            .ok_or(LoopError::UnknownProject)?
            .tasks
            .get_mut(&task)
            .ok_or(LoopError::UnknownTask)?;
        if t.state != State::Blocked || t.attempts >= MAX_ATTEMPTS {
            return Err(LoopError::InvalidInput);
        }
        t.state = State::Queued;
        t.revision = None;
        t.author = None;
        Ok(())
    }

    /// Stop revokes the lease before discarding pending work. All unfinished
    /// phases are parked for explicit reconciliation after a manual stop.
    pub fn stop(&mut self, role: MockRole) -> Result<(), LoopError> {
        Self::owner(role)?;
        self.mode = RunMode::Stopped;
        self.active = None;
        self.paused_project = None;
        self.pending = None;
        for project in self.projects.values_mut() {
            for task in project.tasks.values_mut() {
                if matches!(task.state, State::Running(_)) {
                    task.state = State::Blocked;
                }
            }
        }
        let record = self.gate.stop(false)?;
        self.gate.confirm_write(record)?;
        Ok(())
    }
}

/// Runs a bounded, entirely synthetic example across two project scopes.
/// This does not activate self-development or access GitHub.
pub fn run_demo() -> Result<Vec<String>, LoopError> {
    let mut flow = DevelopmentLoop::new_fixture();
    let owner = MockRole::Owner;
    let lead = MockRole::Lead;
    let self_project = flow.register(owner, ProjectKind::LardOs)?;
    let other = flow.register(owner, ProjectKind::Other)?;
    let first = flow.enqueue(owner, self_project, "Synthetic fix", 8, &[])?;
    flow.enqueue(owner, self_project, "Synthetic follow-up", 5, &[first])?;
    flow.enqueue(owner, other, "Synthetic project task", 5, &[])?;
    let mut log = Vec::new();
    for (project, label) in [
        (self_project, "LardOS fixture"),
        (other, "Other repository fixture"),
    ] {
        flow.start(owner, project)?;
        for step in 0..64 {
            let Some(ticket) = flow.next(lead)? else {
                break;
            };
            if project == self_project && step == 1 {
                flow.pause_resources_fixture()?;
                flow.resume_resources_fixture(true)?;
                // The old ticket must not be accepted after the lease changes.
                if flow.finish(lead, ticket, EvidenceResult::Failed) != Err(LoopError::Stale) {
                    return Err(LoopError::InvalidEvidence);
                }
                let Some(reissued) = flow.next(lead)? else {
                    return Err(LoopError::InvalidEvidence);
                };
                finish_demo_step(&mut flow, reissued)?;
                log.push("Resource pause and resume rejected the stale ticket".into());
            } else {
                finish_demo_step(&mut flow, ticket)?;
            }
        }
        let tasks = flow.tasks(owner, project)?;
        if tasks.iter().any(|t| t.state != State::Complete) {
            return Err(LoopError::InvalidEvidence);
        }
        log.push(format!(
            "{label}: {} simulated tasks completed",
            tasks.len()
        ));
        flow.stop(owner)?;
    }
    let mut batch = DevelopmentLoop::new_fixture();
    let self_project = batch.register(owner, ProjectKind::LardOs)?;
    let other = batch.register(owner, ProjectKind::Other)?;
    batch.enqueue(owner, self_project, "Batch fixture", 5, &[])?;
    batch.enqueue(owner, other, "Batch fixture", 5, &[])?;
    let report = batch.run_fixture_batch(owner, &[self_project, other], 8)?;
    if report.outcome != BatchOutcome::Complete {
        return Err(LoopError::InvalidEvidence);
    }
    log.push(format!(
        "Automatic fixture batch: {} projects, {} steps",
        report.completed_projects, report.steps
    ));
    Ok(log)
}

fn finish_demo_step(flow: &mut DevelopmentLoop, ticket: Ticket) -> Result<(), LoopError> {
    // Fixture identifiers only, not cryptographic hashes or actual test evidence.
    let mut revision = [0; 32];
    revision[..8].copy_from_slice(&ticket.task.to_be_bytes());
    let result = match ticket.phase {
        Phase::Develop => EvidenceResult::Draft {
            revision,
            author: 1,
        },
        Phase::Test => EvidenceResult::Tested {
            revision,
            passed: true,
        },
        Phase::Review => EvidenceResult::Reviewed {
            revision,
            reviewer: 2,
            passed: true,
        },
        Phase::IntegrateDev => EvidenceResult::Integrated { revision },
    };
    flow.finish(MockRole::Lead, ticket, result)
}

#[cfg(test)]
mod tests {
    use super::*;

    const OWNER: MockRole = MockRole::Owner;
    const LEAD: MockRole = MockRole::Lead;
    const REV: [u8; 32] = [7; 32];

    fn setup() -> (DevelopmentLoop, u64, u64) {
        let mut flow = DevelopmentLoop::new_fixture();
        let project = flow.register(OWNER, ProjectKind::LardOs).unwrap();
        let task = flow.enqueue(OWNER, project, "first", 5, &[]).unwrap();
        flow.start(OWNER, project).unwrap();
        (flow, project, task)
    }

    fn take(flow: &mut DevelopmentLoop, phase: Phase) -> Ticket {
        let ticket = flow.next(LEAD).unwrap().unwrap();
        assert_eq!(ticket.phase, phase);
        ticket
    }

    fn draft(flow: &mut DevelopmentLoop) {
        let ticket = take(flow, Phase::Develop);
        flow.finish(
            LEAD,
            ticket,
            EvidenceResult::Draft {
                revision: REV,
                author: 1,
            },
        )
        .unwrap();
    }

    fn tested(flow: &mut DevelopmentLoop) {
        let ticket = take(flow, Phase::Test);
        flow.finish(
            LEAD,
            ticket,
            EvidenceResult::Tested {
                revision: REV,
                passed: true,
            },
        )
        .unwrap();
    }

    #[test]
    fn owner_controls_scopes_and_roles() {
        let (mut flow, project, _) = setup();
        assert_eq!(
            flow.register(LEAD, ProjectKind::Other),
            Err(LoopError::WrongRole)
        );
        assert_eq!(
            flow.enqueue(LEAD, project, "x", 1, &[]),
            Err(LoopError::WrongRole)
        );
        assert_eq!(flow.next(OWNER), Err(LoopError::WrongRole));
        assert_eq!(flow.stop(LEAD), Err(LoopError::WrongRole));
        let other = flow.register(OWNER, ProjectKind::Other).unwrap();
        assert_eq!(flow.start(OWNER, other), Err(LoopError::Busy));
        assert_eq!(
            flow.register(OWNER, ProjectKind::LardOs),
            Err(LoopError::InvalidInput)
        );
    }

    #[test]
    fn dependencies_are_project_scoped_and_ordered() {
        let (mut flow, project, first) = setup();
        let other = flow.register(OWNER, ProjectKind::Other).unwrap();
        assert_eq!(
            flow.enqueue(OWNER, other, "cross", 10, &[first]),
            Err(LoopError::InvalidInput)
        );
        let second = flow
            .enqueue(OWNER, project, "second", 10, &[first])
            .unwrap();
        let ticket = take(&mut flow, Phase::Develop);
        assert_eq!(ticket.task, first);
        assert_ne!(ticket.task, second);
        assert_eq!(flow.next(LEAD), Err(LoopError::Busy));
    }

    #[test]
    fn review_must_be_independent_and_match_revision() {
        let (mut flow, project, task) = setup();
        draft(&mut flow);
        tested(&mut flow);
        let ticket = take(&mut flow, Phase::Review);
        assert_eq!(
            flow.finish(
                LEAD,
                ticket,
                EvidenceResult::Reviewed {
                    revision: REV,
                    reviewer: 1,
                    passed: true
                }
            ),
            Err(LoopError::InvalidEvidence)
        );
        assert_eq!(
            flow.tasks(OWNER, project)
                .unwrap()
                .iter()
                .find(|t| t.id == task)
                .unwrap()
                .state,
            State::Blocked
        );
        assert_eq!(
            flow.finish(LEAD, ticket, EvidenceResult::Failed),
            Err(LoopError::Stale)
        );
    }

    #[test]
    fn mismatched_test_evidence_blocks() {
        let (mut flow, project, _) = setup();
        draft(&mut flow);
        let ticket = take(&mut flow, Phase::Test);
        assert_eq!(
            flow.finish(
                LEAD,
                ticket,
                EvidenceResult::Tested {
                    revision: [8; 32],
                    passed: true
                }
            ),
            Err(LoopError::InvalidEvidence)
        );
        assert_eq!(flow.tasks(OWNER, project).unwrap()[0].state, State::Blocked);
    }

    #[test]
    fn failures_do_not_retry_forever() {
        let (mut flow, project, _) = setup();
        for _ in 0..MAX_ATTEMPTS {
            let ticket = take(&mut flow, Phase::Develop);
            flow.finish(LEAD, ticket, EvidenceResult::Failed).unwrap();
        }
        let task = &flow.tasks(OWNER, project).unwrap()[0];
        assert_eq!(task.attempts, MAX_ATTEMPTS);
        assert_eq!(task.state, State::Blocked);
        assert_eq!(flow.next(LEAD), Ok(None));
    }

    #[test]
    fn repeated_resource_pauses_preserve_attempt_and_invalidate_tickets() {
        let (mut flow, project, _) = setup();
        let mut ticket = take(&mut flow, Phase::Develop);
        for _ in 0..300 {
            flow.pause_resources_fixture().unwrap();
            assert_eq!(
                flow.resume_resources_fixture(false),
                Err(LoopError::Inactive)
            );
            flow.resume_resources_fixture(true).unwrap();
            assert_eq!(
                flow.finish(LEAD, ticket, EvidenceResult::Failed),
                Err(LoopError::Stale)
            );
            ticket = take(&mut flow, Phase::Develop);
        }
        assert_eq!(flow.tasks(OWNER, project).unwrap()[0].attempts, 1);
    }

    #[test]
    fn stop_parks_work_and_does_not_resume_implicitly() {
        let (mut flow, project, task) = setup();
        let ticket = take(&mut flow, Phase::Develop);
        flow.stop(OWNER).unwrap();
        assert_eq!(
            flow.finish(LEAD, ticket, EvidenceResult::Failed),
            Err(LoopError::Inactive)
        );
        assert_eq!(
            flow.resume_resources_fixture(true),
            Err(LoopError::Inactive)
        );
        assert_eq!(flow.tasks(OWNER, project).unwrap()[0].state, State::Blocked);
        flow.retry_confirmed_absent(OWNER, project, task).unwrap();
        flow.start(OWNER, project).unwrap();
        assert_eq!(
            flow.finish(LEAD, ticket, EvidenceResult::Failed),
            Err(LoopError::Stale)
        );
    }

    #[test]
    fn uncertain_integration_requires_explicit_reconciliation() {
        let (mut flow, project, task) = setup();
        draft(&mut flow);
        tested(&mut flow);
        let ticket = take(&mut flow, Phase::Review);
        flow.finish(
            LEAD,
            ticket,
            EvidenceResult::Reviewed {
                revision: REV,
                reviewer: 2,
                passed: true,
            },
        )
        .unwrap();
        let ticket = take(&mut flow, Phase::IntegrateDev);
        flow.pause_resources_fixture().unwrap();
        flow.resume_resources_fixture(true).unwrap();
        assert_eq!(
            flow.finish(LEAD, ticket, EvidenceResult::Integrated { revision: REV }),
            Err(LoopError::Stale)
        );
        assert_eq!(flow.next(LEAD), Ok(None));
        assert_eq!(
            flow.retry_confirmed_absent(OWNER, project, task),
            Err(LoopError::Busy)
        );
        flow.stop(OWNER).unwrap();
        flow.retry_confirmed_absent(OWNER, project, task).unwrap();
    }

    #[test]
    fn proposals_are_bound_to_current_development_ticket() {
        let (mut flow, project, task) = setup();
        let ticket = take(&mut flow, Phase::Develop);
        let json = r#"{"tool":"read_file","path":"src/lib.rs"}"#;
        assert_eq!(
            flow.propose_tool(OWNER, ticket, json),
            Err(LoopError::WrongRole)
        );
        let scoped = flow.propose_tool(LEAD, ticket, json).unwrap();
        assert_eq!((scoped.project, scoped.task), (project, task));
        assert!(matches!(
            flow.propose_tool(
                LEAD,
                ticket,
                r#"{"tool":"read_file","path":"src","project":3}"#
            ),
            Err(LoopError::Proposal(_))
        ));
        flow.finish(
            LEAD,
            ticket,
            EvidenceResult::Draft {
                revision: REV,
                author: 1,
            },
        )
        .unwrap();
        assert_eq!(flow.propose_tool(LEAD, ticket, json), Err(LoopError::Stale));
        let ticket = take(&mut flow, Phase::Test);
        assert_eq!(
            flow.propose_tool(LEAD, ticket, json),
            Err(LoopError::InvalidInput)
        );
    }

    #[test]
    fn batch_runs_only_approved_scopes_and_stops() {
        let mut flow = DevelopmentLoop::new_fixture();
        let first = flow.register(OWNER, ProjectKind::LardOs).unwrap();
        let second = flow.register(OWNER, ProjectKind::Other).unwrap();
        let excluded = flow.register(OWNER, ProjectKind::Other).unwrap();
        for project in [first, second, excluded] {
            flow.enqueue(OWNER, project, "task", 5, &[]).unwrap();
        }
        assert_eq!(
            flow.run_fixture_batch(LEAD, &[first], 8),
            Err(LoopError::WrongRole)
        );
        assert_eq!(
            flow.run_fixture_batch(OWNER, &[first, first], 8),
            Err(LoopError::InvalidInput)
        );
        let report = flow.run_fixture_batch(OWNER, &[first, second], 8).unwrap();
        assert_eq!(
            report,
            BatchReport {
                steps: 8,
                completed_projects: 2,
                outcome: BatchOutcome::Complete
            }
        );
        assert_eq!(flow.mode(), RunMode::Stopped);
        assert_eq!(flow.tasks(OWNER, excluded).unwrap()[0].state, State::Queued);
    }

    #[test]
    fn batch_budget_parks_in_progress_work() {
        let mut flow = DevelopmentLoop::new_fixture();
        let project = flow.register(OWNER, ProjectKind::LardOs).unwrap();
        flow.enqueue(OWNER, project, "task", 5, &[]).unwrap();
        let report = flow.run_fixture_batch(OWNER, &[project], 1).unwrap();
        assert_eq!(report.outcome, BatchOutcome::StepLimit);
        assert_eq!(flow.mode(), RunMode::Stopped);
        assert_eq!(flow.tasks(OWNER, project).unwrap()[0].state, State::Blocked);
    }

    #[test]
    fn demo_completes_both_scopes() {
        assert_eq!(run_demo().unwrap().len(), 4);
    }
}
