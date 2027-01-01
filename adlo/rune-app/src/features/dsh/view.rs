//! Window-level DSH confirmation dialogs: port conflict and restart confirm.

use rune::{Color, El, TextStyle, col, el, row};

use crate::app::state::AppState;
use crate::app::update::{Action, dispatch};
use crate::design::theme::AdloTokens;
use crate::i18n::{format_t, t};
use crate::kit::widgets::txt;

fn confirm_colors(tokens: AdloTokens) -> (Color, Color, Color, Color, Color) {
    if tokens.dark {
        (
            Color::srgb(0xc2bcb0),
            Color::srgb(0xece9e2).alpha(0.2),
            Color::srgb(0xe79a8e),
            Color::srgb(0xd9776a).alpha(0.16),
            Color::srgb(0xd9776a).alpha(0.42),
        )
    } else {
        (
            Color::srgb(0x55524b),
            Color::srgb(0x1f1e1b).alpha(0.18),
            Color::srgb(0x8a2f21),
            Color::srgb(0xa33a2a).alpha(0.1),
            Color::srgb(0xa33a2a).alpha(0.35),
        )
    }
}

fn dialog_button(
    tokens: AdloTokens,
    key: &str,
    label: &str,
    danger: bool,
    enabled: bool,
    action: Action,
) -> El {
    let (cancel_fg, cancel_border, confirm_fg, confirm_bg, confirm_border) = confirm_colors(tokens);
    let (fg, bg, border) = if danger {
        (confirm_fg, confirm_bg, confirm_border)
    } else {
        (cancel_fg, Color::TRANSPARENT, cancel_border)
    };
    let mut button = row()
        .key(key)
        .role("button")
        .label(label.to_string())
        .focusable(enabled)
        .disabled(!enabled)
        .h(28.39)
        .px(13.0)
        .items_center()
        .justify_center()
        .radius(2.0)
        .layer_opacity(if enabled { 1.0 } else { 0.5 })
        .fill(bg)
        .border(1.0, border)
        .hover_brightness(0.96)
        .focus_ring(3.0, 0.0, tokens.focus)
        .child(txt(label.to_string(), fg, 12.0, 500.0).font(TextStyle::new(12.0, 500.0).lh(14.4)));
    if enabled {
        button = button.on_press(move |s: &mut AppState| dispatch(s, action.clone()));
    }
    button
}

#[allow(clippy::too_many_arguments)]
fn dialog_shell(
    tokens: AdloTokens,
    key: &str,
    scrim_key: &str,
    title_key: &str,
    title: String,
    width: f32,
    height: f32,
    dialog_height: f32,
    cancel_action: Action,
    on_mount_key: &'static str,
    body: El,
    buttons: El,
) -> El {
    let dialog = col()
        .key(key)
        .role("dialog")
        .label(title.clone())
        .absolute(
            ((width - 480.0) / 2.0).max(0.0),
            ((height - dialog_height) / 2.0).max(0.0),
        )
        .w(480.0)
        .min_h(dialog_height)
        .padding(16.0)
        .radius(6.0)
        .fill(tokens.card)
        .border(1.0, tokens.border_subtle)
        .shadow(10.0, 15.0, Color::BLACK.alpha(0.35))
        .on_mount(move |_s: &mut AppState, tx: &mut rune::Tx| {
            tx.focus(on_mount_key, true);
        })
        .child(
            txt(title, tokens.text, 14.0, 600.0)
                .key(title_key)
                .font(TextStyle::new(14.0, 600.0).lh(21.0))
                .h(21.0),
        )
        .child(el().w_full().h(8.0).shrink())
        .child(body)
        .child(el().w_full().h(16.0).shrink())
        .child(buttons);
    let scrim_action = cancel_action.clone();
    let scrim = el()
        .key(scrim_key)
        .absolute(0.0, 0.0)
        .w(width)
        .h(height)
        .fill(tokens.text.alpha(0.2))
        .on_press(move |s: &mut AppState| dispatch(s, scrim_action.clone()));
    el().key(format!("{key}-layer"))
        .absolute(0.0, 0.0)
        .w(width)
        .h(height)
        .child(scrim)
        .child(dialog)
}

fn port_conflict_overlay(
    state: &AppState,
    tokens: AdloTokens,
    width: f32,
    height: f32,
) -> Option<El> {
    let conflict = state.dsh.port_occupant.as_ref()?;
    let language = state.language;
    let title = t(language, "dsh.portConflictTitle").to_string();
    let single = conflict.processes.len() == 1;
    let process_text = |process: &adlo_protocol::DshPortOccupant| {
        format_t(
            language,
            "dsh.portConflictProcess",
            &[("name", &process.name), ("pid", &process.pid.to_string())],
        )
    };
    let message = if single {
        format_t(
            language,
            "dsh.portConflictMessage",
            &[("processes", &process_text(&conflict.processes[0]))],
        )
    } else {
        t(language, "dsh.portConflictMessageMulti").to_string()
    };
    let has_other = conflict.processes.iter().any(|process| !process.is_dsh);
    let question = if has_other {
        format!(
            "{}{}{}",
            t(language, "dsh.portConflictOtherWarning"),
            t(language, "dsh.portConflictWarningSuffix"),
            t(language, "dsh.portConflictQuestion"),
        )
    } else {
        t(language, "dsh.portConflictQuestion").to_string()
    };
    let mut body = col().key("dsh-port-conflict-body").w_full().gap(6.0).child(
        txt(message, tokens.text_secondary, 12.0, 400.0)
            .key("dsh-port-conflict-message")
            .font(TextStyle::new(12.0, 400.0).lh(16.8))
            .wrap(),
    );
    if !single {
        let mut list = col().key("dsh-port-conflict-details").gap(2.0);
        for process in &conflict.processes {
            list = list.child(
                txt(process_text(process), tokens.text_secondary, 12.0, 400.0)
                    .key(format!("dsh-port-conflict-process-{}", process.pid))
                    .wrap(),
            );
        }
        body = body.child(list);
    }
    body = body.child(
        txt(question, tokens.text, 12.0, 500.0)
            .key("dsh-port-conflict-question")
            .wrap(),
    );
    let buttons = row()
        .w_full()
        .h(28.39)
        .gap(8.0)
        .items_center()
        .justify_end()
        .child(dialog_button(
            tokens,
            "dsh-port-conflict-cancel",
            t(language, "dsh.portConflictCancel"),
            false,
            true,
            Action::DshPortConflictCancel,
        ))
        .child(dialog_button(
            tokens,
            "dsh-port-conflict-confirm",
            t(language, "dsh.portConflictConfirm"),
            true,
            true,
            Action::DshPortConflictConfirm,
        ));
    Some(dialog_shell(
        tokens,
        "dsh-port-conflict-dialog",
        "dsh-port-conflict-scrim",
        "dsh-port-conflict-title",
        title,
        width,
        height,
        198.0,
        Action::DshPortConflictCancel,
        "dsh-port-conflict-confirm",
        body,
        buttons,
    ))
}

fn restart_confirm_overlay(
    state: &AppState,
    tokens: AdloTokens,
    width: f32,
    height: f32,
) -> Option<El> {
    if !state.dsh.restart_confirm_open {
        return None;
    }
    let language = state.language;
    let title = t(language, "dsh.restartConfirmTitle").to_string();
    let busy = state.dsh.restarting;
    let body = col()
        .key("dsh-restart-confirm-body")
        .w_full()
        .gap(6.0)
        .child(
            txt(
                t(language, "dsh.restartConfirmMessage"),
                tokens.text_secondary,
                12.0,
                400.0,
            )
            .key("dsh-restart-confirm-message")
            .font(TextStyle::new(12.0, 400.0).lh(16.8))
            .wrap(),
        );
    let buttons = row()
        .w_full()
        .h(28.39)
        .gap(8.0)
        .items_center()
        .justify_end()
        .child(dialog_button(
            tokens,
            "dsh-restart-cancel",
            t(language, "common.cancel"),
            false,
            !busy,
            Action::DshRestartCancel,
        ))
        .child(dialog_button(
            tokens,
            "dsh-restart-confirm",
            t(language, "dsh.restartButton"),
            true,
            !busy,
            Action::DshRestartConfirm,
        ));
    Some(dialog_shell(
        tokens,
        "dsh-restart-confirm-dialog",
        "dsh-restart-confirm-scrim",
        "dsh-restart-confirm-title",
        title,
        width,
        height,
        164.0,
        Action::DshRestartCancel,
        "dsh-restart-confirm",
        body,
        buttons,
    ))
}

/// Window-level modal overlay for DSH runtime confirmation dialogs.
pub fn overlay(state: &AppState, tokens: AdloTokens, width: f32, height: f32) -> Option<El> {
    if let Some(overlay) = port_conflict_overlay(state, tokens, width, height) {
        return Some(overlay);
    }
    restart_confirm_overlay(state, tokens, width, height)
}
