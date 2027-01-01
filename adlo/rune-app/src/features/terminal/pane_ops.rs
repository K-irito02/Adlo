//! Pane layout mode helpers, free rectangles, pane metadata and layout-card state.

use std::collections::{BTreeMap, BTreeSet};

use rune::TextEdit;

use super::layout::{PaneLayoutMode, PaneOrientation, PaneRect};
use super::state::TerminalUiState;

#[derive(Clone, Debug)]
pub struct TerminalSplitPending {
    pub tab_id: String,
    pub host: String,
    pub active_pane: String,
    pub direction: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TerminalFreeDrag {
    pub tab_id: String,
    pub pane_id: String,
    pub edge: String,
    pub start: PaneRect,
    pub host: (f32, f32),
}

#[derive(Clone, Debug, PartialEq)]
pub struct TerminalLayoutCardDrag {
    pub tab_id: String,
    pub pane_id: String,
    pub start_window: [f32; 2],
    pub pointer: [f32; 2],
    pub active: bool,
}

/// Per-host equal-layout card UI. One interaction scratch is enough because
/// only the active host receives input; the right panel and center each keep
/// their own open flag, matching the legacy component instances.
#[derive(Default)]
pub struct TerminalLayoutCardState {
    pub open_panel: bool,
    pub open_center: bool,
    pub swap_mode: bool,
    pub selected: Vec<String>,
    pub history: Vec<(String, String)>,
    pub editing: Option<String>,
    pub label: TextEdit,
    pub drag: Option<TerminalLayoutCardDrag>,
    pub drop_target: Option<String>,
    pub rect: Option<[f32; 4]>,
    pub suppress_click: bool,
}

impl TerminalLayoutCardState {
    pub fn is_open(&self, prefix: &str) -> bool {
        if prefix == "center-terminal" {
            self.open_center
        } else {
            self.open_panel
        }
    }

    pub fn set_open(&mut self, prefix: &str, open: bool) {
        if prefix == "center-terminal" {
            self.open_center = open;
        } else {
            self.open_panel = open;
        }
        if open || (!self.open_panel && !self.open_center) {
            self.reset_interactions();
        }
    }

    pub fn reset_interactions(&mut self) {
        self.swap_mode = false;
        self.selected.clear();
        self.history.clear();
        self.editing = None;
        self.label = TextEdit::default();
        self.drag = None;
        self.drop_target = None;
        self.suppress_click = false;
    }

    /// A pane was added, removed, or replaced under an open card. Keep the
    /// card and its swap mode, but drop interactions that name old panes.
    pub fn panes_changed(&mut self) {
        self.selected.clear();
        self.history.clear();
        self.editing = None;
        self.label = TextEdit::default();
        self.drag = None;
        self.drop_target = None;
        self.suppress_click = false;
    }

    pub fn close_all(&mut self) {
        self.open_panel = false;
        self.open_center = false;
        self.reset_interactions();
    }
}

impl TerminalUiState {
    pub fn layout_mode(&self, tab_id: &str) -> PaneLayoutMode {
        self.tab_layout_modes
            .get(tab_id)
            .copied()
            .unwrap_or(PaneLayoutMode::Equal)
    }

    fn derive_layout_rects(&self, tab_id: &str) -> BTreeMap<String, PaneRect> {
        let mut out = BTreeMap::new();
        if let Some(layout) = self.tab_layouts.get(tab_id) {
            let mut rects = Vec::new();
            layout.rects(PaneRect::FULL, &mut rects);
            for (id, rect) in rects {
                out.insert(id, rect);
            }
        } else {
            out.insert(tab_id.to_string(), PaneRect::FULL);
        }
        out
    }

    pub fn free_rects_for_tab(&self, tab_id: &str) -> BTreeMap<String, PaneRect> {
        let panes = self.pane_ids(tab_id);
        let mut rects = self.derive_layout_rects(tab_id);
        if let Some(saved) = self.free_pane_rects.get(tab_id) {
            for (id, rect) in saved {
                if panes.iter().any(|pane| pane == id) {
                    rects.insert(id.clone(), *rect);
                }
            }
        }
        for pane in panes {
            rects.entry(pane).or_insert(PaneRect::FULL);
        }
        rects
    }

    pub fn set_layout_mode(&mut self, tab_id: &str, mode: PaneLayoutMode) {
        match mode {
            PaneLayoutMode::Free => {
                let rects = self.free_rects_for_tab(tab_id);
                self.free_pane_rects.insert(tab_id.to_string(), rects);
            }
            PaneLayoutMode::Equal => {
                self.free_pane_rects.remove(tab_id);
            }
        }
        self.tab_layout_modes.insert(tab_id.to_string(), mode);
    }

    pub fn reset_auto_layout(&mut self, tab_id: &str) {
        if let Some(layout) = self.tab_layouts.get_mut(tab_id) {
            layout.equalize();
        }
        self.free_pane_rects.remove(tab_id);
        self.tab_layout_modes
            .insert(tab_id.to_string(), PaneLayoutMode::Equal);
    }

    /// Activate the legacy layout card only for the active equal-mode tab.
    pub fn toggle_layout_card(&mut self, prefix: &str, tab_id: &str) -> bool {
        if self.layout_mode(tab_id) != PaneLayoutMode::Equal {
            return false;
        }
        let open = !self.layout_card.is_open(prefix);
        self.layout_card.set_open(prefix, open);
        open
    }

    pub fn ensure_pane_color(&mut self, tab_id: &str, pane_id: &str) -> usize {
        if let Some(index) = self.pane_colors.get(pane_id) {
            return *index;
        }
        let used: BTreeSet<usize> = self
            .pane_ids(tab_id)
            .into_iter()
            .filter(|pane| pane != pane_id)
            .filter_map(|pane| self.pane_colors.get(&pane).copied())
            .collect();
        let mut index = 0;
        while used.contains(&index) {
            index += 1;
        }
        self.pane_colors.insert(pane_id.to_string(), index);
        index
    }

    pub fn pane_color_index(&self, tab_id: &str, pane_id: &str) -> usize {
        if let Some(index) = self.pane_colors.get(pane_id) {
            return *index;
        }
        self.pane_ids(tab_id)
            .iter()
            .position(|pane| pane == pane_id)
            .unwrap_or(0)
    }

    pub fn pane_label(&self, pane_id: &str) -> Option<&str> {
        self.pane_labels
            .get(pane_id)
            .map(String::as_str)
            .filter(|label| !label.is_empty())
    }

    pub fn remove_pane_metadata(&mut self, pane_id: &str) {
        self.pane_labels.remove(pane_id);
        self.pane_colors.remove(pane_id);
        self.layout_card.selected.retain(|pane| pane != pane_id);
        self.layout_card
            .history
            .retain(|(a, b)| a != pane_id && b != pane_id);
        if self.layout_card.editing.as_deref() == Some(pane_id) {
            self.layout_card.editing = None;
            self.layout_card.label = TextEdit::default();
        }
        if self.layout_card.drop_target.as_deref() == Some(pane_id) {
            self.layout_card.drop_target = None;
        }
        if self
            .layout_card
            .drag
            .as_ref()
            .is_some_and(|drag| drag.pane_id == pane_id)
        {
            self.layout_card.drag = None;
        }
    }

    pub fn rename_pane_metadata(&mut self, old_id: &str, new_id: &str) {
        if old_id == new_id {
            return;
        }
        if let Some(label) = self.pane_labels.remove(old_id) {
            self.pane_labels.insert(new_id.to_string(), label);
        }
        if let Some(color) = self.pane_colors.remove(old_id) {
            self.pane_colors.insert(new_id.to_string(), color);
        }
        for pane in &mut self.layout_card.selected {
            if pane == old_id {
                *pane = new_id.to_string();
            }
        }
        for (a, b) in &mut self.layout_card.history {
            if a == old_id {
                *a = new_id.to_string();
            }
            if b == old_id {
                *b = new_id.to_string();
            }
        }
        if self.layout_card.editing.as_deref() == Some(old_id) {
            self.layout_card.editing = Some(new_id.to_string());
        }
        if self
            .layout_card
            .drag
            .as_ref()
            .is_some_and(|drag| drag.pane_id == old_id || drag.tab_id == old_id)
        {
            self.layout_card.drag = None;
            self.layout_card.drop_target = None;
        }
        if self.layout_card.drop_target.as_deref() == Some(old_id) {
            self.layout_card.drop_target = Some(new_id.to_string());
        }
    }

    /// Swap two panes in array order and in the equal tree; free rectangles
    /// follow the identity swap when that mode has saved geometry.
    pub fn swap_panes(&mut self, tab_id: &str, a: &str, b: &str) -> bool {
        if a == b
            || !self.pane_ids(tab_id).contains(&a.to_string())
            || !self.pane_ids(tab_id).contains(&b.to_string())
        {
            return false;
        }
        if let Some(panes) = self.tab_panes.get_mut(tab_id) {
            let Some(ia) = panes.iter().position(|pane| pane == a) else {
                return false;
            };
            let Some(ib) = panes.iter().position(|pane| pane == b) else {
                return false;
            };
            panes.swap(ia, ib);
        }
        if let Some(layout) = self.tab_layouts.get_mut(tab_id) {
            layout.swap_leaves(a, b);
        }
        if let Some(rects) = self.free_pane_rects.get_mut(tab_id) {
            let ra = rects.get(a).copied();
            let rb = rects.get(b).copied();
            if let (Some(ra), Some(rb)) = (ra, rb) {
                rects.insert(a.to_string(), rb);
                rects.insert(b.to_string(), ra);
            }
        }
        true
    }

    /// In free mode a new split takes half of the focused pane's rectangle
    /// while every other pane keeps its own geometry.
    pub fn split_free_pane(
        &mut self,
        tab_id: &str,
        active_pane: &str,
        direction: &str,
        new_id: &str,
    ) {
        let mut rects = self.free_rects_for_tab(tab_id);
        let Some(rect) = rects.get(active_pane).copied() else {
            return;
        };
        let horizontal = matches!(direction, "left" | "right");
        let (a, b) = rect.split(
            if horizontal {
                PaneOrientation::Row
            } else {
                PaneOrientation::Column
            },
            0.5,
        );
        let (old, new) = if matches!(direction, "left" | "up") {
            (b, a)
        } else {
            (a, b)
        };
        rects.insert(active_pane.to_string(), old);
        rects.insert(new_id.to_string(), new);
        self.free_pane_rects.insert(tab_id.to_string(), rects);
    }

    /// Drop all split bookkeeping for a tab without touching its PTY sessions.
    pub fn forget_tab_group(&mut self, tab_id: &str) {
        let panes = self.pane_ids(tab_id);
        self.tab_panes.remove(tab_id);
        self.pane_active.remove(tab_id);
        self.tab_layouts.remove(tab_id);
        self.tab_layout_modes.remove(tab_id);
        self.free_pane_rects.remove(tab_id);
        self.split_rects.remove(tab_id);
        if self
            .free_drag
            .as_ref()
            .is_some_and(|drag| drag.tab_id == tab_id)
        {
            self.free_drag = None;
        }
        for pane in &panes {
            self.pane_rects.remove(pane);
            self.pane_viewports.remove(pane);
            self.pane_resize_pending.remove(pane);
            self.remove_pane_metadata(pane);
        }
        if self
            .maximized_pane
            .as_deref()
            .is_some_and(|pane| panes.iter().any(|id| id == pane))
        {
            self.maximized_pane = None;
        }
        if self
            .split_pending
            .as_ref()
            .is_some_and(|pending| pending.tab_id == tab_id)
        {
            self.split_pending = None;
        }
    }

    /// Remove one pane from a split tab, collapsing the tree when two panes
    /// become one. Returns the new focused pane id (or None for single tabs).
    pub fn remove_pane_from_group(&mut self, tab_id: &str, pane_id: &str) -> Option<String> {
        let panes = self.tab_panes.get(tab_id)?.clone();
        if panes.len() <= 1 || !panes.iter().any(|pane| pane == pane_id) {
            return None;
        }
        let index = panes.iter().position(|pane| pane == pane_id)?;
        let remaining: Vec<String> = panes.into_iter().filter(|pane| pane != pane_id).collect();
        let active_before = self.active_pane_for_tab(tab_id);
        let next_active = if active_before == pane_id {
            remaining[index.min(remaining.len() - 1)].clone()
        } else {
            active_before
        };
        if let Some(layout) = self.tab_layouts.get(tab_id) {
            if let Some(layout) = layout.clone().remove_leaf(pane_id) {
                self.tab_layouts.insert(tab_id.to_string(), layout);
            }
        }
        if let Some(rects) = self.free_pane_rects.get_mut(tab_id) {
            rects.remove(pane_id);
        }
        self.remove_pane_metadata(pane_id);
        self.pane_rects.remove(pane_id);
        self.pane_viewports.remove(pane_id);
        self.pane_resize_pending.remove(pane_id);
        if self.maximized_pane.as_deref() == Some(pane_id) {
            self.maximized_pane = None;
        }
        if remaining.len() >= 2 {
            self.pane_active
                .insert(tab_id.to_string(), next_active.clone());
            if let Some(panes) = self.tab_panes.get_mut(tab_id) {
                *panes = remaining;
            }
            Some(next_active)
        } else {
            self.tab_panes.remove(tab_id);
            self.pane_active.remove(tab_id);
            self.tab_layouts.remove(tab_id);
            self.tab_layout_modes.remove(tab_id);
            self.free_pane_rects.remove(tab_id);
            self.split_rects.remove(tab_id);
            if self
                .free_drag
                .as_ref()
                .is_some_and(|drag| drag.tab_id == tab_id)
            {
                self.free_drag = None;
            }
            remaining.first().cloned()
        }
    }
}
