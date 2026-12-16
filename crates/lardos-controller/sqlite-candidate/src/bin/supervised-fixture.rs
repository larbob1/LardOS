//! One manually requested local inference against a generated disposable fixture.
//! The only accepted change is one of three fixed arithmetic expressions.
#![forbid(unsafe_code)]
use lardos_controller::{
    local_model::{self, LocalModel},
    tool_proposal::{self, ToolProposal},
};
use lardos_sqlite_candidate::{ApplicationController, DisposableFixture, MockRole, Worker};
use std::{
    fs, io,
    path::Path,
    process::{Command, ExitCode, Stdio},
    thread,
    time::{Duration, Instant},
};

const BEFORE: &str = "left - right";

fn source(expression: &str) -> io::Result<String> {
    if !matches!(expression, "left + right" | "left - right" | "left * right") {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "expression outside fixture grammar",
        ));
    }
    Ok(format!(
        "pub fn add(left: i32, right: i32) -> i32 {{ {expression} }}\n\
         #[cfg(test)] mod tests {{\n\
         #[test] fn adds_positive() {{ assert_eq!(super::add(2, 3), 5); }}\n\
         #[test] fn adds_negative() {{ assert_eq!(super::add(-4, 2), -2); }}\n}}\n"
    ))
}

fn checked_process(command: &mut Command) -> io::Result<()> {
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                return if status.success() {
                    Ok(())
                } else {
                    Err(io::Error::other("fixture check failed"))
                }
            }
            Ok(None) if Instant::now() < deadline => thread::sleep(Duration::from_millis(20)),
            result => {
                let _ = child.kill();
                let _ = child.wait();
                return match result {
                    Err(error) => Err(error),
                    _ => Err(io::Error::new(
                        io::ErrorKind::TimedOut,
                        "fixture check timed out",
                    )),
                };
            }
        }
    }
}

fn test_fixture(root: &Path) -> io::Result<()> {
    let mut compiler = Command::new("rustc");
    compiler.current_dir(root).env_clear();
    for name in ["PATH", "HOME", "RUSTUP_HOME", "CARGO_HOME"] {
        if let Some(value) = std::env::var_os(name) {
            compiler.env(name, value);
        }
    }
    compiler.args([
        "--edition=2021",
        "--test",
        "src/lib.rs",
        "-o",
        "fixture-test",
    ]);
    checked_process(&mut compiler)?;
    checked_process(
        Command::new(root.join("fixture-test"))
            .current_dir(root)
            .env_clear(),
    )
}

fn run(model: LocalModel) -> Result<(), Box<dyn std::error::Error>> {
    let fixture = DisposableFixture::new()?;
    let root = fixture.directory();
    fs::create_dir(root.join("src"))?;
    fs::write(root.join("src/lib.rs"), source(BEFORE)?)?;
    let mut app = ApplicationController::open_disposable_fixture(&fixture)
        .map_err(|e| format!("storage: {e:?}"))?;
    let owner = MockRole::Owner;
    let lead = MockRole::Lead;
    let project = app
        .create_project(
            owner,
            "Disposable addition fixture",
            "Generated synthetic source",
        )
        .map_err(|e| format!("project: {e:?}"))?;
    app.create_task(
        owner,
        project,
        "Fix add",
        "add must return the sum of its inputs",
        50,
    )
    .map_err(|e| format!("task: {e:?}"))?;

    // This read is fixed by the fixture and never uses a model-selected path.
    let before = fs::read_to_string(root.join("src/lib.rs"))?;
    let prompt = format!(
        "Return only a JSON object in this exact format: \
         {{\"tool\":\"propose_patch\",\"path\":\"src/lib.rs\",\"patch\":\"EXPRESSION\"}}. \
         Replace EXPRESSION with the arithmetic expression that makes add return the sum. \
         Choose exactly one of: left + right, left - right, left * right. \
         Do not return markdown or additional fields. Source:\n{before}"
    );
    let output = local_model::generate(&model, &prompt)?;
    let proposal = tool_proposal::parse(output.trim()).map_err(|e| {
        format!(
            "model proposal rejected: {e:?}; response={:?}",
            output.chars().take(1000).collect::<String>()
        )
    })?;
    let ToolProposal::ProposePatch { path, patch } = proposal else {
        return Err("model did not propose a patch".into());
    };
    if path != "src/lib.rs" {
        return Err("model selected a path outside the fixture".into());
    }
    let after = source(&patch)?;
    app.restart_fixture(owner, false)
        .map_err(|e| format!("restart: {e:?}"))?;
    app.select_project(owner, project)
        .map_err(|e| format!("select: {e:?}"))?;
    let assignment = app
        .claim(lead, Worker::FixtureA)
        .map_err(|e| format!("claim: {e:?}"))?
        .ok_or("no fixture assignment")?;
    fs::write(root.join("src/lib.rs"), after)?;
    if let Err(error) = test_fixture(root) {
        let _ = app.stop(owner, true);
        return Err(error.into());
    }
    let diff = format!(
        "--- a/src/lib.rs\n+++ b/src/lib.rs\n@@ -1 +1 @@\n-\
         pub fn add(left: i32, right: i32) -> i32 {{ {BEFORE} }}\n+\
         pub fn add(left: i32, right: i32) -> i32 {{ {patch} }}"
    );
    app.submit_draft(lead, &assignment, &diff)
        .map_err(|e| format!("draft: {e:?}"))?;
    println!("Local model proposal compiled and both fixture tests passed.");
    println!("{diff}");
    println!("Review the printed diff. The temporary fixture will be removed.");
    app.stop(owner, false).map_err(|e| format!("stop: {e:?}"))?;
    Ok(())
}

fn main() -> ExitCode {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.len() != 2 {
        eprintln!("Usage: supervised-fixture MODEL_NAME SHA256");
        return ExitCode::from(2);
    }
    let model = LocalModel {
        name: args[0].clone(),
        digest: args[1].clone(),
    };
    match run(model) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("Supervised fixture stopped: {error}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_fixed_expressions_can_be_compiled() {
        assert!(source("left + right").is_ok());
        for expression in [
            "",
            "left + right };",
            "std::process::exit(0)",
            "left / right",
        ] {
            assert!(source(expression).is_err());
        }
    }
}
