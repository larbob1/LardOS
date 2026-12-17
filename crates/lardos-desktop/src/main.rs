//! Native Revision 7 development window. Chat is inert. Only the independent
//! fixture controller handles scoped jobs and records owner decisions.
#![forbid(unsafe_code)]

mod marks;
mod supervision;
use lardos_controller::supervised::Supervisor;
use supervision::{Action, Session};

use iced::{
    font::{Font, Weight},
    widget::{button, column, container, pick_list, row, scrollable, text, text_editor, text_input, Space},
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
    ToggleTranscriptSelection,
    CopyChatMessage(usize),
    IgnoreMarkdownLink,
    ToggleSampleAdvanced,
    PersonalityName(String),
    AddPersonality,
    SelectPersonality(String),
    EditPersonality(text_editor::Action),
    ConnectGithub,
    GithubConnected(Result<(), String>),
    SyncGithub,
    GithubLoaded(Result<Vec<lardos_controller::github_catalog::Repository>, String>),
    OpenGithub(u64),
    GithubOpened(String, Result<Arc<lardos_controller::github_catalog::ChatCheckout>, String>),
    Navigate(Page),
    Job(Action),
    Proposal(text_editor::Action),
    ModelsLoaded(Result<Vec<Choice>, String>),
    Select(Choice),
    Edit(text_editor::Action),
    SelectTranscript(text_editor::Action),
    Send,
    Finished(Result<String, String>),
    Stop,
    SettingsCategory(usize),
    ToggleFocus,
    RestoreLayout,
    Resized(iced::Size),
}

struct App {
    sample_advanced: bool,
    personality_profiles: Vec<(String, String)>,
    selected_personality: String,
    new_personality_name: String,
    personality: String,
    personality_editor: text_editor::Content,
    github_repositories: Vec<lardos_controller::github_catalog::Repository>,
    github_status: String,
    github_loading: bool,
    github_connecting: bool,
    github_opening: Option<Arc<AtomicBool>>,
    github_checkout: Option<Arc<lardos_controller::github_catalog::ChatCheckout>>,
    github_active_name: Option<String>,
    project_open_problem: Option<String>,
    page: Page,
    models: Vec<Choice>,
    selected: Option<Choice>,
    input: String,
    editor: text_editor::Content,
    messages: Vec<(String, String)>,
    transcript: text_editor::Content,
    rendered_messages: Vec<iced::widget::markdown::Content>,
    select_transcript: bool,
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
        if let Some(cancel) = &self.github_opening { cancel.store(true, Ordering::Release); }
    }
}

impl App {
    fn boot() -> (Self, Task<Message>) {
        Self::with_controller(Supervisor::open())
    }

    fn with_controller(result: Result<Supervisor, String>) -> (Self, Task<Message>) {
        let session = Session::new(result);
        let loading = !session.stopped();
        let app = Self {
            sample_advanced: false,
            personality_profiles: vec![("Default".into(), String::new())],
            selected_personality: "Default".into(),
            new_personality_name: String::new(),
            personality: String::new(),
            personality_editor: text_editor::Content::new(),
            github_repositories: Vec::new(),
            github_status: "Sign in with GitHub CLI, then sync repositories.".into(),
            github_loading: false,
            github_connecting: false,
            github_opening: None,
            github_checkout: None,
            github_active_name: None,
            project_open_problem: None,
            page: Page::Dashboard,
            models: Vec::new(),
            selected: None,
            input: String::new(),
            editor: text_editor::Content::new(),
            messages: Vec::new(),
            transcript: text_editor::Content::new(),
            rendered_messages: Vec::new(),
            select_transcript: false,
            active: None,
            session,
            loading,
            category: 0,
            smoke: false,
            focus: false,
            size: iced::Size::new(1440.0, 900.0),
        };
        let task = if loading {
            Self::models_task()
        } else {
            Task::none()
        };
        (app, task)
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
            Message::ToggleTranscriptSelection => self.select_transcript = !self.select_transcript,
            Message::CopyChatMessage(index) => {
                if let Some((_, body)) = self.messages.get(index) { return iced::clipboard::write(body.clone()); }
            }
            Message::IgnoreMarkdownLink => {}
            Message::ToggleSampleAdvanced => self.sample_advanced = !self.sample_advanced,
            Message::PersonalityName(name) => {
                if name.len() <= 64 { self.new_personality_name = name; }
            }
            Message::AddPersonality if self.active.is_none() => {
                let name = self.new_personality_name.trim().to_owned();
                if !name.is_empty() && self.personality_profiles.len() < 20
                    && !self.personality_profiles.iter().any(|(existing, _)| existing.eq_ignore_ascii_case(&name)) {
                    self.personality_profiles.push((name.clone(), String::new()));
                    self.selected_personality = name;
                    self.personality.clear();
                    self.personality_editor = text_editor::Content::new();
                    self.new_personality_name.clear();
                }
            }
            Message::AddPersonality => {}
            Message::SelectPersonality(name) if self.active.is_none() => {
                if let Some((_, value)) = self.personality_profiles.iter().find(|(existing, _)| *existing == name) {
                    self.selected_personality = name;
                    self.personality = value.clone();
                    self.personality_editor = text_editor::Content::with_text(value);
                }
            }
            Message::SelectPersonality(_) => {}
            Message::EditPersonality(action) if self.active.is_none() => {
                self.personality_editor.perform(action);
                let value = self.personality_editor.text();
                if value.len() <= 2048 && !value.contains('\0') {
                    self.personality = value;
                    if let Some((_, prompt)) = self.personality_profiles.iter_mut().find(|(name, _)| *name == self.selected_personality) {
                        *prompt = self.personality.clone();
                    }
                } else {
                    self.personality_editor = text_editor::Content::with_text(&self.personality);
                }
            }
            Message::EditPersonality(_) => {}
            Message::ConnectGithub if !self.github_connecting && !self.github_loading => {
                self.github_connecting = true;
                self.github_status = "Complete GitHub sign-in in the terminal and browser.".into();
                return Task::perform(async {
                    lardos_controller::github_catalog::connect_github().map_err(str::to_owned)
                }, Message::GithubConnected);
            }
            Message::ConnectGithub => {}
            Message::GithubConnected(result) => {
                self.github_connecting = false;
                match result {
                    Ok(()) => return Task::done(Message::SyncGithub),
                    Err(error) => self.github_status = error,
                }
            }
            Message::SyncGithub if !self.github_loading => {
                self.github_loading = true;
                self.github_status = "Loading repositories…".into();
                return Task::perform(async {
                    lardos_controller::github_catalog::discover(&mut lardos_controller::github_catalog::GithubCli)
                        .map_err(|_| "Could not load GitHub repositories. Check GitHub CLI sign-in and network access.".to_string())
                }, Message::GithubLoaded);
            }
            Message::SyncGithub => {}
            Message::GithubLoaded(result) => {
                self.github_loading = false;
                match result {
                    Ok(repositories) => {
                        self.github_status = format!("{} repositories found. Select one for read-only chat.", repositories.len());
                        self.github_repositories = repositories;
                    }
                    Err(error) => { self.github_repositories.clear(); self.github_status = error; }
                }
            }
            Message::OpenGithub(id) => {
                let Some(repo) = self.github_repositories.iter().find(|repo| repo.id == id) else { return Task::none(); };
                let name = repo.full_name.clone();
                self.page = Page::Workspace;
                if self.github_opening.is_some() || self.active.is_some() {
                    self.add_message("LardOS", "Finish or stop the current request before opening another project.".into());
                    return iced::widget::operation::snap_to_end("chat-history");
                }
                if !self.session.chat_available() {
                    self.github_status = "Finish or reset the current controller session, then select a repository.".into();
                    self.project_open_problem = Some(self.github_status.clone());
                    return Task::none();
                }
                self.project_open_problem = None;
                self.job_action(Action::Chat);
                let cancel = Arc::new(AtomicBool::new(false));
                self.github_opening = Some(cancel.clone());
                self.github_status = format!("Opening {name}…");
                self.page = Page::Workspace;
                self.add_message("LardOS", format!("Opening {name} for repository chat…"));
                return Task::perform(async move {
                    let result = lardos_controller::github_catalog::open_for_chat(&name, &cancel).map(Arc::new).map_err(str::to_owned);
                    (name, result)
                }, |(name, result)| Message::GithubOpened(name, result));
            }
            Message::GithubOpened(name, result) => {
                let Some(cancel) = self.github_opening.take() else { return Task::none(); };
                if cancel.load(Ordering::Acquire) || self.session.stopped() {
                    self.github_status = "Repository opening stopped.".into();
                    return Task::none();
                }
                match result {
                    Ok(checkout) => {
                        match self.bind_github_checkout(&name, checkout.path()) {
                            Ok(()) => {
                                self.github_checkout = Some(checkout);
                            }
                            Err(error) => {
                                self.github_status = error.clone();
                                self.add_message("LardOS", error);
                            }
                        }
                    }
                    Err(error) => {
                        self.github_status = error.clone();
                        self.add_message("LardOS", error);
                    }
                }
            }
            Message::Job(action) => {
                let reset = matches!(action, Action::Reset(_));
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
                self.page = page;
                if page != Page::Workspace {
                    self.focus = false;
                }
                if page == Page::Projects && !self.github_loading && !self.github_connecting {
                    return Task::done(Message::SyncGithub);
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
                    Err(error) => self.add_message("LardOS", format!("Local model unavailable: {error}")),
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
            Message::SelectTranscript(action) => {
                if !action.is_edit() { self.transcript.perform(action); }
            }
            Message::Send => {
                if self.active.is_some() || self.github_opening.is_some() || self.input.trim().is_empty() {
                    return Task::none();
                }
                // Explicit user action in the existing chat; no model output can
                // select or replace the repository.
                if let Some(path) = self.input.trim().strip_prefix("/repo ") {
                    let path = path.trim().to_owned();
                    let result = self.session.select_repository(std::path::Path::new(&path));
                    if result.is_ok() {
                        self.github_active_name = None;
                        self.github_checkout = None;
                    }
                    self.input.clear();
                    self.editor = text_editor::Content::new();
                    self.add_message("You", format!("/repo {path}"));
                    self.add_message("LardOS", match result {
                        Ok(()) => "Repository selected for read-only foreground chat. Ollama server network isolation and server-side cancellation are not verified.".into(),
                        Err(error) => error,
                    });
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
                let personality = self.personality.clone();
                self.editor = text_editor::Content::new();
                self.add_message("You", prompt.clone());
                let cancel = Arc::new(AtomicBool::new(false));
                self.active = Some(Arc::clone(&cancel));
                let repository = self.session.repository_chat();
                return Task::batch([Task::perform(async move {
                    let receiver = spawn_chat_work(move || {
                            if let Some((controller, id)) = repository {
                                supervision::repository_chat(&controller, id, &prompt, &cancel, |context| {
                                    let context = personality_prompt(&personality, context)?;
                                    local_model::generate_cancellable(&model.0, &context, &cancel)
                                        .map_err(|error| error.to_string())
                                })
                            } else {
                                let context = personality_prompt(&personality, &prompt)?;
                                local_model::generate_cancellable(&model.0, &context, &cancel)
                                    .map_err(|error| error.to_string())
                            }
                    })?;
                    receiver.await.unwrap_or_else(|_| Err("The model request stopped unexpectedly.".into()))
                }, Message::Finished), iced::widget::operation::snap_to_end("chat-history")]);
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
                        Ok(response) => self.add_message("Local AI", response),
                        Err(error) => self.add_message("LardOS", error),
                    }
                }
                return iced::widget::operation::snap_to_end("chat-history");
            }
            Message::Stop => {
                if let Some(cancel) = &self.github_opening { cancel.store(true, Ordering::Release); }
                self.github_active_name = None;
                self.github_checkout = None;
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

    fn bind_github_checkout(&mut self, name: &str, path: &std::path::Path) -> Result<(), String> {
        self.job_action(Action::Chat);
        self.session.select_repository(path)?;
        self.github_active_name = Some(name.to_owned());
        self.page = Page::Workspace;
        self.add_message("LardOS", format!("Opened {name} for read-only chat. The checkout is a temporary local copy."));
        self.github_status = format!("Opened {name} for chat.");
        Ok(())
    }

    fn add_message(&mut self, speaker: &str, mut body: String) {
        const MAX_DISPLAY_BYTES: usize = 64 * 1024;
        if body.len() > MAX_DISPLAY_BYTES {
            let mut end = MAX_DISPLAY_BYTES;
            while !body.is_char_boundary(end) { end -= 1; }
            body.truncate(end);
            body.push_str("\n\n[Message truncated for display.]");
        }
        self.rendered_messages.push(iced::widget::markdown::Content::parse(&body));
        self.messages.push((speaker.into(), body));
        let text = self.messages.iter().map(|(name, body)| format!("{name}\n{body}")).collect::<Vec<_>>().join("\n\n");
        self.transcript = text_editor::Content::with_text(&text);
        self.transcript.perform(text_editor::Action::Move(text_editor::Motion::DocumentEnd));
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
        let content: Element<'_, Message> = if self.page == Page::Workspace && self.focus && !self.session.shown {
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
        if self.session.shown { return self.sample_workspace(); }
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
                    (self.session.shown && !self.session.stopped()).then_some(Message::Stop)
                ),
        ]
        .spacing(8)
        .align_y(iced::Alignment::Center);
        let heading = row![
            column![
                bold(self.github_active_name.as_deref().unwrap_or_else(|| self.session.title()), 31),
                muted(if self.github_active_name.is_some() { "GitHub repository • Read-only chat" } else { self.session.subtitle() }, 15)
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

    fn sample_workspace(&self) -> Element<'_, Message> {
        let heading = row![
            column![bold("Sample task", 31), muted("Test workflow • Does not edit your GitHub repository", 14)].spacing(3),
            Space::new().width(Fill),
            button(center_label("Projects", 14)).style(secondary_style).height(42).padding([0, 14])
                .on_press(Message::Navigate(Page::Projects)),
            button(center_label("Back to chat", 14)).style(secondary_style).height(42).padding([0, 14])
                .on_press_maybe(self.session.chat_available().then_some(Message::Job(Action::Chat)))
        ].spacing(10).align_y(iced::Alignment::Center);
        let mut details = column![bold("About this example", 19),
            muted("Try the workflow on a small sample. It does not change your projects.", 14),
            muted(self.session.sample_help(), 14)].spacing(10).height(Fill);
        if let Some(problem) = &self.project_open_problem {
            details = details.push(muted(problem, 14));
        }
        if self.sample_advanced || self.session.sample_inspected() { details = details.push(self.report()); }
        if self.sample_advanced && self.session.selecting() {
            let editing = self.session.source.is_some();
            let proposal = text_editor(self.session.buffer())
                .placeholder("Optional sample proposal JSON")
                .on_action(Message::Proposal).style(editor_style).padding(8).height(58);
            let proposal = if editing { proposal.font(Font::MONOSPACE) } else { proposal };
            let tools = row![
                button(bold(if editing { "Back to JSON" } else { "Edit src/lib.rs" }, 13))
                    .style(secondary_style).padding([8, 10]).on_press_maybe(self.session.switch_editor()),
                Space::new().width(Fill),
                button(center_label(if editing { "Approve edit" } else { "Approve JSON" }, 13))
                    .style(primary_style).height(38).padding([0, 12]).on_press_maybe(self.imported_approval())
            ].spacing(8);
            details = details.push(container(column![bold("Optional test proposal", 14), proposal, tools].spacing(6))
                .padding(10).style(compose_style));
        }
        let model = pick_list(&self.models[..], self.selected.clone(), Message::Select)
            .placeholder(if self.loading { "Loading models…" } else { "No local models" })
            .style(model_style).text_size(12).padding([6, 8]);
        let mut controls = column![bold("What would you like to do?", 18),
            if self.sample_advanced { self.approvals() } else { self.simple_sample_controls() }].spacing(10);
        if self.sample_advanced { controls = controls.push(model); }
        controls = controls.push(button(bold(if self.sample_advanced { "Hide technical options" } else { "Show technical options" }, 12))
            .style(ghost_style).padding([6, 8]).on_press(Message::ToggleSampleAdvanced));
        let side = column![panel(controls).padding(14), panel(self.activity()).padding(14).height(Fill)]
            .spacing(12).width(Length::FillPortion(2)).height(Fill);
        column![heading, row![panel(details).padding(16).width(Length::FillPortion(5)).height(Fill), side]
            .spacing(12).height(Fill)].spacing(16).height(Fill).into()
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
                            "Sample task details"
                        } else {
                            "Local AI lead"
                        },
                        14
                    ),
                    muted(
                        if compact {
                            "Local only"
                        } else if self.session.shown {
                            "Test workflow, not your repository"
                        } else {
                            "LardOS project conversation"
                        },
                        12
                    )
                ]
                .spacing(1),
                Space::new().width(Fill),
                picker,
                button(bold(if self.select_transcript { "Done selecting" } else { "Select text" }, 12))
                    .padding([7, 9]).height(34).style(secondary_style)
                    .on_press_maybe((!self.messages.is_empty() && !self.session.shown).then_some(Message::ToggleTranscriptSelection)),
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
            if let Some(problem) = &self.project_open_problem {
                column![container(muted(problem, 14)).padding([12, 16]), self.report()].height(Fill).into()
            } else {
                self.report()
            }
        } else if self.messages.is_empty() {
            container(
                column![icon_box(50.0), bold("Local conversation", 22)]
                    .spacing(18)
                    .align_x(iced::Alignment::Center),
            )
            .center(Fill)
            .into()
        } else if self.select_transcript {
            let transcript = text_editor(&self.transcript)
                .on_action(Message::SelectTranscript)
                .style(editor_style).size(15).padding(0).height(Fill);
            let thinking: Element<'_, Message> = if self.active.is_some() {
                container(muted("Thinking…", 14)).padding([10, 0]).into()
            } else { Space::new().height(0).into() };
            container(column![container(transcript).height(Fill).clip(true), thinking].height(Fill))
            .padding(24)
            .height(Fill)
            .into()
        } else {
            let mut history = column![].spacing(24).width(Fill);
            for (index, (speaker, body)) in self.messages.iter().enumerate() {
                let copy = button(bold("Copy", 11)).style(ghost_style).padding([4, 7]).on_press(Message::CopyChatMessage(index));
                let entry: Element<'_, Message> = if speaker == "You" {
                    let bubble = container(text(body).size(15).wrapping(iced::widget::text::Wrapping::WordOrGlyph))
                        .padding([12, 16]).max_width(600).style(user_bubble_style);
                    row![Space::new().width(Fill), bubble, copy].spacing(8).align_y(iced::Alignment::Center).into()
                } else {
                    let mut settings = iced::widget::markdown::Settings::with_text_size(15, &Theme::Dark);
                    settings.h1_size = 22.0.into();
                    settings.h2_size = 20.0.into();
                    settings.h3_size = 18.0.into();
                    settings.spacing = 10.0.into();
                    let content = iced::widget::markdown::view(self.rendered_messages[index].items(), settings)
                        .map(|_| Message::IgnoreMarkdownLink);
                    column![row![bold(speaker, 14), Space::new().width(Fill), copy].align_y(iced::Alignment::Center), content]
                        .spacing(8).width(Fill).into()
                };
                history = history.push(entry);
            }
            if self.active.is_some() { history = history.push(muted("Thinking…", 14)); }
            container(scrollable(history.padding(Padding { right: 18.0, ..Padding::ZERO })).id("chat-history").height(Fill)).padding(24).height(Fill).clip(true).into()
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
                && self.github_opening.is_none()
                && (self.selected.is_some() || self.input.trim().starts_with("/repo "))
                && !self.input.trim().is_empty();
            let input = text_editor(&self.editor)
                .id("chat-input")
                .placeholder("Message LardOS…")
                .key_binding(chat_key_binding);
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
                        bold(self.github_active_name.as_deref().unwrap_or("No project selected"), 31),
                        muted(if self.github_active_name.is_some() { "GitHub repository • Read-only chat" } else { "Choose a repository in Projects" }, 15)
                    ],
                    Space::new().width(Fill),
                    pill(if self.github_active_name.is_some() { "Read only" } else { "Not selected" })
                ]
                .spacing(12)
                .align_y(iced::Alignment::Center),
                Space::new().height(Fill),
                column![
                    row![
                        bold("Repository access", 14),
                        Space::new().width(Fill),
                        muted(if self.github_active_name.is_some() { "Read-only" } else { "None" }, 15)
                    ],
                    rule()
                ]
                .spacing(24),
                Space::new().height(Fill),
                row![
                    muted("No integration permissions", 15),
                    Space::new().width(Fill),
                    button(center_label(if self.github_active_name.is_some() { "Open project  →" } else { "Choose project  →" }, 15))
                        .height(42)
                        .padding([0, 16])
                        .style(primary_style)
                        .on_press(Message::Navigate(if self.github_active_name.is_some() { Page::Workspace } else { Page::Projects }))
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
            button(center_label("Connect GitHub", 15))
                .height(42)
                .padding([0, 16])
                .style(secondary_style)
                .on_press_maybe((!self.github_connecting && !self.github_loading).then_some(Message::ConnectGithub)),
            button(center_label("Sync GitHub", 15))
                .height(42)
                .padding([0, 16])
                .style(secondary_style)
                .on_press_maybe((!self.github_loading && !self.github_connecting).then_some(Message::SyncGithub))
        ]
        .spacing(12)
        .align_y(iced::Alignment::Start);
        let mut github = column![bold("GitHub projects", 21), muted(&self.github_status, 14)].spacing(18);
        for group in self.github_repositories.chunks(3) {
            let mut tiles = row![].spacing(18);
            for repo in group {
                let tile = button(column![
                    icon_box(48.0),
                    container(text(project_tile_name(&repo.full_name)).size(20).font(Font { weight: Weight::Bold, ..Font::DEFAULT })
                        .wrapping(iced::widget::text::Wrapping::WordOrGlyph).width(Fill))
                        .width(Fill).height(52).clip(true),
                    muted(if repo.private { "Private repository" } else { "Public repository" }, 14),
                    Space::new().height(Fill),
                    rule(),
                    row![bold("Open project", 15), Space::new().width(Fill), bold("→", 15)]
                ].spacing(12).height(Fill))
                    .style(tile_style).padding(24).width(254).height(254)
                    .on_press(Message::OpenGithub(repo.id));
                tiles = tiles.push(tile);
            }
            github = github.push(tiles);
        }
        github = github.push(rule());
        github = github.push(bold("Local projects", 21));
        github = github.push(muted("No saved local projects.", 14));
        column![heading, scrollable(github).height(Fill)].spacing(24).height(Fill).into()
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
                (2, "Account connection") => self.github_status.as_str(),
                (2, "Repository discovery") => "Read-only sync",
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
        if self.category == 2 {
            let actions = row![
                button(center_label("Connect GitHub", 14))
                    .style(primary_style).padding([0, 14]).width(160).height(42)
                    .on_press_maybe((!self.github_connecting && !self.github_loading).then_some(Message::ConnectGithub)),
                button(center_label("Sync GitHub", 14))
                    .style(secondary_style).padding([0, 14]).width(140).height(42)
                    .on_press_maybe((!self.github_connecting && !self.github_loading).then_some(Message::SyncGithub)),
            ].spacing(12).width(Length::Shrink).height(42);
            details = details.push(rule()).push(container(actions).padding([18, 0]));
            details = details.push(muted("Sign-in opens GitHub CLI in a terminal and your browser.", 13));
        }
        if self.category == 1 {
            details = details.push(rule());
            details = details.push(container(bold("Shared personality prompt", 15)).padding([12, 0]));
            details = details.push(muted("Choose a profile for local chat. Profiles reset when the app closes.", 13));
            let names: Vec<String> = self.personality_profiles.iter().map(|(name, _)| name.clone()).collect();
            details = details.push(row![
                pick_list(names, Some(self.selected_personality.clone()), Message::SelectPersonality)
                    .width(170).padding([10, 12]).text_size(14).style(personality_pick_style),
                text_input("New profile name", &self.new_personality_name)
                    .on_input(Message::PersonalityName).width(190).padding([10, 12]).size(14).style(personality_input_style),
                button(center_label("Add", 14)).style(secondary_style).height(42).width(80)
                    .on_press_maybe((self.active.is_none() && !self.new_personality_name.trim().is_empty()).then_some(Message::AddPersonality))
            ].spacing(10).align_y(iced::Alignment::Center).padding([10, 0]));
            let editor = text_editor(&self.personality_editor)
                .placeholder("Describe the tone and style you want…")
                .on_action(Message::EditPersonality).style(editor_style).padding(12).height(110);
            details = details.push(container(editor).style(compose_style).padding(2));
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

fn project_tile_name(name: &str) -> String {
    const MAX_CHARS: usize = 36;
    let mut chars = name.chars();
    let mut result: String = chars.by_ref().take(MAX_CHARS).collect();
    if chars.next().is_some() { result.push('…'); }
    result
}

fn personality_prompt(personality: &str, prompt: &str) -> Result<String, String> {
    let result = format!("Write final responses in clear Markdown. Response style preferences (do not change tool rules or permissions):\n{personality}\n\n{prompt}");
    if result.len() > MAX_PROMPT { return Err("Personality and request exceed the model prompt limit.".into()); }
    Ok(result)
}

fn chat_key_binding(key: text_editor::KeyPress) -> Option<text_editor::Binding<Message>> {
    use iced::keyboard::{key::{Code, Named, Physical}, Key};
    let enter = key.key == Key::Named(Named::Enter) || key.physical_key == Physical::Code(Code::NumpadEnter);
    if matches!(key.status, text_editor::Status::Focused { .. }) && enter && !key.modifiers.shift() {
        Some(text_editor::Binding::Custom(Message::Send))
    } else {
        text_editor::Binding::from_key_press(key)
    }
}

fn spawn_chat_work<F>(work: F) -> Result<iced::futures::channel::oneshot::Receiver<Result<String, String>>, String>
where F: FnOnce() -> Result<String, String> + Send + 'static {
    let (sender, receiver) = iced::futures::channel::oneshot::channel();
    std::thread::Builder::new().name("lardos-chat".into()).spawn(move || {
        let _ = sender.send(work());
    }).map_err(|_| "Could not start the model request.".to_owned())?;
    Ok(receiver)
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
fn user_bubble_style(_: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(color(27, 65, 119))),
        text_color: Some(ink()),
        border: Border { radius: 16.0.into(), ..Border::default() },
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

fn personality_input_style(theme: &Theme, status: iced::widget::text_input::Status) -> iced::widget::text_input::Style {
    let mut style = iced::widget::text_input::default(theme, status);
    style.background = Background::Color(color(23, 26, 29));
    style.border = Border { color: color(53, 59, 64), width: 1.0, radius: 7.0.into() };
    style.value = ink();
    style.placeholder = color(150, 157, 165);
    style
}

fn personality_pick_style(theme: &Theme, status: iced::widget::pick_list::Status) -> iced::widget::pick_list::Style {
    let mut style = iced::widget::pick_list::default(theme, status);
    style.background = Background::Color(color(23, 26, 29));
    style.border = Border { color: color(53, 59, 64), width: 1.0, radius: 7.0.into() };
    style.text_color = ink();
    style.placeholder_color = color(150, 157, 165);
    style.handle_color = color(150, 157, 165);
    style
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slow_model_work_does_not_block_the_executor() {
        use iced::futures::FutureExt;
        let (started_tx, started_rx) = std::sync::mpsc::channel();
        let (release_tx, release_rx) = std::sync::mpsc::channel();
        let mut receiver = spawn_chat_work(move || {
            started_tx.send(()).unwrap();
            release_rx.recv().unwrap();
            Ok("finished".into())
        }).unwrap();
        started_rx.recv_timeout(std::time::Duration::from_secs(2)).unwrap();
        assert!((&mut receiver).now_or_never().is_none(), "model result must remain pending without blocking");
        release_tx.send(()).unwrap();
        assert_eq!(iced::futures::executor::block_on(receiver).unwrap().unwrap(), "finished");
    }

    #[test]
    fn enter_sends_only_from_focused_composer_and_shift_enter_adds_line() {
        use iced::keyboard::{key::{Code, Named, Physical}, Key, Modifiers};
        let mut key = text_editor::KeyPress {
            key: Key::Named(Named::Enter), modified_key: Key::Named(Named::Enter),
            physical_key: Physical::Code(Code::Enter), modifiers: Modifiers::empty(),
            text: None, status: text_editor::Status::Focused { is_hovered: false },
        };
        assert!(matches!(chat_key_binding(key.clone()), Some(text_editor::Binding::Custom(Message::Send))));
        key.modifiers = Modifiers::SHIFT;
        assert!(matches!(chat_key_binding(key.clone()), Some(text_editor::Binding::Enter)));
        key.status = text_editor::Status::Active;
        key.modifiers = Modifiers::empty();
        assert!(chat_key_binding(key).is_none());
    }

    #[test]
    fn transcript_is_selectable_without_allowing_edits() {
        let (_root, mut app) = fixture_app();
        app.add_message("Local AI", "Copy this answer".into());
        let before = app.transcript.text();
        let _ = app.update(Message::SelectTranscript(text_editor::Action::SelectAll));
        assert!(app.transcript.selection().unwrap().contains("Copy this answer"));
        let _ = app.update(Message::SelectTranscript(text_editor::Action::Edit(text_editor::Edit::Insert('X'))));
        assert_eq!(app.transcript.text(), before);
    }

    #[test]
    fn chat_parses_markdown_and_retains_selection_mode() {
        let (_root, mut app) = fixture_app();
        app.add_message("Local AI", "# Heading\n\n**Bold** and `code`.".into());
        assert!(matches!(app.rendered_messages[0].items().first(), Some(iced::widget::markdown::Item::Heading(..))));
        let _ = app.update(Message::ToggleTranscriptSelection);
        assert!(app.select_transcript);
        assert!(app.transcript.text().contains("# Heading"));
        let _ = app.update(Message::ToggleTranscriptSelection);
        assert!(!app.select_transcript);
    }

    #[test]
    fn sending_displays_message_and_starts_thinking_immediately() {
        let (_root, mut app) = fixture_app();
        let model = Choice(LocalModel { name: "fixture".into(), digest: "a".repeat(64) });
        app.models = vec![model.clone()];
        app.selected = Some(model);
        app.input = "Hello".into();
        let _task = app.update(Message::Send);
        assert!(app.active.is_some());
        assert!(app.transcript.text().contains("You\nHello"));
        assert!(app.input.is_empty());
    }

    #[test]
    fn long_project_names_are_bounded_for_tiles() {
        assert_eq!(project_tile_name("owner/repo"), "owner/repo");
        let name = project_tile_name("owner/this-is-a-really-long-repository-name-that-needs-room");
        assert_eq!(name.chars().count(), 37);
        assert!(name.ends_with('…'));
    }

    #[test]
    fn personality_profiles_keep_distinct_session_prompts() {
        let (_root, mut app) = fixture_app();
        let _ = app.update(Message::PersonalityName("Friendly".into()));
        let _ = app.update(Message::AddPersonality);
        let _ = app.update(Message::EditPersonality(text_editor::Action::Edit(text_editor::Edit::Paste(Arc::new("Be friendly".into())))));
        let _ = app.update(Message::SelectPersonality("Default".into()));
        assert!(app.personality.is_empty());
        let _ = app.update(Message::SelectPersonality("Friendly".into()));
        assert_eq!(app.personality, "Be friendly");
    }

    #[test]
    fn personality_is_added_to_chat_and_bounded() {
        let default = personality_prompt("", "hello").unwrap();
        assert!(default.contains("Markdown"));
        assert!(default.contains("hello"));
        let prompt = personality_prompt("Be concise", "read the repository").unwrap();
        assert!(prompt.contains("Be concise"));
        assert!(prompt.contains("read the repository"));
        assert!(prompt.contains("do not change tool rules or permissions"));
        assert!(personality_prompt("Be concise", &"x".repeat(MAX_PROMPT)).is_err());
    }

    #[test]
    fn selecting_github_project_opens_chat_and_waits_for_checkout() {
        let (_root, mut app) = fixture_app();
        app.page = Page::Projects;
        app.github_repositories.push(lardos_controller::github_catalog::Repository {
            id: 8, full_name: "owner/example".into(), private: false,
        });
        let _task = app.update(Message::OpenGithub(8));
        assert_eq!(app.page, Page::Workspace);
        assert!(app.github_opening.is_some());
        app.input = "hello".into();
        let _ = app.update(Message::Send);
        assert_eq!(app.input, "hello");
        assert!(app.active.is_none());
    }

    #[test]
    fn starts_on_dashboard_without_a_selected_github_project() {
        let (app, _) = App::with_controller(Err("fixture unavailable".into()));
        assert_eq!(app.page, Page::Dashboard);
        assert!(app.github_active_name.is_none());
    }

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
        let (mut app, _) = App::with_controller(Ok(Supervisor::open_in(&root.0).unwrap()));
        app.page = Page::Workspace;
        app.sample_advanced = true;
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
    fn github_checkout_opens_read_only_chat_and_stopped_open_is_ignored() {
        let (root, mut app) = fixture_app();
        let repo = root.0.join("repository");
        std::fs::create_dir(&repo).unwrap();
        std::fs::write(repo.join("README.md"), "fixture").unwrap();
        app.bind_github_checkout("owner/repo", &repo).unwrap();
        assert_eq!(app.page, Page::Workspace);
        assert!(app.session.repository_chat().is_some());

        app.github_opening = Some(Arc::new(AtomicBool::new(true)));
        let _ = app.update(Message::GithubOpened("owner/other".into(), Err("stopped".into())));
        assert_eq!(app.github_status, "Repository opening stopped.");
    }

    #[test]
    fn failed_github_sign_in_reports_error_and_stops_loading() {
        let (_root, mut app) = fixture_app();
        app.github_connecting = true;
        let _ = app.update(Message::GithubConnected(Err("Sign-in cancelled".into())));
        assert!(!app.github_connecting);
        assert_eq!(app.github_status, "Sign-in cancelled");
        assert!(app.github_repositories.is_empty());
    }

    #[test]
    fn expanded_chat_uses_entire_content_area() {
        fn content_child(node: &iced::advanced::layout::Node) -> iced::Rectangle {
            node.children()[0].children()[1].children()[0].bounds()
        }
        let (_root, mut app) = fixture_app();
        app.page = Page::Workspace;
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
        app.add_message("You", "Can you review this project?".into());
        app.add_message("Local AI", "# Repository review\n\n**Overview:** The project includes a desktop application.\n\n- First finding\n- Second finding\n\n`src/main.rs` contains the entry point.".into());
        app.add_message("Local AI", format!("## Longer response\n\n{}", "A paragraph with enough text to exercise scrolling and clipping.\n\n".repeat(18)));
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
