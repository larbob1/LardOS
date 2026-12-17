//! Headless Iced pointer events over real, generated Git fixtures.
use super::*;
use crate::tests::fixture_app;
use iced::advanced::{
    clipboard, layout, mouse,
    widget::{Id, Operation, Tree},
    Layout, Shell,
};

#[test]
fn repository_tile_reports_when_controller_needs_attention() {
    let (_root, mut app) = fixture_app();
    app.github_repositories.push(lardos_controller::github_catalog::Repository {
        id: 1, full_name: "owner/example".into(), private: false,
    });
    let _ = app.update(Message::Stop);
    app.page = Page::Projects;
    click(&mut app, "Open project");
    assert!(app.github_status.contains("Finish or reset"));
    assert!(app.project_open_problem.is_some());
    assert_eq!(app.page, Page::Workspace);
}

#[test]
fn repository_tile_dispatches_selected_repository() {
    let (_root, mut app) = fixture_app();
    app.github_repositories.push(lardos_controller::github_catalog::Repository {
        id: 42, full_name: "owner/example".into(), private: true,
    });
    app.page = Page::Projects;
    assert!(matches!(pointer(&app, "Open project"), Message::OpenGithub(42)));
}

#[derive(Default)]
struct Labels(Vec<(String, iced::Rectangle)>);

#[test]
fn focused_chat_editor_dispatches_enter_to_send() {
    use iced::keyboard::{self, key::{Code, Named, Physical}, Key, Location, Modifiers};
    struct FocusComposer;
    impl Operation for FocusComposer {
        fn traverse(&mut self, visit: &mut dyn FnMut(&mut dyn Operation)) { visit(self); }
        fn focusable(&mut self, id: Option<&Id>, _: iced::Rectangle, state: &mut dyn iced::advanced::widget::operation::Focusable) {
            if id == Some(&Id::new("chat-input")) { state.focus(); }
        }
    }
    let (_root, app) = fixture_app();
    let renderer = iced::Renderer::new(Font::with_name("Noto Sans"), 15.0.into());
    let mut view = app.view();
    let mut tree = Tree::new(view.as_widget());
    let node = view.as_widget_mut().layout(&mut tree, &renderer, &layout::Limits::new(iced::Size::ZERO, app.size));
    view.as_widget_mut().operate(&mut tree, Layout::new(&node), &renderer, &mut FocusComposer);
    let event = iced::Event::Keyboard(keyboard::Event::KeyPressed {
        key: Key::Named(Named::Enter), modified_key: Key::Named(Named::Enter),
        physical_key: Physical::Code(Code::Enter), location: Location::Standard,
        modifiers: Modifiers::empty(), text: None, repeat: false,
    });
    let mut messages = Vec::new();
    view.as_widget_mut().update(&mut tree, &event, Layout::new(&node), mouse::Cursor::Unavailable,
        &renderer, &mut clipboard::Null, &mut Shell::new(&mut messages), &iced::Rectangle::with_size(app.size));
    assert!(messages.iter().any(|message| matches!(message, Message::Send)));
}

#[test]
fn chat_shows_thinking_while_response_is_pending() {
    let (_root, mut app) = fixture_app();
    app.add_message("You", "Hello".into());
    app.active = Some(Arc::new(AtomicBool::new(false)));
    let renderer = iced::Renderer::new(Font::with_name("Noto Sans"), 15.0.into());
    let mut view = app.view();
    let mut tree = Tree::new(view.as_widget());
    let node = view.as_widget_mut().layout(&mut tree, &renderer, &layout::Limits::new(iced::Size::ZERO, app.size));
    let mut labels = Labels::default();
    view.as_widget_mut().operate(&mut tree, Layout::new(&node), &renderer, &mut labels);
    assert!(labels.0.iter().any(|(text, bounds)| text == "Thinking…" && bounds.height > 0.0));
}

#[test]
fn sample_task_has_its_own_screen_instead_of_chat() {
    let (_root, mut app) = fixture_app();
    app.sample_advanced = false;
    click(&mut app, "Open sample task");
    let renderer = iced::Renderer::new(Font::with_name("Noto Sans"), 15.0.into());
    let mut view = app.view();
    let mut tree = Tree::new(view.as_widget());
    let node = view.as_widget_mut().layout(&mut tree, &renderer, &layout::Limits::new(iced::Size::ZERO, app.size));
    let mut labels = Labels::default();
    view.as_widget_mut().operate(&mut tree, Layout::new(&node), &renderer, &mut labels);
    assert!(labels.0.iter().any(|(text, _)| text == "Sample task"));
    assert!(labels.0.iter().any(|(text, _)| text == "What would you like to do?"));
    assert!(!labels.0.iter().any(|(text, _)| text == "Local AI lead"));
}

#[test]
fn simplified_sample_can_be_run_and_reviewed() {
    let (_root, mut app) = fixture_app();
    app.sample_advanced = false;
    click(&mut app, "Open sample task");
    click(&mut app, "Prepare example");
    click(&mut app, "Run example");
    assert_eq!(app.session.stage(), Stage::Review);
    click(&mut app, "View example result");
    click(&mut app, "Keep example result");
    assert_eq!(app.session.stage(), Stage::Accepted);
}

impl Operation for Labels {
    fn traverse(&mut self, visit: &mut dyn FnMut(&mut dyn Operation)) {
        visit(self);
    }

    fn text(&mut self, _: Option<&Id>, bounds: iced::Rectangle, value: &str) {
        self.0.push((value.to_owned(), bounds));
    }
}

fn pointer(app: &App, label: &str) -> Message {
    let renderer = iced::Renderer::new(Font::with_name("Noto Sans"), 15.0.into());
    let mut view = app.view();
    let mut tree = Tree::new(view.as_widget());
    let node = view.as_widget_mut().layout(
        &mut tree,
        &renderer,
        &layout::Limits::new(iced::Size::ZERO, app.size),
    );
    let mut labels = Labels::default();
    view.as_widget_mut()
        .operate(&mut tree, Layout::new(&node), &renderer, &mut labels);
    let bounds = labels
        .0
        .iter()
        .find(|(name, _)| name == label)
        .unwrap_or_else(|| panic!("Missing {label} in {:?}", labels.0))
        .1;
    let viewport = iced::Rectangle::with_size(app.size);
    assert!(
        bounds.width > 5. && bounds.height > 5. && viewport.contains(bounds.center()),
        "Unreachable {label} {bounds:?}"
    );
    let mut messages = Vec::new();
    for event in [
        mouse::Event::ButtonPressed(mouse::Button::Left),
        mouse::Event::ButtonReleased(mouse::Button::Left),
    ] {
        view.as_widget_mut().update(
            &mut tree,
            &iced::Event::Mouse(event),
            Layout::new(&node),
            mouse::Cursor::Available(bounds.center()),
            &renderer,
            &mut clipboard::Null,
            &mut Shell::new(&mut messages),
            &viewport,
        );
    }
    assert_eq!(
        messages.len(),
        1,
        "Expected one action for {label} at {bounds:?}"
    );
    messages.pop().unwrap()
}

fn click(app: &mut App, label: &str) {
    let message = pointer(app, label);
    // Resolve the same dispatch on this thread without an OS window, a
    // network request at startup, or a separate executor in the test.
    if let Message::Job(action @ (Action::Start(_) | Action::Decide(_, _, true))) = message {
        let work = app.job_action(action).unwrap();
        let _ = app.update(work.run());
    } else {
        let _ = app.update(message);
    }
}

#[test]
fn owner_selects_approves_inspects_and_accepts_exact_rehearsal() {
    let (root, mut app) = fixture_app();
    app.size = iced::Size::new(900., 600.);
    click(&mut app, "Open sample task");
    assert!(app.session.selecting());
    click(&mut app, "Rehearse");
    assert_eq!(app.session.stage(), Stage::Approved);
    click(&mut app, "Start rehearsal");
    assert_eq!(
        app.session.stage(),
        Stage::Review,
        "{:?}",
        app.session.error
    );
    let snapshot = app.session.snapshot.as_ref().unwrap().clone();
    assert_eq!(snapshot.revision.len(), 64);
    assert!(snapshot.detail.contains("diff --git"));
    assert!(snapshot.detail.contains("5/5"));
    let _ = app.update(Message::Job(Action::Decide(
        snapshot.id,
        snapshot.revision.clone(),
        true,
    )));
    assert_eq!(app.session.stage(), Stage::Review);
    click(&mut app, "Inspect patch");
    click(&mut app, "Accept");
    assert_eq!(app.session.stage(), Stage::Accepted);
    drop(app);
    let saved = Supervisor::open_in(&root.0).unwrap().snapshot();
    assert_eq!(saved.revision, snapshot.revision);
    assert_eq!(saved.stage, Stage::Accepted);
}

#[test]
fn imported_proposal_is_separate_from_chat_and_can_be_rejected() {
    let (_root, mut app) = fixture_app();
    app.input = "private draft".into();
    click(&mut app, "Open sample task");
    let proposal = r#"{"tool":"propose_patch","path":"src/lib.rs","patch":"left + right"}"#;
    let _ = app.update(Message::Proposal(text_editor::Action::Edit(
        text_editor::Edit::Paste(Arc::new(proposal.into())),
    )));
    let _ = app.update(Message::Send);
    assert_eq!(app.input, "private draft");
    assert!(app.active.is_none());
    click(&mut app, "Approve JSON");
    click(&mut app, "Start checks");
    click(&mut app, "Inspect patch");
    let old = pointer(&app, "Accept");
    click(&mut app, "Reject");
    assert_eq!(app.session.stage(), Stage::Rejected);
    click(&mut app, "New task");
    let _ = app.update(old);
    assert_eq!(app.session.stage(), Stage::Selected);
    assert!(app.session.draft.text().is_empty());
}

#[test]
fn local_selection_binds_digest_and_cannot_bypass_isolation() {
    let (_root, mut app) = fixture_app();
    let model = LocalModel {
        name: "synthetic:fixture".into(),
        digest: "b".repeat(64),
    };
    let _ = app.update(Message::ModelsLoaded(Ok(vec![Choice(model.clone())])));
    click(&mut app, "Open sample task");
    click(&mut app, "Approve local job");
    assert_eq!(
        app.session.snapshot.as_ref().unwrap().mode,
        Some(Mode::Local(model))
    );
    click(&mut app, "Start local job");
    assert_eq!(app.session.stage(), Stage::Blocked);
    assert!(app.session.snapshot.as_ref().unwrap().revision.is_empty());
    assert!(app.session.error.is_some());
}

#[test]
fn stop_survives_reopen_and_queued_work_cannot_restart_it() {
    let (root, mut app) = fixture_app();
    click(&mut app, "Open sample task");
    click(&mut app, "Rehearse");
    let Message::Job(start) = pointer(&app, "Start rehearsal") else {
        panic!()
    };
    let work = app.job_action(start).unwrap();
    let _ = app.update(Message::ToggleFocus);
    click(&mut app, "■   Stop All");
    let _ = app.update(work.run());
    assert_eq!(app.session.stage(), Stage::Stopped);
    assert!(!app.focus);
    drop(app);
    let (mut reopened, _) = App::with_controller(Supervisor::open_in(&root.0));
    reopened.page = Page::Workspace;
    assert_eq!(reopened.session.stage(), Stage::Stopped);
    assert!(!reopened.loading);
    click(&mut reopened, "Acknowledge stop");
    assert_eq!(reopened.session.stage(), Stage::Idle);
    assert!(reopened.active.is_none());
}

#[test]
fn closing_before_dispatch_revokes_approval_and_missing_controller_denies_work() {
    let (root, mut app) = fixture_app();
    click(&mut app, "Open sample task");
    click(&mut app, "Rehearse");
    let Message::Job(start) = pointer(&app, "Start rehearsal") else {
        panic!()
    };
    let work = app.job_action(start).unwrap();
    drop(app);
    assert!(matches!(
        work.run(),
        Message::Job(Action::Returned(_, Err(_)))
    ));
    assert_eq!(
        Supervisor::open_in(&root.0).unwrap().snapshot().stage,
        Stage::Stopped
    );
    let (mut locked, _) = App::with_controller(Err("busy".into()));
    let _ = locked.update(Message::Job(Action::Open));
    assert!(locked.session.stopped());
    assert!(!locked.loading);
    assert!(locked.job_action(Action::Start(1)).is_none());
}

#[test]
fn stop_revokes_queued_acceptance_after_review() {
    let (_root, mut app) = fixture_app();
    click(&mut app, "Open sample task");
    click(&mut app, "Rehearse");
    click(&mut app, "Start rehearsal");
    click(&mut app, "Inspect patch");
    let Message::Job(accept) = pointer(&app, "Accept") else {
        panic!()
    };
    let verification = app.job_action(accept).unwrap();
    click(&mut app, "■   Stop All");
    let _ = app.update(verification.run());
    assert_eq!(app.session.stage(), Stage::Stopped);
    assert!(app.session.inspected.is_none());
}

#[test]
fn stale_chat_view_cannot_send_after_controller_stop() {
    let (_root, mut app) = fixture_app();
    let model = LocalModel {
        name: "synthetic:fixture".into(),
        digest: "c".repeat(64),
    };
    let _ = app.update(Message::ModelsLoaded(Ok(vec![Choice(model)])));
    app.input = "do not send".into();
    app.session.controller.as_ref().unwrap().stop().unwrap();
    let _ = app.update(Message::Send);
    assert_eq!(app.session.stage(), Stage::Stopped);
    assert!(app.active.is_none());
    assert!(app.messages.is_empty());
}

#[test]
fn malformed_import_remains_unapproved_and_never_enters_a_report() {
    let (_root, mut app) = fixture_app();
    click(&mut app, "Open sample task");
    let raw = r#"{"tool":"run","command":"synthetic-private-token"}"#;
    let _ = app.update(Message::Proposal(text_editor::Action::Edit(
        text_editor::Edit::Paste(Arc::new(raw.into())),
    )));
    click(&mut app, "Approve JSON");
    let s = app.session.snapshot.as_ref().unwrap();
    assert_eq!(s.stage, Stage::Selected);
    assert!(s.mode.is_none());
    assert!(!s.detail.contains("synthetic-private-token"));
    assert!(!app
        .session
        .error
        .as_ref()
        .unwrap()
        .contains("synthetic-private-token"));
    click(&mut app, "Cancel sample");
    assert_eq!(app.session.stage(), Stage::Rejected);
    assert!(app.session.draft.text().is_empty());
}

#[test]
fn edit_source_preview_revert_and_accept_only_the_current_buffer() {
    let (_root, mut app) = fixture_app();
    app.size = iced::Size::new(900., 600.);
    click(&mut app, "Open sample task");
    let stale = pointer(&app, "Rehearse");
    click(&mut app, "Edit src/lib.rs");
    assert_eq!(app.session.buffer().text(), fixture_source());
    let _ = app.update(stale);
    assert!(app.session.selecting());
    assert!(app.imported_approval().is_none());
    let good = fixture_source().replace("left -", "left +");
    let paste = |app: &mut App, content: String| {
        let _ = app.update(Message::Proposal(text_editor::Action::SelectAll));
        let _ = app.update(Message::Proposal(text_editor::Action::Edit(
            text_editor::Edit::Paste(Arc::new(content)),
        )));
    };
    paste(&mut app, good.clone());
    let old = pointer(&app, "Approve edit");
    paste(&mut app, good.replace("5);", "9);"));
    assert!(app.imported_approval().is_none());
    let _ = app.update(old);
    assert!(app.session.selecting());
    click(&mut app, "Revert");
    assert_eq!(app.session.buffer().text(), fixture_source());
    click(&mut app, "Back to JSON");
    assert!(app.session.buffer().text().is_empty());
    click(&mut app, "Edit src/lib.rs");
    paste(&mut app, good);
    click(&mut app, "Approve edit");
    assert!(app.session.source.is_none());
    click(&mut app, "Start checks");
    click(&mut app, "Inspect patch");
    click(&mut app, "Accept");
    assert_eq!(app.session.stage(), Stage::Accepted);
}

#[test]
fn build_preflight_binds_the_edit_and_never_shows_a_pass() {
    let (root, mut app) = fixture_app();
    app.size = iced::Size::new(900., 600.);
    click(&mut app, "Open sample task");
    click(&mut app, "Edit src/lib.rs");
    let edit = fixture_source().replace("left -", "left +");
    *app.session.buffer_mut() = text_editor::Content::with_text(&edit);
    let old = pointer(&app, "Approve preflight");
    click(&mut app, "Revert");
    let _ = app.update(old);
    assert!(app.session.selecting());
    *app.session.buffer_mut() = text_editor::Content::with_text(&edit);
    click(&mut app, "Approve preflight");
    click(&mut app, "Check isolation");
    assert_eq!(app.session.stage(), Stage::Blocked);
    assert_eq!(app.session.test_count(), "0");
    assert_eq!(app.session.steps()[3], ("Checks", "Blocked"));
    let snap = app.session.snapshot.clone().unwrap();
    assert_eq!(snap.revision.len(), 64);
    assert!(snap.detail.contains("No compiled evidence"));
    drop(app);
    let saved = Supervisor::open_in(&root.0).unwrap().snapshot();
    assert_eq!(saved.detail, snap.detail);
}

#[test]
fn foreground_chat_selects_reads_switches_and_stops_repository() {
    use std::sync::atomic::AtomicBool;
    let (root, mut app) = fixture_app();
    std::fs::write(root.0.join("README.md"), "first repository").unwrap();
    let second = root.0.join("other");
    std::fs::create_dir(&second).unwrap();
    std::fs::write(second.join("README.md"), "second repository").unwrap();

    app.input = format!("/repo {}", root.0.display());
    click(&mut app, "Send ↑");
    let (controller, id) = app.session.repository_chat().expect("repository selected");
    let mut calls = 0;
    let result = repository_chat(&controller, id, "Read README", &AtomicBool::new(false), |prompt| {
        calls += 1;
        if calls == 1 {
            assert!(prompt.contains("Root directory entries"));
            assert!(prompt.contains("README.md"));
            Ok(r#"{"tool":"read_file","path":"README.md"}"#.into())
        } else {
            assert!(prompt.contains("first repository"));
            Ok("Read complete".into())
        }
    }).unwrap();
    assert!(result.contains("Read complete"));
    assert!(result.contains("file README.md"));
    assert!(result.contains("directory ."));
    assert_eq!(calls, 2);

    let request = lardos_controller::tool_proposal::ToolProposal::ReadFile {
        path: "README.md".into(),
    };
    app.active = Some(Arc::new(AtomicBool::new(false)));
    app.input = format!("/repo {}", second.display());
    let _ = app.update(Message::Send);
    assert_eq!(controller.read_fixture_model_request(id, &request).unwrap(), "first repository");
    app.active = None;
    let _ = app.update(Message::Send);
    assert_eq!(controller.read_fixture_model_request(id, &request).unwrap(), "second repository");
    assert!(controller.read_fixture_repository(id,
        r#"{"tool":"read_file","path":"../README.md"}"#).is_err());
    let _ = app.update(Message::Stop);
    assert!(controller.read_fixture_model_request(id, &request).is_err());
}

#[test]
fn repository_chat_supplies_listing_even_if_model_requests_no_files() {
    let (root, mut app) = fixture_app();
    std::fs::write(root.0.join("README.md"), "fixture").unwrap();
    app.input = format!("/repo {}", root.0.display());
    let _ = app.update(Message::Send);
    let (controller, id) = app.session.repository_chat().unwrap();
    let answer = repository_chat(&controller, id, "Can you see it?", &AtomicBool::new(false), |prompt| {
        assert!(prompt.contains("README.md"));
        Ok("I can see the root listing.".into())
    }).unwrap();
    assert!(answer.contains("directory ."));
    assert!(!answer.contains("No repository files or directories were read"));
}

#[test]
fn repository_chat_displays_patch_without_modifying_files() {
    let (root, mut app) = fixture_app();
    let file = root.0.join("source.txt");
    std::fs::write(&file, "original").unwrap();
    app.input = format!("/repo {}", root.0.display());
    let _ = app.update(Message::Send);
    let (controller, id) = app.session.repository_chat().unwrap();
    let cancel = AtomicBool::new(false);
    let result = repository_chat(&controller, id, "edit", &cancel, |_| {
        Ok(r#"{"tool":"propose_patch","path":"source.txt","patch":"-original\n+updated"}"#.into())
    }).unwrap();
    assert!(result.contains("not applied"));
    assert!(result.contains("+updated"));
    assert_eq!(std::fs::read_to_string(file).unwrap(), "original");
}

#[test]
fn foreground_repository_chat_rejects_commands_and_observes_cancellation() {
    use std::sync::atomic::AtomicBool;
    let (root, mut app) = fixture_app();
    app.input = format!("/repo {}", root.0.display());
    let _ = app.update(Message::Send);
    let (controller, id) = app.session.repository_chat().unwrap();
    let cancel = AtomicBool::new(false);
    let result = repository_chat(&controller, id, "run tests", &cancel, |_| {
        Ok(r#"{"tool":"run_checks","suite":"tests"}"#.into())
    });
    assert!(result.is_err());
    cancel.store(true, Ordering::Release);
    let stopped = repository_chat(&controller, id, "read", &cancel, |_| {
        panic!("cancelled chat must not invoke model")
    });
    assert!(stopped.is_err());
}
