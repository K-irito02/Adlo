//! terminal keyboard, paste, mouse and transient event actions

use super::super::shared::*;
use super::super::*;
use super::visible_terminal_session_id;

/// Whether a known session exists and should accept input.
fn session_running(state: &AppState, session_id: &str) -> Option<bool> {
    let session = state
        .terminal
        .sessions
        .iter()
        .find(|session| session.session_id == session_id)?;
    Some(
        state
            .terminal
            .snapshots
            .get(session_id)
            .map(|snapshot| snapshot.running)
            .unwrap_or(session.running),
    )
}

fn sent(state: &mut AppState, session_id: &str, ok: bool) -> Vec<Effect> {
    if ok {
        state.terminal_runtime.clear_error(session_id);
        if visible_terminal_session_id(state).as_deref() == Some(session_id) {
            state.terminal.error = None;
        }
    } else {
        state.terminal_runtime.record_error(session_id, "rejected");
    }
    Vec::new()
}

fn failed(state: &mut AppState, session_id: String, message: String) -> Vec<Effect> {
    state
        .terminal_runtime
        .record_error(&session_id, message.clone());
    if visible_terminal_session_id(state).as_deref() == Some(session_id.as_str()) {
        state.terminal.error = Some(message);
    }
    Vec::new()
}

pub(crate) fn reduce(state: &mut AppState, action: Action) -> Vec<Effect> {
    match action {
        Action::TerminalKey {
            session_id,
            key,
            action,
            text,
            modifiers,
            repeat,
            unshifted_codepoint,
            win32,
        } => {
            #[cfg(test)]
            state
                .terminal
                .trace(crate::features::terminal::TerminalTestTrace::Key(
                    TerminalKeyRequest {
                        session_id: session_id.clone(),
                        key: key.clone(),
                        action,
                        text: text.clone(),
                        modifiers: modifiers.clone(),
                        repeat,
                        unshifted_codepoint,
                        win32,
                    },
                ));
            if session_running(state, &session_id) != Some(true) {
                return Vec::new();
            }
            if state.base_url.is_none() {
                state.terminal.error =
                    Some(i18n::t(state.language, "workspace.offline").to_string());
                return Vec::new();
            }
            state.terminal.error = None;
            vec![Effect::TerminalKey(TerminalKeyRequest {
                session_id,
                key,
                action,
                text,
                modifiers,
                repeat,
                unshifted_codepoint,
                win32,
            })]
        }
        Action::TerminalPasteText {
            session_id,
            text,
            bracketed,
        } => {
            #[cfg(test)]
            state
                .terminal
                .trace(crate::features::terminal::TerminalTestTrace::Paste(
                    TerminalPasteRequest {
                        session_id: session_id.clone(),
                        text: text.clone(),
                        bracketed,
                    },
                ));
            if text.is_empty() || session_running(state, &session_id) != Some(true) {
                return Vec::new();
            }
            if state.base_url.is_none() {
                state.terminal.error =
                    Some(i18n::t(state.language, "workspace.offline").to_string());
                return Vec::new();
            }
            state.terminal.error = None;
            vec![Effect::TerminalPaste(TerminalPasteRequest {
                session_id,
                text,
                bracketed,
            })]
        }
        Action::TerminalMouse {
            session_id,
            action,
            button,
            modifiers,
            col,
            row,
            x,
            y,
            pixel_x,
            pixel_y,
            geometry,
        } => {
            #[cfg(test)]
            state
                .terminal
                .trace(crate::features::terminal::TerminalTestTrace::Mouse(
                    TerminalMouseRequest {
                        session_id: session_id.clone(),
                        action,
                        button,
                        modifiers: modifiers.clone(),
                        col,
                        row,
                        x,
                        y,
                        pixel_x,
                        pixel_y,
                        geometry: geometry.clone(),
                    },
                ));
            if session_running(state, &session_id) != Some(true) {
                return Vec::new();
            }
            if state.base_url.is_none() {
                return Vec::new();
            }
            vec![Effect::TerminalMouse(TerminalMouseRequest {
                session_id,
                action,
                button,
                modifiers,
                col,
                row,
                x,
                y,
                pixel_x,
                pixel_y,
                geometry,
            })]
        }
        Action::TerminalFocus {
            session_id,
            focused,
        } => {
            #[cfg(test)]
            state
                .terminal
                .trace(crate::features::terminal::TerminalTestTrace::Focus(
                    TerminalFocusRequest {
                        session_id: session_id.clone(),
                        focused,
                    },
                ));
            if session_running(state, &session_id) != Some(true) || state.base_url.is_none() {
                return Vec::new();
            }
            vec![Effect::TerminalFocus(TerminalFocusRequest {
                session_id,
                focused,
            })]
        }
        Action::TerminalPollEvents { session_id, since } => {
            if state.base_url.is_none()
                || !state
                    .terminal
                    .sessions
                    .iter()
                    .any(|session| session.session_id == session_id)
            {
                return Vec::new();
            }
            vec![Effect::TerminalEvents { session_id, since }]
        }
        Action::TerminalCwdReported { session_id, cwd } => {
            state.terminal_runtime.report_cwd(&session_id, &cwd);
            Vec::new()
        }
        Action::TerminalKeySent { session_id, ok }
        | Action::TerminalPasteSent { session_id, ok }
        | Action::TerminalMouseSent { session_id, ok }
        | Action::TerminalFocusSent { session_id, ok } => sent(state, &session_id, ok),
        Action::TerminalKeyFailed {
            session_id,
            message,
        }
        | Action::TerminalPasteFailed {
            session_id,
            message,
        }
        | Action::TerminalMouseFailed {
            session_id,
            message,
        }
        | Action::TerminalFocusFailed {
            session_id,
            message,
        } => failed(state, session_id, message),
        Action::TerminalEventsLoaded {
            session_id,
            events,
            next_seq,
            dropped,
        } => {
            state
                .terminal_runtime
                .apply_events(&session_id, &events, next_seq, dropped);
            Vec::new()
        }
        Action::TerminalEventsFailed {
            session_id,
            message,
        } => {
            state.terminal_runtime.record_error(&session_id, message);
            Vec::new()
        }
        Action::TerminalGraphicsLoaded {
            session_id,
            graphics,
        } => {
            let decoded = crate::features::terminal::decode_terminal_graphics(&graphics);
            state.terminal.graphics.insert(session_id, decoded);
            Vec::new()
        }
        Action::TerminalGraphicsFailed {
            session_id,
            message,
        } => {
            state.terminal_runtime.record_error(&session_id, message);
            Vec::new()
        }
        _ => unreachable!("terminal/input received an action outside its domain"),
    }
}
