//! Local patch: Terax-style notifications. Collects bells from terminals you
//! are not looking at (Claude Code and other agents ring the terminal bell
//! when they finish or need input) so the title bar can list them and jump
//! back to the right terminal.

use std::time::Duration;

use gpui::{
    AnyWindowHandle, App, AppContext as _, Context, Entity, Focusable as _, Global, Render,
    SharedString, Size, WeakEntity, Window, WindowBackgroundAppearance, WindowBounds,
    WindowDecorations, WindowKind, WindowOptions, point, px,
};
use ui::prelude::*;
use util::ResultExt as _;
use workspace::{Pane, Workspace};

use crate::{TerminalView, terminal_panel::TerminalPanel};

pub struct BellEntry {
    pub terminal: WeakEntity<TerminalView>,
    pub title: SharedString,
    /// What happened, for example "needs your input" or "finished".
    pub message: SharedString,
}

#[derive(Default)]
pub struct BellCenter {
    entries: Vec<BellEntry>,
    popups: Vec<(WeakEntity<TerminalView>, AnyWindowHandle)>,
}

struct GlobalBellCenter(Entity<BellCenter>);

impl Global for GlobalBellCenter {}

impl BellCenter {
    pub fn global(cx: &mut App) -> Entity<BellCenter> {
        if let Some(global) = cx.try_global::<GlobalBellCenter>() {
            return global.0.clone();
        }
        let center = cx.new(|_| BellCenter::default());
        cx.set_global(GlobalBellCenter(center.clone()));
        center
    }

    /// Newest first. Terminals that were closed are skipped.
    pub fn entries(&self) -> impl Iterator<Item = &BellEntry> {
        self.entries
            .iter()
            .filter(|entry| entry.terminal.upgrade().is_some())
    }

    pub fn count(&self) -> usize {
        self.entries().count()
    }

    pub fn clear_all(&mut self, cx: &mut Context<Self>) {
        self.entries.clear();
        cx.notify();
    }

    /// A plain terminal bell. Does not replace a more specific notification
    /// that is already listed for the same terminal.
    pub(crate) fn ring(terminal: WeakEntity<TerminalView>, title: SharedString, cx: &mut App) {
        let center = Self::global(cx);
        center.update(cx, |center, cx| {
            center
                .entries
                .retain(|entry| entry.terminal.upgrade().is_some());
            if center
                .entries
                .iter()
                .any(|entry| entry.terminal == terminal)
            {
                return;
            }
            center.entries.insert(
                0,
                BellEntry {
                    terminal,
                    title,
                    message: "rang the bell".into(),
                },
            );
            cx.notify();
        });
    }

    /// A desktop notification (OSC 777 / OSC 9). Terax's Claude Code hooks
    /// send `working`, `attention` and `finished`; pi sends `pi;finished`.
    pub(crate) fn notify(
        terminal: WeakEntity<TerminalView>,
        terminal_title: SharedString,
        title: Option<String>,
        body: String,
        looking: bool,
        zed_window: AnyWindowHandle,
        window_active: bool,
        cx: &mut App,
    ) {
        let (agent_from_body, state) = match body.rsplit_once(';') {
            Some((agent, state)) if matches!(state, "working" | "attention" | "finished") => {
                (Some(agent.trim().to_owned()), state.to_owned())
            }
            _ => (None, body.clone()),
        };
        let (message, sound): (SharedString, &str) = match state.as_str() {
            "working" => {
                Self::clear(&terminal, cx);
                return;
            }
            "attention" => ("needs your input".into(), "Ping"),
            "finished" => ("finished".into(), "Glass"),
            "" => (title.unwrap_or_default().into(), "Glass"),
            other => (other.to_owned().into(), "Glass"),
        };
        if looking {
            return;
        }

        let center = Self::global(cx);
        center.update(cx, |center, cx| {
            center
                .entries
                .retain(|entry| entry.terminal != terminal && entry.terminal.upgrade().is_some());
            center.entries.insert(
                0,
                BellEntry {
                    terminal: terminal.clone(),
                    title: terminal_title.clone(),
                    message: message.clone(),
                },
            );
            cx.notify();
        });

        play_sound(sound);
        if !window_active {
            let (project, process) = match terminal_title.split_once(" — ") {
                Some((project, process)) => (project.to_owned(), process.to_owned()),
                None => (terminal_title.to_string(), String::new()),
            };
            let agent = agent_display_name(agent_from_body.as_deref(), &process);
            show_popup(terminal, zed_window, agent, project, message, cx);
        }
    }

    pub(crate) fn clear(terminal: &WeakEntity<TerminalView>, cx: &mut App) {
        let Some(center) = cx
            .try_global::<GlobalBellCenter>()
            .map(|global| global.0.clone())
        else {
            return;
        };
        let popups = center.update(cx, |center, cx| {
            let before = center.entries.len();
            center.entries.retain(|entry| &entry.terminal != terminal);
            if center.entries.len() != before {
                cx.notify();
            }
            center.take_popups(terminal)
        });
        close_popups(popups, cx);
    }

    fn take_popups(&mut self, terminal: &WeakEntity<TerminalView>) -> Vec<AnyWindowHandle> {
        let mut taken = Vec::new();
        self.popups.retain(|(popup_terminal, window)| {
            if popup_terminal == terminal {
                taken.push(*window);
                false
            } else {
                true
            }
        });
        taken
    }
}

/// Brings a terminal into view and focuses it, whether it is a tab in the
/// center or lives in the terminal panel.
pub fn reveal_terminal(
    terminal: Entity<TerminalView>,
    workspace: &mut Workspace,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    if !workspace.activate_item(&terminal, true, true, window, cx) {
        let Some(panel) = workspace.panel::<TerminalPanel>(cx) else {
            return;
        };
        workspace.open_panel::<TerminalPanel>(window, cx);
        let panes: Vec<Entity<Pane>> = panel.read(cx).panes().into_iter().cloned().collect();
        for pane in panes {
            if let Some(index) = pane.read(cx).index_for_item(&terminal) {
                pane.update(cx, |pane, cx| {
                    pane.activate_item(index, true, true, window, cx)
                });
                break;
            }
        }
    }
    window.focus(&terminal.focus_handle(cx), cx);
    BellCenter::clear(&terminal.downgrade(), cx);
}

/// Plays one of the macOS system sounds in /System/Library/Sounds.
fn play_sound(name: &str) {
    #[cfg(target_os = "macos")]
    {
        let path = format!("/System/Library/Sounds/{name}.aiff");
        util::command::new_command("afplay")
            .arg(path)
            .spawn()
            .log_err();
    }
    #[cfg(not(target_os = "macos"))]
    let _ = name;
}

fn agent_display_name(agent_from_body: Option<&str>, process: &str) -> SharedString {
    let program = agent_from_body
        .filter(|agent| !agent.is_empty())
        .or_else(|| process.split_whitespace().next())
        .unwrap_or_default();
    match program {
        "claude" => "Claude".into(),
        "codex" => "Codex".into(),
        // Launchers and shells say nothing about what ran in the terminal.
        "" | "env" | "node" | "sh" | "zsh" | "bash" | "fish" => "Terminal".into(),
        other => other.to_owned().into(),
    }
}

fn close_popups(popups: Vec<AnyWindowHandle>, cx: &mut App) {
    // Popups close themselves after POPUP_LIFETIME but stay in the list, so
    // skip the ones that are gone instead of logging "window not found".
    let open_windows = cx.windows();
    for popup in popups
        .into_iter()
        .filter(|popup| open_windows.contains(popup))
    {
        popup
            .update(cx, |_, window, _| window.remove_window())
            .log_err();
    }
}

const POPUP_LIFETIME: Duration = Duration::from_secs(8);

/// A Zed-styled popup in the top-right corner of the main display, like the
/// one for incoming calls, used while Zed is in the background.
fn show_popup(
    terminal: WeakEntity<TerminalView>,
    zed_window: AnyWindowHandle,
    agent: SharedString,
    project: String,
    message: SharedString,
    cx: &mut App,
) {
    let Some(screen) = cx.primary_display() else {
        return;
    };
    let size = Size {
        width: px(380.),
        height: px(72.),
    };
    let margin_right = px(16.);
    // Below the menu bar, where macOS puts its own banners.
    let margin_top = px(48.);
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(gpui::Bounds {
            origin: screen.bounds().top_right() - point(size.width + margin_right, -margin_top),
            size,
        })),
        titlebar: None,
        focus: false,
        show: true,
        kind: WindowKind::PopUp,
        is_movable: false,
        display_id: Some(screen.id()),
        window_background: WindowBackgroundAppearance::Transparent,
        window_decorations: Some(WindowDecorations::Client),
        ..Default::default()
    };

    let center = BellCenter::global(cx);
    let previous = center.update(cx, |center, _| center.take_popups(&terminal));
    close_popups(previous, cx);

    let icon = if agent.as_ref() == "Claude" {
        IconName::AiClaude
    } else {
        IconName::Terminal
    };
    let headline: SharedString = format!("{agent} {message}").into();
    let popup_terminal = terminal.clone();
    let Some(popup) = cx
        .open_window(options, |window, cx| {
            cx.new(|cx| {
                cx.spawn_in(window, async move |_, cx| {
                    cx.background_executor().timer(POPUP_LIFETIME).await;
                    // Fails only when clear() already closed the popup.
                    cx.update(|window, _| window.remove_window()).ok();
                })
                .detach();
                AgentNotification {
                    terminal: popup_terminal,
                    zed_window,
                    icon,
                    headline,
                    project: project.into(),
                }
            })
        })
        .log_err()
    else {
        return;
    };
    center.update(cx, |center, _| center.popups.push((terminal, popup.into())));
}

struct AgentNotification {
    terminal: WeakEntity<TerminalView>,
    zed_window: AnyWindowHandle,
    icon: IconName,
    headline: SharedString,
    project: SharedString,
}

impl AgentNotification {
    fn show(&mut self, cx: &mut App) {
        let Some(terminal) = self.terminal.upgrade() else {
            return;
        };
        let workspace = terminal.read(cx).workspace.clone();
        cx.activate(true);
        self.zed_window
            .update(cx, |_, window, cx| {
                window.activate_window();
                workspace
                    .update(cx, |workspace, cx| {
                        reveal_terminal(terminal, workspace, window, cx)
                    })
                    .log_err();
            })
            .log_err();
    }
}

impl Render for AgentNotification {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ui_font = theme_settings::setup_ui_font(window, cx);
        div().size_full().font(ui_font).child(
            h_flex()
                .p_2()
                .size_full()
                .text_ui(cx)
                .justify_between()
                .overflow_hidden()
                .elevation_3(cx)
                .gap_2()
                .child(
                    h_flex()
                        .min_w_0()
                        .gap_3()
                        .pl_1()
                        .child(
                            Icon::new(self.icon)
                                .size(IconSize::Custom(rems(1.75)))
                                .color(Color::Accent),
                        )
                        .child(
                            v_flex()
                                .min_w_0()
                                .truncate()
                                .child(Label::new(self.headline.clone()))
                                .child(
                                    Label::new(self.project.clone())
                                        .size(LabelSize::Small)
                                        .color(Color::Muted),
                                ),
                        ),
                )
                .child(
                    v_flex()
                        .items_center()
                        .child(Button::new("show", "Show").on_click(cx.listener(
                            |this, _event, window, cx| {
                                this.show(cx);
                                window.remove_window();
                            },
                        )))
                        .child(
                            Button::new("dismiss", "Dismiss").on_click(
                                cx.listener(|_, _event, window, _| window.remove_window()),
                            ),
                        ),
                ),
        )
    }
}
