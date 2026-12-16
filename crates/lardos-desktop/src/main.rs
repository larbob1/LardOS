//! Native Revision 7 development window. Model output is displayed as inert text.
#![forbid(unsafe_code)]

use iced::{
    widget::{button, column, container, pick_list, row, scrollable, text, text_input, Space},
    Background, Border, Color, Element, Fill, Task, Theme,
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
    let smoke = std::env::args().skip(1).any(|arg| arg == "--smoke-test");
    let boot = if smoke { App::boot_smoke } else { App::boot };
    iced::application(boot, App::update, App::view)
        .title("LardOS")
        .theme(|_: &App| Theme::Dark)
        .subscription(|_: &App| {
            iced::keyboard::listen().filter_map(|event| match event {
                iced::keyboard::Event::KeyPressed {
                    key: iced::keyboard::Key::Named(iced::keyboard::key::Named::Escape),
                    ..
                } => Some(Message::RestoreLayout),
                _ => None,
            })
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
    ModelsLoaded(Result<Vec<Choice>, String>),
    Select(Choice),
    Input(String),
    Send,
    Finished(Result<String, String>),
    Stop,
    SettingsCategory(usize),
    ToggleFocus,
    RestoreLayout,
}

struct App {
    page: Page,
    models: Vec<Choice>,
    selected: Option<Choice>,
    input: String,
    messages: Vec<(String, String)>,
    active: Option<Arc<AtomicBool>>,
    stopped: bool,
    loading: bool,
    category: usize,
    smoke: bool,
    focus: bool,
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
        let app = Self {
            page: Page::Workspace,
            models: Vec::new(),
            selected: None,
            input: String::new(),
            messages: Vec::new(),
            active: None,
            stopped: false,
            loading: true,
            category: 0,
            smoke: false,
            focus: false,
        };
        let task = Task::perform(
            async {
                local_model::list()
                    .map(|models| models.into_iter().map(Choice).collect())
                    .map_err(|error| error.to_string())
            },
            Message::ModelsLoaded,
        );
        (app, task)
    }

    fn boot_smoke() -> (Self, Task<Message>) {
        let (mut app, task) = Self::boot();
        app.smoke = true;
        (app, task)
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Navigate(page) => {
                self.page = page;
                if page != Page::Workspace {
                    self.focus = false;
                }
            }
            Message::ToggleFocus => self.focus = !self.focus,
            Message::RestoreLayout => self.focus = false,
            Message::SettingsCategory(category) => self.category = category.min(SETTINGS.len() - 1),
            Message::ModelsLoaded(result) => {
                self.loading = false;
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
            Message::Select(model) if !self.stopped && self.active.is_none() => {
                if self.models.contains(&model) {
                    self.selected = Some(model);
                }
            }
            Message::Select(_) => {}
            Message::Input(value) if value.len() <= MAX_PROMPT => self.input = value,
            Message::Input(_) => {}
            Message::Send => {
                if self.stopped || self.active.is_some() || self.input.trim().is_empty() {
                    return Task::none();
                }
                let Some(model) = self.selected.clone() else {
                    return Task::none();
                };
                if !self.models.contains(&model) {
                    return Task::none();
                }
                let prompt = std::mem::take(&mut self.input);
                self.messages.push(("You".into(), prompt.clone()));
                let cancel = Arc::new(AtomicBool::new(false));
                self.active = Some(Arc::clone(&cancel));
                return Task::batch([
                    Task::perform(
                        async move {
                            local_model::generate_cancellable(&model.0, &prompt, &cancel)
                                .map_err(|error| error.to_string())
                        },
                        Message::Finished,
                    ),
                    iced::widget::operation::snap_to_end("chat-history"),
                ]);
            }
            Message::Finished(result) => {
                self.active = None;
                if self.smoke {
                    let passed = matches!(&result, Ok(text) if text.trim() == "READY");
                    println!(
                        "native_inference_smoke={}",
                        if passed { "passed" } else { "failed" }
                    );
                }
                if !self.stopped {
                    match result {
                        Ok(response) => self.messages.push(("Local AI".into(), response)),
                        Err(error) => self.messages.push(("LardOS".into(), error)),
                    }
                }
                return iced::widget::operation::snap_to_end("chat-history");
            }
            Message::Stop => {
                self.stopped = true;
                if let Some(cancel) = &self.active {
                    cancel.store(true, Ordering::Release);
                }
                self.messages.push((
                    "LardOS".into(),
                    "Stopped. Restart the application to continue.".into(),
                ));
            }
        }
        Task::none()
    }

    fn view(&self) -> Element<'_, Message> {
        let top = row![
            button(text("◆  LardOS").size(22))
                .style(button::text)
                .on_press(Message::Navigate(Page::Dashboard)),
            Space::new().width(Fill),
            text(if self.stopped {
                "Stopped"
            } else {
                "Development"
            })
            .size(13),
        ]
        .align_y(iced::Alignment::Center);
        let content = match self.page {
            Page::Workspace => self.workspace(),
            Page::Dashboard => self.dashboard(),
            Page::Projects => self.projects(),
            Page::Settings => self.settings(),
        };
        let footer = row![
            button("Dashboard")
                .style(secondary_style)
                .on_press(Message::Navigate(Page::Dashboard)),
            button("Projects")
                .style(secondary_style)
                .on_press(Message::Navigate(Page::Projects)),
            button("Workspace")
                .style(secondary_style)
                .on_press(Message::Navigate(Page::Workspace)),
            button("Settings")
                .style(secondary_style)
                .on_press(Message::Navigate(Page::Settings)),
            Space::new().width(Fill),
            button("■  Stop All")
                .style(stop_style)
                .on_press(Message::Stop),
        ]
        .spacing(8)
        .align_y(iced::Alignment::Center);
        container(column![top, content, footer].spacing(18))
            .padding(24)
            .width(Fill)
            .height(Fill)
            .style(background)
            .into()
    }

    fn workspace(&self) -> Element<'_, Message> {
        let heading = row![
            column![
                text("LardOS").size(30),
                text("Local model workspace").size(14)
            ]
            .spacing(2),
            Space::new().width(Fill),
            button("Projects")
                .style(secondary_style)
                .on_press(Message::Navigate(Page::Projects)),
        ]
        .align_y(iced::Alignment::Center);
        let mut progress = column![
            text("Project progress").size(18),
            text("Progress not measured").size(13)
        ]
        .spacing(12);
        for _ in 0..7 {
            progress = progress.push(container(Space::new()).width(Fill).height(6).style(track));
        }
        let left = panel(progress).width(210).height(Fill);
        let model = pick_list(&self.models[..], self.selected.clone(), Message::Select)
            .placeholder(if self.loading {
                "Loading models…"
            } else {
                "Select local model"
            });
        let chat_header = row![
            column![
                text("Local AI lead").size(17),
                text("LardOS project conversation").size(12)
            ]
            .spacing(2),
            Space::new().width(Fill),
            model,
            button(if self.focus {
                "Restore layout"
            } else {
                "Expand chat"
            })
            .style(secondary_style)
            .on_press(Message::ToggleFocus),
        ]
        .spacing(8)
        .align_y(iced::Alignment::Center);
        let mut history = column![].spacing(16);
        if self.messages.is_empty() {
            history = history.push(
                text(if self.loading {
                    "Checking local models…"
                } else if self.models.is_empty() {
                    "No local models available"
                } else {
                    "Start a conversation"
                })
                .size(20),
            );
        }
        for (speaker, body) in &self.messages {
            history = history.push(column![text(speaker).size(15), text(body).size(15)].spacing(5));
        }
        let conversation = scrollable(history)
            .id("chat-history")
            .width(Fill)
            .height(Fill);
        let can_send = !self.stopped
            && self.active.is_none()
            && self.selected.is_some()
            && !self.input.trim().is_empty();
        let input = text_input("Message LardOS…", &self.input)
            .on_input_maybe(if !self.stopped && self.active.is_none() {
                Some(Message::Input)
            } else {
                None
            })
            .on_submit_maybe(if can_send { Some(Message::Send) } else { None })
            .padding(12);
        let send = button("Send ↑")
            .style(primary_style)
            .on_press_maybe(if can_send { Some(Message::Send) } else { None });
        let composer = row![input, send]
            .spacing(8)
            .align_y(iced::Alignment::Center);
        let chat = panel(
            column![chat_header, conversation, composer]
                .spacing(14)
                .height(Fill),
        )
        .width(Fill)
        .height(Fill);
        if self.focus {
            return chat.into();
        }
        let right = column![
            panel(
                column![
                    text("Approvals & blockers").size(16),
                    text("No connected approvals").size(13)
                ]
                .spacing(10)
            )
            .width(Fill),
            panel(
                column![
                    text("Tasks & activity").size(16),
                    text("No connected task activity").size(13)
                ]
                .spacing(10)
            )
            .width(Fill)
            .height(Fill),
        ]
        .spacing(12)
        .width(235);
        column![heading, row![left, chat, right].spacing(12).height(Fill)]
            .spacing(18)
            .height(Fill)
            .into()
    }

    fn dashboard(&self) -> Element<'_, Message> {
        column![
            text("Dashboard").size(34),
            panel(
                column![
                    text("Local model workspace").size(22),
                    text(if self.stopped {
                        "Stopped"
                    } else {
                        "Development session"
                    }),
                    button("Open workspace")
                        .style(primary_style)
                        .on_press(Message::Navigate(Page::Workspace)),
                ]
                .spacing(12)
            ),
        ]
        .spacing(18)
        .height(Fill)
        .into()
    }

    fn projects(&self) -> Element<'_, Message> {
        column![
            text("Projects").size(34),
            text("Select a workspace to open its chat."),
            button(column![text("LardOS").size(24), text("Open workspace")].spacing(8))
                .style(secondary_style)
                .padding(24)
                .width(220)
                .height(160)
                .on_press(Message::Navigate(Page::Workspace)),
        ]
        .spacing(18)
        .height(Fill)
        .into()
    }

    fn settings(&self) -> Element<'_, Message> {
        let mut categories = column![].spacing(4);
        for (index, category) in SETTINGS.iter().enumerate() {
            categories = categories.push(
                button(text(*category))
                    .style(secondary_style)
                    .width(Fill)
                    .on_press(Message::SettingsCategory(index)),
            );
        }
        let detail = if self.category == 1 {
            format!(
                "Inference runtime  ·  Ollama on 127.0.0.1:11434\nSelected model  ·  {}",
                self.selected
                    .as_ref()
                    .map(ToString::to_string)
                    .unwrap_or_else(|| "None".into())
            )
        } else {
            "Configuration is not connected in this development build.".into()
        };
        column![
            text("Settings").size(34),
            row![
                panel(categories).width(230),
                panel(column![text(SETTINGS[self.category]).size(22), text(detail)].spacing(14))
                    .width(Fill)
            ]
            .spacing(14)
            .height(Fill),
        ]
        .spacing(18)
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

fn color(r: u8, g: u8, b: u8) -> Color {
    Color::from_rgb8(r, g, b)
}

fn background(_: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(color(8, 9, 10))),
        ..Default::default()
    }
}

fn track(_: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(color(36, 40, 43))),
        ..Default::default()
    }
}

fn panel<'a>(content: impl Into<Element<'a, Message>>) -> iced::widget::Container<'a, Message> {
    container(content).padding(16).style(|_| container::Style {
        background: Some(Background::Color(color(16, 18, 20))),
        border: Border {
            color: color(40, 44, 48),
            width: 1.0,
            radius: 10.0.into(),
        },
        ..Default::default()
    })
}

fn secondary_style(theme: &Theme, status: button::Status) -> button::Style {
    let mut style = button::secondary(theme, status);
    style.background = Some(Background::Color(
        if matches!(status, button::Status::Hovered | button::Status::Pressed) {
            color(41, 45, 49)
        } else {
            color(27, 30, 33)
        },
    ));
    style.text_color = color(232, 233, 235);
    style.border = Border {
        color: color(54, 59, 64),
        width: 1.0,
        radius: 7.0.into(),
    };
    style
}

fn primary_style(theme: &Theme, status: button::Status) -> button::Style {
    let mut style = button::primary(theme, status);
    style.background = Some(Background::Color(if status == button::Status::Disabled {
        color(54, 59, 64)
    } else if status == button::Status::Hovered {
        color(233, 235, 237)
    } else {
        color(217, 220, 223)
    }));
    style.text_color = if status == button::Status::Disabled {
        color(150, 157, 165)
    } else {
        color(17, 19, 21)
    };
    style.border = Border {
        color: color(90, 95, 100),
        width: 1.0,
        radius: 7.0.into(),
    };
    style
}

fn stop_style(theme: &Theme, status: button::Status) -> button::Style {
    let mut style = button::danger(theme, status);
    style.background = Some(Background::Color(color(185, 31, 46)));
    style.text_color = color(240, 233, 233);
    style
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stop_blocks_submission_and_discards_late_results() {
        let (mut app, _) = App::boot();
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
        assert!(app.stopped);
        assert!(app.messages.iter().all(|(_, body)| body != "late"));
        assert!(app.active.is_none());
    }
}
