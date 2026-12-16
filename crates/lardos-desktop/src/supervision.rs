//! The desktop holds a display snapshot only. Chat, imported text and worker
//! notifications never become controller evidence or owner decisions.
use super::*;
use iced::widget::column;
use lardos_controller::supervised::{Mode, Snapshot, Stage, Supervisor};

#[derive(Clone, Debug)]
pub(super) enum Action {
    Open,
    Chat,
    New(u64),
    Approve(u64, Mode),
    Start(u64),
    Returned(u64, Result<(), String>),
    Inspect(u64, String),
    Decide(u64, String, bool),
    Reset(u64),
}

pub(super) struct Session {
    controller: Option<Supervisor>,
    snapshot: Option<Snapshot>,
    error: Option<String>,
    pending: Option<u64>,
    inspected: Option<(u64, String)>,
    pub(super) shown: bool,
    pub(super) draft: text_editor::Content,
}

impl Session {
    pub(super) fn new(result: Result<Supervisor, String>) -> Self {
        let (controller, error) = match result {
            Ok(controller) => (Some(controller), None),
            Err(reason) => (None, Some(reason)),
        };
        let snapshot = controller.as_ref().map(Supervisor::snapshot);
        let shown = !matches!(snapshot.as_ref().map(|s| s.stage), Some(Stage::Idle));
        Self {
            controller,
            snapshot,
            error,
            pending: None,
            inspected: None,
            shown,
            draft: text_editor::Content::new(),
        }
    }

    fn stage(&self) -> Stage {
        self.snapshot.as_ref().map_or(Stage::Incident, |s| s.stage)
    }

    pub(super) fn stopped(&self) -> bool {
        matches!(self.stage(), Stage::Stopped | Stage::Incident)
    }

    pub(super) fn chat_available(&self) -> bool {
        self.pending.is_none()
            && matches!(
                self.stage(),
                Stage::Idle | Stage::Accepted | Stage::Rejected | Stage::Blocked
            )
    }

    pub(super) fn selecting(&self) -> bool {
        self.pending.is_none() && self.stage() == Stage::Selected
    }

    fn refresh(&mut self, result: Result<(), String>) {
        self.snapshot = self.controller.as_ref().map(Supervisor::snapshot);
        self.error = result.err();
        self.inspected = None;
        self.shown = self.stage() != Stage::Idle;
        if !self.selecting() {
            self.draft = text_editor::Content::new();
        }
    }

    pub(super) fn stop(&mut self) {
        if let Some(controller) = &self.controller {
            let result = controller.stop();
            self.refresh(result);
            if !self.stopped() {
                self.snapshot = None;
                self.shown = true;
            }
        }
    }

    pub(super) fn summary(&self) -> &str {
        if !self.shown {
            "Chat only"
        } else if self.pending.is_some() && !self.stopped() {
            "Job submitted"
        } else {
            self.snapshot
                .as_ref()
                .map_or("Controller unavailable", |s| s.summary.as_str())
        }
    }

    pub(super) fn title(&self) -> &'static str {
        if self.shown && self.snapshot.as_ref().is_some_and(|s| s.id != 0) {
            "Addition fixture"
        } else {
            "LardOS"
        }
    }

    pub(super) fn subtitle(&self) -> &'static str {
        if self.shown {
            "Supervised • Disposable Git project"
        } else {
            "Local chat • Development disabled"
        }
    }

    pub(super) fn test_count(&self) -> &'static str {
        if self.shown
            && self
                .snapshot
                .as_ref()
                .is_some_and(|s| !s.revision.is_empty())
        {
            "1"
        } else {
            "0"
        }
    }

    pub(super) fn steps(&self) -> [(&'static str, &'static str); 7] {
        let selected = self.shown && self.snapshot.as_ref().is_some_and(|s| s.id != 0);
        let approved = self.shown && self.snapshot.as_ref().is_some_and(|s| s.mode.is_some());
        let tested = self.test_count() == "1";
        let done = |yes| if yes { "Done" } else { "—" };
        [
            ("Task", done(selected)),
            ("Approval", done(approved)),
            ("Patch", done(tested)),
            ("Checks", done(tested)),
            (
                "Decision",
                done(self.shown && matches!(self.stage(), Stage::Accepted | Stage::Rejected)),
            ),
            ("AI review", "Pending"),
            ("Integration", "Off"),
        ]
    }

    pub(super) fn notice(&self) -> &'static str {
        if self.error.is_some() || self.stopped() {
            return "Open the workspace to inspect the controller report.";
        }
        if !self.shown {
            return "Select the addition fixture in Projects for a supervised job.";
        }
        match self.stage() {
            Stage::Selected => "Review the task and limits before approving one attempt.",
            Stage::Approved => "Approved for one attempt. Start or decline in the workspace.",
            Stage::Review => "Inspect the patch and test evidence before deciding.",
            Stage::Blocked => "Check the controller report before requesting another task.",
            _ => "Integration and unattended work are disabled.",
        }
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        if self.pending.is_some() || self.stage() == Stage::Running {
            self.stop();
        }
    }
}

pub(super) struct Dispatch(Supervisor, u64);

impl Dispatch {
    pub(super) fn run(self) -> Message {
        Message::Job(Action::Returned(self.1, self.0.start(self.1)))
    }
}

impl App {
    pub(super) fn job_action(&mut self, action: Action) -> Option<Dispatch> {
        let state = &mut self.session;
        let Some(controller) = state.controller.as_ref() else {
            self.page = Page::Workspace;
            return None;
        };
        if let Action::Returned(id, result) = action {
            if state.pending == Some(id) {
                state.pending = None;
                state.refresh(result);
            }
            return None;
        }
        if let Action::Open = action {
            self.page = Page::Workspace;
            if state.stage() != Stage::Idle {
                state.shown = true;
                return None;
            }
        }
        if self.active.is_some() || state.pending.is_some() {
            return None;
        }
        let snapshot = state.snapshot.as_ref()?;
        let result = match action {
            Action::Chat if state.chat_available() => {
                self.page = Page::Workspace;
                state.shown = false;
                return None;
            }
            Action::Open => controller.select(),
            Action::New(id) if snapshot.id == id && state.shown && state.chat_available() => {
                controller.select()
            }
            Action::Approve(id, mode) if state.shown && state.selecting() && snapshot.id == id => {
                match &mode {
                    Mode::Local(model) => {
                        let choice = self.selected.as_ref()?;
                        if choice.0 != *model || !self.models.contains(choice) {
                            return None;
                        }
                    }
                    Mode::Imported(raw) if *raw != state.draft.text() => return None,
                    _ => {}
                }
                controller.approve(id, mode)
            }
            Action::Start(id)
                if state.shown && snapshot.stage == Stage::Approved && snapshot.id == id =>
            {
                state.pending = Some(id);
                return Some(Dispatch(controller.clone(), id));
            }
            Action::Inspect(id, revision)
                if state.shown
                    && snapshot.stage == Stage::Review
                    && snapshot.id == id
                    && snapshot.revision == revision =>
            {
                state.inspected = Some((id, revision));
                return None;
            }
            Action::Decide(id, revision, accept) if state.shown && snapshot.id == id => {
                let inspected = state
                    .inspected
                    .as_ref()
                    .is_some_and(|(job, sha)| *job == id && *sha == revision);
                if (accept || snapshot.stage == Stage::Review) && !inspected {
                    return None;
                }
                controller.decide(id, &revision, accept)
            }
            Action::Reset(id) if snapshot.stage == Stage::Stopped && snapshot.id == id => {
                controller.reset(id)
            }
            _ => return None,
        };
        state.refresh(result);
        None
    }

    pub(super) fn approvals(&self) -> Element<'_, Message> {
        let state = &self.session;
        let action = |label, operation| {
            button(bold(label, 12))
                .style(secondary_style)
                .padding([6, 8])
                .on_press(Message::Job(operation))
        };
        let Some(s) = &state.snapshot else {
            return muted("Controller locked. See report.", 13).into();
        };
        if state.pending.is_some() || self.active.is_some() {
            return muted("Waiting for the job to finish.", 13).into();
        }
        if !state.shown {
            return action("Open fixture", Action::Open).into();
        }
        let id = s.id;
        let decline = || action("Decline", Action::Decide(id, String::new(), false));
        match s.stage {
            Stage::Selected => {
                let local = self
                    .selected
                    .as_ref()
                    .map(|c| Message::Job(Action::Approve(id, Mode::Local(c.0.clone()))));
                column![
                    button(bold("Approve local job", 12))
                        .style(primary_style)
                        .padding([6, 8])
                        .on_press_maybe(local),
                    row![
                        action("Rehearse", Action::Approve(id, Mode::Rehearsal)),
                        decline()
                    ]
                    .spacing(5)
                ]
                .spacing(5)
                .into()
            }
            Stage::Approved => {
                let label = match s.mode {
                    Some(Mode::Rehearsal) => "Start rehearsal",
                    Some(Mode::Imported(_)) => "Start checks",
                    _ => "Start local job",
                };
                row![action(label, Action::Start(id)), decline()]
                    .spacing(5)
                    .into()
            }
            Stage::Review => {
                if state
                    .inspected
                    .as_ref()
                    .is_some_and(|(job, sha)| *job == id && *sha == s.revision)
                {
                    row![
                        action("Reject", Action::Decide(id, s.revision.clone(), false)),
                        action("Accept", Action::Decide(id, s.revision.clone(), true))
                    ]
                    .spacing(6)
                    .into()
                } else {
                    action("Inspect patch", Action::Inspect(id, s.revision.clone())).into()
                }
            }
            Stage::Accepted | Stage::Rejected | Stage::Blocked => {
                action("New task", Action::New(id)).into()
            }
            Stage::Stopped => action("Acknowledge stop", Action::Reset(id)).into(),
            _ => muted(state.summary(), 13).into(),
        }
    }

    pub(super) fn imported_approval(&self) -> Option<Message> {
        let s = self.session.snapshot.as_ref()?;
        let draft = self.session.draft.text();
        (self.session.selecting() && !draft.trim().is_empty())
            .then(|| Message::Job(Action::Approve(s.id, Mode::Imported(draft))))
    }

    pub(super) fn report(&self) -> Element<'_, Message> {
        let state = &self.session;
        let block = |body: String| {
            text(body)
                .size(14)
                .color(ink())
                .wrapping(text::Wrapping::WordOrGlyph)
        };
        let mut history = column![bold("Controller report", 16)]
            .spacing(12)
            .width(Fill);
        if let Some(error) = &state.error {
            history = history.push(block(error.clone()));
        }
        if let Some(s) = &state.snapshot {
            history = history.push(block(s.detail.clone()));
            if s.stage == Stage::Selected {
                history = history.push(block(match &self.selected {
                    Some(model) => format!("Selected model\n{}\nDigest\n{}", model.0.name, model.0.digest),
                    None => "No installed model selected. Rehearse or paste a proposal for offline checks.".into(),
                }));
            }
            if s.stage == Stage::Review {
                history = history.push(block(format!("Tested revision\n{}\nAccept records a fixture decision only. Integration remains disabled.", s.revision)));
            }
        }
        container(
            scrollable(history)
                .id("fixture-report")
                .width(Fill)
                .height(Fill),
        )
        .padding(self.panel_padding())
        .height(Fill)
        .into()
    }

    pub(super) fn activity(&self) -> Element<'_, Message> {
        let state = &self.session;
        let mut body = column![panel_heading("Tasks & activity")].spacing(10);
        if state.shown {
            if let Some(s) = &state.snapshot {
                if s.id != 0 {
                    body = body.push(text(format!("Task {} · Fix add", s.id)).size(13));
                    let mode = match s.mode {
                        Some(Mode::Local(_)) => "Local model",
                        Some(Mode::Imported(_)) => "Offline proposal",
                        Some(Mode::Rehearsal) => "Rehearsal",
                        None => "No job approved",
                    };
                    body = body.push(muted(mode, 12));
                }
            }
            body = body.push(rule()).push(muted(state.summary(), 13));
            if state.chat_available() {
                body = body.push(
                    button(bold("Back to LardOS", 12))
                        .style(secondary_style)
                        .on_press(Message::Job(Action::Chat)),
                );
            }
        } else {
            body = body
                .push(muted("No active job", 13))
                .push(rule())
                .push(muted(
                    "Only the disposable project can run a supervised task.",
                    13,
                ));
        }
        body.into()
    }
}

#[cfg(test)]
#[path = "interaction.rs"]
mod interaction;
