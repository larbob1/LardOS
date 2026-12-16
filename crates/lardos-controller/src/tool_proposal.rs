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
