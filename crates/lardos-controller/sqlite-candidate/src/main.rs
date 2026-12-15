//! Manually invoked unified native synthetic application demonstration.
//! No actual provider calls, file-backed workspace or task execution.
#![forbid(unsafe_code)]

use lardos_sqlite_candidate::{
    ApplicationController, AttemptState, ControllerError, MemoryKind, MockRole, Mode,
    Outcome, Result, ReviewStage, TaskProposal, Worker,
};

fn require(condition: bool) -> Result<()> {
    if condition {
        Ok(())
    } else {
        Err(ControllerError::InconsistentState)
    }
}

fn run() -> Result<()> {
    let owner = MockRole::Owner;
    let lead = MockRole::Lead;
    let worker = MockRole::Worker;
    let mut app = ApplicationController::new_fixture()?;
    require(app.mode() == Mode::EmergencyStopped)?;
    let status = app.fixture_status(owner)?;
    require(status.review_stage == ReviewStage::Idle && status.active_project.is_none())?;
    require(!status.execution_enabled && !status.live_providers_enabled)?;
    require(matches!(app.fixture_status(lead), Err(ControllerError::WrongRole)))?;
    let project = app.create_project(owner, "Example application", "Synthetic fixture only")?;
    let other = app.create_project(owner, "Other project", "Separate synthetic data")?;
    let plan = app.create_task(owner, project, "Plan", "Record plan", 40)?;
    let review = app.create_task(owner, project, "Review", "Record review", 90)?;
    let parked = app.create_task(owner, other, "Draft", "Record draft", 50)?;
    app.add_dependency(owner, project, review, plan)?;
    app.remember(owner, project, "Lesson", "Use a bounded interface", MemoryKind::Lesson)?;
    app.remember(owner, other, "Private fixture", "Use a different interface", MemoryKind::Note)?;

    require(app.projects(owner)?.len() == 2)?;
    require(matches!(app.claim(lead, Worker::FixtureA), Err(ControllerError::Inactive)))?;
    require(matches!(app.restart_fixture(lead, false), Err(ControllerError::WrongRole)))?;
    app.restart_fixture(owner, false)?;
    require(app.mode() == Mode::Operational)?;
    require(matches!(app.claim(lead, Worker::FixtureA), Err(ControllerError::WrongProject)))?;
    require(matches!(app.select_project(lead, project), Err(ControllerError::WrongRole)))?;
    app.select_project(owner, project)?;
    require(matches!(app.search_memory(lead, other, "interface"), Err(ControllerError::WrongProject)))?;
    require(matches!(app.claim(worker, Worker::FixtureA), Err(ControllerError::WrongRole)))?;
    let first = app.claim(lead, Worker::FixtureA)?.ok_or(ControllerError::InconsistentState)?;
    require(first.task == plan)?;
    require(app.fixture_status(owner)?.review_stage == ReviewStage::AwaitingDraft)?;
    require(app.claim(lead, Worker::FixtureB)?.is_none())?;
    require(matches!(app.select_project(owner, other), Err(ControllerError::Busy)))?;
    require(matches!(
        app.record_result(worker, &first, Outcome::Success, "Unadmitted result"),
        Err(ControllerError::WrongRole)
    ))?;
    require(app.record_result(lead, &first, Outcome::Retryable, "Synthetic transient result")?
        == AttemptState::Retryable)?;
    let second = app.claim(lead, Worker::FixtureB)?.ok_or(ControllerError::InconsistentState)?;
    require(second.task == plan && second.attempt == 2)?;
    require(matches!(
        app.record_result(lead, &first, Outcome::Success, "Stale result"),
        Err(ControllerError::StaleAssignment)
    ))?;
    require(matches!(
        app.record_result(lead, &second, Outcome::Success, "Unreviewed plan"),
        Err(ControllerError::ReviewRequired)
    ))?;
    require(matches!(app.review_snapshot(owner, &second), Err(ControllerError::ReviewRequired)))?;
    app.submit_draft(lead, &second, "Synthetic plan")?;
    require(app.fixture_status(owner)?.review_stage == ReviewStage::AwaitingReview)?;
    require(matches!(
        app.review_draft(lead, &second, Worker::FixtureB, "Self review"),
        Err(ControllerError::InvalidReview)
    ))?;
    app.review_draft(lead, &second, Worker::FixtureA, "Separate fixture review")?;
    require(app.fixture_status(owner)?.review_stage == ReviewStage::AwaitingOwner)?;
    let snapshot = app.review_snapshot(owner, &second)?;
    require(snapshot.draft == "Synthetic plan" && snapshot.acceptance == "Record plan")?;
    require(matches!(app.review_snapshot(lead, &second), Err(ControllerError::WrongRole)))?;
    require(matches!(app.approve_draft(lead, &snapshot), Err(ControllerError::WrongRole)))?;
    let mut changed = snapshot.clone();
    changed.draft.push_str(" altered");
    require(matches!(app.approve_draft(owner, &changed), Err(ControllerError::InvalidReview)))?;
    require(app.approve_draft(owner, &snapshot)? == AttemptState::Succeeded)?;
    require(app.fixture_status(owner)?.review_stage == ReviewStage::Idle)?;
    require(matches!(app.approve_draft(owner, &snapshot), Err(ControllerError::StaleAssignment)))?;
    let next = app.claim(lead, Worker::FixtureA)?.ok_or(ControllerError::InconsistentState)?;
    require(next.task == review)?;
    app.submit_draft(lead, &next, "Synthetic review task result")?;
    app.review_draft(lead, &next, Worker::FixtureB, "Separate fixture review")?;
    let reviewed = app.review_snapshot(owner, &next)?;
    require(app.approve_draft(owner, &reviewed)? == AttemptState::Succeeded)?;
    require(app.tasks(lead, project)?.iter().all(|task| task.state == "completed"))?;
    require(app.history(lead, project)?.len() == 3)?;
    let memory = app.search_memory(lead, project, "interface")?;
    require(memory.len() == 1 && memory[0].title == "Lesson")?;
    println!("Controller admitted scoped synthetic tasks in dependency order");

    let proposal = TaskProposal {
        title: "Document fixture results".to_owned(),
        acceptance: "Record a short synthetic summary".to_owned(),
        priority: 10,
    };
    require(matches!(
        app.propose_task(worker, project, proposal.clone()),
        Err(ControllerError::WrongRole)
    ))?;
    require(matches!(
        app.propose_task(lead, other, proposal.clone()),
        Err(ControllerError::WrongProject)
    ))?;
    let count = app.tasks(owner, project)?.len();
    let pending = app.propose_task(lead, project, proposal.clone())?;
    require(app.fixture_status(owner)?.proposal_id == Some(pending.id()))?;
    require(app.tasks(owner, project)?.len() == count)?;
    require(app.pending_proposal(owner)?.as_ref() == Some(&pending))?;
    require(matches!(
        app.approve_proposal(lead, &pending),
        Err(ControllerError::WrongRole)
    ))?;
    app.reject_proposal(owner, &pending)?;
    require(matches!(
        app.approve_proposal(owner, &pending),
        Err(ControllerError::StaleProposal)
    ))?;
    let approved = app.propose_task(lead, project, proposal.clone())?;
    app.approve_proposal(owner, &approved)?;
    require(app.tasks(owner, project)?.len() == count + 1)?;
    require(matches!(
        app.approve_proposal(owner, &approved),
        Err(ControllerError::StaleProposal)
    ))?;
    let switched = app.propose_task(lead, project, proposal.clone())?;
    app.select_project(owner, other)?;
    require(matches!(
        app.approve_proposal(owner, &switched),
        Err(ControllerError::StaleProposal)
    ))?;
    let history = app.proposal_history(owner, project, 0)?;
    require(history.len() == 3)?;
    require(history[0].state == "rejected" && history[0].task_id.is_none())?;
    require(history[1].state == "approved" && history[1].task_id.is_some())?;
    require(history[2].state == "invalidated" && history[2].task_id.is_none())?;
    require(app.proposal_history(owner, project, history[0].id)?.len() == 2)?;
    require(matches!(
        app.proposal_history(lead, project, 0),
        Err(ControllerError::WrongRole)
    ))?;
    println!("Proposal approval created one inert task; rejection and switching invalidated snapshots");

    app.select_project(owner, other)?;
    require(matches!(app.tasks(lead, project), Err(ControllerError::WrongProject)))?;
    let interrupted = app.claim(lead, Worker::FixtureB)?.ok_or(ControllerError::InconsistentState)?;
    require(interrupted.task == parked)?;
    app.submit_draft(lead, &interrupted, "Pending synthetic draft")?;
    app.review_draft(lead, &interrupted, Worker::FixtureA, "Pending separate review")?;
    let interrupted_snapshot = app.review_snapshot(owner, &interrupted)?;
    app.recover_fixture(owner)?;
    require(matches!(
        app.approve_draft(owner, &interrupted_snapshot), Err(ControllerError::Inactive)
    ))?;
    require(app.fixture_status(owner)?.review_stage == ReviewStage::Idle)?;
    require(app.mode() == Mode::SecurityLockdown && app.active_project().is_none())?;
    require(matches!(
        app.record_result(lead, &interrupted, Outcome::Success, "Late result"),
        Err(ControllerError::Inactive)
    ))?;
    require(matches!(app.claim(lead, Worker::FixtureA), Err(ControllerError::Inactive)))?;
    require(app.restart_fixture(owner, false).is_err())?;
    require(app.history(owner, other)?[0].state == "interrupted")?;
    app.restart_fixture(owner, true)?;
    app.select_project(owner, other)?;
    require(app.claim(lead, Worker::FixtureA)?.is_none())?;
    require(matches!(
        app.record_result(lead, &interrupted, Outcome::Success, "Late result after restart"),
        Err(ControllerError::StaleAssignment)
    ))?;
    let stopped_proposal = app.propose_task(lead, other, proposal)?;
    app.stop(owner, false)?;
    require(app.pending_proposal(owner)?.is_none())?;
    require(matches!(
        app.approve_proposal(owner, &stopped_proposal),
        Err(ControllerError::Inactive)
    ))?;
    require(app.mode() == Mode::EmergencyStopped && app.active_project().is_none())?;
    println!("Incident recovery required explicit review; stop revoked scheduling and results");
    println!("Native synthetic fixture complete; execution=disabled; live_providers=disabled");
    Ok(())
}

fn main() -> std::process::ExitCode {
    if std::env::args_os().len() != 1 {
        eprintln!("This demonstration accepts no arguments or database paths.");
        return std::process::ExitCode::from(2);
    }
    match run() {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("Synthetic fixture blocked: {error:?}");
            std::process::ExitCode::FAILURE
        }
    }
}
