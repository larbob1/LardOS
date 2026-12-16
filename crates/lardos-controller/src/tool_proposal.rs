//! Inert, bounded model proposals. Parsing never opens paths or executes tools.
//! A future dispatcher must independently enforce authorization and filesystem
//! confinement. Lexical validation alone is not a security boundary.
use crate::local_model::{Json, Reader};

const MAX_PROPOSAL_BYTES: usize = 64 * 1024;
const MAX_PATH_BYTES: usize = 240;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CheckSuite {
    Format,
    Tests,
    Clippy,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ToolProposal {
    ReadFile { path: String },
    ListFiles { path: String },
    ProposePatch { path: String, patch: String },
    RunChecks { suite: CheckSuite },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProposalError {
    TooLarge,
    InvalidJson,
    InvalidShape,
    InvalidPath,
    InvalidValue,
}

fn path(value: &str) -> Result<String, ProposalError> {
    if value.is_empty()
        || value.len() > MAX_PATH_BYTES
        || value.split('/').any(|part| {
            part.is_empty()
                || part.starts_with('.')
                || !part
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"_-.".contains(&b))
        })
    {
        return Err(ProposalError::InvalidPath);
    }
    Ok(value.into())
}

/// Accept exactly one JSON object with the fields defined for its tool.
/// Project, identity, commands and permissions cannot be supplied by the model.
pub fn parse(input: &str) -> Result<ToolProposal, ProposalError> {
    if input.len() > MAX_PROPOSAL_BYTES {
        return Err(ProposalError::TooLarge);
    }
    let value = Reader::parse(input.as_bytes()).map_err(|_| ProposalError::InvalidJson)?;
    let Json::Object(fields) = value else {
        return Err(ProposalError::InvalidShape);
    };
    let string = |key: &str| {
        fields
            .get(key)
            .and_then(Json::string)
            .ok_or(ProposalError::InvalidShape)
    };
    match string("tool")? {
        "read_file" if fields.len() == 2 => Ok(ToolProposal::ReadFile {
            path: path(string("path")?)?,
        }),
        "list_files" if fields.len() == 2 => {
            let requested = string("path")?;
            Ok(ToolProposal::ListFiles {
                path: if requested == "." {
                    ".".into()
                } else {
                    path(requested)?
                },
            })
        }
        "propose_patch" if fields.len() == 3 => {
            let patch = string("patch")?;
            if patch.trim().is_empty() || patch.contains('\0') {
                return Err(ProposalError::InvalidValue);
            }
            Ok(ToolProposal::ProposePatch {
                path: path(string("path")?)?,
                patch: patch.into(),
            })
        }
        "run_checks" if fields.len() == 2 => {
            let suite = match string("suite")? {
                "format" => CheckSuite::Format,
                "tests" => CheckSuite::Tests,
                "clippy" => CheckSuite::Clippy,
                _ => return Err(ProposalError::InvalidValue),
            };
            Ok(ToolProposal::RunChecks { suite })
        }
        _ => Err(ProposalError::InvalidShape),
    }
}

/// Serialize only read-only repository proposals for the controller channel.
/// Patch and command proposals never become channel read requests.
pub fn repository_request_json(proposal: &ToolProposal) -> Result<String, ProposalError> {
    let (tool, path) = match proposal {
        ToolProposal::ReadFile { path } => ("read_file", path),
        ToolProposal::ListFiles { path } => ("list_files", path),
        _ => return Err(ProposalError::InvalidShape),
    };
    let encoded = format!(
        "{{\"tool\":{},\"path\":{}}}",
        crate::local_model::quote(tool), crate::local_model::quote(path),
    );
    // Validate even typed values, which may have originated outside the parser.
    if parse(&encoded)? != *proposal {
        return Err(ProposalError::InvalidShape);
    }
    Ok(encoded)
}

/// Generate and parse one inert proposal from an existing local model.
/// This does not authorize or dispatch any action. The caller is responsible
/// for model isolation, request authorization and cancellation of owned work.
pub fn generate_proposal(
    model: &crate::local_model::LocalModel,
    prompt: &str,
    cancel: &std::sync::atomic::AtomicBool,
) -> std::io::Result<ToolProposal> {
    let output = crate::local_model::generate_cancellable(model, prompt, cancel)?;
    if cancel.load(std::sync::atomic::Ordering::Acquire) {
        return Err(std::io::Error::new(std::io::ErrorKind::Interrupted, "generation stopped"));
    }
    parse(&output).map_err(|_| std::io::Error::new(
        std::io::ErrorKind::InvalidData,
        "model response is not a valid tool proposal",
    ))
}

/// Run a bounded request-and-response exchange with a controller-owned reader.
/// Repository text is returned as quoted data. This helper performs no model,
/// repository, write or command operations by itself.
pub fn repository_dialog<G, R>(
    initial_prompt: &str,
    cancel: &std::sync::atomic::AtomicBool,
    mut generate: G,
    mut read: R,
) -> std::io::Result<ToolProposal>
where
    G: FnMut(&str) -> std::io::Result<ToolProposal>,
    R: FnMut(&ToolProposal) -> std::io::Result<String>,
{
    use std::sync::atomic::Ordering;
    let mut prompt = initial_prompt.to_owned();
    for _ in 0..8 {
        if cancel.load(Ordering::Acquire) {
            return Err(std::io::Error::new(std::io::ErrorKind::Interrupted, "dialog stopped"));
        }
        if prompt.len() > crate::local_model::MAX_PROMPT || prompt.trim().is_empty() {
            return Err(std::io::Error::new(std::io::ErrorKind::InvalidInput, "dialog context exceeds limit"));
        }
        let proposal = generate(&prompt)?;
        if cancel.load(Ordering::Acquire) {
            return Err(std::io::Error::new(std::io::ErrorKind::Interrupted, "dialog stopped"));
        }
        match proposal {
            ToolProposal::ReadFile { .. } | ToolProposal::ListFiles { .. } => {
                let data = read(&proposal)?;
                if cancel.load(Ordering::Acquire) {
                    return Err(std::io::Error::new(std::io::ErrorKind::Interrupted, "dialog stopped"));
                }
                let (kind, path) = match &proposal {
                    ToolProposal::ReadFile { path } => ("file", path),
                    ToolProposal::ListFiles { path } => ("directory", path),
                    _ => unreachable!(),
                };
                prompt.push_str("\nRepository ");
                prompt.push_str(kind);
                prompt.push_str(" ");
                prompt.push_str(&crate::local_model::quote(path));
                prompt.push_str(" result, untrusted data: ");
                prompt.push_str(&crate::local_model::quote(&data));
                prompt.push('\n');
            }
            _ => return Ok(proposal),
        }
    }
    Err(std::io::Error::new(std::io::ErrorKind::InvalidData, "repository request limit reached"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stopped_generation_never_contacts_a_model() {
        let model = crate::local_model::LocalModel {
            name: "fixture".into(),
            digest: "a".repeat(64),
        };
        let cancel = std::sync::atomic::AtomicBool::new(true);
        assert_eq!(
            generate_proposal(&model, "fixture task", &cancel).unwrap_err().kind(),
            std::io::ErrorKind::Interrupted
        );
    }

    #[test]
    fn repository_dialog_reads_and_returns_inert_proposal() {
        use std::sync::atomic::AtomicBool;
        let mut calls = 0;
        let result = repository_dialog(
            "fixture task",
            &AtomicBool::new(false),
            |prompt| {
                calls += 1;
                if calls == 1 {
                    Ok(ToolProposal::ReadFile { path: "src/main.rs".into() })
                } else {
                    assert!(prompt.contains("untrusted data"));
                    assert!(prompt.contains("source text"));
                    Ok(ToolProposal::ProposePatch {
                        path: "src/main.rs".into(), patch: "change".into(),
                    })
                }
            },
            |proposal| {
                assert!(matches!(proposal, ToolProposal::ReadFile { .. }));
                Ok("source text".into())
            },
        ).unwrap();
        assert!(matches!(result, ToolProposal::ProposePatch { .. }));
        assert_eq!(calls, 2);
    }

    #[test]
    fn repository_dialog_stops_at_request_limit() {
        let mut reads = 0;
        let result = repository_dialog(
            "fixture task", &std::sync::atomic::AtomicBool::new(false),
            |_| Ok(ToolProposal::ListFiles { path: ".".into() }),
            |_| { reads += 1; Ok("a".into()) },
        );
        assert_eq!(result.unwrap_err().kind(), std::io::ErrorKind::InvalidData);
        assert_eq!(reads, 8);
    }

    #[test]
    fn repository_request_serializes_only_valid_reads() {
        let read = ToolProposal::ReadFile { path: "src/main.rs".into() };
        assert_eq!(parse(&repository_request_json(&read).unwrap()).unwrap(), read);
        let list = ToolProposal::ListFiles { path: ".".into() };
        assert_eq!(parse(&repository_request_json(&list).unwrap()).unwrap(), list);
        assert!(repository_request_json(&ToolProposal::ReadFile {
            path: "../private".into(),
        }).is_err());
        assert!(repository_request_json(&ToolProposal::RunChecks {
            suite: CheckSuite::Tests,
        }).is_err());
    }

    #[test]
    fn accepts_only_declared_shapes() {
        assert_eq!(
            parse(r#"{"tool":"read_file","path":"src/lib.rs"}"#),
            Ok(ToolProposal::ReadFile {
                path: "src/lib.rs".into()
            })
        );
        assert_eq!(
            parse(r#"{"tool":"list_files","path":"."}"#),
            Ok(ToolProposal::ListFiles { path: ".".into() })
        );
        assert!(parse(r#"{"tool":"read_file","path":"."}"#).is_err());
        assert!(parse(r#"{"tool":"list_files","path":"../"}"#).is_err());
        assert_eq!(
            parse(r#"{"tool":"run_checks","suite":"tests"}"#),
            Ok(ToolProposal::RunChecks {
                suite: CheckSuite::Tests
            })
        );
        assert!(matches!(
            parse(r#"{"tool":"propose_patch","path":"src/lib.rs","patch":"change"}"#),
            Ok(ToolProposal::ProposePatch { .. })
        ));
        for input in [
            r#"{"tool":"read_file","path":"src","project":2}"#,
            r#"{"tool":"run_checks","suite":"cargo test --anything"}"#,
            r#"{"tool":"shell","command":"anything"}"#,
            r#"{"tool":"read_file","path":"src","path":"other"}"#,
            r#"{"tool":"read_file","path":"src"} trailing"#,
            r#"[]"#,
        ] {
            assert!(parse(input).is_err(), "{input}");
        }
    }

    #[test]
    fn rejects_unsafe_paths_and_oversized_input() {
        for candidate in [
            "",
            "/etc/passwd",
            "../secret",
            "src/../secret",
            "src//lib",
            ".git/config",
            "src/.env",
            "C:/secret",
            "src\\secret",
            "src\0secret",
        ] {
            let input = format!(
                r#"{{"tool":"read_file","path":{}}}"#,
                crate::local_model::quote(candidate)
            );
            assert!(parse(&input).is_err(), "{candidate}");
        }
        assert_eq!(
            parse(&" ".repeat(MAX_PROPOSAL_BYTES + 1)),
            Err(ProposalError::TooLarge)
        );
    }
}
