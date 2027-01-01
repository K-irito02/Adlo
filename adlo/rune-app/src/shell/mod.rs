//! The Adlo skeleton shell: titlebar, leftbar, center and right panel, plus
//! overlay hosts for the first-run wizard and toasts.

pub mod center;
pub mod leftbar;
pub mod right_panel;
pub mod titlebar;

use rune::{El, col, el, row};

use crate::app::state::{AppState, ConnectionState, Screen, ToastKind};
use crate::app::update::{Action, dispatch};
use crate::design::theme::{AdloTokens, CENTER_MIN, LEFT_WIDTH, RIGHT_MAX, RIGHT_MIN, RIGHT_WIDTH};
use crate::features::changes;
use crate::features::clipboard;
use crate::features::environment::view::wizard;
use crate::kit::widgets::txt;

/// Root shell view, using the legacy slot-2 docked/overlay geometry.
pub fn view(state: &AppState, tokens: AdloTokens, width: f32, height: f32, maximized: bool) -> El {
    let root_key = if state.screen == Screen::Base {
        "base-root"
    } else {
        "shell-root"
    };
    let left_width = if state.shell.left_collapsed {
        0.0
    } else {
        state
            .shell
            .left_width
            .clamp(crate::design::LEFT_MIN, crate::design::LEFT_MAX)
    };
    let right_max = RIGHT_MIN.max(width - left_width);
    let overlay_threshold = RIGHT_MIN.max(right_max - CENTER_MIN);
    let overlay_expanded = !state.shell.right_collapsed && state.shell.right_maximized;
    let overlay_partial = !state.shell.right_collapsed
        && !overlay_expanded
        && state.shell.right_width >= overlay_threshold;
    let overlay_active = overlay_expanded || overlay_partial;
    let panel_width = if overlay_expanded {
        right_max
    } else {
        state
            .shell
            .right_width
            .clamp(RIGHT_MIN, RIGHT_MAX)
            .min(right_max)
    };
    let panel_left = (width - panel_width).max(0.0);

    let mut body = row()
        .key("shell-body")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .shrink()
        .fill(tokens.bg);
    if !state.shell.left_collapsed {
        body = body.child(
            leftbar::view(state, tokens).on_press_within(|s: &mut AppState| {
                dispatch(s, Action::TerminalClearNavigatorActiveWorkspace);
            }),
        );
    }
    body = body.child(
        center::view(state, tokens).on_press_within(|s: &mut AppState| {
            dispatch(s, Action::TerminalClearNavigatorActiveWorkspace);
        }),
    );
    if !state.shell.right_collapsed {
        if !overlay_active {
            body = body.child(el().key("rightpanel-dock-spacer").w(panel_width).h_full());
        }
        body = body.child(right_panel::view(
            state,
            tokens,
            panel_width,
            Some(panel_left),
        ));
    }

    let mut root = col()
        .key(root_key)
        .w_full()
        .h_full()
        .fill(tokens.bg)
        .child(
            titlebar::view(state, tokens, width, maximized).on_press_within(|s: &mut AppState| {
                dispatch(s, Action::TerminalClearNavigatorActiveWorkspace);
            }),
        )
        .child(body);
    if !state.toasts.is_empty() {
        root = root.child(toasts_overlay(state, tokens, width));
    }
    if let Some(menu) = titlebar::menu_overlay(state, tokens, width, height) {
        root = root.child(menu);
    }
    if let Some(panel) = titlebar::notifications_overlay(state, tokens, width, height) {
        root = root.child(panel);
    }
    if state.environment.wizard_visible && state.screen != Screen::Gallery {
        root = root.child(wizard::overlay(state, tokens, width, height));
    }
    if let Some(viewer) = clipboard::view::viewer_overlay(state, tokens, width, height) {
        root = root.child(viewer);
    }
    if let Some(dialog) = changes::view::overlay(state, tokens, width, height) {
        root = root.child(dialog);
    }
    if let Some(dialog) = crate::features::files::view::remove_overlay(state, tokens, width, height)
    {
        root = root.child(dialog);
    }
    if let Some(dialog) = crate::features::browser::view::overlay(state, tokens, width, height) {
        root = root.child(dialog);
    }
    if let Some(dialog) =
        crate::features::browser::landing_view::overlay(state, tokens, width, height)
    {
        root = root.child(dialog);
    }
    if let Some(dialog) =
        crate::features::browser::downloads_view::overlay(state, tokens, width, height)
    {
        root = root.child(dialog);
    }
    if let Some(dialog) = crate::features::dsh::view::overlay(state, tokens, width, height) {
        root = root.child(dialog);
    }
    root = root.on_key_preview(
        |s: &mut AppState, event: &rune::KeyEvent, tx: &mut rune::Tx| {
            use crate::features::settings::shortcuts as setting_shortcuts;
            // Settings shortcut key capture owns every key until it resolves.
            if s.settings_ui.shortcut_capture.is_some() {
                if event.key == rune::Key::Escape {
                    dispatch(s, Action::SettingsShortcutCaptureCancel);
                } else if matches!(&event.key, rune::Key::Backspace | rune::Key::Delete)
                    && event.mods.is_empty()
                {
                    dispatch(s, Action::SettingsShortcutCaptureKey("none".into()));
                } else if matches!(&event.key, rune::Key::Modifier { .. }) {
                    if let Some(preview) = setting_shortcuts::modifier_preview(event.mods) {
                        dispatch(s, Action::SettingsShortcutCapturePreview(preview));
                    }
                } else if let Some(raw) = setting_shortcuts::event_to_keybind(event) {
                    dispatch(s, Action::SettingsShortcutCaptureKey(raw));
                }
                return true;
            }
            // Settings search result navigation while the query is non-empty.
            if s.settings_search_open && !s.settings_search.text.trim().is_empty() {
                match &event.key {
                    rune::Key::Down => {
                        dispatch(s, Action::SettingsSearchIndexStep(1));
                        return true;
                    }
                    rune::Key::Up => {
                        dispatch(s, Action::SettingsSearchIndexStep(-1));
                        return true;
                    }
                    rune::Key::Enter => {
                        dispatch(s, Action::SettingsSearchActivateSelected);
                        return true;
                    }
                    rune::Key::Escape => {
                        dispatch(s, Action::SettingsSearchToggle);
                        return true;
                    }
                    _ => {}
                }
            }
            // Real keybind dispatch (terminal search/split, tool switching,
            // settings open, file commands, workspace dialogs...).
            let focused = tx.focused().map(str::to_owned);
            let text_focused = tx.text_focused();
            let browser_page_focused = s.browser.page_focus_tab.is_some()
                && focused
                    .as_deref()
                    .is_some_and(|key| key.ends_with("-frame"));
            if !browser_page_focused
                && let Some(command) =
                    setting_shortcuts::command_for_event(s, event, focused.as_deref(), text_focused)
            {
                let id = command.id;
                return setting_shortcuts::dispatch_command(s, id, tx);
            }
            false
        },
    );
    root = root.on_key(
        |s: &mut AppState, event: &rune::KeyEvent, tx: &mut rune::Tx| {
            let terminal_host = crate::features::terminal::view::active_host(s);
            if event.key == rune::Key::Escape && s.dsh.port_occupant.is_some() {
                dispatch(s, Action::DshPortConflictCancel);
                true
            } else if event.key == rune::Key::Escape
                && s.dsh.restart_confirm_open
                && !s.dsh.restarting
            {
                dispatch(s, Action::DshRestartCancel);
                true
            } else if event.key == rune::Key::Escape && s.settings_ui.about_dialog.is_some() {
                dispatch(s, Action::SettingsAboutDialogClose);
                true
            } else if event.key == rune::Key::Escape && s.settings_ui.reset_group_pending.is_some()
            {
                dispatch(s, Action::SettingsResetGroupCancelled);
                true
            } else if event.key == rune::Key::Escape && s.settings_ui.reset_all_open {
                dispatch(s, Action::SettingsResetAllClose);
                true
            } else if event.key == rune::Key::Escape && s.settings_search_open {
                dispatch(s, Action::SettingsSearchToggle);
                true
            } else if event.key == rune::Key::Escape && s.files.workspace_remove_confirm.is_some() {
                dispatch(s, Action::WorkspaceRemoveCancelled);
                true
            } else if event.key == rune::Key::Escape && s.browser.delete_all_confirm {
                dispatch(s, Action::BrowserDeleteAllBookmarksCancel);
                true
            } else if event.key == rune::Key::Escape && s.browser.bookmark_dialog.is_some() {
                dispatch(s, Action::BrowserBookmarkDialogClose);
                true
            } else if event.key == rune::Key::Escape && s.browser.search_engine_menu_open {
                dispatch(s, Action::BrowserSearchEngineMenuClose);
                true
            } else if event.key == rune::Key::Escape && s.terminal.search_open {
                dispatch(s, Action::TerminalCloseSearch);
                if let Some(host) = terminal_host {
                    tx.focus(format!("{host}-input"), true);
                }
                true
            } else if event.key == rune::Key::Escape && s.shell.title_menu.is_some() {
                dispatch(s, Action::CloseTitleMenu);
                true
            } else if event.key == rune::Key::Escape && s.notifications.panel_open {
                dispatch(s, Action::NotificationsClosePanel);
                true
            } else if event.key == rune::Key::Escape && s.clipboard.viewer_id.is_some() {
                let return_key = s
                    .clipboard
                    .viewer_id
                    .as_ref()
                    .map(|id| format!("clipboard-item-{id}"));
                dispatch(s, Action::ClipboardViewerClose);
                if let Some(key) = return_key {
                    tx.focus(key, true);
                }
                true
            } else if event.key == rune::Key::Escape && s.changes.discard_file_confirm.is_some() {
                dispatch(s, Action::ChangesDiscardFileCancelled);
                true
            } else if event.key == rune::Key::Escape && s.changes.discard_all_confirm {
                dispatch(s, Action::ChangesDiscardAllCancelled);
                true
            } else if event.key == rune::Key::Escape && s.changes.commit_open {
                dispatch(s, Action::ChangesCommitDialogClose);
                true
            } else if event.key == rune::Key::Escape && s.browser.shortcut_dialog.open {
                dispatch(s, Action::BrowserShortcutDialogClose);
                true
            } else if event.key == rune::Key::Escape && s.browser.manual_port_dialog.open {
                dispatch(s, Action::BrowserManualPortDialogClose);
                true
            } else if event.key == rune::Key::Escape && s.browser.port_config_dialog.open {
                dispatch(s, Action::BrowserPortConfigClose);
                true
            } else if event.key == rune::Key::Escape && s.browser.port_rename.is_some() {
                dispatch(s, Action::BrowserPortRenameClose);
                true
            } else if event.key == rune::Key::Escape && s.browser.port_details_open.is_some() {
                dispatch(s, Action::BrowserPortDetailsClose);
                true
            } else if event.key == rune::Key::Escape && s.browser.background_dialog_open {
                dispatch(s, Action::BrowserBackgroundDialogClose);
                true
            } else if event.key == rune::Key::Escape && s.browser.downloads.pause_confirm.is_some()
            {
                dispatch(s, Action::BrowserDownloadPauseCancel);
                true
            } else if event.key == rune::Key::Escape && s.browser.downloads.settings_dialog_open {
                dispatch(s, Action::BrowserDownloadSettingsDialogClose);
                true
            } else if event.key == rune::Key::Escape && s.browser.downloads.open {
                dispatch(s, Action::BrowserDownloadsClose);
                true
            } else {
                false
            }
        },
    );
    root = root.on_paste_content(
        |s: &mut AppState, content: &rune::ClipboardContent, tx: &mut rune::Tx| {
            let Some(focused) = tx.focused().map(str::to_owned) else {
                return;
            };
            // Browser page frames paste host clipboard text through the engine's
            // host-bridged clipboard wire instead of the PTY paste path.
            if focused.ends_with("-frame")
                && let Some(tab_id) = s.browser.page_focus_tab.clone()
            {
                let text = content.text().to_string();
                if !text.is_empty() {
                    dispatch(
                        s,
                        Action::BrowserClipboardInput(adlo_protocol::BrowserClipboardInput {
                            tab_id,
                            action: adlo_protocol::BrowserClipboardAction::Paste,
                            text: Some(text),
                        }),
                    );
                }
                return;
            }
            let Some(session_id) =
                crate::features::terminal::view::paste_target_for_focus(s, &focused)
            else {
                return;
            };
            let Some((text, has_media)) =
                crate::features::terminal::view::clipboard_paste_payload(content)
            else {
                return;
            };
            if !text.is_empty() {
                let bracketed = s
                    .terminal
                    .snapshots
                    .get(&session_id)
                    .map(|snapshot| snapshot.bracketed_paste);
                dispatch(
                    s,
                    Action::TerminalPasteText {
                        session_id,
                        text,
                        bracketed,
                    },
                );
            } else if has_media {
                // Empty text with an image/file falls back to a synthetic
                // Ctrl+V so the program can handle its own paste command.
                dispatch(
                    s,
                    Action::TerminalKey {
                        session_id,
                        key: "v".into(),
                        action: adlo_protocol::TerminalKeyAction::Press,
                        text: None,
                        modifiers: vec!["ctrl".into()],
                        repeat: false,
                        unshifted_codepoint: None,
                        win32: None,
                    },
                );
            }
        },
    );
    root
}

/// Connection status label used by the titlebar and center pane.
pub fn connection_label(state: &AppState) -> &'static str {
    match state.connection {
        ConnectionState::Disconnected => crate::i18n::t(state.language, "conn.disconnected"),
        ConnectionState::Connecting => crate::i18n::t(state.language, "conn.connecting"),
        ConnectionState::Connected(_) => crate::i18n::t(state.language, "conn.connected"),
        ConnectionState::Error(_) => crate::i18n::t(state.language, "conn.error"),
    }
}

fn toasts_overlay(state: &AppState, tokens: AdloTokens, width: f32) -> El {
    let mut list = col()
        .key("toasts")
        .absolute((width - 284.0).max(8.0), 44.0)
        .w(276.0)
        .gap(4.0);
    for toast in &state.toasts {
        let (tone, accent) = match toast.kind {
            ToastKind::Info => ("toast.info", tokens.accent),
            ToastKind::Success => ("toast.success", tokens.success),
            ToastKind::Error => ("toast.error", tokens.danger),
            ToastKind::Warning => ("toast.warning", tokens.warning),
        };
        let id = toast.id;
        list = list.child(
            row()
                .key(format!("toast-{id}"))
                .role("status")
                .label(toast.text.clone())
                .w_full()
                .padding(8.0)
                .gap(6.0)
                .items_center()
                .radius(6.0)
                .fill(tokens.surface_raised)
                .border(1.0, tokens.border_strong)
                .hover_fill(tokens.hover)
                .child(
                    txt(
                        format!("{}: {}", crate::i18n::t(state.language, tone), toast.text),
                        accent,
                        12.0,
                        500.0,
                    )
                    .wrap(),
                )
                .on_press(move |s: &mut AppState| dispatch(s, Action::ClearToast(id))),
        );
    }
    list
}

/// A plain 1x1 transparent filler used for flexible gaps.
pub fn spacer() -> El {
    el().grow(1.0)
}

#[allow(dead_code)]
fn _left_width_marker() -> f32 {
    LEFT_WIDTH
}

#[allow(dead_code)]
fn _right_width_marker() -> f32 {
    RIGHT_WIDTH
}
