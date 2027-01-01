//! Saved terminal tab/pane layout descriptors, serde shapes, hydration and preference snapshots.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use super::layout::{
    PaneLayoutMode, PaneNode, PaneOrientation, PaneRect, auto_grid_tree, auto_rect_for_index,
};
use super::prefs::TerminalPreferences;
use super::state::TerminalUiState;

/// Persisted view of one terminal tab's layout. The JSON shape follows the
/// legacy `mode` / `tree` / `freeRects` archive so equal-mode ratios and free
/// rectangles survive a reload with the same tab identity.
#[derive(Clone, Debug, PartialEq)]
pub struct SavedPaneLayout {
    pub mode: PaneLayoutMode,
    pub tree: Option<PaneNode>,
    pub free_rects: BTreeMap<String, PaneRect>,
}

fn saved_tree_json(node: &PaneNode) -> serde_json::Value {
    match node {
        PaneNode::Leaf(id) => serde_json::json!({"kind": "leaf", "paneId": id}),
        PaneNode::Split {
            orientation,
            ratio,
            first,
            second,
        } => serde_json::json!({
            "kind": "split",
            "orientation": match orientation {
                PaneOrientation::Row => "row",
                PaneOrientation::Column => "column",
            },
            "ratio": ratio,
            "first": saved_tree_json(first),
            "second": saved_tree_json(second),
        }),
    }
}

fn read_saved_tree(raw: &serde_json::Value) -> Option<PaneNode> {
    let object = raw.as_object()?;
    match object.get("kind").and_then(serde_json::Value::as_str)? {
        "leaf" => {
            let pane_id = object.get("paneId")?.as_str()?;
            Some(PaneNode::Leaf(pane_id.to_string()))
        }
        "split" => {
            let orientation = match object.get("orientation")?.as_str()? {
                "row" => PaneOrientation::Row,
                "column" => PaneOrientation::Column,
                _ => return None,
            };
            let ratio = object.get("ratio")?.as_f64()?;
            if !ratio.is_finite() || ratio <= 0.0 || ratio >= 1.0 {
                return None;
            }
            Some(PaneNode::Split {
                orientation,
                ratio: ratio as f32,
                first: Box::new(read_saved_tree(object.get("first")?)?),
                second: Box::new(read_saved_tree(object.get("second")?)?),
            })
        }
        _ => None,
    }
}

fn read_saved_rect(raw: &serde_json::Value) -> Option<PaneRect> {
    let object = raw.as_object()?;
    let unit = |name: &str| {
        object
            .get(name)
            .and_then(serde_json::Value::as_f64)
            .filter(|value| value.is_finite() && (0.0..=1.0).contains(value))
            .map(|value| value as f32)
    };
    Some(PaneRect {
        x: unit("x")?,
        y: unit("y")?,
        w: unit("w")?,
        h: unit("h")?,
    })
}

impl SavedPaneLayout {
    fn from_json(raw: &serde_json::Value) -> Option<Self> {
        let object = raw.as_object()?;
        if !object.contains_key("tree") && !object.contains_key("freeRects") {
            return None;
        }
        let mode = if object.get("mode").and_then(serde_json::Value::as_str) == Some("free") {
            PaneLayoutMode::Free
        } else {
            PaneLayoutMode::Equal
        };
        let tree = object.get("tree").and_then(read_saved_tree);
        let free_rects = if mode == PaneLayoutMode::Free {
            object
                .get("freeRects")
                .and_then(serde_json::Value::as_object)
                .map(|rects| {
                    rects
                        .iter()
                        .filter_map(|(pane, value)| {
                            read_saved_rect(value).map(|rect| (pane.clone(), rect))
                        })
                        .collect()
                })
                .unwrap_or_default()
        } else {
            BTreeMap::new()
        };
        Some(Self {
            mode,
            tree,
            free_rects,
        })
    }
}

impl Serialize for SavedPaneLayout {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeMap;
        let mut map = serializer.serialize_map(Some(3))?;
        map.serialize_entry(
            "mode",
            if self.mode == PaneLayoutMode::Free {
                "free"
            } else {
                "equal"
            },
        )?;
        map.serialize_entry(
            "tree",
            &self
                .tree
                .as_ref()
                .map(saved_tree_json)
                .unwrap_or(serde_json::Value::Null),
        )?;
        let rects: serde_json::Map<String, serde_json::Value> = self
            .free_rects
            .iter()
            .map(|(pane, rect)| {
                (
                    pane.clone(),
                    serde_json::json!({"x": rect.x, "y": rect.y, "w": rect.w, "h": rect.h}),
                )
            })
            .collect();
        map.serialize_entry("freeRects", &rects)?;
        map.end()
    }
}

pub(super) fn deserialize_saved_pane_layouts<'de, D>(
    deserializer: D,
) -> Result<BTreeMap<String, SavedPaneLayout>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let raw = serde_json::Value::deserialize(deserializer)?;
    let Some(object) = raw.as_object() else {
        return Ok(BTreeMap::new());
    };
    Ok(object
        .iter()
        .filter_map(|(tab, value)| {
            SavedPaneLayout::from_json(value).map(|layout| (tab.clone(), layout))
        })
        .collect())
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SavedTerminalLocation {
    #[default]
    Panel,
    Center,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedTerminalPane {
    pub id: String,
    pub shell: String,
    #[serde(default)]
    pub cwd: String,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub label: Option<String>,
    #[serde(default)]
    pub color: Option<usize>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedTerminalTab {
    pub root_id: String,
    #[serde(default)]
    pub location: SavedTerminalLocation,
    pub panes: Vec<SavedTerminalPane>,
    #[serde(default)]
    pub active_pane: Option<String>,
}

impl SavedTerminalTab {
    fn sanitized(mut self) -> Option<Self> {
        if self.root_id.trim().is_empty()
            || self.panes.is_empty()
            || self.panes.len() > 32
            || self.panes[0].id != self.root_id
        {
            return None;
        }
        let mut ids = BTreeSet::new();
        for pane in &self.panes {
            if pane.id.trim().is_empty() || pane.shell.trim().is_empty() {
                return None;
            }
            if !ids.insert(pane.id.clone()) {
                return None;
            }
            if pane.color.is_some_and(|color| color >= 8) {
                return None;
            }
        }
        if self
            .active_pane
            .as_deref()
            .is_some_and(|active| !ids.contains(active))
        {
            self.active_pane = None;
        }
        Some(self)
    }
}

#[derive(Clone, Debug)]
pub struct TerminalRestoreActive {
    pub tab: SavedTerminalTab,
    pub created: Vec<String>,
    pub next: usize,
}

pub(super) fn deserialize_saved_terminal_tabs<'de, D>(
    deserializer: D,
) -> Result<Vec<SavedTerminalTab>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let raw = serde_json::Value::deserialize(deserializer)?;
    let Some(items) = raw.as_array() else {
        return Ok(Vec::new());
    };
    let mut roots = BTreeSet::new();
    Ok(items
        .iter()
        .filter_map(|item| {
            serde_json::from_value::<SavedTerminalTab>(item.clone())
                .ok()
                .and_then(SavedTerminalTab::sanitized)
        })
        .filter(|tab| roots.insert(tab.root_id.clone()))
        .collect())
}

impl TerminalUiState {
    fn live_saved_tabs(&self) -> Vec<SavedTerminalTab> {
        let mut roots = Vec::new();
        let mut seen = BTreeSet::new();
        for session in &self.sessions {
            let root = self.tab_id_for_session(&session.session_id);
            if seen.insert(root.clone()) {
                roots.push(root);
            }
        }
        for root in self.tab_panes.keys() {
            if seen.insert(root.clone()) {
                roots.push(root.clone());
            }
        }
        for session_id in &self.center_sessions {
            let root = self.tab_id_for_session(session_id);
            if seen.insert(root.clone()) {
                roots.push(root);
            }
        }
        roots
            .into_iter()
            .filter_map(|root| {
                let mut pane_ids = self.pane_ids(&root);
                let root_at = pane_ids.iter().position(|pane| pane == &root)?;
                if root_at != 0 {
                    let root_id = pane_ids.remove(root_at);
                    pane_ids.insert(0, root_id);
                }
                let mut panes = Vec::with_capacity(pane_ids.len());
                for pane_id in &pane_ids {
                    let session = self
                        .sessions
                        .iter()
                        .find(|session| &session.session_id == pane_id)?;
                    panes.push(SavedTerminalPane {
                        id: pane_id.clone(),
                        shell: session.shell.clone(),
                        cwd: session.cwd.clone(),
                        title: self
                            .session_titles
                            .get(pane_id)
                            .cloned()
                            .or_else(|| self.session_label(pane_id)),
                        label: self
                            .pane_labels
                            .get(pane_id)
                            .cloned()
                            .filter(|label| !label.is_empty()),
                        color: self.pane_colors.get(pane_id).copied(),
                    });
                }
                Some(SavedTerminalTab {
                    root_id: root.clone(),
                    location: if self.is_center_session(&root) {
                        SavedTerminalLocation::Center
                    } else {
                        SavedTerminalLocation::Panel
                    },
                    active_pane: self
                        .pane_active
                        .get(&root)
                        .filter(|active| pane_ids.contains(active))
                        .cloned()
                        .or(Some(root)),
                    panes,
                })
            })
            .collect()
    }

    fn live_active_panel_root(&self) -> Option<String> {
        let root = self
            .active_session_id
            .as_deref()
            .map(|session_id| self.tab_id_for_session(session_id))?;
        (!self.is_center_session(&root)).then_some(root)
    }

    pub fn preferences(&self) -> TerminalPreferences {
        let mut pane_layouts = self.saved_pane_layouts.clone();
        let roots = self.terminal_layout_roots();
        if !roots.is_empty() {
            pane_layouts.retain(|tab, _| roots.contains(tab));
            for tab_id in &roots {
                pane_layouts.insert(tab_id.clone(), self.layout_snapshot(tab_id));
            }
        }
        let restoring = self.restore_active.is_some() || !self.restore_queue.is_empty();
        let saved_tabs = if restoring {
            self.saved_tabs.clone()
        } else {
            self.live_saved_tabs()
        };
        let active_panel_root = if restoring {
            self.saved_active_panel_root.clone()
        } else {
            self.live_active_panel_root()
        };
        let active_center_root = if restoring {
            self.saved_active_center_root.clone()
        } else {
            None
        };
        TerminalPreferences {
            preferred_shell: self.preferred_shell.clone(),
            preferred_workspace: self.preferred_workspace.clone(),
            center_terminal_profile: self.center_terminal_profile.clone(),
            center_workspace_id: self.center_workspace_id.clone(),
            default_terminal_profile: self.default_terminal_profile.clone(),
            workspace_default_profiles: self.workspace_default_profiles.clone(),
            navigator_collapsed: self.navigator_collapsed,
            navigator_active_workspace: self.navigator_active_workspace.clone(),
            collapsed_groups: self.collapsed_groups.iter().cloned().collect(),
            display: self.display.clone().normalized(),
            injected_wsl_profiles: self.wsl_injected_profiles.clone(),
            wsl_detection_result: self.wsl_detection_result.clone(),
            pane_layouts,
            saved_tabs,
            active_panel_root,
            active_center_root,
        }
    }

    fn terminal_layout_roots(&self) -> BTreeSet<String> {
        let mut roots = BTreeSet::new();
        for session in &self.sessions {
            roots.insert(self.tab_id_for_session(&session.session_id));
        }
        for session_id in &self.center_sessions {
            roots.insert(self.tab_id_for_session(session_id));
        }
        for tab_id in self.tab_panes.keys() {
            roots.insert(tab_id.clone());
        }
        roots
    }

    /// Current layout in the persisted shape. Every pane gets a rectangle in
    /// free mode (missing entries use the legacy auto-grid cell), while equal
    /// mode always omits the free rectangle map.
    pub fn layout_snapshot(&self, tab_id: &str) -> SavedPaneLayout {
        let panes = self.pane_ids(tab_id);
        let tree = self
            .tab_layouts
            .get(tab_id)
            .cloned()
            .or_else(|| auto_grid_tree(&panes));
        let mode = self.layout_mode(tab_id);
        let free_rects = if mode == PaneLayoutMode::Free {
            let current = self.free_rects_for_tab(tab_id);
            panes
                .iter()
                .enumerate()
                .map(|(index, pane)| {
                    let rect = current
                        .get(pane)
                        .copied()
                        .unwrap_or_else(|| auto_rect_for_index(index, panes.len()));
                    (pane.clone(), rect)
                })
                .collect()
        } else {
            BTreeMap::new()
        };
        SavedPaneLayout {
            mode,
            tree,
            free_rects,
        }
    }

    /// Apply a restored layout once the tab and its live panes exist. A saved
    /// tree naming a different pane set is left alone until all of its panes
    /// are present; a missing/invalid tree falls back to the auto grid.
    pub fn hydrate_pane_layout(&mut self, tab_id: &str) {
        let tab_id = self.tab_id_for_session(tab_id);
        if self.tab_layouts.contains_key(&tab_id)
            || self.tab_layout_modes.contains_key(&tab_id)
            || self.free_pane_rects.contains_key(&tab_id)
        {
            return;
        }
        let Some(saved) = self.saved_pane_layouts.get(&tab_id).cloned() else {
            return;
        };
        let panes = self.pane_ids(&tab_id);
        if panes.is_empty() {
            return;
        }
        let tree = match saved.tree {
            Some(tree) => {
                let mut rects = Vec::new();
                tree.rects(PaneRect::FULL, &mut rects);
                let saved_panes: BTreeSet<String> =
                    rects.into_iter().map(|(pane, _)| pane).collect();
                let live_panes: BTreeSet<String> = panes.iter().cloned().collect();
                if saved_panes != live_panes {
                    return;
                }
                tree
            }
            None => auto_grid_tree(&panes).unwrap_or_else(|| PaneNode::leaf(tab_id.clone())),
        };
        self.tab_layouts.insert(tab_id.clone(), tree);
        self.tab_layout_modes.insert(tab_id.clone(), saved.mode);
        if saved.mode == PaneLayoutMode::Free {
            let rects = panes
                .iter()
                .enumerate()
                .map(|(index, pane)| {
                    let rect = saved
                        .free_rects
                        .get(pane)
                        .copied()
                        .unwrap_or_else(|| auto_rect_for_index(index, panes.len()));
                    (pane.clone(), rect)
                })
                .collect();
            self.free_pane_rects.insert(tab_id, rects);
        } else {
            self.free_pane_rects.remove(&tab_id);
        }
    }

    pub fn hydrate_saved_pane_layouts(&mut self) {
        for root in self.terminal_layout_roots() {
            self.hydrate_pane_layout(&root);
        }
    }

    pub fn restore_preferences(&mut self, preferences: TerminalPreferences) {
        self.wsl_injected_profiles = preferences.injected_wsl_profiles;
        self.wsl_detection_result = preferences.wsl_detection_result;
        self.wsl_detecting = false;
        self.wsl_detection_failed = false;
        self.wsl_detection_error = None;
        self.wsl_probe = None;
        self.preferred_shell = preferences
            .preferred_shell
            .filter(|shell| self.saved_profile_available(shell));
        self.preferred_workspace = preferences.preferred_workspace;
        self.center_terminal_profile = preferences
            .center_terminal_profile
            .filter(|shell| self.saved_profile_available(shell));
        self.center_workspace_id = preferences.center_workspace_id;
        self.default_terminal_profile = preferences
            .default_terminal_profile
            .filter(|shell| self.saved_profile_available(shell));
        self.workspace_default_profiles = preferences
            .workspace_default_profiles
            .into_iter()
            .filter(|(_, shell)| self.saved_profile_available(shell))
            .collect();
        self.navigator_collapsed = preferences.navigator_collapsed;
        self.navigator_active_workspace = preferences.navigator_active_workspace;
        self.collapsed_groups = preferences.collapsed_groups.into_iter().collect();
        self.display = preferences.display.normalized();
        self.saved_pane_layouts = preferences.pane_layouts;
        self.saved_tabs = preferences.saved_tabs;
        self.saved_active_panel_root = preferences.active_panel_root;
        self.saved_active_center_root = preferences.active_center_root;
        self.restore_queue = self.saved_tabs.iter().cloned().collect();
        self.restore_active = None;
        self.restore_target_panel = self.saved_active_panel_root.clone();
        self.restore_target_center = self.saved_active_center_root.clone();
        self.hydrate_saved_pane_layouts();
    }
}
