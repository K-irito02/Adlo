//! Shared terminal screen input wiring: keyboard, paste/focus reporting, mouse
//! tracking, wheel, IME composition and scroll metrics.

use adlo_protocol::{
    TerminalKeyAction, TerminalKeyRequest, TerminalMouseAction, TerminalMouseButton,
    TerminalMouseGeometry, TerminalSnapshot,
};
use rune::{Cursor, El, PointerButton, el};

use crate::app::state::AppState;
use crate::app::update::{Action, dispatch};

use super::super::{TerminalImePreedit, TerminalScrollMetrics};
use super::geometry::{paste_target_for_focus, terminal_cursor_cell, terminal_grid_cell_position};
use super::{TERMINAL_CELL_HEIGHT, TERMINAL_CELL_WIDTH, TERMINAL_PADDING};

fn modifier_names(mods: rune::Mods) -> Vec<String> {
    let mut names = Vec::new();
    if mods.ctrl {
        names.push("ctrl".to_string());
    }
    if mods.alt {
        names.push("alt".to_string());
    }
    if mods.shift {
        names.push("shift".to_string());
    }
    if mods.logo {
        names.push("super".to_string());
    }
    names
}

fn pointer_button_name(button: PointerButton) -> TerminalMouseButton {
    match button {
        PointerButton::Primary => TerminalMouseButton::Left,
        PointerButton::Secondary => TerminalMouseButton::Right,
        PointerButton::Middle => TerminalMouseButton::Middle,
        PointerButton::Back => TerminalMouseButton::Four,
        PointerButton::Forward => TerminalMouseButton::Five,
        _ => TerminalMouseButton::Left,
    }
}

/// Translate a Rune key event into the adapter's key name and optional text.
/// Returns `None` for keys the terminal does not forward.
pub(crate) fn terminal_key_fields(event: &rune::KeyEvent) -> Option<(String, Option<String>)> {
    match &event.key {
        rune::Key::Text(text) => {
            if text == " " {
                Some(("space".to_string(), Some(" ".to_string())))
            } else {
                Some((text.clone(), Some(text.clone())))
            }
        }
        rune::Key::Enter => Some(("enter".to_string(), None)),
        rune::Key::Backspace => Some(("backspace".to_string(), None)),
        rune::Key::Delete => Some(("delete".to_string(), None)),
        rune::Key::Left => Some(("arrowleft".to_string(), None)),
        rune::Key::Right => Some(("arrowright".to_string(), None)),
        rune::Key::Up => Some(("arrowup".to_string(), None)),
        rune::Key::Down => Some(("arrowdown".to_string(), None)),
        rune::Key::Home => Some(("home".to_string(), None)),
        rune::Key::End => Some(("end".to_string(), None)),
        rune::Key::PageUp => Some(("pageup".to_string(), None)),
        rune::Key::PageDown => Some(("pagedown".to_string(), None)),
        rune::Key::Insert => Some(("insert".to_string(), None)),
        rune::Key::Escape => Some(("escape".to_string(), None)),
        rune::Key::Tab => Some(("tab".to_string(), None)),
        rune::Key::Function(number) => Some((format!("f{number}"), None)),
        rune::Key::Command(ch) => Some((ch.to_ascii_lowercase().to_string(), None)),
        _ => None,
    }
}

fn is_copy_shortcut(event: &rune::KeyEvent) -> bool {
    let primary = event.mods.cmd || event.mods.ctrl || event.mods.logo;
    if !primary || event.mods.alt {
        return false;
    }
    match &event.key {
        rune::Key::Command('c') | rune::Key::Command('C') => true,
        rune::Key::Text(text) => text.eq_ignore_ascii_case("c"),
        rune::Key::Insert => true,
        _ => false,
    }
}

fn is_paste_shortcut(event: &rune::KeyEvent) -> bool {
    let primary = event.mods.cmd || event.mods.ctrl || event.mods.logo;
    match &event.key {
        rune::Key::Command('v') | rune::Key::Command('V') => true,
        rune::Key::Text(text) => {
            (primary && !event.mods.alt && text.eq_ignore_ascii_case("v"))
                || (event.mods.shift && text.eq_ignore_ascii_case("insert"))
        }
        rune::Key::Insert => event.mods.shift && !event.mods.ctrl && !event.mods.cmd,
        _ => false,
    }
}

/// Shell-level Escape handlers own Escape while a modal/menu/search is open.
fn shell_consumes_escape(state: &AppState) -> bool {
    state.files.workspace_remove_confirm.is_some()
        || state.terminal.search_open
        || state.shell.title_menu.is_some()
        || state.clipboard.viewer_id.is_some()
        || state.changes.discard_file_confirm.is_some()
        || state.changes.discard_all_confirm
        || state.changes.commit_open
}

fn session_tracking(state: &AppState, session_id: &str) -> bool {
    state
        .terminal
        .snapshots
        .get(session_id)
        .is_some_and(|snapshot| snapshot.mouse_tracking)
}

fn session_is_active(state: &AppState, session_id: &str, center: bool) -> bool {
    if center {
        crate::features::terminal::center_session_id(&state.shell)
            .map(|root| state.terminal.active_pane_for_tab(root))
            .as_deref()
            == Some(session_id)
    } else {
        let tab = state.terminal.tab_id_for_session(session_id);
        if state.terminal.pane_ids(&tab).len() > 1 {
            state.terminal.active_pane_for_tab(&tab) == session_id
        } else {
            state.terminal.active_session_id.as_deref() == Some(session_id)
                || state
                    .terminal
                    .active_session()
                    .map(|s| s.session_id.as_str())
                    == Some(session_id)
        }
    }
}

fn dispatch_key(
    state: &mut AppState,
    session_id: &str,
    event: &rune::KeyEvent,
    action: TerminalKeyAction,
    repeat: bool,
    unshifted_codepoint: Option<u32>,
) {
    let Some((key, text)) = terminal_key_fields(event) else {
        return;
    };
    dispatch(
        state,
        Action::TerminalKey {
            session_id: session_id.to_string(),
            key,
            action,
            text,
            modifiers: modifier_names(event.mods),
            repeat,
            unshifted_codepoint,
            win32: None,
        },
    );
}

fn mouse_geometry(w: f32, h: f32, font_size: u16) -> (TerminalMouseGeometry, f32, f32) {
    let (cell_w, cell_h) = terminal_cursor_cell(font_size);
    let geometry = TerminalMouseGeometry {
        screen_width: f64::from(w),
        screen_height: f64::from(h),
        cell_width: f64::from(cell_w),
        cell_height: f64::from(cell_h),
        padding_left: f64::from(TERMINAL_PADDING),
        padding_top: f64::from(TERMINAL_PADDING),
    };
    (geometry, cell_w, cell_h)
}

struct MouseCell {
    col: Option<u32>,
    row: Option<u32>,
    x: Option<f32>,
    y: Option<f32>,
    pixel_x: Option<u32>,
    pixel_y: Option<u32>,
    geometry: TerminalMouseGeometry,
}

fn mouse_cell(local_x: f32, local_y: f32, w: f32, h: f32, font_size: u16) -> MouseCell {
    let (geometry, cell_w, cell_h) = mouse_geometry(w, h, font_size);
    let content_x = (local_x - TERMINAL_PADDING).max(0.0);
    let content_y = (local_y - TERMINAL_PADDING).max(0.0);
    let col = ((content_x / cell_w).floor().max(0.0)) as u32;
    let row = ((content_y / cell_h).floor().max(0.0)) as u32;
    MouseCell {
        col: Some(col),
        row: Some(row),
        x: Some(content_x),
        y: Some(content_y),
        pixel_x: Some(content_x.floor() as u32),
        pixel_y: Some(content_y.floor() as u32),
        geometry,
    }
}

#[allow(clippy::too_many_arguments)]
fn dispatch_mouse(
    state: &mut AppState,
    session_id: &str,
    action: TerminalMouseAction,
    button: Option<TerminalMouseButton>,
    modifiers: Vec<String>,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    font_size: u16,
) {
    let cell = mouse_cell(x, y, w, h, font_size);
    dispatch(
        state,
        Action::TerminalMouse {
            session_id: session_id.to_string(),
            action,
            button,
            modifiers,
            col: cell.col,
            row: cell.row,
            x: cell.x,
            y: cell.y,
            pixel_x: cell.pixel_x,
            pixel_y: cell.pixel_y,
            geometry: Some(cell.geometry),
        },
    );
}

/// Map an OSC 22 CSS cursor keyword onto Rune's native cursor shapes.
pub(crate) fn cursor_from_mouse_shape(shape: &str) -> Option<Cursor> {
    let normalized = shape.trim().to_ascii_lowercase();
    Some(match normalized.as_str() {
        "default" | "auto" => Cursor::Default,
        "pointer" | "hand" => Cursor::Pointer,
        "text" | "ibeam" => Cursor::Text,
        "grab" | "open-hand" => Cursor::Grab,
        "grabbing" | "closed-hand" => Cursor::Grabbing,
        "move" => Cursor::Move,
        "all-scroll" => Cursor::AllScroll,
        "not-allowed" | "no-drop" => Cursor::NotAllowed,
        "crosshair" => Cursor::Crosshair,
        "cell" => Cursor::Cell,
        "copy" | "alias" => Cursor::Copy,
        "help" => Cursor::Help,
        "progress" => Cursor::Progress,
        "wait" => Cursor::Wait,
        "none" => Cursor::Hidden,
        "col-resize" | "ew-resize" => Cursor::ResizeEw,
        "row-resize" | "ns-resize" => Cursor::ResizeNs,
        "nwse-resize" => Cursor::ResizeNwse,
        "nesw-resize" => Cursor::ResizeNesw,
        "n-resize" => Cursor::ResizeN,
        "s-resize" => Cursor::ResizeS,
        "e-resize" => Cursor::ResizeE,
        "w-resize" => Cursor::ResizeW,
        "zoom-in" => Cursor::ZoomIn,
        "zoom-out" => Cursor::ZoomOut,
        _ => return None,
    })
}

pub(super) struct ScreenInteraction<'a> {
    pub session_id: &'a str,
    pub screen_key: &'a str,
    pub center: bool,
    pub font_size: u16,
}

/// Attach keyboard, focus, paste/focus-reporting, mouse tracking, wheel and
/// scroll-metrics handlers shared by the single-pane and split terminal views.
pub(super) fn attach_screen_interaction(
    mut screen: El,
    snapshot: &TerminalSnapshot,
    spec: ScreenInteraction<'_>,
) -> El {
    let ScreenInteraction {
        session_id,
        screen_key,
        center,
        font_size,
    } = spec;
    let session = session_id.to_string();
    let screen_key_owned = screen_key.to_string();

    // Keyboard + release/focus reporting.
    let key_session = session.clone();
    screen = screen.on_key(
        move |s: &mut AppState, event: &rune::KeyEvent, tx: &mut rune::Tx| {
            if s.terminal.ime_composing(&key_session) {
                return true;
            }
            if event.key == rune::Key::Escape && shell_consumes_escape(s) {
                return false;
            }
            if is_paste_shortcut(event) {
                return false;
            }
            if is_copy_shortcut(event)
                && tx
                    .text_selection()
                    .is_some_and(|selection| !selection.text().is_empty())
            {
                return false;
            }
            let repeat = tx.key_repeat();
            dispatch_key(
                s,
                &key_session,
                event,
                if repeat {
                    TerminalKeyAction::Repeat
                } else {
                    TerminalKeyAction::Press
                },
                repeat,
                tx.key_base().map(|ch| ch as u32),
            );
            true
        },
    );
    let key_up_session = session.clone();
    screen = screen.on_key_up(
        move |s: &mut AppState, event: &rune::KeyEvent, _tx: &mut rune::Tx| {
            if s.terminal.ime_composing(&key_up_session) {
                return true;
            }
            if event.key == rune::Key::Escape && shell_consumes_escape(s) {
                return false;
            }
            dispatch_key(
                s,
                &key_up_session,
                event,
                TerminalKeyAction::Release,
                false,
                None,
            );
            true
        },
    );

    // Focus change: blink/cursor focus + DECSET 1004 focus reporting.
    let focus_session = session.clone();
    let focus_center = center;
    let focus_key = screen_key_owned.clone();
    screen = screen.on_focus_change(move |s: &mut AppState, focused: bool, tx: &mut rune::Tx| {
        dispatch(
            s,
            Action::TerminalScreenFocus {
                key: focus_key.clone(),
                focused,
                clock: tx.clock(),
            },
        );
        let active_now = session_is_active(s, &focus_session, focus_center);
        if focused {
            if active_now {
                dispatch(
                    s,
                    Action::TerminalFocus {
                        session_id: focus_session.clone(),
                        focused: true,
                    },
                );
            }
        } else {
            s.terminal.clear_ime_for(&focus_session);
            if active_now {
                dispatch(
                    s,
                    Action::TerminalFocus {
                        session_id: focus_session.clone(),
                        focused: false,
                    },
                );
            }
        }
    });

    // Scroll offset tracking for cursor overlay and scrollbar.
    let scroll_session = session.clone();
    screen = screen.on_scroll_offset_state(
        move |s: &mut AppState, pos: rune::ScrollPos, _tx: &mut rune::Tx| {
            s.terminal.set_scroll_metrics(
                &scroll_session,
                pos.offset[1],
                pos.max[1],
                pos.viewport[1],
            );
        },
    );

    // Existing primary press focus/pane activation semantics.
    let _ = (TERMINAL_CELL_HEIGHT, TERMINAL_CELL_WIDTH);
    let press_focus = screen_key_owned.clone();
    let press_session = session.clone();
    let press_center = center;
    screen = screen.on_pressing_change(move |s: &mut AppState, down: bool, tx: &mut rune::Tx| {
        if down {
            tx.focus(press_focus.clone(), true);
            dispatch(
                s,
                Action::TerminalFocusPane {
                    session_id: press_session.clone(),
                    center: press_center,
                },
            );
        }
    });
    let click_focus = screen_key_owned.clone();
    let click_session = session.clone();
    let click_center = center;
    screen = screen.on_press(move |s: &mut AppState, tx: &mut rune::Tx| {
        tx.focus(click_focus.clone(), true);
        dispatch(
            s,
            Action::TerminalFocusPane {
                session_id: click_session.clone(),
                center: click_center,
            },
        );
    });

    // Pointer move / motion reporting (tracking) and release tracking.
    let move_session = session.clone();
    screen = screen.on_pointer_move_local(
        move |s: &mut AppState, event: rune::PointerEvent, tx: &mut rune::Tx| {
            if !session_tracking(s, &move_session) {
                return;
            }
            let button = if event.pressing {
                s.terminal
                    .pointer_button
                    .as_ref()
                    .filter(|(owner, _)| owner == &move_session)
                    .map(|(_, button)| *button)
            } else {
                None
            };
            dispatch_mouse(
                s,
                &move_session,
                TerminalMouseAction::Motion,
                button,
                modifier_names(tx.mods()),
                event.x,
                event.y,
                event.w,
                event.h,
                font_size,
            );
        },
    );

    // Mouse tracking press/release/drag lifecycle. Only installed while the
    // session enables tracking so normal text selection is never disturbed.
    if snapshot.mouse_tracking {
        let drag_session = session.clone();
        screen = screen
            .pointer_buttons([PointerButton::Secondary, PointerButton::Middle])
            .on_drag(
                move |s: &mut AppState, drag: &mut rune::Drag, tx: &mut rune::Tx| {
                    if !session_tracking(s, &drag_session) {
                        return;
                    }
                    let button = pointer_button_name(tx.button());
                    match drag.phase {
                        rune::Phase::Down => {
                            s.terminal.pointer_button = Some((drag_session.clone(), button));
                            dispatch_mouse(
                                s,
                                &drag_session,
                                TerminalMouseAction::Press,
                                Some(button),
                                modifier_names(tx.mods()),
                                drag.x,
                                drag.y,
                                drag.w,
                                drag.h,
                                font_size,
                            );
                        }
                        rune::Phase::Move => {}
                        rune::Phase::Up => {
                            s.terminal.pointer_button = None;
                            dispatch_mouse(
                                s,
                                &drag_session,
                                TerminalMouseAction::Release,
                                Some(button),
                                modifier_names(tx.mods()),
                                drag.x,
                                drag.y,
                                drag.w,
                                drag.h,
                                font_size,
                            );
                        }
                    }
                },
            );
        screen = screen.on_secondary_press_local(
            move |_s: &mut AppState, _event: rune::PointerEvent, _tx: &mut rune::Tx| {
                // Under tracking the press/release is reported to the PTY and
                // the browser context menu is suppressed.
            },
        );
        screen = screen.on_middle_press(|_s: &mut AppState, _tx: &mut rune::Tx| {
            // Tracking owns the middle button; suppress platform autoscroll.
        });
    }

    // Wheel: report as buttons 4/5 under tracking, otherwise let the Rune
    // scroll viewport clamp/scroll and clear any text selection.
    let wheel_session = session.clone();
    screen = screen.on_wheel(
        move |s: &mut AppState, event: rune::WheelEvent, tx: &mut rune::Tx| {
            if session_tracking(s, &wheel_session) {
                let button = if event.dy >= 0.0 {
                    TerminalMouseButton::Five
                } else {
                    TerminalMouseButton::Four
                };
                let rect = s
                    .terminal
                    .pane_rects
                    .get(&wheel_session)
                    .copied()
                    .or(s.terminal.viewport_rect)
                    .unwrap_or([0.0, 0.0, 0.0, 0.0]);
                dispatch_mouse(
                    s,
                    &wheel_session,
                    TerminalMouseAction::Press,
                    Some(button),
                    modifier_names(event.mods),
                    event.x,
                    event.y,
                    rect[2],
                    rect[3],
                    font_size,
                );
                true
            } else {
                tx.clear_text_selection();
                false
            }
        },
    );

    // OSC 22 mouse shape (when requested).
    if let Some(shape) = snapshot.mouse_shape.as_deref()
        && let Some(cursor) = cursor_from_mouse_shape(shape)
    {
        screen = screen.cursor(cursor);
    }

    screen
}

/// Cursor anchor that hands IME composition to `App::on_ime`.
pub(super) fn ime_anchor(
    prefix: &str,
    snapshot: &TerminalSnapshot,
    focused: bool,
    font_size: u16,
    scroll: Option<TerminalScrollMetrics>,
) -> Option<El> {
    if !focused || !snapshot.running {
        return None;
    }
    let row = snapshot.cursor_row as usize;
    let col = snapshot.cursor_col as usize;
    if row >= snapshot.lines.len() || col >= snapshot.cols as usize {
        return None;
    }
    let (cell_w, cell_h) = terminal_cursor_cell(font_size);
    let (x, y) = terminal_grid_cell_position(snapshot, row, col, font_size, scroll)?;
    Some(
        el().key(format!("{prefix}-ime-anchor"))
            .absolute(0.0, 0.0)
            .live_offset(&rune::Live::new([x, y]))
            .w(cell_w)
            .h(cell_h)
            .ime_cursor()
            .ime_purpose(rune::ImePurpose::Terminal)
            .ime_option_as_alt(true),
    )
}

/// `App::on_ime` hook: routes composition to the focused terminal screen.
pub fn terminal_on_ime(state: &mut AppState, event: &rune::Ime, _tx: &mut rune::Tx) -> bool {
    let target = state
        .terminal
        .cursor_focus
        .as_deref()
        .and_then(|focused| paste_target_for_focus(state, focused));
    match event {
        rune::Ime::Preedit(text, cursor, _) => {
            let Some(session_id) = target else {
                return false;
            };
            state
                .terminal
                .set_ime_preedit(&session_id, text.clone(), *cursor);
            true
        }
        rune::Ime::Commit(text) => {
            let Some(session_id) = target else {
                return false;
            };
            state.terminal.clear_ime_for(&session_id);
            if !text.is_empty() {
                dispatch(
                    state,
                    Action::TerminalKey {
                        session_id,
                        key: "ime".into(),
                        action: TerminalKeyAction::Press,
                        text: Some(text.clone()),
                        modifiers: Vec::new(),
                        repeat: false,
                        unshifted_codepoint: None,
                        win32: None,
                    },
                );
            }
            true
        }
        rune::Ime::Enabled => target.is_some(),
        rune::Ime::Disabled => {
            let had = state.terminal.ime_preedit.take().is_some();
            had || target.is_some()
        }
        rune::Ime::Select(_) => false,
    }
}

#[allow(dead_code)]
pub(crate) fn preedit_is_empty(preedit: &TerminalImePreedit) -> bool {
    preedit.text.is_empty()
}

#[allow(dead_code)]
pub(crate) fn key_request_for(
    session_id: &str,
    event: &rune::KeyEvent,
) -> Option<TerminalKeyRequest> {
    let (key, text) = terminal_key_fields(event)?;
    Some(TerminalKeyRequest {
        session_id: session_id.to_string(),
        key,
        action: TerminalKeyAction::Press,
        text,
        modifiers: modifier_names(event.mods),
        repeat: false,
        unshifted_codepoint: None,
        win32: None,
    })
}
