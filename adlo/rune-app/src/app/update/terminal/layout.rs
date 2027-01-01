//! terminal layout, free drag and runtime I/O actions

use super::super::shared::*;
use super::super::*;
use super::create::restart_terminal_session_at;
use super::layout_card::commit_layout_card_label;
use super::*;

pub(crate) fn drag_free_rect(
    start: PaneRect,
    edge: &str,
    dx: f32,
    dy: f32,
    min_w: f32,
    min_h: f32,
) -> PaneRect {
    let mut x = start.x;
    let mut y = start.y;
    let mut w = start.w;
    let mut h = start.h;
    if edge == "move" {
        x += dx;
        y += dy;
    } else {
        if edge.contains('e') {
            w += dx;
        }
        if edge.contains('w') {
            x += dx;
            w -= dx;
        }
        if edge.contains('s') {
            h += dy;
        }
        if edge.contains('n') {
            y += dy;
            h -= dy;
        }
        if w < min_w {
            if edge.contains('w') {
                x = start.x + start.w - min_w;
            }
            w = min_w;
        }
        if h < min_h {
            if edge.contains('n') {
                y = start.y + start.h - min_h;
            }
            h = min_h;
        }
    }
    w = w.clamp(min_w, 1.0);
    h = h.clamp(min_h, 1.0);
    PaneRect {
        x: x.clamp(0.0, 1.0 - w),
        y: y.clamp(0.0, 1.0 - h),
        w,
        h,
    }
}

/// Recompute the measured grid after a font-size change and sync the active
/// PTY when the visible host is already known. The layout rect stays fixed;
/// only the cell metrics change.
pub(crate) fn reflow_terminal_after_font_change(state: &mut AppState) -> Vec<Effect> {
    if let Some(host) = crate::features::terminal::view::active_host(state) {
        if let Some(tab_id) = terminal_host_tab_id(state, host) {
            let panes = state.terminal.pane_ids(&tab_id);
            if panes.len() > 1 {
                let font_size = state.terminal.display.font_size;
                let rects: Vec<(String, [f32; 4])> = panes
                    .iter()
                    .filter_map(|pane| {
                        state
                            .terminal
                            .pane_rects
                            .get(pane)
                            .map(|rect| (pane.clone(), *rect))
                    })
                    .collect();
                let mut effects = Vec::new();
                for (pane, rect) in rects {
                    let (cols, rows) =
                        crate::features::terminal::view::grid_for_rect_with_font(rect, font_size);
                    state
                        .terminal
                        .pane_viewports
                        .insert(pane.clone(), (cols, rows));
                    effects.extend(queue_pane_resize(state, &pane, cols, rows));
                }
                return effects;
            }
        }
    }
    if let Some(rect) = state.terminal.viewport_rect {
        let (cols, rows) = crate::features::terminal::view::grid_for_rect_with_font(
            rect,
            state.terminal.display.font_size,
        );
        state.terminal.viewport = Some((cols, rows));
    }
    terminal_resize_effect(state)
}

pub(crate) fn reduce(state: &mut AppState, action: Action) -> Vec<Effect> {
    match action {
        Action::TerminalTogglePaneBorders => {
            state.terminal.display.show_pane_borders = !state.terminal.display.show_pane_borders;
            persist_ui(state)
        }
        Action::TerminalToggleActiveHighlight => {
            state.terminal.display.show_active_highlight =
                !state.terminal.display.show_active_highlight;
            persist_ui(state)
        }
        Action::TerminalFontIncrease => {
            if state.terminal.display.font_size >= TERMINAL_FONT_SIZE_MAX {
                return Vec::new();
            }
            state.terminal.display.font_size = (state.terminal.display.font_size + 1)
                .clamp(TERMINAL_FONT_SIZE_MIN, TERMINAL_FONT_SIZE_MAX);
            let mut effects = persist_ui(state);
            effects.extend(reflow_terminal_after_font_change(state));
            effects
        }
        Action::TerminalFontDecrease => {
            if state.terminal.display.font_size <= TERMINAL_FONT_SIZE_MIN {
                return Vec::new();
            }
            state.terminal.display.font_size = state.terminal.display.font_size.saturating_sub(1);
            let mut effects = persist_ui(state);
            effects.extend(reflow_terminal_after_font_change(state));
            effects
        }
        Action::TerminalFontReset => {
            if state.terminal.display.font_size == TERMINAL_FONT_SIZE_DEFAULT {
                return Vec::new();
            }
            state.terminal.display.font_size = TERMINAL_FONT_SIZE_DEFAULT;
            let mut effects = persist_ui(state);
            effects.extend(reflow_terminal_after_font_change(state));
            effects
        }
        Action::TerminalSplitSession { direction } => begin_terminal_split(state, &direction),
        Action::TerminalSplitSessionAt { direction, center } => {
            let host = if center {
                "center-terminal"
            } else {
                "terminal"
            };
            begin_terminal_split_at(state, host, &direction)
        }
        Action::TerminalFocusPane { session_id, center } => {
            let tab_root = state.terminal.tab_id_for_session(&session_id);
            let pane = session_id.clone();
            if !state
                .terminal
                .sessions
                .iter()
                .any(|session| session.session_id == pane)
            {
                return Vec::new();
            }
            let running = state
                .terminal
                .snapshots
                .get(&pane)
                .map(|snapshot| snapshot.running)
                .or_else(|| {
                    state
                        .terminal
                        .sessions
                        .iter()
                        .find(|session| session.session_id == pane)
                        .map(|session| session.running)
                })
                .unwrap_or(false);
            finish_terminal_rename(state, true);
            state.terminal.selector_menu_open = false;
            state.terminal.close_more_menu();
            state.terminal.close_group_menu();
            state.terminal.close_tab_menu();
            state.terminal.close_search();
            if center {
                let Some(tab_id) = state
                    .shell
                    .center_tabs
                    .iter()
                    .find(|tab| {
                        tab.kind == CenterTabKind::Terminal
                            && tab.ref_id.as_deref() == Some(tab_root.as_str())
                    })
                    .map(|tab| tab.id.clone())
                else {
                    return Vec::new();
                };
                state.shell.center_active_tab_id = Some(tab_id);
                state.terminal.pane_active.insert(tab_root, pane.clone());
                state.terminal.center_chooser_open = false;
                state.terminal.center_input = rune::TextEdit::default();
                state.terminal.pending_input = None;
                state.terminal.sending = false;
                state.terminal.error = None;
                state.terminal.next_poll_at = None;
                let needs_snapshot = !state.terminal.snapshots.contains_key(&pane);
                let mut effects = persist_ui(state);
                if needs_snapshot && running && state.base_url.is_some() {
                    effects.push(Effect::TerminalSnapshot {
                        session_id: pane.clone(),
                    });
                }
                effects.extend(terminal_resize_effect(state));
                if !running {
                    effects.extend(restart_terminal_session_at(state, &pane, true));
                }
                effects
            } else {
                if state.terminal.is_center_session(&tab_root) {
                    return Vec::new();
                }
                state.terminal.pane_active.insert(tab_root, pane.clone());
                state.terminal.active_session_id = Some(pane.clone());
                state.terminal.error = None;
                state.terminal.input = rune::TextEdit::default();
                state.terminal.pending_input = None;
                state.terminal.sending = false;
                state.terminal.next_poll_at = None;
                let needs_snapshot = !state.terminal.snapshots.contains_key(&pane);
                state.terminal.loading = needs_snapshot;
                let mut effects = persist_ui(state);
                if needs_snapshot && running && state.base_url.is_some() {
                    effects.push(Effect::TerminalSnapshot {
                        session_id: pane.clone(),
                    });
                }
                effects.extend(terminal_resize_effect(state));
                if !running {
                    effects.extend(restart_terminal_session_at(state, &pane, false));
                }
                effects
            }
        }
        Action::TerminalClosePane(session_id) => {
            let tab_root = state.terminal.tab_id_for_session(&session_id);
            let panes = state.terminal.pane_ids(&tab_root);
            if panes.len() <= 1 {
                return update(state, Action::TerminalCloseSession(tab_root));
            }
            let pane = if panes.contains(&session_id) {
                session_id
            } else {
                state.terminal.active_pane_for_tab(&tab_root)
            };
            let was_center = state.terminal.is_center_session(&tab_root)
                || state
                    .terminal
                    .active_session_id
                    .as_deref()
                    .is_some_and(|_| state.terminal.is_center_session(&pane));
            let closing_root = pane == tab_root;
            if closing_root {
                let new_root = panes
                    .iter()
                    .find(|id| id.as_str() != pane.as_str())
                    .cloned()
                    .unwrap_or_else(|| tab_root.clone());
                let remaining: Vec<String> = panes
                    .iter()
                    .filter(|id| id.as_str() != pane)
                    .cloned()
                    .collect();
                state.terminal.tab_panes.remove(&tab_root);
                if remaining.len() >= 2 {
                    state.terminal.tab_panes.insert(new_root.clone(), remaining);
                }
                let active = state
                    .terminal
                    .pane_active
                    .remove(&tab_root)
                    .map(|active| {
                        if active == pane {
                            new_root.clone()
                        } else {
                            active
                        }
                    })
                    .unwrap_or_else(|| new_root.clone());
                if state.terminal.tab_panes.contains_key(&new_root) {
                    state.terminal.pane_active.insert(new_root.clone(), active);
                } else {
                    state.terminal.pane_active.remove(&new_root);
                }
                if let Some(layout) = state.terminal.tab_layouts.remove(&tab_root) {
                    if let Some(next) = layout.remove_leaf(&pane) {
                        if state.terminal.tab_panes.contains_key(&new_root) {
                            state.terminal.tab_layouts.insert(new_root.clone(), next);
                        }
                    }
                }
                for tab in state
                    .shell
                    .center_tabs
                    .iter_mut()
                    .filter(|tab| tab.kind == CenterTabKind::Terminal)
                {
                    if tab.ref_id.as_deref() == Some(tab_root.as_str()) {
                        tab.ref_id = Some(new_root.clone());
                    }
                }
            } else {
                state.terminal.remove_pane_from_group(&tab_root, &pane);
            }
            state.terminal.remove_pane_metadata(&pane);
            state.terminal.layout_card.panes_changed();
            let mut effects = update(state, Action::TerminalCloseSession(pane));
            if was_center {
                recompute_center_chooser(state);
            } else if !state.terminal.is_center_session(&tab_root) {
                let root_now = if closing_root {
                    state.terminal.tab_id_for_session(&tab_root)
                } else {
                    tab_root.clone()
                };
                let exists = state
                    .terminal
                    .sessions
                    .iter()
                    .any(|session| session.session_id == root_now);
                if exists && !closing_root {
                    let active = state.terminal.active_pane_for_tab(&root_now);
                    state.terminal.active_session_id = Some(active);
                    state.terminal.input = rune::TextEdit::default();
                    state.terminal.pending_input = None;
                    state.terminal.sending = false;
                    state.terminal.loading = state.terminal.active_session().is_some()
                        && state.terminal.active_snapshot().is_none()
                        && state.terminal.running();
                }
            }
            effects.extend(terminal_resize_effect(state));
            effects
        }
        Action::TerminalTogglePaneMaximized(session_id) => {
            let tab_root = state.terminal.tab_id_for_session(&session_id);
            if state.terminal.pane_ids(&tab_root).len() <= 1 {
                return Vec::new();
            }
            state.terminal.maximized_pane =
                if state.terminal.maximized_pane.as_deref() == Some(session_id.as_str()) {
                    None
                } else {
                    Some(session_id)
                };
            Vec::new()
        }
        Action::TerminalPaneLayoutMeasured { session_id, rect } => {
            if !state
                .terminal
                .sessions
                .iter()
                .any(|session| session.session_id == session_id)
            {
                return Vec::new();
            }
            state.terminal.pane_rects.insert(session_id.clone(), rect);
            let font_size = state.terminal.display.font_size;
            let (cols, rows) =
                crate::features::terminal::view::grid_for_rect_with_font(rect, font_size);
            state
                .terminal
                .pane_viewports
                .insert(session_id.clone(), (cols, rows));
            queue_pane_resize(state, &session_id, cols, rows)
        }
        Action::TerminalSetLayoutMode { tab_id, mode } => {
            let tab_id = state.terminal.tab_id_for_session(&tab_id);
            if !state.terminal.pane_ids(&tab_id).iter().any(|pane| {
                state
                    .terminal
                    .sessions
                    .iter()
                    .any(|session| session.session_id == *pane)
            }) {
                return Vec::new();
            }
            commit_layout_card_label(state);
            state.terminal.set_layout_mode(&tab_id, mode);
            state.terminal.free_drag = None;
            state.terminal.layout_card.close_all();
            persist_ui(state)
        }
        Action::TerminalAutoLayout { tab_id } => {
            let tab_id = state.terminal.tab_id_for_session(&tab_id);
            if state.terminal.pane_ids(&tab_id).len() <= 1 {
                return Vec::new();
            }
            state.terminal.reset_auto_layout(&tab_id);
            state.terminal.free_drag = None;
            persist_ui(state)
        }
        Action::TerminalSetSplitRatio {
            tab_id,
            path,
            ratio,
        } => {
            let tab_id = state.terminal.tab_id_for_session(&tab_id);
            if state.terminal.layout_mode(&tab_id) != PaneLayoutMode::Equal {
                return Vec::new();
            }
            let host = state
                .terminal
                .split_rects
                .get(&tab_id)
                .map(|rect| (rect[2], rect[3]))
                .or_else(|| {
                    state
                        .terminal
                        .pane_rects
                        .get(&tab_id)
                        .map(|rect| (rect[2], rect[3]))
                })
                .unwrap_or((800.0, 500.0));
            let Some(layout) = state.terminal.tab_layouts.get_mut(&tab_id) else {
                return Vec::new();
            };
            if layout.set_ratio_clamped(&path, ratio, host, (200.0, 120.0)) {
                state.terminal.free_drag = None;
            }
            Vec::new()
        }
        Action::TerminalPersistPaneLayout => persist_ui(state),
        Action::TerminalSplitLayoutMeasured { tab_id, rect } => {
            let tab_id = state.terminal.tab_id_for_session(&tab_id);
            if !state.terminal.pane_ids(&tab_id).iter().any(|pane| {
                state
                    .terminal
                    .sessions
                    .iter()
                    .any(|session| session.session_id == *pane)
            }) {
                return Vec::new();
            }
            state.terminal.split_rects.insert(tab_id, rect);
            Vec::new()
        }
        Action::TerminalFreeDragStart {
            tab_id,
            pane_id,
            edge,
        } => {
            let tab_id = state.terminal.tab_id_for_session(&tab_id);
            if state.terminal.layout_mode(&tab_id) != PaneLayoutMode::Free {
                return Vec::new();
            }
            let valid_edge = matches!(
                edge.as_str(),
                "move" | "n" | "s" | "e" | "w" | "nw" | "ne" | "sw" | "se"
            );
            if !valid_edge || !state.terminal.pane_ids(&tab_id).contains(&pane_id) {
                return Vec::new();
            }
            let Some(rect) = state.terminal.split_rects.get(&tab_id).copied() else {
                return Vec::new();
            };
            if rect[2] <= 1.0 || rect[3] <= 1.0 {
                return Vec::new();
            }
            let Some(start) = state
                .terminal
                .free_rects_for_tab(&tab_id)
                .get(&pane_id)
                .copied()
            else {
                return Vec::new();
            };
            state.terminal.free_drag = Some(TerminalFreeDrag {
                tab_id,
                pane_id,
                edge,
                start,
                host: (rect[2], rect[3]),
            });
            Vec::new()
        }
        Action::TerminalFreeDragMove { dx, dy } => {
            let Some(drag) = state.terminal.free_drag.clone() else {
                return Vec::new();
            };
            if drag.host.0 <= 1.0 || drag.host.1 <= 1.0 {
                return Vec::new();
            }
            let min_w = (200.0 / drag.host.0).min(0.45);
            let min_h = (120.0 / drag.host.1).min(0.45);
            let next = drag_free_rect(
                drag.start,
                &drag.edge,
                dx / drag.host.0,
                dy / drag.host.1,
                min_w,
                min_h,
            );
            let mut rects = state.terminal.free_rects_for_tab(&drag.tab_id);
            rects.insert(drag.pane_id.clone(), next);
            state
                .terminal
                .free_pane_rects
                .insert(drag.tab_id.clone(), rects);
            Vec::new()
        }
        Action::TerminalFreeDragEnd => {
            if state.terminal.free_drag.take().is_some() {
                persist_ui(state)
            } else {
                Vec::new()
            }
        }
        Action::TerminalPoll => {
            if state.base_url.is_none() {
                return Vec::new();
            }
            let mut effects = Vec::new();
            for session in &state.terminal.sessions {
                let running = state
                    .terminal
                    .snapshots
                    .get(&session.session_id)
                    .map(|snapshot| snapshot.running)
                    .unwrap_or(session.running);
                if running {
                    effects.push(Effect::TerminalSnapshot {
                        session_id: session.session_id.clone(),
                    });
                }
            }
            let host_has_snapshot = crate::features::terminal::view::active_host(state)
                .and_then(|host| crate::features::terminal::view::host_snapshot(state, host))
                .is_some();
            if !host_has_snapshot {
                state.terminal.loading = true;
            }
            effects
        }
        Action::TerminalSnapshotLoaded(snapshot) => {
            let Some(session) = state
                .terminal
                .sessions
                .iter_mut()
                .find(|session| session.session_id == snapshot.session_id)
            else {
                return Vec::new();
            };
            session.running = snapshot.running;
            session.exit_code = snapshot.exit_code;
            session.cols = snapshot.cols;
            session.rows = snapshot.rows;
            let snapshot_id = snapshot.session_id.clone();
            let stopped = !snapshot.running;
            let placements = snapshot.graphics.clone();
            let graphics_changed = state
                .terminal
                .graphics_placements
                .get(&snapshot_id)
                .map(Vec::as_slice)
                != Some(placements.as_slice());
            state.terminal_runtime.observe_snapshot(&snapshot);
            state
                .terminal
                .snapshots
                .insert(snapshot_id.clone(), snapshot);
            let mut effects = Vec::new();
            if graphics_changed {
                if placements.is_empty() {
                    state.terminal.graphics.remove(&snapshot_id);
                } else if state.base_url.is_some() {
                    effects.push(Effect::TerminalGraphics {
                        session_id: snapshot_id.clone(),
                    });
                }
                state
                    .terminal
                    .graphics_placements
                    .insert(snapshot_id.clone(), placements);
            }
            if visible_terminal_session_id(state).as_deref() == Some(snapshot_id.as_str()) {
                state.terminal.loading = false;
                state.terminal.error = None;
            }
            if stopped {
                state.terminal.next_poll_at = None;
            }
            effects
        }
        Action::TerminalSnapshotFailed(message) => {
            state.terminal.loading = false;
            state.terminal.error = Some(message);
            Vec::new()
        }
        Action::TerminalInputSubmit => submit_terminal_input(state, false),
        Action::TerminalCenterInputSubmit => submit_terminal_input(state, true),
        Action::TerminalPaste {
            session_id,
            text,
            has_media,
        } => {
            let data = if !text.is_empty() {
                text
            } else if has_media {
                "\u{16}".to_string()
            } else {
                return Vec::new();
            };
            let Some(session) = state
                .terminal
                .sessions
                .iter()
                .find(|session| session.session_id == session_id)
            else {
                return Vec::new();
            };
            let running = state
                .terminal
                .snapshots
                .get(&session_id)
                .map(|snapshot| snapshot.running)
                .unwrap_or(session.running);
            if !running {
                return Vec::new();
            }
            if state.base_url.is_none() {
                state.terminal.error =
                    Some(i18n::t(state.language, "workspace.offline").to_string());
                return Vec::new();
            }
            state.terminal.error = None;
            vec![Effect::TerminalInput { session_id, data }]
        }
        Action::TerminalInputSent => {
            state.terminal.sending = false;
            state.terminal.pending_input = None;
            state.terminal.pending_input_center = false;
            state.terminal.error = None;
            Vec::new()
        }
        Action::TerminalInputFailed(message) => {
            state.terminal.sending = false;
            let target_is_center = state.terminal.pending_input_center;
            state.terminal.pending_input_center = false;
            if let Some(data) = state.terminal.pending_input.take() {
                let target = if target_is_center {
                    &mut state.terminal.center_input
                } else {
                    &mut state.terminal.input
                };
                if target.text.is_empty() {
                    target.text = data.trim_end_matches('\r').to_string();
                }
            }
            state.terminal.error = Some(message.clone());
            toast(state, ToastKind::Error, message);
            Vec::new()
        }
        Action::TerminalKill => kill_terminal_session(state, visible_terminal_session_id(state)),
        Action::TerminalKillAt(host) => {
            let session_id = crate::features::terminal::view::host_session(state, &host)
                .map(|session| session.session_id.clone());
            kill_terminal_session(state, session_id)
        }
        Action::TerminalKillResult { session_id, ok } => {
            if ok {
                if let Some(session) = state
                    .terminal
                    .sessions
                    .iter_mut()
                    .find(|session| session.session_id == session_id)
                {
                    session.running = false;
                }
                if let Some(snapshot) = state.terminal.snapshots.get_mut(&session_id) {
                    snapshot.running = false;
                }
                state.terminal.next_poll_at = None;
            } else {
                state.terminal.error =
                    Some(i18n::t(state.language, "terminal.exitedHint").to_string());
            }
            Vec::new()
        }
        Action::TerminalKillFailed {
            session_id,
            message,
        } => {
            if visible_terminal_session_id(state).as_deref() == Some(session_id.as_str()) {
                state.terminal.error = Some(message.clone());
            }
            toast(state, ToastKind::Error, message);
            Vec::new()
        }
        Action::TerminalViewportResized { cols, rows } => {
            let cols = cols.clamp(20, 300);
            let rows = rows.clamp(4, 120);
            if state.terminal.viewport == Some((cols, rows)) {
                return Vec::new();
            }
            state.terminal.viewport = Some((cols, rows));
            terminal_resize_effect(state)
        }
        Action::TerminalLayoutMeasured { rect } => {
            let (cols, rows) = crate::features::terminal::view::grid_for_rect_with_font(
                rect,
                state.terminal.display.font_size,
            );
            let cols = cols.clamp(20, 300);
            let rows = rows.clamp(4, 120);
            state.terminal.viewport_rect = Some(rect);
            if state.terminal.viewport == Some((cols, rows)) {
                return Vec::new();
            }
            state.terminal.viewport = Some((cols, rows));
            terminal_resize_effect(state)
        }
        Action::TerminalResizeResult {
            session_id,
            cols,
            rows,
            ok,
        } => {
            let pane_pending = state
                .terminal
                .pane_resize_pending
                .get(&session_id)
                .is_some_and(|pending| pending.cols == cols && pending.rows == rows);
            if pane_pending {
                state.terminal.pane_resize_pending.remove(&session_id);
            } else if state.terminal.pane_resize_pending.contains_key(&session_id) {
                return Vec::new();
            }
            let matches_pending = state
                .terminal
                .resize_pending
                .as_ref()
                .is_some_and(|pending| {
                    pending.session_id == session_id && pending.cols == cols && pending.rows == rows
                });
            if !matches_pending
                && state
                    .terminal
                    .resize_pending
                    .as_ref()
                    .is_some_and(|pending| pending.session_id == session_id)
            {
                // A newer geometry superseded this in-flight request.
                return Vec::new();
            }
            if matches_pending {
                state.terminal.resize_pending = None;
            }
            if ok {
                if let Some(session) = state
                    .terminal
                    .sessions
                    .iter_mut()
                    .find(|session| session.session_id == session_id)
                {
                    session.cols = cols;
                    session.rows = rows;
                }
                if let Some(snapshot) = state.terminal.snapshots.get_mut(&session_id) {
                    snapshot.cols = cols;
                    snapshot.rows = rows;
                }
                if visible_terminal_session_id(state).as_deref() == Some(session_id.as_str()) {
                    state.terminal.next_poll_at = None;
                }
            } else if visible_terminal_session_id(state).as_deref() == Some(session_id.as_str()) {
                state.terminal.error =
                    Some(i18n::t(state.language, "terminal.resizeFailed").to_string());
            }
            Vec::new()
        }
        Action::TerminalResizeFailed {
            session_id,
            message,
        } => {
            state.terminal.pane_resize_pending.remove(&session_id);
            if state
                .terminal
                .resize_pending
                .as_ref()
                .is_some_and(|pending| pending.session_id == session_id)
            {
                state.terminal.resize_pending = None;
            }
            if visible_terminal_session_id(state).as_deref() == Some(session_id.as_str()) {
                state.terminal.error = Some(message);
            }
            Vec::new()
        }
        _ => unreachable!("terminal/layout received an action outside its domain"),
    }
}
