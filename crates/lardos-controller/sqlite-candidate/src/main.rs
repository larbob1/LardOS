//! Manually invoked native synthetic application demonstration.
//! No actual provider calls, file-backed workspace or task execution.
#![forbid(unsafe_code)]

use lardos_sqlite_candidate::{
    ApplicationStore, AttemptState, MemoryKind, Outcome, Result, StoreError, Worker,
};

fn require(condition: bool) -> Result<()> {
    if condition {
        Ok(())
    } else {
        Err(StoreError::InvalidSchema)
    }
}

fn run() -> Result<()> {
    let mut app = ApplicationStore::new_fixture()?;
    let project = app.create_project("Example application", "Synthetic fixture only")?;
    let other = app.create_project("Other project", "Separate synthetic data")?;
    let plan = app.create_task(project, "Plan", "Record plan", 40)?;
    let review = app.create_task(project, "Review", "Record review", 90)?;
    let parked = app.create_task(other, "Draft", "Record draft", 50)?;
    app.add_dependency(project, review, plan)?;
    app.remember(project, "Lesson", "Use a bounded interface", MemoryKind::Lesson)?;
    app.remember(other, "Private fixture", "Use a different interface", MemoryKind::Note)?;

    require(app.projects()?.len() == 2)?;
    require(app.claim(Worker::FixtureA)?.is_none())?;
    app.select_project(project)?;
    let first = app.claim(Worker::FixtureA)?.ok_or(StoreError::NotAvailable)?;
    require(first.task == plan)?;
    require(app.claim(Worker::FixtureB)?.is_none())?;
    require(matches!(app.select_project(other), Err(StoreError::NotAvailable)))?;
    require(app.record_result(&first, Outcome::Retryable, "Synthetic transient result")?
        == AttemptState::Retryable)?;
    let second = app.claim(Worker::FixtureB)?.ok_or(StoreError::NotAvailable)?;
    require(second.task == plan && second.attempt == 2)?;
    require(matches!(
        app.record_result(&first, Outcome::Success, "Stale result"),
        Err(StoreError::StaleAssignment)
    ))?;
    app.record_result(&second, Outcome::Success, "Synthetic plan")?;
    let next = app.claim(Worker::FixtureA)?.ok_or(StoreError::NotAvailable)?;
    require(next.task == review)?;
    app.record_result(&next, Outcome::Success, "Synthetic review")?;
    require(app.tasks(project)?.iter().all(|task| task.state == "completed"))?;
    require(app.history(project)?.len() == 3)?;
    let memory = app.search_memory(project, "interface")?;
    require(memory.len() == 1 && memory[0].title == "Lesson")?;
    println!("Project tasks completed in dependency order; memory query scoped to project");

    app.select_project(other)?;
    let interrupted = app.claim(Worker::FixtureB)?.ok_or(StoreError::NotAvailable)?;
    require(interrupted.task == parked)?;
    app.recover_session()?;
    require(matches!(
        app.record_result(&interrupted, Outcome::Success, "Late result"),
        Err(StoreError::StaleAssignment)
    ))?;
    require(app.claim(Worker::FixtureA)?.is_none())?;
    app.select_project(other)?;
    require(app.claim(Worker::FixtureA)?.is_none())?;
    require(app.history(other)?[0].state == "interrupted")?;
    app.stop()?;
    println!("Recovery parked interrupted assignment; stale result rejected");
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
