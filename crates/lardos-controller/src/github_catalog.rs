//! Bounded repository discovery. The optional CLI transport uses the user's
//! existing GitHub CLI authentication and never exposes its credential.

use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, Ordering};

const MAX_PAGES: usize = 100;
const MAX_REPOSITORIES: usize = 10_000;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Repository {
    pub id: u64,
    pub full_name: String,
    pub private: bool,
}

#[derive(Debug, PartialEq, Eq)]
pub enum CatalogError {
    Transport,
    InvalidResponse,
    LimitExceeded,
}

/// A transport must provide only repositories visible to the authenticated
/// account. A cursor is opaque and must never be constructed from model input.
pub struct Page {
    pub repositories: Vec<Repository>,
    pub next: Option<String>,
}

pub trait RepositoryTransport {
    fn page(&mut self, cursor: Option<&str>) -> Result<Page, CatalogError>;
}

/// Uses a previously authenticated GitHub CLI on github.com. No login, token
/// persistence, repository contents or write operation is performed here.
pub struct GithubCli;

/// Start the GitHub CLI's official browser/device sign-in in a terminal. The
/// CLI handles the code and credential store; LardOS never receives a token.
/// A desktop terminal is required for the CLI's interactive prompt.
pub fn connect_github() -> Result<(), &'static str> {
    use std::{
        process::{Command, Stdio},
        time::{Duration, Instant},
    };
    let args = [
        "auth",
        "login",
        "--web",
        "--hostname",
        "github.com",
        "--git-protocol",
        "https",
    ];
    let mut child = ["konsole", "gnome-terminal", "xterm"]
        .iter()
        .find_map(|terminal| {
            let mut command = Command::new(terminal);
            match *terminal {
                "konsole" => {
                    command.args(["--nofork", "-e", "gh"]);
                }
                "gnome-terminal" => {
                    command.args(["--wait", "--", "gh"]);
                }
                _ => {
                    command.args(["-e", "gh"]);
                }
            }
            command
                .args(args)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .ok()
        })
        .ok_or(
            "No supported desktop terminal was found; install GitHub CLI and use gh auth login.",
        )?;
    let deadline = Instant::now() + Duration::from_secs(300);
    loop {
        match child.try_wait() {
            Ok(Some(status)) if status.success() => return Ok(()),
            Ok(Some(_)) | Err(_) => return Err("GitHub sign-in was cancelled or failed."),
            Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(100)),
            Ok(None) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err("GitHub sign-in timed out.");
            }
        }
    }
}

impl RepositoryTransport for GithubCli {
    fn page(&mut self, cursor: Option<&str>) -> Result<Page, CatalogError> {
        use std::{
            io::Read,
            process::{Command, Stdio},
            time::{Duration, Instant},
        };
        let page: usize = cursor
            .unwrap_or("1")
            .parse()
            .map_err(|_| CatalogError::InvalidResponse)?;
        if !(1..=MAX_PAGES).contains(&page) {
            return Err(CatalogError::InvalidResponse);
        }
        let endpoint = format!("/user/repos?per_page=100&page={page}&affiliation=owner,collaborator,organization_member");
        let mut child = Command::new("gh")
            .args([
                "api",
                "--hostname",
                "github.com",
                &endpoint,
                "--jq",
                ".[] | [.id, .full_name, .private] | @tsv",
            ])
            .env("GH_PROMPT_DISABLED", "1")
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .stdout(Stdio::piped())
            .spawn()
            .map_err(|_| CatalogError::Transport)?;
        let stdout = child.stdout.take().ok_or(CatalogError::Transport)?;
        let (send, receive) = std::sync::mpsc::sync_channel(1);
        std::thread::spawn(move || {
            let mut data = Vec::new();
            let result = stdout.take(32_769).read_to_end(&mut data).map(|_| data);
            let _ = send.send(result);
        });
        let deadline = Instant::now() + Duration::from_secs(30);
        let status = loop {
            match child.try_wait() {
                Ok(Some(status)) => break status,
                Ok(None) if Instant::now() < deadline => {
                    std::thread::sleep(Duration::from_millis(50))
                }
                _ => {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(CatalogError::Transport);
                }
            }
        };
        let output = receive
            .recv_timeout(Duration::from_secs(1))
            .map_err(|_| CatalogError::Transport)?
            .map_err(|_| CatalogError::Transport)?;
        if !status.success() || output.len() > 32_768 {
            return Err(CatalogError::Transport);
        }
        let text = std::str::from_utf8(&output).map_err(|_| CatalogError::InvalidResponse)?;
        let mut repositories = Vec::new();
        for line in text.lines() {
            let mut fields = line.split('\t');
            let id = fields
                .next()
                .and_then(|v| v.parse().ok())
                .ok_or(CatalogError::InvalidResponse)?;
            let full_name = fields
                .next()
                .ok_or(CatalogError::InvalidResponse)?
                .to_owned();
            let private = match fields.next() {
                Some("true") => true,
                Some("false") => false,
                _ => return Err(CatalogError::InvalidResponse),
            };
            if fields.next().is_some() {
                return Err(CatalogError::InvalidResponse);
            }
            repositories.push(Repository {
                id,
                full_name,
                private,
            });
        }
        if repositories.len() > 100 {
            return Err(CatalogError::InvalidResponse);
        }
        let next = (repositories.len() == 100).then(|| (page + 1).to_string());
        Ok(Page { repositories, next })
    }
}

/// Returns a complete snapshot or an error; never silently returns a partial list.
pub fn discover(transport: &mut impl RepositoryTransport) -> Result<Vec<Repository>, CatalogError> {
    let mut result = Vec::new();
    let mut ids = HashSet::new();
    let mut cursors = HashSet::new();
    let mut cursor: Option<String> = None;
    for _ in 0..MAX_PAGES {
        let page = transport.page(cursor.as_deref())?;
        for repo in page.repositories {
            if repo.id == 0 || !valid_name(&repo.full_name) || !ids.insert(repo.id) {
                return Err(CatalogError::InvalidResponse);
            }
            if result.len() == MAX_REPOSITORIES {
                return Err(CatalogError::LimitExceeded);
            }
            result.push(repo);
        }
        match page.next {
            None => return Ok(result),
            Some(next)
                if !next.is_empty() && next.len() <= 2048 && cursors.insert(next.clone()) =>
            {
                cursor = Some(next);
            }
            Some(_) => return Err(CatalogError::InvalidResponse),
        }
    }
    Err(CatalogError::LimitExceeded)
}

fn valid_name(name: &str) -> bool {
    if name.len() > 200 {
        return false;
    }
    let Some((owner, repo)) = name.split_once('/') else {
        return false;
    };
    !owner.is_empty()
        && !repo.is_empty()
        && !matches!(owner, "." | "..")
        && !matches!(repo, "." | "..")
        && !repo.contains('/')
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'/'))
}

/// Make a private, disposable checkout for the foreground read-only chat.
/// The remote is constructed from a catalog name, never from a model response.
#[derive(Debug)]
pub struct ChatCheckout {
    root: std::path::PathBuf,
    path: std::path::PathBuf,
}

impl ChatCheckout {
    pub fn path(&self) -> &std::path::Path {
        &self.path
    }
}

impl Drop for ChatCheckout {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

#[cfg(unix)]
pub fn open_for_chat(name: &str, cancel: &AtomicBool) -> Result<ChatCheckout, &'static str> {
    use std::{
        os::unix::fs::DirBuilderExt,
        process::{Command, Stdio},
        time::{Duration, Instant, SystemTime, UNIX_EPOCH},
    };
    if !valid_name(name) || cancel.load(Ordering::Acquire) {
        return Err("Repository selection is invalid or was stopped.");
    }
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| "Clock unavailable.")?
        .as_nanos();
    let root = std::env::temp_dir().join(format!("lardos-github-{}-{stamp}", std::process::id()));
    std::fs::DirBuilder::new()
        .mode(0o700)
        .create(&root)
        .map_err(|_| "Could not create private checkout directory.")?;
    let destination = root.join("repository");
    let url = format!("https://github.com/{name}.git");
    let result = (|| {
        let mut child = Command::new("git")
            .args([
                "-c",
                "credential.helper=",
                "-c",
                "credential.helper=!gh auth git-credential",
                "-c",
                "core.hooksPath=/dev/null",
                "-c",
                "protocol.file.allow=never",
                "-c",
                "protocol.ext.allow=never",
                "-c",
                "submodule.recurse=false",
                "clone",
                "--depth=1",
                "--no-recurse-submodules",
                "--",
                &url,
            ])
            .arg(&destination)
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_COUNT", "0")
            .env("GIT_TERMINAL_PROMPT", "0")
            .env("GIT_LFS_SKIP_SMUDGE", "1")
            .env("GH_PROMPT_DISABLED", "1")
            .env_remove("GIT_DIR")
            .env_remove("GIT_WORK_TREE")
            .env_remove("GIT_INDEX_FILE")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|_| "Could not start Git.")?;
        let deadline = Instant::now() + Duration::from_secs(120);
        loop {
            if cancel.load(Ordering::Acquire) || Instant::now() >= deadline {
                let _ = child.kill();
                let _ = child.wait();
                return Err("Repository download stopped or timed out.");
            }
            match child.try_wait() {
                Ok(Some(status)) if status.success() => break,
                Ok(Some(_)) | Err(_) => {
                    return Err("Repository download failed; check access and GitHub CLI sign-in.")
                }
                Ok(None) => std::thread::sleep(Duration::from_millis(50)),
            }
        }
        destination
            .canonicalize()
            .map_err(|_| "Checkout unavailable.")
    })();
    match result {
        Ok(path) => Ok(ChatCheckout { root, path }),
        Err(error) => {
            let _ = std::fs::remove_dir_all(root);
            Err(error)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;

    struct Fixture(VecDeque<Result<Page, CatalogError>>);
    impl RepositoryTransport for Fixture {
        fn page(&mut self, _: Option<&str>) -> Result<Page, CatalogError> {
            self.0.pop_front().unwrap_or(Err(CatalogError::Transport))
        }
    }
    fn repo(id: u64, name: &str) -> Repository {
        Repository {
            id,
            full_name: name.into(),
            private: true,
        }
    }
    fn page(repositories: Vec<Repository>, next: Option<&str>) -> Result<Page, CatalogError> {
        Ok(Page {
            repositories,
            next: next.map(str::to_owned),
        })
    }

    #[test]
    fn collects_all_pages_including_private_repositories() {
        let mut f = Fixture(VecDeque::from([
            page(vec![repo(1, "alice/one")], Some("next")),
            page(vec![repo(2, "org/two")], None),
        ]));
        assert_eq!(
            discover(&mut f).unwrap(),
            vec![repo(1, "alice/one"), repo(2, "org/two")]
        );
    }
    #[test]
    fn rejects_partial_results_when_a_later_page_fails() {
        let mut f = Fixture(VecDeque::from([
            page(vec![repo(1, "alice/one")], Some("next")),
            Err(CatalogError::Transport),
        ]));
        assert_eq!(discover(&mut f), Err(CatalogError::Transport));
    }
    #[test]
    fn rejects_repeated_cursors_and_invalid_or_duplicate_entries() {
        let mut f = Fixture(VecDeque::from([
            page(vec![], Some("same")),
            page(vec![], Some("same")),
        ]));
        assert_eq!(discover(&mut f), Err(CatalogError::InvalidResponse));
        let mut f = Fixture(VecDeque::from([page(
            vec![repo(1, "alice/one"), repo(1, "alice/two")],
            None,
        )]));
        assert_eq!(discover(&mut f), Err(CatalogError::InvalidResponse));
        let mut f = Fixture(VecDeque::from([page(vec![repo(2, "../secret")], None)]));
        assert_eq!(discover(&mut f), Err(CatalogError::InvalidResponse));
    }

    #[cfg(unix)]
    #[test]
    fn checkout_rejects_invalid_and_cancelled_requests_before_starting_git() {
        let cancel = AtomicBool::new(false);
        assert!(open_for_chat("../outside", &cancel).is_err());
        cancel.store(true, Ordering::Release);
        assert!(open_for_chat("owner/repository", &cancel).is_err());
    }

    #[test]
    fn checkout_removes_its_private_directory_when_released() {
        let root = std::env::temp_dir().join(format!(
            "lardos-cleanup-test-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        std::fs::create_dir(&root).unwrap();
        let path = root.join("repository");
        std::fs::create_dir(&path).unwrap();
        let checkout = ChatCheckout {
            root: root.clone(),
            path,
        };
        drop(checkout);
        assert!(!root.exists());
    }
}
