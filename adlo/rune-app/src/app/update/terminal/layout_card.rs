//! terminal layout card actions

use super::super::shared::*;
use super::super::*;
use super::*;

pub(crate) fn clamp_pane_label(value: &str) -> String {
    value.chars().next().map(String::from).unwrap_or_default()
}

pub(crate) fn layout_card_active(state: &AppState) -> Option<(String, String)> {
    let host = crate::features::terminal::view::active_host(state)?;
    if !state.terminal.layout_card.is_open(host) {
        return None;
    }
    let tab_id = terminal_host_tab_id(state, host)?;
    Some((host.to_string(), tab_id))
}

pub(crate) fn layout_card_target(
    state: &AppState,
    tab_id: &str,
    pointer: [f32; 2],
    exclude: Option<&str>,
) -> Option<String> {
    let rect = state.terminal.layout_card.rect?;
    if rect[2] <= 1.0 || rect[3] <= 1.0 {
        return None;
    }
    if rect[2] <= 2.0 || rect[3] <= 2.0 {
        return None;
    }
    let nx = (pointer[0] - rect[0] - 1.0) / (rect[2] - 2.0);
    let ny = (pointer[1] - rect[1] - 1.0) / (rect[3] - 2.0);
    if !(0.0..=1.0).contains(&nx) || !(0.0..=1.0).contains(&ny) {
        return None;
    }
    let layout = state
        .terminal
        .tab_layouts
        .get(tab_id)
        .cloned()
        .or_else(|| {
            state
                .terminal
                .pane_ids(tab_id)
                .first()
                .cloned()
                .map(PaneNode::Leaf)
        })?;
    let mut rects = Vec::new();
    layout.rects(PaneRect::FULL, &mut rects);
    rects
        .into_iter()
        .rev()
        .find(|(pane, rect)| {
            exclude != Some(pane.as_str())
                && nx >= rect.x
                && nx <= rect.x + rect.w
                && ny >= rect.y
                && ny <= rect.y + rect.h
        })
        .map(|(pane, _)| pane)
}

pub(crate) fn swap_card_panes(state: &mut AppState, tab_id: &str, a: &str, b: &str) -> bool {
    if !state.terminal.swap_panes(tab_id, a, b) {
        return false;
    }
    state
        .terminal
        .layout_card
        .history
        .push((a.to_string(), b.to_string()));
    true
}

/// Commit an in-progress tile label before the card loses focus or closes.
pub(crate) fn commit_layout_card_label(state: &mut AppState) {
    let Some(pane_id) = state.terminal.layout_card.editing.take() else {
        return;
    };
    let label = clamp_pane_label(&state.terminal.layout_card.label.text);
    state.terminal.layout_card.label = rune::TextEdit::default();
    if !state
        .terminal
        .sessions
        .iter()
        .any(|session| session.session_id == pane_id)
    {
        return;
    }
    if label.is_empty() {
        state.terminal.pane_labels.remove(&pane_id);
    } else {
        state.terminal.pane_labels.insert(pane_id, label);
    }
}

pub(crate) fn reduce(state: &mut AppState, action: Action) -> Vec<Effect> {
    match action {
        Action::TerminalToggleLayoutCard { prefix } => {
            let host = if prefix == "center-terminal" {
                "center-terminal"
            } else {
                "terminal"
            };
            let Some(tab_id) = terminal_host_tab_id(state, host) else {
                return Vec::new();
            };
            let was_open = state.terminal.layout_card.is_open(host);
            if was_open {
                commit_layout_card_label(state);
            }
            let opened = state.terminal.toggle_layout_card(host, &tab_id);
            if opened {
                let other = if host == "center-terminal" {
                    "terminal"
                } else {
                    "center-terminal"
                };
                state.terminal.layout_card.set_open(other, false);
                state.terminal.close_more_menu();
                state.terminal.close_add_pane_menu();
                state.terminal.close_tab_menu();
                state.terminal.close_group_menu();
                state.terminal.selector_menu_open = false;
            }
            Vec::new()
        }
        Action::TerminalCloseLayoutCard { prefix } => {
            let host = if prefix == "center-terminal" {
                "center-terminal"
            } else {
                "terminal"
            };
            commit_layout_card_label(state);
            state.terminal.layout_card.set_open(host, false);
            Vec::new()
        }
        Action::TerminalLayoutCardMeasured { prefix, rect } => {
            let host = if prefix == "center-terminal" {
                "center-terminal"
            } else {
                "terminal"
            };
            if state.terminal.layout_card.is_open(host) {
                state.terminal.layout_card.rect = Some(rect);
            }
            Vec::new()
        }
        Action::TerminalLayoutCardEnterSwap => {
            let Some((host, tab_id)) = layout_card_active(state) else {
                return Vec::new();
            };
            if state.terminal.layout_mode(&tab_id) != PaneLayoutMode::Equal {
                return Vec::new();
            }
            let card = &mut state.terminal.layout_card;
            if !card.is_open(&host) {
                return Vec::new();
            }
            card.swap_mode = true;
            card.selected.clear();
            card.history.clear();
            card.editing = None;
            card.label = rune::TextEdit::default();
            card.drag = None;
            card.drop_target = None;
            card.suppress_click = false;
            Vec::new()
        }
        Action::TerminalLayoutCardExitSwap => {
            let Some((host, tab_id)) = layout_card_active(state) else {
                return Vec::new();
            };
            if state.terminal.layout_mode(&tab_id) != PaneLayoutMode::Equal {
                return Vec::new();
            }
            let card = &mut state.terminal.layout_card;
            if !card.is_open(&host) {
                return Vec::new();
            }
            card.swap_mode = false;
            card.selected.clear();
            card.history.clear();
            card.editing = None;
            card.label = rune::TextEdit::default();
            card.drag = None;
            card.drop_target = None;
            card.suppress_click = false;
            Vec::new()
        }
        Action::TerminalLayoutCardClick { pane_id } => {
            let Some((host, tab_id)) = layout_card_active(state) else {
                return Vec::new();
            };
            if state.terminal.layout_mode(&tab_id) != PaneLayoutMode::Equal {
                return Vec::new();
            }
            if !state.terminal.layout_card.is_open(&host) {
                return Vec::new();
            }
            let valid_pane = state.terminal.pane_ids(&tab_id).contains(&pane_id);
            let card = &mut state.terminal.layout_card;
            if card.suppress_click {
                card.suppress_click = false;
                return Vec::new();
            }
            if !card.swap_mode || !valid_pane {
                return Vec::new();
            }
            if let Some(position) = card.selected.iter().position(|pane| *pane == pane_id) {
                card.selected.remove(position);
            } else if card.selected.len() < 2 {
                card.selected.push(pane_id);
            }
            Vec::new()
        }
        Action::TerminalLayoutCardConfirmSwap => {
            let Some((host, tab_id)) = layout_card_active(state) else {
                return Vec::new();
            };
            let card = &state.terminal.layout_card;
            if !card.is_open(&host)
                || !card.swap_mode
                || state.terminal.layout_mode(&tab_id) != PaneLayoutMode::Equal
                || card.selected.len() != 2
            {
                return Vec::new();
            }
            let a = card.selected[0].clone();
            let b = card.selected[1].clone();
            let swapped = swap_card_panes(state, &tab_id, &a, &b);
            if swapped {
                state.terminal.layout_card.selected.clear();
                state.terminal.layout_card.suppress_click = false;
            }
            if swapped {
                persist_ui(state)
            } else {
                Vec::new()
            }
        }
        Action::TerminalLayoutCardRevertSwap => {
            let Some((host, tab_id)) = layout_card_active(state) else {
                return Vec::new();
            };
            let card = &state.terminal.layout_card;
            if !card.is_open(&host)
                || !card.swap_mode
                || state.terminal.layout_mode(&tab_id) != PaneLayoutMode::Equal
            {
                return Vec::new();
            }
            let Some((a, b)) = card.history.last().cloned() else {
                return Vec::new();
            };
            let swapped = state.terminal.swap_panes(&tab_id, &a, &b);
            if swapped {
                let card = &mut state.terminal.layout_card;
                card.history.pop();
                card.selected.clear();
                card.suppress_click = false;
            }
            if swapped {
                persist_ui(state)
            } else {
                Vec::new()
            }
        }
        Action::TerminalLayoutCardBeginLabel { pane_id } => {
            let Some((host, tab_id)) = layout_card_active(state) else {
                return Vec::new();
            };
            let card = &state.terminal.layout_card;
            if !card.is_open(&host)
                || card.swap_mode
                || card.editing.is_some()
                || state.terminal.layout_mode(&tab_id) != PaneLayoutMode::Equal
                || !state.terminal.pane_ids(&tab_id).contains(&pane_id)
            {
                return Vec::new();
            }
            let existing = state
                .terminal
                .pane_label(&pane_id)
                .unwrap_or_default()
                .to_string();
            let card = &mut state.terminal.layout_card;
            card.editing = Some(pane_id);
            card.label = rune::TextEdit::new(existing);
            card.suppress_click = false;
            card.drag = None;
            card.drop_target = None;
            Vec::new()
        }
        Action::TerminalLayoutCardCommitLabel => {
            let Some((host, tab_id)) = layout_card_active(state) else {
                return Vec::new();
            };
            if !state.terminal.layout_card.is_open(&host)
                || state.terminal.layout_mode(&tab_id) != PaneLayoutMode::Equal
            {
                return Vec::new();
            }
            commit_layout_card_label(state);
            Vec::new()
        }
        Action::TerminalLayoutCardCancelLabel => {
            let Some((host, _tab_id)) = layout_card_active(state) else {
                return Vec::new();
            };
            let card = &mut state.terminal.layout_card;
            if !card.is_open(&host) {
                return Vec::new();
            }
            card.editing = None;
            card.label = rune::TextEdit::default();
            Vec::new()
        }
        Action::TerminalLayoutCardDragStart { pane_id, x, y } => {
            let Some((host, tab_id)) = layout_card_active(state) else {
                return Vec::new();
            };
            if !state.terminal.layout_card.is_open(&host)
                || state.terminal.layout_card.swap_mode
                || state.terminal.layout_card.editing.is_some()
                || state.terminal.layout_mode(&tab_id) != PaneLayoutMode::Equal
                || !state.terminal.pane_ids(&tab_id).contains(&pane_id)
            {
                return Vec::new();
            }
            let card = &mut state.terminal.layout_card;
            card.suppress_click = false;
            card.drop_target = None;
            card.drag = Some(TerminalLayoutCardDrag {
                tab_id,
                pane_id,
                start_window: [x, y],
                pointer: [x, y],
                active: false,
            });
            Vec::new()
        }
        Action::TerminalLayoutCardDragMove { x, y } => {
            let Some((host, tab_id)) = layout_card_active(state) else {
                return Vec::new();
            };
            let active_pane = {
                let card = &mut state.terminal.layout_card;
                if !card.is_open(&host) {
                    return Vec::new();
                }
                let Some(drag) = card.drag.as_mut() else {
                    return Vec::new();
                };
                if drag.tab_id != tab_id {
                    return Vec::new();
                }
                drag.pointer = [x, y];
                if !drag.active {
                    let dx = x - drag.start_window[0];
                    let dy = y - drag.start_window[1];
                    if dx * dx + dy * dy > 16.0 {
                        drag.active = true;
                    }
                }
                drag.active.then(|| drag.pane_id.clone())
            };
            if let Some(pane_id) = active_pane {
                let target = layout_card_target(state, &tab_id, [x, y], Some(&pane_id));
                state.terminal.layout_card.drop_target = target;
            }
            Vec::new()
        }
        Action::TerminalLayoutCardDragEnd { x, y } => {
            let Some((host, tab_id)) = layout_card_active(state) else {
                return Vec::new();
            };
            let card = &mut state.terminal.layout_card;
            if !card.is_open(&host) {
                return Vec::new();
            }
            let Some(drag) = card.drag.take() else {
                return Vec::new();
            };
            card.drop_target = None;
            let mut swapped = false;
            if drag.tab_id == tab_id
                && drag.active
                && state.terminal.layout_mode(&tab_id) == PaneLayoutMode::Equal
            {
                if let Some(target) =
                    layout_card_target(state, &tab_id, [x, y], Some(&drag.pane_id))
                {
                    swapped = swap_card_panes(state, &tab_id, &drag.pane_id, &target);
                }
                state.terminal.layout_card.suppress_click = true;
            }
            if swapped {
                persist_ui(state)
            } else {
                Vec::new()
            }
        }
        _ => unreachable!("terminal/layout_card received an action outside its domain"),
    }
}
