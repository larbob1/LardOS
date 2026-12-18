//! Native Revision 7 development window. Chat is inert. Only the independent
//! fixture controller handles scoped jobs and records owner decisions.
#![forbid(unsafe_code)]

mod marks;
mod project_binding;
mod supervision;
use lardos_controller::supervised::Supervisor;
use supervision::{Action, Session};
use project_binding::{ProjectList, ProjectSnapshot, ProjectTile, RegisteredProjects};

use iced::{
    font::{Font, Weight},
    widget::{button, column, container, pick_list, row, scrollable, text, text_editor, Space},
    Background, Border, Color, Element, Fill, Length, Padding, Task, Theme,
};
use lardos_controller::local_model::{self, LocalModel, MAX_PROMPT};
use std::{
    fmt,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
};

fn main() -> iced::Result {
    lardos_controller::supervised::handle_service_request();
    let smoke = std::env::args().skip(1).any(|arg| arg == "--smoke-test");
    let boot = if smoke { App::boot_smoke } else { App::boot };
    iced::application(boot, App::update, App::view)
        .title("LardOS")
        .default_font(Font::with_name("Noto Sans"))
        .theme(|_: &App| Theme::Dark)
        .subscription(|_: &App| {
            iced::Subscription::batch([
                iced::keyboard::listen().filter_map(|event| match event {
                    iced::keyboard::Event::KeyPressed {
                        key: iced::keyboard::Key::Named(iced::keyboard::key::Named::Escape),
                        ..
                    } => Some(Message::RestoreLayout),
                    _ => None,
                }),
                iced::window::resize_events().map(|(_, size)| Message::Resized(size)),
            ])
        })
        .window_size((1440, 900))
        .window(iced::window::Settings {
            size: iced::Size::new(1440.0, 900.0),
            min_size: Some(iced::Size::new(900.0, 600.0)),
            ..Default::default()
        })
        .run()
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Choice(LocalModel);

impl fmt::Display for Choice {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0.name)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Page {
    Dashboard,
    Projects,
    Workspace,
    Settings,
}

#[derive(Debug, Clone)]
enum Message {
    Navigate(Page),
    Job(Action),
    Proposal(text_editor::Action),
    ModelsLoaded(Result<Vec<Choice>, String>),
    Select(Choice),
    Edit(text_editor::Action),
    Send,
    OpenRegistered(project_binding::ProjectId),
    RegisterHelp,
    Finished(Result<String, String>),
    Stop,
    SettingsCategory(usize),
    ToggleFocus,
    RestoreLayout,
    Resized(iced::Size),
}

struct App {
    page: Page,
    project_snapshot: ProjectSnapshot,
    registered_projects: RegisteredProjects,
    active_project_name: Option<String>,
    models: Vec<Choice>,
    selected: Option<Choice>,
    input: String,
    editor: text_editor::Content,
    messages: Vec<(String, String)>,
    active: Option<Arc<AtomicBool>>,
    session: Session,
    loading: bool,
    category: usize,
    smoke: bool,
    focus: bool,
    size: iced::Size,
}

impl Drop for App {
    fn drop(&mut self) {
        if let Some(cancel) = &self.active {
            cancel.store(true, Ordering::Release);
        }
    }
}

impl App {
    fn boot() -> (Self, Task<Message>) {
        Self::with_controller(Supervisor::open())
    }

    fn with_controller(result: Result<Supervisor, String>) -> (Self, Task<Message>) {
        let session = Session::new(result);
        let loading = !session.stopped();
        let mut app = Self {
            page: Page::Workspace,
            project_snapshot: project_binding::fixture_snapshot(),
            registered_projects: RegisteredProjects::default(),
            active_project_name: None,
            models: Vec::new(),
            selected: None,
            input: String::new(),
            editor: text_editor::Content::new(),
            messages: Vec::new(),
            active: None,
            session,
            loading,
            category: 0,
            smoke: false,
            focus: false,
            size: iced::Size::new(1440.0, 900.0),
        };
        app.refresh_registered_projects();
        let task = if loading {
            Self::models_task()
        } else {
            Task::none()
        };
        (app, task)
    }

    fn refresh_registered_projects(&mut self) {
        // The fixture endpoint has no durable registry revision. Invalidate
        // the previous presentation epoch before accepting a new full listing.
        self.registered_projects.disconnect();
        let Some(epoch) = self.registered_projects.connection_epoch() else { return; };
        match self.session.registered_fixture_tiles() {
            Ok((revision, rows)) => {
                let tiles = rows.into_iter().map(|(id, name, status)| ProjectTile {
                    id: project_binding::ProjectId::from_registered(id),
                    name,
                    scope: "Local".into(),
                    status,
                    progress_percent: None,
                }).collect();
                let snapshot = ProjectSnapshot {
                    revision,
                    projects: ProjectList::Ready(tiles),
                };
                if !self.registered_projects.refresh_for_connection(epoch, snapshot) {
                    self.messages.push(("LardOS".into(),
                        "Controller registry response was rejected; no project was opened.".into()));
                }
            }
            Err(error) => {
                self.registered_projects.disconnect();
                self.messages.push(("LardOS".into(), format!("Local Projects unavailable: {error}")));
            }
        }
    }

    fn models_task() -> Task<Message> {
        Task::perform(
            async {
                local_model::list()
                    .map(|models| models.into_iter().map(Choice).collect())
                    .map_err(|error| error.to_string())
            },
            Message::ModelsLoaded,
        )
    }

    fn boot_smoke() -> (Self, Task<Message>) {
        let (mut app, task) = Self::boot();
        app.smoke = true;
        (app, task)
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Job(action) => {
                let reset = matches!(action, Action::Reset(_) | Action::Recover(_));
                if reset {
                    self.registered_projects.disconnect();
                    self.active_project_name = None;
                    self.messages.clear();
                    self.input.clear();
                    self.editor = text_editor::Content::new();
                }
                if let Some(dispatch) = self.job_action(action) {
                    return Task::perform(async move { dispatch.run() }, |message| message);
                }
                if reset && !self.session.stopped() {
                    self.loading = true;
                    return Self::models_task();
                }
                return iced::widget::operation::snap_to(
                    "fixture-report",
                    scrollable::RelativeOffset::START,
                );
            }
            Message::Proposal(edit) => {
                if self.session.selecting() {
                    let previous = self.session.buffer().text();
                    self.session.buffer_mut().perform(edit);
                    if self.session.buffer().text().len() > MAX_PROMPT {
                        *self.session.buffer_mut() = text_editor::Content::with_text(&previous);
                    }
                }
            }
            Message::Navigate(page) => {
                if page == Page::Projects {
                    self.refresh_registered_projects();
                }
                self.page = page;
                if page != Page::Workspace {
                    self.focus = false;
                }
            }
            Message::Resized(size) => self.size = size,
            Message::ToggleFocus => self.focus = !self.focus,
            Message::RestoreLayout => self.focus = false,
            Message::SettingsCategory(category) => self.category = category.min(SETTINGS.len() - 1),
            Message::ModelsLoaded(result) => {
                self.loading = false;
                if self.session.stopped() {
                    return Task::none();
                }
                match result {
                    Ok(models) => {
                        self.selected = models.first().cloned();
                        self.models = models;
                        if self.smoke {
                            if self.selected.is_some() {
                                self.input = "Reply with exactly the word READY.".into();
                                return Task::done(Message::Send);
                            }
                            println!("native_inference_smoke=failed no_local_models");
                        }
                    }
                    Err(error) => self
                        .messages
                        .push(("LardOS".into(), format!("Local model unavailable: {error}"))),
                }
            }
            Message::Select(model)
                if self.active.is_none() && (!self.session.shown || self.session.selecting()) =>
            {
                if self.models.contains(&model) {
                    self.selected = Some(model);
                }
            }
            Message::Select(_) => {}
            Message::Edit(action) if !self.session.shown && self.active.is_none() => {
                self.editor.perform(action);
                let value = self.editor.text();
                if value.len() <= MAX_PROMPT {
                    self.input = value;
                } else {
                    self.editor = text_editor::Content::with_text(&self.input);
                }
            }
            Message::Edit(_) => {}
            Message::OpenRegistered(id) => {
                // Only an explicit tile click enters this path. The controller
                // resolves the actual root from its persistent registry.
                if self.active.is_some() || self.session.stopped() {
                    return Task::none();
                }
                let Some(project) = id.registered_id() else { return Task::none(); };
                let Some(revision) = self.registered_projects.observed_revision() else {
                    return Task::none();
                };
                let Some(title) = self.registered_projects.visible().iter()
                    .find(|tile| tile.id == id).map(|tile| tile.name.clone())
                else { return Task::none(); };
                // A requested switch must never reuse the previous project's
                // chat history, even when activation subsequently fails.
                self.messages.clear();
                self.input.clear();
                self.editor = text_editor::Content::new();
                self.active_project_name = None;
                match self.session.open_registered(project, revision) {
                    Ok(()) => {
                        self.active_project_name = Some(title);
                        self.messages.push(("LardOS".into(),
                            "Registered repository activated. Ask the local AI to inspect files, or use /edit YOUR_REQUEST to stage a Rust change. Review the source, then use /approve, /build, /result and /export. Use /recover-draft for a saved unapproved edit. Stop All revokes access.".into()));
                        self.page = Page::Workspace;
                        self.focus = false;
                    }
                    Err(error) => self.messages.push(("LardOS".into(),
                        format!("Project was not opened: {error}"))),
                }
                return iced::widget::operation::snap_to_end("chat-history");
            }
            Message::RegisterHelp => {
                self.page = Page::Workspace;
                self.focus = false;
                self.messages.push(("LardOS".into(),
                    "To register an existing Git checkout under the portable repositories/ folder, enter: /register NAME https://github.com/OWNER/REPO repositories/NAME. LardOS reads the current branch and commit locally. It does not download or run the repository.".into()));
                return iced::widget::operation::snap_to_end("chat-history");
            }
            Message::Send => {
                if self.active.is_some() || self.input.trim().is_empty() {
                    return Task::none();
                }
                // Registration is an explicit foreground owner chat command.
                // It is never routed from local-model output to controller tools.
                if let Some(spec) = self.input.trim().strip_prefix("/register ") {
                    let words: Vec<&str> = spec.split_whitespace().collect();
                    let result = if words.len() == 3 {
                        self.session.register_discovered(
                            words[0], words[1], words[2],
                        ).map(|id| format!("Repository registered as project {id}. Open it from Local Projects."))
                    } else if (4..=5).contains(&words.len()) {
                        let metadata = lardos_controller::local_projects::RepositoryMetadata {
                            name: words[0].into(),
                            remote_url: words[1].into(),
                            relative_path: words[2].into(),
                            revision: words[3].into(),
                            branch: words.get(4).map(|value| (*value).into()),
                        };
                        self.session.register_portable(&metadata)
                            .map(|id| format!("Repository registered as project {id}. Open it from Local Projects."))
                    } else {
                        Err("Usage: /register NAME https://github.com/OWNER/REPO repositories/NAME [COMMIT_SHA [BRANCH]]. The checked-out commit is detected when omitted.".into())
                    };
                    self.input.clear();
                    self.editor = text_editor::Content::new();
                    if result.is_ok() { self.refresh_registered_projects(); }
                    self.messages.push(("LardOS".into(), match result { Ok(message) => message, Err(error) => error }));
                    return iced::widget::operation::snap_to_end("chat-history");
                }
                // Explicit user action in the existing chat; no model output can
                // select or replace the repository.
                if let Some(path) = self.input.trim().strip_prefix("/repo ") {
                    let path = path.trim().to_owned();
                    let result = self.session.select_repository(std::path::Path::new(&path));
                    self.input.clear();
                    self.editor = text_editor::Content::new();
                    self.messages.push(("You".into(), format!("/repo {path}")));
                    self.messages.push(("LardOS".into(), match result {
                        Ok(()) => "Repository selected for read-only foreground chat. Ollama server network isolation and server-side cancellation are not verified.".into(),
                        Err(error) => error,
                    }));
                    return iced::widget::operation::snap_to_end("chat-history");
                }
                // Foreground review actions never originate in model output.
                // They operate only on the currently approved repository.
                if matches!(self.input.trim(), "/approve" | "/build" | "/result" | "/discard" | "/export" | "/recover-draft") {
                    let command = self.input.trim().to_owned();
                    let response = match self.session.repository_chat() {
                        Some((controller, id)) => match command.as_str() {
                            "/recover-draft" => controller.recover_candidate(id),
                            "/approve" => controller.approve_candidate(id),
                            "/build" => controller.begin_candidate_build(id),
                            "/result" => controller.candidate_report(id),
                            "/discard" => controller.discard_candidate(id),
                            "/export" => controller.export_candidate(id),
                            _ => unreachable!(),
                        },
                        None => Err("Select and activate a registered repository first".into()),
                    };
                    self.messages.push(("You".into(), command));
                    self.messages.push(("LardOS".into(), match response {
                        Ok(message) => message,
                        Err(error) => error,
                    }));
                    self.input.clear();
                    self.editor = text_editor::Content::new();
                    return iced::widget::operation::snap_to_end("chat-history");
                }
                if !self.session.confirm_chat() {
                    return Task::none();
                }
                let Some(model) = self.selected.clone() else {
                    return Task::none();
                };
                if !self.models.contains(&model) {
                    return Task::none();
                }
                let prompt = std::mem::take(&mut self.input);
                self.editor = text_editor::Content::new();
                self.messages.push(("You".into(), prompt.clone()));
                let cancel = Arc::new(AtomicBool::new(false));
                self.active = Some(Arc::clone(&cancel));
                let repository = self.session.repository_chat();
                return Task::batch([
                    Task::perform(
                        async move {
                            if let Some(instructions) = prompt.strip_prefix("/edit ") {
                                let (controller, id) = repository
                                    .ok_or("Activate a registered repository before proposing edits")?;
                                supervision::scoped_repository_edit(
                                    &controller, id, instructions, &cancel, |context| {
                                        local_model::generate_cancellable(&model.0, context, &cancel)
                                            .map_err(|error| error.to_string())
                                    },
                                )
                            } else if let Some((controller, id)) = repository {
                                supervision::scoped_repository_chat(&controller, id, &prompt, &cancel, |context| {
                                    local_model::generate_cancellable(&model.0, context, &cancel)
                                        .map_err(|error| error.to_string())
                                })
                            } else {
                                local_model::generate_cancellable(&model.0, &prompt, &cancel)
                                    .map_err(|error| error.to_string())
                            }
                        },
                        Message::Finished,
                    ),
                    iced::widget::operation::snap_to_end("chat-history"),
                ]);
            }
            Message::Finished(result) => {
                let Some(cancel) = self.active.take() else {
                    return Task::none();
                };
                if cancel.load(Ordering::Acquire) || self.session.stopped() {
                    return Task::none();
                }
                if self.smoke {
                    let passed = matches!(&result, Ok(text) if text.trim() == "READY");
                    println!(
                        "native_inference_smoke={}",
                        if passed { "passed" } else { "failed" }
                    );
                }
                if self.session.confirm_chat() {
                    match result {
                        Ok(response) => self.messages.push(("Local AI".into(), response)),
                        Err(error) => self.messages.push(("LardOS".into(), error)),
                    }
                }
                return iced::widget::operation::snap_to_end("chat-history");
            }
            Message::Stop => {
                self.registered_projects.disconnect();
                self.active_project_name = None;
                if let Some(cancel) = &self.active {
                    cancel.store(true, Ordering::Release);
                }
                self.session.stop();
                self.focus = false;
                self.page = Page::Workspace;
            }
        }
        Task::none()
    }

    fn view(&self) -> Element<'_, Message> {
        let logo = button(mark(28.0))
            .padding(3)
            .style(logo_style)
            .on_press(Message::Navigate(Page::Dashboard));
        let compact = self.size.height <= 650.0;
        let margin = if self.size.width <= 1200.0 {
            24.0
        } else {
            44.0
        };
        let top = container(logo)
            .padding(Padding {
                top: if compact { 7.0 } else { 12.0 },
                left: 36.0,
                ..Padding::ZERO
            })
            .height(if compact { 49 } else { 58 });
        let content: Element<'_, Message> = if self.page == Page::Workspace && self.focus {
            self.chat().into()
        } else {
            let content = match self.page {
                Page::Workspace => self.workspace(),
                Page::Dashboard => self.dashboard(),
                Page::Projects => self.projects(),
                Page::Settings => self.settings(),
            };
            container(content)
                .padding(Padding {
                    top: 12.0,
                    bottom: 8.0,
                    left: margin,
                    right: margin,
                })
                .width(Fill)
                .height(Fill)
                .into()
        };
        let stop = button(center_label("■   Stop All", 15))
            .width(146)
            .height(46)
            .padding(0)
            .style(stop_style)
            .on_press(Message::Stop);
        let footer = container(row![Space::new().width(Fill), stop])
            .padding(Padding {
                bottom: if compact { 8.0 } else { 20.0 },
                right: 26.0,
                ..Padding::ZERO
            })
            .align_y(iced::Alignment::End)
            .height(if compact { 55 } else { 70 });
        container(column![top, content, footer].height(Fill))
            .width(Fill)
            .height(Fill)
            .style(background)
            .into()
    }

    fn workspace(&self) -> Element<'_, Message> {
        let actions = row![
            pill(self.session.summary()),
            button(center_label("Projects", 15))
                .height(42)
                .padding([0, 16])
                .style(secondary_style)
                .on_press(Message::Navigate(Page::Projects)),
            button(center_label("Pause", 15))
                .height(42)
                .padding([0, 16])
                .style(secondary_style),
            button(center_label("Stop", 15))
                .height(42)
                .padding([0, 16])
                .style(secondary_style)
                .on_press_maybe(
                    ((self.session.shown || self.active_project_name.is_some())
                        && !self.session.stopped()).then_some(Message::Stop)
                ),
        ]
        .spacing(8)
        .align_y(iced::Alignment::Center);
        let heading = row![
            column![
                bold(self.active_project_name.as_deref().unwrap_or(self.session.title()), 31),
                muted(if self.active_project_name.is_some() && !self.session.shown {
                    "Registered local repository • Supervised development"
                } else {
                    self.session.subtitle()
                }, 15)
            ]
            .spacing(0),
            Space::new().width(Fill),
            actions
        ]
        .align_y(iced::Alignment::Center)
        .height(60);

        let chat = self.chat();
        let gap = if self.size.width <= 900.0 {
            8
        } else if self.size.width <= 1200.0 {
            12
        } else {
            16
        };
        let portions = if self.size.width <= 900.0 {
            [18, 35, 20]
        } else if self.size.width <= 1200.0 {
            [16, 34, 17]
        } else {
            [17, 40, 19]
        };
        let body: Element<'_, Message> = {
            let right = column![
                panel(column![panel_heading("Approvals & blockers"), self.approvals()].spacing(9))
                    .padding(self.panel_padding())
                    .width(Fill)
                    .height(Length::FillPortion(1)),
                panel(self.activity())
                    .padding(self.panel_padding())
                    .width(Fill)
                    .height(Length::FillPortion(2))
            ]
            .spacing(gap)
            .width(Length::FillPortion(portions[2]))
            .height(Fill);
            row![
                self.progress().width(Length::FillPortion(portions[0])),
                chat.width(Length::FillPortion(portions[1])),
                right
            ]
            .spacing(gap)
            .height(Fill)
            .into()
        };
        column![heading, body].spacing(16).height(Fill).into()
    }

    fn panel_padding(&self) -> f32 {
        if self.size.width <= 900.0 {
            10.0
        } else if self.size.height <= 800.0 {
            12.0
        } else if self.size.width <= 1200.0 {
            14.0
        } else {
            18.0
        }
    }

    fn test_bar(&self, height: f32) -> iced::widget::Container<'_, Message> {
        if self.session.test_count() == "1" {
            bar(height).style(|_| flat(color(37, 92, 68)))
        } else {
            bar(height)
        }
    }

    fn progress(&self) -> iced::widget::Container<'_, Message> {
        let overall = column![
            row![
                bold("Tested patches", 14),
                Space::new().width(Fill),
                muted(self.session.test_count(), 14)
            ]
            .align_y(iced::Alignment::Center),
            self.test_bar(12.0),
            rule()
        ]
        .spacing(15);
        let mut items = column![].spacing(0).height(Fill);
        for (index, (label, status)) in self.session.steps().into_iter().enumerate() {
            let item = column![
                row![bold(label, 13), Space::new().width(Fill), muted(status, 12)],
                bar(6.0).style(move |theme| if status == "Done" {
                    flat(color(37, 92, 68))
                } else {
                    bar_style(theme)
                })
            ]
            .spacing(8);
            let centered = container(item).center_y(Fill).width(Fill).height(Fill);
            items = if index < 6 {
                items.push(column![centered, rule()].height(Fill))
            } else {
                items.push(centered)
            };
        }
        panel(
            column![
                panel_heading("Project progress"),
                column![overall, items].spacing(9).height(Fill)
            ]
            .spacing(16)
            .height(Fill),
        )
        .padding(Padding {
            bottom: if self.size.height <= 800.0 {
                10.0
            } else {
                12.0
            },
            ..Padding::new(self.panel_padding())
        })
        .height(Fill)
    }

    fn chat(&self) -> iced::widget::Container<'_, Message> {
        let model = pick_list(&self.models[..], self.selected.clone(), Message::Select)
            .placeholder(if self.loading {
                "Loading models…"
            } else {
                "No local models"
            })
            .style(model_style)
            .text_size(12)
            .padding([6, 8]);
        let compact = self.size.width < 1250. && !self.focus;
        let picker: Element<'_, Message> = if !self.session.shown || self.session.selecting() {
            model.width(if compact { 115 } else { 172 }).into()
        } else {
            Space::new().into()
        };
        let chat_head = container(
            row![
                icon_box(37.0),
                column![
                    bold(
                        if self.session.shown {
                            "Controller"
                        } else {
                            "Local AI lead"
                        },
                        14
                    ),
                    muted(
                        if compact {
                            "Local only"
                        } else if self.session.shown {
                            "Supervised fixture"
                        } else {
                            "LardOS project conversation"
                        },
                        12
                    )
                ]
                .spacing(1),
                Space::new().width(Fill),
                picker,
                button(bold(
                    if self.focus {
                        "Restore layout"
                    } else if compact {
                        "Expand"
                    } else {
                        "⛶  Expand chat"
                    },
                    12
                ))
                .padding([7, 9])
                .height(34)
                .style(secondary_style)
                .on_press(Message::ToggleFocus)
            ]
            .spacing(10)
            .align_y(iced::Alignment::Center),
        )
        .padding(if self.focus { [18, 24] } else { [16, 16] })
        .width(Fill);
        let conversation: Element<'_, Message> = if self.session.shown {
            self.report()
        } else if self.messages.is_empty() {
            container(
                column![icon_box(50.0), bold("Local conversation", 22)]
                    .spacing(18)
                    .align_x(iced::Alignment::Center),
            )
            .center(Fill)
            .into()
        } else {
            let mut history = column![].spacing(16);
            for (speaker, body) in &self.messages {
                history = history
                    .push(column![bold(speaker, 15), text(body).size(15).color(ink())].spacing(5));
            }
            container(
                scrollable(history)
                    .id("chat-history")
                    .width(Fill)
                    .height(Fill),
            )
            .padding(24)
            .height(Fill)
            .into()
        };
        let (input, send) = if self.session.shown {
            let draft =
                text_editor(self.session.buffer()).placeholder(if self.session.selecting() {
                    "Optional: paste proposal JSON for offline checks…"
                } else {
                    "Read-only controller report"
                });
            let draft = if self.session.selecting() {
                draft.on_action(Message::Proposal)
            } else {
                draft
            };
            (draft, self.imported_approval())
        } else {
            let can_send = self.session.chat_available()
                && self.active.is_none()
                && (self.selected.is_some()
                    || self.input.trim().starts_with("/repo ")
                    || self.input.trim().starts_with("/register ")
                    || matches!(self.input.trim(), "/approve" | "/build" | "/result" | "/discard"))
                && !self.input.trim().is_empty();
            let input = text_editor(&self.editor)
                .placeholder("Message LardOS…")
                .key_binding(|key| {
                    if key.key == iced::keyboard::Key::Named(iced::keyboard::key::Named::Enter)
                        && !key.modifiers.shift()
                    {
                        Some(text_editor::Binding::Custom(Message::Send))
                    } else {
                        text_editor::Binding::from_key_press(key)
                    }
                });
            let input = if self.active.is_none() {
                input.on_action(Message::Edit)
            } else {
                input
            };
            (input, can_send.then_some(Message::Send))
        };
        let input = input.style(editor_style).size(15).padding(0).height(58);
        let editing = self.session.source.is_some();
        let input = if editing {
            input.font(Font::MONOSPACE)
        } else {
            input
        };
        let attachment = if self.session.selecting() {
            button(bold(
                if editing {
                    "Back to JSON"
                } else {
                    "Edit src/lib.rs"
                },
                13,
            ))
            .on_press_maybe(self.session.switch_editor())
        } else {
            button(bold("+ Attach", 15))
        };
        let compose = container(
            column![
                container(input).height(58).align_y(iced::Alignment::Start),
                row![
                    attachment.style(ghost_style).padding([10, 14]),
                    Space::new().width(Fill),
                    button(center_label(
                        if editing {
                            "Approve edit"
                        } else if self.session.shown {
                            "Approve JSON"
                        } else {
                            "Send ↑"
                        },
                        15
                    ))
                    .style(primary_style)
                    .height(42)
                    .padding([0, 16])
                    .on_press_maybe(send)
                ]
                .align_y(iced::Alignment::Center)
            ]
            .spacing(8),
        )
        .padding(12)
        .width(Fill)
        .style(compose_style);
        let composer = container(container(compose).width(Fill).max_width(if self.focus {
            1000
        } else {
            880
        }))
        .center_x(Fill)
        .padding(Padding {
            left: 16.0,
            right: 16.0,
            bottom: 16.0,
            top: 0.0,
        })
        .width(Fill);
        container(column![chat_head, rule(), conversation, composer].height(Fill))
            .style(if self.focus { background } else { panel_style })
            .width(Fill)
            .height(Fill)
    }

    fn dashboard(&self) -> Element<'_, Message> {
        let active = container(
            column![
                row![
                    icon_box(54.0),
                    column![
                        kicker("Active project"),
                        bold(self.active_project_name.as_deref().unwrap_or(self.session.title()), 31),
                        muted(if self.active_project_name.is_some() && !self.session.shown {
                            "Registered local repository • Supervised development"
                        } else {
                            self.session.subtitle()
                        }, 15)
                    ],
                    Space::new().width(Fill),
                    pill(self.session.summary())
                ]
                .spacing(12)
                .align_y(iced::Alignment::Center),
                Space::new().height(Fill),
                column![
                    row![
                        bold("Tested patches", 14),
                        Space::new().width(Fill),
                        muted(self.session.test_count(), 15)
                    ],
                    self.test_bar(10.0)
                ]
                .spacing(24),
                Space::new().height(Fill),
                row![
                    muted("No integration permissions", 15),
                    Space::new().width(Fill),
                    button(center_label("Open project  →", 15))
                        .height(42)
                        .padding([0, 16])
                        .style(primary_style)
                        .on_press(Message::Navigate(Page::Workspace))
                ]
                .align_y(iced::Alignment::Center)
            ]
            .height(Fill),
        )
        .padding([27, 32])
        .style(panel_style)
        .width(Fill)
        .height(Length::FillPortion(165));
        let approvals = panel(
            column![
                bold("Approvals & blockers", 22),
                muted(self.session.notice(), 14)
            ]
            .spacing(18),
        )
        .padding(22)
        .width(Fill)
        .height(Length::FillPortion(75));
        let shortcuts = row![
            shortcut("Projects", "Browse repositories", false, Page::Projects),
            shortcut("Settings", "System and integrations", true, Page::Settings)
        ]
        .spacing(18)
        .height(Fill);
        column![
            page_heading("Dashboard", "Your active project, approvals and blockers."),
            active,
            approvals,
            container(shortcuts).height(Length::FillPortion(72))
        ]
        .spacing(18)
        .height(Fill)
        .into()
    }

    fn projects(&self) -> Element<'_, Message> {
        let heading = row![
            titled(
                "Workspace",
                "Projects",
                "Select a project to open its workspace and chat."
            ),
            Space::new().width(Fill),
            button(center_label("Sync GitHub", 15))
                .height(42)
                .padding([0, 16])
                .style(secondary_style),
            button(center_label("+ New project", 15))
                .height(42)
                .padding([0, 16])
                .style(primary_style)
                .on_press(Message::RegisterHelp)
        ]
        .spacing(12)
        .align_y(iced::Alignment::Start);
        fn tile(project: &ProjectTile, action: Option<Message>) -> iced::widget::Button<'_, Message> {
            button(
                column![
                    icon_box(48.0),
                    column![bold(&project.name, 22), muted(&project.scope, 15)].spacing(3),
                    column![bar(8.0), muted(&project.status, 12)].spacing(6),
                    column![
                        rule(),
                        row![
                            bold("Open project", 15),
                            Space::new().width(Fill),
                            bold("→", 15)
                        ]
                    ]
                    .spacing(14)
                ]
                .spacing(12)
                .height(Fill),
            )
            .style(tile_style)
            .padding(24)
            .width(254)
            .height(254)
            .on_press_maybe(action)
        }
        let mut projects = row![].spacing(18);
        if let ProjectList::Ready(records) = &self.project_snapshot.projects {
            for project in records {
                // Only the two existing synthetic fixtures retain their old actions.
                let action = match project.id.0.as_str() {
                    "fixture:lardos" => self.session.chat_available()
                        .then_some(Message::Job(Action::Chat)),
                    "fixture:addition" => self.active.is_none()
                        .then_some(Message::Job(Action::Open)),
                    _ => None,
                };
                projects = projects.push(tile(project, action));
            }
        }
        // Registered records never enter the fixture action dispatch.
        for project in self.registered_projects.visible() {
            let action = (self.active.is_none() && !self.session.stopped())
                .then(|| Message::OpenRegistered(project.id.clone()));
            projects = projects.push(tile(project, action));
        }
        column![heading, projects].spacing(24).height(Fill).into()
    }

    fn settings(&self) -> Element<'_, Message> {
        let mut categories = column![].spacing(5);
        for (index, category) in SETTINGS.iter().enumerate() {
            categories = categories.push(
                button(container(bold(category, 14)).center_y(Fill))
                    .style(if index == self.category {
                        selected_tab
                    } else {
                        tab_style
                    })
                    .padding([0, 14])
                    .height(44)
                    .width(Fill)
                    .on_press(Message::SettingsCategory(index)),
            );
        }
        let mut details = column![
            container(bold(SETTINGS[self.category], 22)).padding(Padding {
                bottom: 8.0,
                ..Padding::ZERO
            })
        ]
        .spacing(0);
        for (index, label) in SETTING_ROWS[self.category].iter().enumerate() {
            let value = match (self.category, *label) {
                (1, "Inference runtime") => "Ollama on localhost",
                (2, _) | (3, _) | (6, "Unattended execution" | "Host OS modification") => {
                    "Disabled"
                }
                (6, "Dedicated-drive isolation") => "Unverified",
                (6, "Zero additional spending") => "No paid operations",
                (6, "Computer-operation authority") => "Controller • fixture only",
                (6, "Emergency stop") if self.session.stopped() => "Locked",
                (6, "Emergency stop") => "Stop All available",
                _ => "Place holder",
            };
            let entry = container(
                row![bold(label, 14), Space::new().width(Fill), muted(value, 13)]
                    .align_y(iced::Alignment::Center),
            )
            .padding([18, 0]);
            details = details.push(entry);
            if index + 1 < SETTING_ROWS[self.category].len() {
                details = details.push(rule());
            }
        }
        column![
            titled("Preferences", "Settings", "System, AI and integrations."),
            row![
                panel(categories).padding(10).width(235),
                panel(details).padding(24).width(Fill)
            ]
            .spacing(18)
        ]
        .spacing(24)
        .height(Fill)
        .into()
    }
}

const SETTINGS: [&str; 9] = [
    "General",
    "Local AI",
    "GitHub",
    "Cloud providers",
    "System & gaming",
    "Interface",
    "Security & permissions",
    "Storage & memory",
    "Updates",
];

const SETTING_ROWS: [&[&str]; 9] = [
    &[
        "Active projects",
        "Startup",
        "Cloud outage behavior",
        "Notifications",
    ],
    &[
        "Model routing",
        "Routine coordinator",
        "Complex coordinator",
        "Inference runtime",
    ],
    &[
        "Account connection",
        "Repository discovery",
        "Active repository writes",
        "Main merges and releases",
    ],
    &[
        "OpenAI Codex",
        "GitHub Copilot",
        "Other providers",
        "Provider connector modules",
        "Browser",
    ],
    &[
        "Gaming Mode",
        "Model and worker unloading",
        "CPU / RAM / VRAM limits",
        "Tray process",
    ],
    &["Theme", "Primary navigation", "Chat", "Status colors"],
    &[
        "Dedicated-drive isolation",
        "Zero additional spending",
        "Host OS modification",
        "Computer-operation authority",
        "Emergency stop",
        "Unattended execution",
    ],
    &[
        "Workspace",
        "Minimum free space",
        "Memory cleanup",
        "Backup / recovery",
    ],
    &[
        "Installed version",
        "Update source",
        "Installation approval",
        "Failed update",
    ],
];

fn color(r: u8, g: u8, b: u8) -> Color {
    Color::from_rgb8(r, g, b)
}
fn ink() -> Color {
    color(232, 233, 235)
}
fn bold<'a>(label: &'a str, size: u16) -> iced::widget::Text<'a> {
    text(label).size(u32::from(size)).font(Font {
        weight: Weight::Bold,
        ..Font::DEFAULT
    })
}
fn center_label(label: &str, size: u16) -> iced::widget::Container<'_, Message> {
    container(bold(label, size))
        .center_y(Fill)
        .center_x(Length::Shrink)
}
fn muted<'a>(label: &'a str, size: u16) -> iced::widget::Text<'a> {
    text(label)
        .size(u32::from(size))
        .color(color(150, 157, 165))
}
fn page_heading<'a>(title: &'a str, subtitle: &'a str) -> Element<'a, Message> {
    column![bold(title, 34), muted(subtitle, 15)]
        .spacing(2)
        .height(72)
        .into()
}
fn kicker(label: &str) -> iced::widget::Text<'_> {
    text(label.to_uppercase())
        .size(11)
        .font(Font {
            weight: Weight::Bold,
            ..Font::DEFAULT
        })
        .color(color(150, 157, 165))
}
fn titled<'a>(category: &'a str, title: &'a str, subtitle: &'a str) -> Element<'a, Message> {
    column![kicker(category), bold(title, 34), muted(subtitle, 15)]
        .spacing(3)
        .height(88)
        .into()
}
fn shortcut<'a>(
    title: &'a str,
    subtitle: &'a str,
    settings: bool,
    page: Page,
) -> Element<'a, Message> {
    button(
        container(
            row![
                symbol_box(settings),
                column![bold(title, 21), muted(subtitle, 13)].spacing(3),
                Space::new().width(Fill),
                muted("›", 22)
            ]
            .spacing(18)
            .align_y(iced::Alignment::Center),
        )
        .center_y(Fill)
        .width(Fill),
    )
    .style(tile_style)
    .padding([20, 24])
    .width(Fill)
    .height(Fill)
    .on_press(Message::Navigate(page))
    .into()
}
fn panel_heading<'a>(title: &'a str) -> Element<'a, Message> {
    column![bold(title, 17), rule()].spacing(10).into()
}
fn rule<'a>() -> iced::widget::Container<'a, Message> {
    container(Space::new())
        .width(Fill)
        .height(1)
        .style(|_| flat(color(40, 44, 48)))
}
fn bar<'a>(height: f32) -> iced::widget::Container<'a, Message> {
    container(Space::new())
        .width(Fill)
        .height(height)
        .style(bar_style)
}
fn bar_style(_: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(color(36, 40, 43))),
        border: Border {
            radius: 3.0.into(),
            ..Border::default()
        },
        ..Default::default()
    }
}
fn flat(c: Color) -> container::Style {
    container::Style {
        background: Some(Background::Color(c)),
        ..Default::default()
    }
}
fn background(_: &Theme) -> container::Style {
    container::Style {
        text_color: Some(ink()),
        ..flat(color(8, 9, 10))
    }
}
fn panel_style(_: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(color(16, 18, 20))),
        border: Border {
            color: color(40, 44, 48),
            width: 1.0,
            radius: 12.0.into(),
        },
        ..Default::default()
    }
}
fn panel<'a>(content: impl Into<Element<'a, Message>>) -> iced::widget::Container<'a, Message> {
    container(content).padding(18).style(panel_style)
}
fn compose_style(_: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(color(23, 26, 29))),
        border: Border {
            color: color(53, 59, 64),
            width: 1.0,
            radius: 10.0.into(),
        },
        ..Default::default()
    }
}
fn pill<'a>(label: &'a str) -> Element<'a, Message> {
    container(
        row![
            text("●").size(10).color(color(170, 176, 183)),
            muted(label, 12)
        ]
        .spacing(7)
        .align_y(iced::Alignment::Center),
    )
    .padding([5, 9])
    .style(|_| container::Style {
        border: Border {
            color: color(66, 71, 76),
            width: 1.0,
            radius: 6.0.into(),
        },
        ..Default::default()
    })
    .into()
}

fn mark(size: f32) -> Element<'static, Message> {
    marks::Mark::new(marks::Kind::Logo, size).into()
}
fn symbol_box(settings: bool) -> iced::widget::Container<'static, Message> {
    let kind = if settings {
        marks::Kind::Settings
    } else {
        marks::Kind::Folder
    };
    container(marks::Mark::new(kind, 25.0))
        .width(48)
        .height(48)
        .center(48)
        .style(|_| container::Style {
            background: Some(Background::Color(color(28, 32, 35))),
            border: Border {
                color: color(48, 54, 59),
                width: 1.0,
                radius: 9.0.into(),
            },
            ..Default::default()
        })
}
fn icon_box(size: f32) -> iced::widget::Container<'static, Message> {
    container(mark(size * 0.65))
        .width(size)
        .height(size)
        .center(size)
        .style(|_| container::Style {
            background: Some(Background::Color(color(28, 32, 35))),
            border: Border {
                color: color(48, 54, 59),
                width: 1.0,
                radius: 9.0.into(),
            },
            ..Default::default()
        })
}
fn logo_style(theme: &Theme, status: button::Status) -> button::Style {
    if status == button::Status::Hovered {
        secondary_style(theme, status)
    } else {
        button::text(theme, status)
    }
}
fn secondary_style(_: &Theme, status: button::Status) -> button::Style {
    let disabled = status == button::Status::Disabled;
    button::Style {
        background: Some(Background::Color(if disabled {
            color(23, 26, 29)
        } else if status == button::Status::Hovered {
            color(41, 45, 49)
        } else {
            color(27, 30, 33)
        })),
        text_color: if disabled {
            color(165, 165, 165)
        } else {
            ink()
        },
        border: Border {
            color: if disabled {
                color(40, 44, 48)
            } else {
                color(54, 59, 64)
            },
            width: 1.0,
            radius: 7.0.into(),
        },
        ..Default::default()
    }
}
fn tile_style(theme: &Theme, status: button::Status) -> button::Style {
    let mut style = secondary_style(theme, status);
    style.background = Some(Background::Color(if status == button::Status::Hovered {
        color(23, 27, 30)
    } else {
        color(16, 18, 20)
    }));
    style.border = Border {
        color: color(40, 44, 48),
        width: 1.0,
        radius: 12.0.into(),
    };
    style
}
fn tab_style(theme: &Theme, status: button::Status) -> button::Style {
    let mut style = button::text(theme, status);
    style.text_color = ink();
    if status == button::Status::Hovered {
        style.background = Some(Background::Color(color(28, 32, 35)));
    }
    style
}
fn selected_tab(theme: &Theme, status: button::Status) -> button::Style {
    let mut style = tab_style(theme, status);
    style.background = Some(Background::Color(color(40, 44, 48)));
    style.border = Border {
        color: color(65, 71, 77),
        width: 1.0,
        radius: 7.0.into(),
    };
    style
}
fn ghost_style(theme: &Theme, status: button::Status) -> button::Style {
    let mut style = button::text(theme, status);
    style.text_color = color(150, 157, 165);
    style
}
fn primary_style(_: &Theme, status: button::Status) -> button::Style {
    button::Style {
        background: Some(Background::Color(if status == button::Status::Disabled {
            color(145, 148, 151)
        } else if status == button::Status::Hovered {
            color(233, 235, 237)
        } else {
            color(217, 220, 223)
        })),
        text_color: color(17, 19, 21),
        border: Border {
            color: color(227, 229, 231),
            width: 1.0,
            radius: 7.0.into(),
        },
        ..Default::default()
    }
}
fn stop_style(_: &Theme, status: button::Status) -> button::Style {
    button::Style {
        background: Some(Background::Color(if status == button::Status::Hovered {
            color(208, 41, 58)
        } else {
            color(185, 31, 46)
        })),
        text_color: color(240, 233, 233),
        border: Border {
            color: color(209, 43, 59),
            width: 1.0,
            radius: 7.0.into(),
        },
        ..Default::default()
    }
}
fn editor_style(
    theme: &Theme,
    status: iced::widget::text_editor::Status,
) -> iced::widget::text_editor::Style {
    let mut style = iced::widget::text_editor::default(theme, status);
    style.background = Background::Color(Color::TRANSPARENT);
    style.border = Border::default();
    style.value = ink();
    style.placeholder = color(160, 166, 173);
    style
}
fn model_style(
    theme: &Theme,
    status: iced::widget::pick_list::Status,
) -> iced::widget::pick_list::Style {
    let mut style = iced::widget::pick_list::default(theme, status);
    style.background = Background::Color(Color::TRANSPARENT);
    style.text_color = color(150, 157, 165);
    style.placeholder_color = color(150, 157, 165);
    style.border = Border::default();
    style
}

#[cfg(test)]
mod tests {
    use super::*;

    pub(super) struct Root(pub(super) std::path::PathBuf);

    impl Drop for Root {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    pub(super) fn fixture_app() -> (Root, App) {
        use std::os::unix::fs::DirBuilderExt;
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let path = std::env::temp_dir().canonicalize().unwrap().join(format!(
            "lardos-iced-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::DirBuilder::new()
            .mode(0o700)
            .create(&path)
            .unwrap();
        let root = Root(path);
        let (app, _) = App::with_controller(Ok(Supervisor::open_in(&root.0).unwrap()));
        (root, app)
    }

    fn layout_for(app: &App, renderer: &mut iced::Renderer) -> iced::advanced::layout::Node {
        let mut view = app.view();
        let mut tree = iced::advanced::widget::Tree::new(view.as_widget());
        view.as_widget_mut().layout(
            &mut tree,
            renderer,
            &iced::advanced::layout::Limits::new(iced::Size::ZERO, app.size),
        )
    }

    #[test]
    fn expanded_chat_uses_entire_content_area() {
        fn content_child(node: &iced::advanced::layout::Node) -> iced::Rectangle {
            node.children()[0].children()[1].children()[0].bounds()
        }
        let (_root, mut app) = fixture_app();
        let mut renderer = iced::Renderer::new(Font::with_name("Noto Sans"), 15.0.into());
        let normal = content_child(&layout_for(&app, &mut renderer));
        assert_eq!(normal.width, 1352.0);
        let _ = app.update(Message::ToggleFocus);
        let expanded = content_child(&layout_for(&app, &mut renderer));
        assert_eq!(expanded.width, 1440.0);
        assert_eq!(expanded.height, 772.0);
        let _ = app.update(Message::RestoreLayout);
        assert!(!app.focus);
    }

    #[test]
    #[ignore = "manual headless rendering benchmark and snapshots"]
    fn bench_render_and_snapshot() {
        use iced::advanced::{
            layout, mouse, renderer::Headless, widget::Tree, Layout, Renderer as _,
        };
        let (_root, mut app) = fixture_app();
        let mut renderer = iced::Renderer::new(Font::with_name("Noto Sans"), 15.0.into());
        for focus in [false, true] {
            app.focus = focus;
            let start = std::time::Instant::now();
            for iteration in 0..10 {
                let mut view = app.view();
                let mut tree = Tree::new(view.as_widget());
                let node = view.as_widget_mut().layout(
                    &mut tree,
                    &renderer,
                    &layout::Limits::new(iced::Size::ZERO, app.size),
                );
                renderer.reset(iced::Rectangle::with_size(app.size));
                view.as_widget().draw(
                    &tree,
                    &mut renderer,
                    &Theme::Dark,
                    &iced::advanced::renderer::Style { text_color: ink() },
                    Layout::new(&node),
                    mouse::Cursor::Unavailable,
                    &iced::Rectangle::with_size(app.size),
                );
                let pixels = renderer.screenshot(iced::Size::new(1440, 900), 1.0, color(8, 9, 10));
                assert_eq!(pixels.len(), 1440 * 900 * 4);
                if iteration == 9 {
                    if let Some(dir) = std::env::var_os("LARDOS_SNAPSHOT_DIR") {
                        let name = if focus {
                            "expanded.rgba"
                        } else {
                            "workspace.rgba"
                        };
                        std::fs::write(std::path::Path::new(&dir).join(name), pixels).unwrap();
                    }
                }
            }
            eprintln!(
                "10 headless frames (expanded={focus}): {:?}",
                start.elapsed()
            );
        }
    }

    #[test]
    #[ignore = "manual view construction timing"]
    fn bench_view_construction() {
        let (_root, app) = fixture_app();
        let start = std::time::Instant::now();
        for _ in 0..100 {
            std::hint::black_box(app.view());
        }
        eprintln!("100 workspace views: {:?}", start.elapsed());
    }

    #[test]
    fn editor_preserves_multiline_input_and_rejects_oversized_paste() {
        let (_root, mut app) = fixture_app();
        let paste = |value: &str| {
            Message::Edit(text_editor::Action::Edit(text_editor::Edit::Paste(
                Arc::new(value.to_owned()),
            )))
        };
        let _ = app.update(paste("first\nsecond"));
        assert_eq!(app.input, "first\nsecond");
        assert_eq!(app.editor.text(), app.input);
        let _ = app.update(paste(&"x".repeat(MAX_PROMPT + 1)));
        assert_eq!(app.input, "first\nsecond");
        assert_eq!(app.editor.text(), app.input);
    }

    #[test]
    fn settings_rows_follow_the_preview_categories() {
        assert_eq!(SETTINGS.len(), SETTING_ROWS.len());
        assert_eq!(SETTINGS[1], "Local AI");
        assert!(SETTING_ROWS[1].contains(&"Inference runtime"));
        assert_eq!(SETTINGS[2], "GitHub");
        assert!(SETTING_ROWS[2].contains(&"Repository discovery"));
    }

    #[test]
    fn stop_blocks_submission_and_discards_late_results() {
        let (_root, mut app) = fixture_app();
        let model = Choice(LocalModel {
            name: "fixture".into(),
            digest: "a".repeat(64),
        });
        let cancel = Arc::new(AtomicBool::new(false));
        app.models = vec![model.clone()];
        app.selected = Some(model);
        app.input = "hello".into();
        app.active = Some(Arc::clone(&cancel));
        let _ = app.update(Message::Stop);
        assert!(cancel.load(Ordering::Acquire));
        let _ = app.update(Message::Finished(Ok("late".into())));
        let _ = app.update(Message::Send);
        assert!(app.session.stopped());
        assert!(app.messages.iter().all(|(_, body)| body != "late"));
        assert!(app.active.is_none());
    }
}
