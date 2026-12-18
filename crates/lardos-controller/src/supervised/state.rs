use super::{isolation::Readiness, repository::Evidence, Mode, Snapshot, Stage};
use crate::local_model::{quote, Json, LocalModel, Reader};

pub(super) const APPROVAL_SECONDS: u64 = 300;
pub(super) const REVIEW_SECONDS: u64 = 1800;
const STALE: &str = "Stale, expired or out-of-scope fixture action denied.";
pub(super) const SAMPLE: &str =
    r#"{"tool":"propose_patch","path":"src/lib.rs","patch":"left + right"}"#;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Action {
    Select,
    Approve(Mode),
    Start,
    Tested(Evidence),
    BuildDenied(Evidence, Readiness),
    Verify(String),
    Accept(String),
    Reject(String),
    Block(String),
    Stop,
    Drained,
    Incident(String),
    Reset,
    Recover,
}

#[derive(Clone, Debug)]
pub(super) struct Event {
    pub id: u64,
    pub at: u64,
    pub action: Action,
}

// The only variable-length fields are bounded, validated strings. No prompt,
// unvalidated model response, stderr, environmental data or paths enter the log.
impl Event {
    pub fn encode(&self) -> Vec<u8> {
        use Action::*;
        let mut fields = vec![self.id.to_string(), self.at.to_string()];
        let values: Vec<&str> = match &self.action {
            Select => vec!["select"],
            Approve(Mode::Rehearsal) => vec!["rehearse"],
            Approve(Mode::BuildCheck(raw)) => vec!["build-check", raw],
            Approve(Mode::Imported(raw)) => vec!["import", raw],
            Approve(Mode::Local(m)) => vec!["local", &m.name, &m.digest],
            Start => vec!["start"],
            BuildDenied(e, report) => vec![
                "build-denied-v1",
                &e.base,
                &e.revision,
                &e.diff,
                &e.source,
                &e.checks,
                &e.seal,
                report.code(),
            ],
            Tested(e) => vec![
                "tested",
                &e.base,
                &e.revision,
                &e.diff,
                &e.source,
                &e.checks,
                &e.seal,
            ],
            Verify(sha) => vec!["verify", sha],
            Accept(sha) => vec!["accept", sha],
            Reject(sha) => vec!["reject", sha],
            Block(reason) => vec!["blocked", reason],
            Stop => vec!["stop"],
            Drained => vec!["drained"],
            Incident(reason) => vec!["incident", reason],
            Reset => vec!["reset"],
            Recover => vec!["recover"],
        };
        fields.extend(values.into_iter().map(str::to_owned));
        format!(
            "[{}]",
            fields
                .iter()
                .map(|s| quote(s))
                .collect::<Vec<_>>()
                .join(",")
        )
        .into_bytes()
    }

    pub fn decode(bytes: &[u8]) -> Option<Self> {
        use Action::*;
        let Json::Array(fields) = Reader::parse(bytes).ok()? else {
            return None;
        };
        let fields = fields
            .iter()
            .map(Json::string)
            .collect::<Option<Vec<_>>>()?;
        let [id, at, tail @ ..] = fields.as_slice() else {
            return None;
        };
        let action = match *tail {
            ["select"] => Select,
            ["rehearse"] => Approve(Mode::Rehearsal),
            ["build-check", raw] => Approve(Mode::BuildCheck(raw.to_owned())),
            ["import", raw] => Approve(Mode::Imported(raw.to_owned())),
            ["local", name, digest] => Approve(Mode::Local(LocalModel {
                name: name.into(),
                digest: digest.into(),
            })),
            ["start"] => Start,
            ["build-denied-v1", base, revision, diff, source, checks, seal, code] => BuildDenied(
                Evidence {
                    base: base.into(),
                    revision: revision.into(),
                    diff: diff.into(),
                    source: source.into(),
                    checks: checks.into(),
                    seal: seal.into(),
                },
                Readiness::decode(code)?,
            ),
            ["tested", base, revision, diff, source, checks, seal] => Tested(Evidence {
                base: base.into(),
                revision: revision.into(),
                diff: diff.into(),
                source: source.into(),
                checks: checks.into(),
                seal: seal.into(),
            }),
            ["verify", sha] => Verify(sha.to_owned()),
            ["accept", sha] => Accept(sha.to_owned()),
            ["reject", sha] => Reject(sha.to_owned()),
            ["blocked", s] => Block(s.to_owned()),
            ["stop"] => Stop,
            ["drained"] => Drained,
            ["incident", s] => Incident(s.to_owned()),
            ["reset"] => Reset,
            ["recover"] => Recover,
            _ => return None,
        };
        Some(Self {
            id: id.parse().ok()?,
            at: at.parse().ok()?,
            action,
        })
    }
}

#[derive(Default, Clone)]
pub(super) struct State {
    pub id: u64,
    pub stage: Stage,
    pub mode: Option<Mode>,
    pub evidence: Option<Evidence>,
    pub since: u64,
    pub draining: bool,
    pub reason: String,
    log: Vec<String>,
}

impl State {
    pub fn revision(&self) -> &str {
        self.evidence.as_ref().map_or("", |e| &e.revision)
    }

    pub fn apply(&mut self, event: Event) -> Result<(), &'static str> {
        use Action::*;
        let Event { id, at, action } = event;
        let age = at.checked_sub(self.since);
        if id != self.id && action != Select {
            return Err(STALE);
        }
        let mut reason = String::new();
        let stage = match action {
            Select
                if matches!(
                    self.stage,
                    Stage::Idle
                        | Stage::Accepted
                        | Stage::Rejected
                        | Stage::Blocked
                        | Stage::Selected
                ) && self.id.checked_add(1) == Some(id) =>
            {
                self.id = id;
                self.mode = None;
                self.evidence = None;
                self.log.clear();
                Stage::Selected
            }
            Approve(mode) if self.stage == Stage::Selected => {
                self.mode = Some(mode.validated()?);
                Stage::Approved
            }
            Start if self.stage == Stage::Approved && age.is_some_and(|n| n < APPROVAL_SECONDS) => {
                Stage::Running
            }
            BuildDenied(e, report)
                if self.stage == Stage::Running
                    && age.is_some_and(|n| n < APPROVAL_SECONDS)
                    && matches!(&self.mode, Some(Mode::BuildCheck(raw)) if raw == SAMPLE)
                    && e.valid() =>
            {
                reason = report.report();
                self.evidence = Some(e);
                Stage::Blocked
            }
            Tested(e)
                if self.stage == Stage::Running
                    && age.is_some_and(|n| n < APPROVAL_SECONDS)
                    // A compiled lane needs its own evidence schema. A v1
                    // arithmetic-only record can never stand in for that proof.
                    && matches!(&self.mode, Some(Mode::Rehearsal | Mode::Imported(_)))
                    && !matches!(&self.mode, Some(Mode::Imported(raw)) if raw != SAMPLE)
                    && e.valid() =>
            {
                self.evidence = Some(e);
                Stage::Review
            }
            Verify(sha)
                if self.stage == Stage::Review
                    && self.revision() == sha
                    && age.is_some_and(|n| n < REVIEW_SECONDS) =>
            {
                Stage::Verifying
            }
            // A previously recorded v1 decision can follow Review directly.
            // New decisions are emitted only after cancellable verification.
            Accept(sha)
                if matches!(self.stage, Stage::Verifying | Stage::Review)
                    && self.revision() == sha
                    && age.is_some_and(|n| n < REVIEW_SECONDS) =>
            {
                Stage::Accepted
            }
            Reject(sha)
                if matches!(
                    self.stage,
                    Stage::Selected | Stage::Approved | Stage::Review
                ) && self.revision() == sha =>
            {
                Stage::Rejected
            }
            Block(s)
                if matches!(
                    self.stage,
                    Stage::Running | Stage::Approved | Stage::Review | Stage::Verifying
                ) =>
            {
                reason = s;
                Stage::Blocked
            }
            Incident(s) => {
                reason = s;
                Stage::Incident
            }
            Stop if !matches!(self.stage, Stage::Incident | Stage::Stopped) => {
                self.draining = matches!(self.stage, Stage::Running | Stage::Verifying);
                Stage::Stopped
            }
            Drained if self.stage == Stage::Stopped && self.draining => {
                self.draining = false;
                Stage::Stopped
            }
            Reset if self.stage == Stage::Stopped && !self.draining => {
                self.id = self.id.checked_add(1).ok_or(STALE)?;
                self.mode = None;
                self.evidence = None;
                Stage::Idle
            }
            Recover if self.stage == Stage::Incident && !self.draining => {
                self.id = self.id.checked_add(1).ok_or(STALE)?;
                self.mode = None;
                self.evidence = None;
                Stage::Idle
            }
            _ => return Err(STALE),
        };
        if stage != Stage::Verifying {
            self.since = at;
        }
        self.reason = reason;
        self.stage = stage;
        self.log.push(format!("{stage:?} @ {at}"));
        if self.log.len() > 10 {
            self.log.remove(0);
        }
        Ok(())
    }

    pub fn snapshot(&self) -> Snapshot {
        use Stage::*;
        let summary = match self.stage {
            Idle => "No active fixture",
            Selected => "Approve task & limits",
            Approved => "Ready to start",
            Running => "Checking fixture",
            Review => "Review tested patch",
            Verifying => "Rechecking revision",
            Accepted => "Accepted locally",
            Rejected => "Rejected",
            Blocked => "Job blocked",
            Stopped => "Stopped by owner",
            Incident => "Recovery locked",
        };
        let mut detail = format!("Addition fixture #{} · {summary}\nFix add(left, right) to return the sum. One generated Git repo, one expression in src/lib.rs, one attempt. No real project access, cloud, spend or integration.\n", self.id);
        if !self.reason.is_empty() {
            detail.push_str(&format!("{}\n", self.reason));
        }
        match &self.mode {
            Some(Mode::Rehearsal) => detail.push_str("Rehearsal uses a fixed response. In-process arithmetic checks only. No model or compiler.\n"),
            Some(Mode::Local(m)) => detail.push_str(&format!("Local model {}\nDigest {}\n", m.name, m.digest)),
            Some(Mode::BuildCheck(raw)) => detail.push_str(&format!("One isolated build readiness check for this proposal\n{raw}\nNo model, compiler, integration or fallback.\n")),
            Some(Mode::Imported(raw)) => detail.push_str(&format!("Owner-supplied proposal\n{raw}\nIn-process arithmetic checks only. No model or compiler.\n")),
            None if self.stage == Selected => {
                detail.push_str(&format!("Rehearse a fixed response or paste a proposal for in-process checks only. Example\n{SAMPLE}\n"));
            }
            _ => {}
        }
        if matches!(self.stage, Selected | Approved) {
            detail.push_str("Start within 5 min. Keep 2 GiB free plus 128 MiB headroom. Local job runs a readiness check only. Inference is disabled until provenance, isolation and cancellation are verified. Test ceilings are 2 CPUs, 2 GiB, 32 tasks, 64 MiB scratch and 20 s per pass (preflight and candidate). No fallback.\n");
        }
        if let Some(e) = &self.evidence {
            detail.push_str(&format!(
                "Base {}\nCandidate {}\n{}\n{}\n",
                e.base, e.revision, e.diff, e.checks
            ));
            if matches!(self.mode, Some(Mode::BuildCheck(_))) {
                detail.push_str("Diagnostic only. No compiled evidence or decision available.\n");
            } else {
                detail.push_str("Decision applies to this fixture only. Review within 30 min. Independent review pending. No merge, release or installation.\n");
            }
        }
        if self.stage == Incident {
            detail.push_str(
                "No restart available. Owner investigation and security revalidation required.\n",
            );
        }
        if self.stage == Stopped {
            detail.push_str("Outstanding approvals revoked. Reset only returns to idle.\n");
        }
        detail.push_str(super::providers::status());
        detail.push('\n');
        if !self.log.is_empty() {
            detail.push_str(&format!(
                "Controller log (Unix seconds)\n{}",
                self.log.join("\n")
            ));
        }
        Snapshot {
            id: self.id,
            stage: self.stage,
            mode: self.mode.clone(),
            revision: self.revision().into(),
            summary: summary.into(),
            detail,
        }
    }
}
