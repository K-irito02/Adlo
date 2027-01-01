//! R4a terminal panel state: one real PTY session with polled screen snapshots.
//! Multi-tab/split panes, center-terminal hosting and dynamic resize are later
//! terminal slices; this module never fabricates terminal output.

pub mod view;

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use crate::app::state::{CenterTabKind, ShellState};
use adlo_protocol::{TerminalSessionInfo, TerminalSnapshot, WslDetectionResult, WslDistroInfo};
use rune::TextEdit;
use serde::{Deserialize, Serialize};

pub const TERMINAL_FONT_SIZE_DEFAULT: u16 = 13;
pub const TERMINAL_FONT_SIZE_MIN: u16 = 10;
pub const TERMINAL_FONT_SIZE_MAX: u16 = 24;
/// Legacy navigator id for the synthetic "default terminal directory" group.
pub const TERMINAL_INDEPENDENT_GROUP_ID: &str = "__independent__";

/// Legacy WebLinks: lowercase `http(s)://` spans in a visible terminal row,
/// ending at whitespace or one of `"`, `'`, `<`, `>`. Ranges are UTF-8 byte
/// offsets for Rune's inline text links.
pub(crate) fn terminal_url_links(line: &str) -> Vec<(std::ops::Range<usize>, String)> {
    let mut links = Vec::new();
    let mut index = 0;
    while index < line.len() {
        let rest = &line[index..];
        let scheme_len = if rest.starts_with("https://") {
            8
        } else if rest.starts_with("http://") {
            7
        } else {
            0
        };
        if scheme_len == 0 {
            if let Some(ch) = rest.chars().next() {
                index += ch.len_utf8();
            }
            continue;
        }
        let start = index;
        let tail_start = start + scheme_len;
        let mut end = tail_start;
        for (offset, ch) in line[tail_start..].char_indices() {
            if ch.is_whitespace() || matches!(ch, '"' | '\'' | '<' | '>') {
                end = tail_start + offset;
                break;
            }
            end = tail_start + offset + ch.len_utf8();
        }
        links.push((index..end, line[index..end].to_string()));
        index = end;
    }
    links
}

fn default_terminal_font_size() -> u16 {
    TERMINAL_FONT_SIZE_DEFAULT
}

fn default_pane_borders() -> bool {
    true
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TerminalDisplayPreferences {
    #[serde(default = "default_terminal_font_size")]
    pub font_size: u16,
    #[serde(default = "default_pane_borders")]
    pub show_pane_borders: bool,
    #[serde(default)]
    pub show_active_highlight: bool,
}

impl Default for TerminalDisplayPreferences {
    fn default() -> Self {
        Self {
            font_size: TERMINAL_FONT_SIZE_DEFAULT,
            show_pane_borders: true,
            show_active_highlight: false,
        }
    }
}

impl TerminalDisplayPreferences {
    pub fn normalized(mut self) -> Self {
        self.font_size = self
            .font_size
            .clamp(TERMINAL_FONT_SIZE_MIN, TERMINAL_FONT_SIZE_MAX);
        self
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TerminalPreferences {
    #[serde(default)]
    pub preferred_shell: Option<String>,
    #[serde(default)]
    pub preferred_workspace: Option<String>,
    /// Shell and workspace selected by the center terminal chooser. They are
    /// independent from the right panel's shell/workspace preferences.
    #[serde(default)]
    pub center_terminal_profile: Option<String>,
    #[serde(default)]
    pub center_workspace_id: Option<String>,
    /// Legacy default profile for the independent terminal group.
    #[serde(default)]
    pub default_terminal_profile: Option<String>,
    /// Legacy per-workspace default profiles; workspace ids not present here
    /// inherit `default_terminal_profile`.
    #[serde(default)]
    pub workspace_default_profiles: BTreeMap<String, String>,
    #[serde(default)]
    pub navigator_collapsed: bool,
    /// Legacy `adl:terminal.activeWorkspace`: the directory group the user
    /// clicked to mark as the current folder. Kept even when the id is no
    /// longer selectable; the navigator only paints a selectable indicator.
    #[serde(default)]
    pub navigator_active_workspace: Option<String>,
    #[serde(default)]
    pub collapsed_groups: Vec<String>,
    #[serde(flatten)]
    pub display: TerminalDisplayPreferences,
    /// WSL profiles are explicit user choices; a default preferences file has
    /// no injected WSL entries.
    #[serde(default)]
    pub injected_wsl_profiles: Vec<InjectedWslProfile>,
    /// Last explicit detection snapshot, retained so stale saved entries remain
    /// visible in Terminal settings after a restart.
    #[serde(default)]
    pub wsl_detection_result: Option<WslDetectionResult>,
    /// Per-tab split layout archive, keyed by the tab's root pane session id.
    /// Legacy persisted this in its own localStorage registry entry; Rune stores
    /// the same normalized shape inside the server-owned UI-state snapshot.
    #[serde(default, deserialize_with = "deserialize_saved_pane_layouts")]
    pub pane_layouts: BTreeMap<String, SavedPaneLayout>,
    /// Live terminal tab descriptors. Rune stores these in the same server-owned
    /// UI-state snapshot as the layouts, then creates fresh PTY sessions for them
    /// after a complete restart (the legacy app also never reattached sessions).
    #[serde(default, deserialize_with = "deserialize_saved_terminal_tabs")]
    pub saved_tabs: Vec<SavedTerminalTab>,
    #[serde(default)]
    pub active_panel_root: Option<String>,
    #[serde(default)]
    pub active_center_root: Option<String>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WslProfileStatus {
    #[default]
    Active,
    Deleted,
    Invalid,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InjectedWslProfile {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub version: Option<u32>,
    #[serde(default)]
    pub status: WslProfileStatus,
    #[serde(default)]
    pub in_menus: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WslSettingsRow {
    pub name: String,
    pub version: Option<u32>,
    pub is_default: bool,
    pub duplicate_count: u32,
    pub injected: bool,
    pub stale_status: Option<WslProfileStatus>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WslProbeContext {
    Select,
    Open,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WslProbeIntent {
    SelectPreferred {
        shell: String,
    },
    SelectCenterPreferred {
        shell: String,
    },
    SetDefaultProfile {
        workspace_id: Option<String>,
        shell: String,
    },
    Create {
        workspace_id: Option<String>,
        fallback_current: bool,
        shell: Option<String>,
        center: bool,
    },
    Restart {
        session_id: String,
        center: bool,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WslProbePending {
    pub request_id: u64,
    pub profile: String,
    pub name: String,
    pub context: WslProbeContext,
    pub intent: WslProbeIntent,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TerminalResizePending {
    pub session_id: String,
    pub cols: u16,
    pub rows: u16,
}

/// Equal-mode split layout for one terminal tab. Every leaf is a pane session;
/// splitting replaces the focused leaf with a two-child branch.
#[derive(Clone, Debug, PartialEq)]
pub enum PaneNode {
    Leaf(String),
    Split {
        orientation: PaneOrientation,
        ratio: f32,
        first: Box<PaneNode>,
        second: Box<PaneNode>,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PaneOrientation {
    Row,
    Column,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PaneLayoutMode {
    Equal,
    Free,
}

/// Normalized pane geometry inside a terminal host (0..1 on both axes).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PaneRect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl PaneRect {
    pub const FULL: Self = Self {
        x: 0.0,
        y: 0.0,
        w: 1.0,
        h: 1.0,
    };

    pub fn split(&self, orientation: PaneOrientation, ratio: f32) -> (Self, Self) {
        match orientation {
            PaneOrientation::Row => (
                Self {
                    w: self.w * ratio,
                    ..*self
                },
                Self {
                    x: self.x + self.w * ratio,
                    w: self.w * (1.0 - ratio),
                    ..*self
                },
            ),
            PaneOrientation::Column => (
                Self {
                    h: self.h * ratio,
                    ..*self
                },
                Self {
                    y: self.y + self.h * ratio,
                    h: self.h * (1.0 - ratio),
                    ..*self
                },
            ),
        }
    }
}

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

fn deserialize_saved_pane_layouts<'de, D>(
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

fn deserialize_saved_terminal_tabs<'de, D>(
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

fn auto_grid_cols(n: usize) -> usize {
    let safe = n.max(1) as f64;
    safe.sqrt().ceil().max(1.0) as usize
}

pub(crate) fn auto_rect_for_index(index: usize, n: usize) -> PaneRect {
    let cols = auto_grid_cols(n);
    let rows = n.max(1).div_ceil(cols);
    PaneRect {
        x: (index % cols) as f32 / cols as f32,
        y: (index / cols) as f32 / rows as f32,
        w: 1.0 / cols as f32,
        h: 1.0 / rows as f32,
    }
}

fn weighted_nodes(nodes: Vec<PaneNode>, orientation: PaneOrientation) -> Option<PaneNode> {
    if nodes.is_empty() {
        return None;
    }
    if nodes.len() == 1 {
        return nodes.into_iter().next();
    }
    let weight = 1.0 / nodes.len() as f32;
    let mut iter = nodes.into_iter().rev();
    let mut acc = iter.next()?;
    let mut rest = weight;
    for node in iter {
        let sum = weight + rest;
        acc = PaneNode::Split {
            orientation,
            ratio: weight / sum,
            first: Box::new(node),
            second: Box::new(acc),
        };
        rest = sum;
    }
    Some(acc)
}

pub(crate) fn auto_grid_tree(panes: &[String]) -> Option<PaneNode> {
    if panes.is_empty() {
        return None;
    }
    let cols = auto_grid_cols(panes.len());
    let rows = panes.len().div_ceil(cols);
    let mut row_nodes = Vec::new();
    for row in 0..rows {
        let start = row * cols;
        let end = (start + cols).min(panes.len());
        let leaves = panes[start..end]
            .iter()
            .cloned()
            .map(PaneNode::Leaf)
            .collect();
        row_nodes.push(weighted_nodes(leaves, PaneOrientation::Row)?);
    }
    weighted_nodes(row_nodes, PaneOrientation::Column)
}

impl PaneNode {
    pub fn leaf(id: impl Into<String>) -> Self {
        Self::Leaf(id.into())
    }

    pub fn split_leaf(self, target: &str, direction: &str, new_id: &str) -> (Self, bool) {
        match self {
            Self::Leaf(id) if id == target => {
                let horizontal = matches!(direction, "left" | "right");
                let new_first = matches!(direction, "left" | "up");
                let old_leaf = Self::Leaf(id);
                let new_leaf = Self::Leaf(new_id.to_string());
                let (first, second) = if new_first {
                    (new_leaf, old_leaf)
                } else {
                    (old_leaf, new_leaf)
                };
                (
                    Self::Split {
                        orientation: if horizontal {
                            PaneOrientation::Row
                        } else {
                            PaneOrientation::Column
                        },
                        ratio: 0.5,
                        first: Box::new(first),
                        second: Box::new(second),
                    },
                    true,
                )
            }
            Self::Leaf(_) => (self, false),
            Self::Split {
                orientation,
                ratio,
                first,
                second,
            } => {
                let (new_first, done_first) =
                    (*first).clone().split_leaf(target, direction, new_id);
                if done_first {
                    return (
                        Self::Split {
                            orientation,
                            ratio,
                            first: Box::new(new_first),
                            second,
                        },
                        true,
                    );
                }
                let (new_second, done_second) =
                    (*second).clone().split_leaf(target, direction, new_id);
                (
                    Self::Split {
                        orientation,
                        ratio,
                        first,
                        second: Box::new(new_second),
                    },
                    done_second,
                )
            }
        }
    }

    pub fn remove_leaf(self, target: &str) -> Option<Self> {
        match self {
            Self::Leaf(id) => (id != target).then_some(Self::Leaf(id)),
            Self::Split {
                orientation,
                ratio,
                first,
                second,
            } => {
                let new_first = (*first).remove_leaf(target);
                let new_second = (*second).remove_leaf(target);
                match (new_first, new_second) {
                    (Some(first), Some(second)) => Some(Self::Split {
                        orientation,
                        ratio,
                        first: Box::new(first),
                        second: Box::new(second),
                    }),
                    (Some(node), None) | (None, Some(node)) => Some(node),
                    (None, None) => None,
                }
            }
        }
    }

    pub fn rename_leaf(&mut self, old_id: &str, new_id: &str) {
        match self {
            Self::Leaf(id) => {
                if id == old_id {
                    *id = new_id.to_string();
                }
            }
            Self::Split { first, second, .. } => {
                first.rename_leaf(old_id, new_id);
                second.rename_leaf(old_id, new_id);
            }
        }
    }

    pub fn remap_leaves(&mut self, mapping: &BTreeMap<String, String>) {
        match self {
            Self::Leaf(id) => {
                if let Some(new_id) = mapping.get(id) {
                    *id = new_id.clone();
                }
            }
            Self::Split { first, second, .. } => {
                first.remap_leaves(mapping);
                second.remap_leaves(mapping);
            }
        }
    }

    pub fn contains(&self, target: &str) -> bool {
        match self {
            Self::Leaf(id) => id == target,
            Self::Split { first, second, .. } => first.contains(target) || second.contains(target),
        }
    }

    /// Swap the identities of two leaves in place, keeping the split tree and
    /// every ratio untouched. Used by the custom layout card.
    pub fn swap_leaves(&mut self, a: &str, b: &str) {
        if a == b {
            return;
        }
        match self {
            Self::Leaf(id) => {
                if id == a {
                    *id = b.to_string();
                } else if id == b {
                    *id = a.to_string();
                }
            }
            Self::Split { first, second, .. } => {
                first.swap_leaves(a, b);
                second.swap_leaves(a, b);
            }
        }
    }

    pub fn equalize(&mut self) {
        match self {
            Self::Leaf(_) => {}
            Self::Split {
                ratio,
                first,
                second,
                ..
            } => {
                *ratio = 0.5;
                first.equalize();
                second.equalize();
            }
        }
    }

    pub fn rects(&self, rect: PaneRect, out: &mut Vec<(String, PaneRect)>) {
        match self {
            Self::Leaf(id) => out.push((id.clone(), rect)),
            Self::Split {
                orientation,
                ratio,
                first,
                second,
            } => {
                let ratio = ratio.clamp(0.1, 0.9);
                let (a, b) = rect.split(*orientation, ratio);
                first.rects(a, out);
                second.rects(b, out);
            }
        }
    }

    /// Collect every split divider geometry in normalized host coordinates.
    pub fn dividers(&self, rect: PaneRect, path: String, out: &mut Vec<PaneDivider>) {
        if let Self::Split {
            orientation,
            ratio,
            first,
            second,
        } = self
        {
            let ratio = ratio.clamp(0.1, 0.9);
            out.push(PaneDivider {
                path: path.clone(),
                orientation: *orientation,
                ratio,
                rect,
            });
            let (a, b) = rect.split(*orientation, ratio);
            first.dividers(a, format!("{path}0"), out);
            second.dividers(b, format!("{path}1"), out);
        }
    }

    pub fn ratio_at(&self, path: &str) -> Option<f32> {
        let mut node = self;
        for ch in path.chars() {
            match node {
                Self::Leaf(_) => return None,
                Self::Split { first, second, .. } => match ch {
                    '0' => node = first,
                    '1' => node = second,
                    _ => return None,
                },
            }
        }
        match node {
            Self::Split { ratio, .. } => Some(*ratio),
            Self::Leaf(_) => None,
        }
    }

    /// Update one split ratio, clamping both children to the minimum useful
    /// pane size and the legacy 14%/12% split limits.
    pub fn set_ratio_clamped(
        &mut self,
        path: &str,
        desired: f32,
        host: (f32, f32),
        min_px: (f32, f32),
    ) -> bool {
        self.set_ratio_clamped_at(path, desired, host, min_px, PaneRect::FULL)
    }

    fn set_ratio_clamped_at(
        &mut self,
        path: &str,
        desired: f32,
        host: (f32, f32),
        min_px: (f32, f32),
        rect: PaneRect,
    ) -> bool {
        let Self::Split {
            orientation,
            ratio,
            first,
            second,
        } = self
        else {
            return false;
        };
        if path.is_empty() {
            let (region_px, min_px, floor) = match orientation {
                PaneOrientation::Row => (rect.w * host.0, min_px.0, 0.14),
                PaneOrientation::Column => (rect.h * host.1, min_px.1, 0.12),
            };
            if region_px <= 0.0 {
                return false;
            }
            let min_ratio = (min_px / region_px).max(floor).min(0.45);
            let low = min_ratio;
            let high = 1.0 - min_ratio;
            if low >= high {
                return false;
            }
            *ratio = desired.clamp(low, high);
            return true;
        }
        let Some(head) = path.chars().next() else {
            return false;
        };
        let rest = &path[head.len_utf8()..];
        let current = *ratio;
        let (a, b) = rect.split(*orientation, current.clamp(0.1, 0.9));
        match head {
            '0' => first.set_ratio_clamped_at(rest, desired, host, min_px, a),
            '1' => second.set_ratio_clamped_at(rest, desired, host, min_px, b),
            _ => false,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct PaneDivider {
    pub path: String,
    pub orientation: PaneOrientation,
    pub ratio: f32,
    pub rect: PaneRect,
}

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

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TerminalRestartPending {
    pub old_session_id: String,
    pub title: Option<String>,
    /// The replacement session belongs to an independent center tab.
    pub center: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TerminalTabMenu {
    pub session_id: String,
    pub x: f32,
    pub y: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TerminalGroupMenu {
    /// Displayed group name (workspace name or the localized independent group).
    pub group: String,
    /// `None` for the independent/default directory group.
    pub workspace_id: Option<String>,
    /// Element key of the group's more button, used to anchor the menu.
    pub anchor: String,
    /// Right-click position (window points) when opened from the group name;
    /// the legacy menu sits at x + 4, y instead of beside the more button.
    pub pointer: Option<(f32, f32)>,
    pub default_submenu_open: bool,
    /// Pending 150 ms hide deadline after leaving the default-profile row or
    /// its submenu, matching the legacy delayed close.
    pub default_submenu_hide_at: Option<f64>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TerminalSearchMatch {
    /// Index into `snapshot.scrollback` followed by `snapshot.lines`.
    pub line: usize,
    /// Inclusive/exclusive character offsets in the original line.
    pub start: usize,
    pub end: usize,
}

fn folded_with_origins(text: &str) -> (Vec<char>, Vec<usize>) {
    let mut folded = Vec::new();
    let mut origins = Vec::new();
    for (index, ch) in text.chars().enumerate() {
        for lower in ch.to_lowercase() {
            folded.push(lower);
            origins.push(index);
        }
    }
    (folded, origins)
}

/// Case-insensitive, non-overlapping substring matches on one terminal line.
/// Offsets refer to the original characters so callers can render highlights
/// without changing the terminal text.
pub fn find_line_matches(line: &str, query: &str) -> Vec<(usize, usize)> {
    let folded_query: Vec<char> = query.chars().flat_map(char::to_lowercase).collect();
    if folded_query.is_empty() || query.trim().is_empty() {
        return Vec::new();
    }
    let (folded_line, origins) = folded_with_origins(line);
    let mut matches = Vec::new();
    let mut cursor = 0;
    while cursor + folded_query.len() <= folded_line.len() {
        if folded_line[cursor..cursor + folded_query.len()]
            .iter()
            .eq(folded_query.iter())
        {
            let start = origins[cursor];
            let end = origins[cursor + folded_query.len() - 1] + 1;
            matches.push((start, end));
            cursor += folded_query.len();
        } else {
            cursor += 1;
        }
    }
    matches
}

/// Search the cached scrollback history followed by the visible screen rows.
pub fn search_snapshot(snapshot: &TerminalSnapshot, query: &str) -> Vec<TerminalSearchMatch> {
    let mut matches = Vec::new();
    for (line_index, line) in snapshot
        .scrollback
        .iter()
        .chain(snapshot.lines.iter())
        .enumerate()
    {
        for (start, end) in find_line_matches(line, query) {
            matches.push(TerminalSearchMatch {
                line: line_index,
                start,
                end,
            });
        }
    }
    matches
}

#[derive(Default)]
pub struct TerminalUiState {
    pub sessions: Vec<TerminalSessionInfo>,
    /// Sessions whose owning tab lives in the center strip. The legacy data
    /// model keeps one terminal tab list with a location per tab; the Rune
    /// snapshot keeps the sessions shared and tracks center ownership here.
    pub center_sessions: BTreeSet<String>,
    pub snapshots: BTreeMap<String, TerminalSnapshot>,
    pub active_session_id: Option<String>,
    pub creating: bool,
    pub loading: bool,
    pub error: Option<String>,
    pub input: TextEdit,
    pub sending: bool,
    pub pending_input: Option<String>,
    /// Whether the in-flight input belongs to the center host draft.
    pub pending_input_center: bool,
    /// Center terminal input draft, independent from the right panel draft.
    pub center_input: TextEdit,
    pub auto_started: bool,
    pub next_poll_at: Option<f64>,
    pub preferred_shell: Option<String>,
    pub preferred_workspace: Option<String>,
    pub center_terminal_profile: Option<String>,
    pub center_workspace_id: Option<String>,
    pub default_terminal_profile: Option<String>,
    pub workspace_default_profiles: BTreeMap<String, String>,
    pub selector_menu_open: bool,
    pub more_menu_open: bool,
    pub more_menu_host: Option<String>,
    /// Keyboard-invoked four-direction split menu (host prefix).
    pub add_pane_menu_host: Option<String>,
    /// Pointer-hovered split direction for the add-pane tooltip (prefix, direction).
    pub add_pane_hover: Option<(String, String, [f32; 4])>,
    /// Host whose add-pane button should regain focus once the split's new
    /// pane mounts (the button is disabled while the PTY is being created).
    pub add_pane_focus_pending: Option<String>,
    /// Legacy tab context menu anchored at the secondary-click position.
    pub tab_menu: Option<TerminalTabMenu>,
    pub group_menu: Option<TerminalGroupMenu>,
    pub navigator_collapsed: bool,
    pub navigator_active_workspace: Option<String>,
    pub collapsed_groups: BTreeSet<String>,
    pub center_chooser_open: bool,
    /// The in-flight create belongs to the center terminal chooser.
    pub center_create_pending: bool,
    /// Center tab selected when the in-flight create was submitted, so a later
    /// tab switch while the PTY is starting cannot redirect the new session.
    pub center_create_tab_id: Option<String>,
    /// Split tabs only: tab root session id -> all pane session ids. A plain
    /// single-pane tab has no entry and behaves as a one-pane group.
    pub tab_panes: BTreeMap<String, Vec<String>>,
    /// Focused pane for each split tab.
    pub pane_active: BTreeMap<String, String>,
    /// Equal-mode split tree for each split tab.
    pub tab_layouts: BTreeMap<String, PaneNode>,
    /// Equal (automatic tree) vs free (arbitrary rects) layout per tab.
    pub tab_layout_modes: BTreeMap<String, PaneLayoutMode>,
    /// Free-mode normalized rectangles per tab. Missing entries fall back to
    /// rectangles derived from the equal-mode tree.
    pub free_pane_rects: BTreeMap<String, BTreeMap<String, PaneRect>>,
    /// Restored per-tab layouts waiting for their live pane identities to be
    /// available again. Active tabs override these on the next UI-state write.
    pub saved_pane_layouts: BTreeMap<String, SavedPaneLayout>,
    /// Saved tab descriptors from the last complete session, plus the queue that
    /// is recreated with fresh PTY identities after bootstrap.
    pub saved_tabs: Vec<SavedTerminalTab>,
    pub saved_active_panel_root: Option<String>,
    pub saved_active_center_root: Option<String>,
    pub restore_queue: VecDeque<SavedTerminalTab>,
    pub restore_active: Option<TerminalRestoreActive>,
    pub restore_target_panel: Option<String>,
    pub restore_target_center: Option<String>,
    /// Last measured host rect for each split tab (w/h drive divider drags).
    pub split_rects: BTreeMap<String, [f32; 4]>,
    /// In-flight free pane move/resize gesture.
    pub free_drag: Option<TerminalFreeDrag>,
    /// Pane display labels and identity colors used by the layout card.
    pub pane_labels: BTreeMap<String, String>,
    pub pane_colors: BTreeMap<String, usize>,
    pub layout_card: TerminalLayoutCardState,
    /// In-flight split/tab-create panes. `TerminalSessionCreated` appends the
    /// new PTY to this tab instead of creating a new tab.
    pub split_pending: Option<TerminalSplitPending>,
    /// Per-pane measured rects and grid sizes for independent PTY resizing.
    pub pane_rects: BTreeMap<String, [f32; 4]>,
    pub pane_viewports: BTreeMap<String, (u16, u16)>,
    pub pane_resize_pending: BTreeMap<String, TerminalResizePending>,
    /// The pane temporarily maximized inside its host, if any.
    pub maximized_pane: Option<String>,
    pub available_profiles: Vec<String>,
    pub profiles_loaded: bool,
    pub profiles_loading: bool,
    pub profiles_error: Option<String>,
    pub wsl_injected_profiles: Vec<InjectedWslProfile>,
    pub wsl_detection_result: Option<WslDetectionResult>,
    pub wsl_detecting: bool,
    pub wsl_detection_failed: bool,
    pub wsl_detection_error: Option<String>,
    pub wsl_detection_generation: u64,
    /// In-flight stale-WSL guard. Its request id invalidates detached results.
    pub wsl_probe: Option<WslProbePending>,
    pub wsl_probe_serial: u64,
    pub session_titles: BTreeMap<String, String>,
    pub renaming_session_id: Option<String>,
    pub rename_input: TextEdit,
    /// Last viewport measured by the active Rune terminal host, in columns/rows.
    pub viewport: Option<(u16, u16)>,
    /// The in-flight resize request; its result is matched by session and size.
    pub resize_pending: Option<TerminalResizePending>,
    /// Display preferences shared by the right panel and center terminal.
    pub display: TerminalDisplayPreferences,
    /// Populated only when an in-flight create replaces an existing session.
    pub restarting: Option<TerminalRestartPending>,
    /// A replaced tab was closed while its new PTY was still being created.
    pub discard_next_create: bool,
    /// The last screen rect measured by the controlling host, used to reflow
    /// the PTY grid immediately when the font size changes.
    pub viewport_rect: Option<[f32; 4]>,
    /// Renderer-side search over the cached snapshot (scrollback + screen).
    pub search_open: bool,
    pub search_host: Option<String>,
    pub search_input: TextEdit,
    /// Zero-based index into `search_snapshot` matches.
    pub search_current: usize,
    /// Query that `search_current` was computed against.
    pub search_index_query: String,
    /// Key of the terminal screen that currently owns keyboard focus.
    pub cursor_focus: Option<String>,
    /// Reference clock for the legacy 600ms cursor blink interval.
    pub cursor_blink_epoch: f64,
    /// Current blink-off phase for focused blinking cursors.
    pub cursor_blink_hidden: bool,
}

pub fn shell_display_name(shell: &str) -> String {
    if let Some(distro) = wsl_distro_name(shell) {
        return distro.to_string();
    }
    match shell.to_ascii_lowercase().as_str() {
        "powershell" | "powershell.exe" => "PowerShell".to_string(),
        "pwsh" | "pwsh.exe" => "pwsh".to_string(),
        "cmd" | "cmd.exe" => "cmd".to_string(),
        "bash" => "bash".to_string(),
        "sh" => "sh".to_string(),
        other => other.to_string(),
    }
}

/// Session owned by the active center terminal tab. `None` covers the center
/// chooser, a non-terminal center tab, and a detached terminal tab.
pub fn center_session_id(shell: &ShellState) -> Option<&str> {
    let tab = shell.active_center_tab()?;
    (tab.kind == CenterTabKind::Terminal)
        .then_some(tab.ref_id.as_deref())
        .flatten()
}

pub fn shell_profiles() -> &'static [(&'static str, &'static str)] {
    if cfg!(windows) {
        &[("powershell", "PowerShell"), ("cmd", "cmd")]
    } else {
        &[("bash", "bash"), ("sh", "sh")]
    }
}

pub fn supported_shell_ids() -> &'static [&'static str] {
    &["powershell", "pwsh", "cmd", "bash", "sh"]
}

pub fn wsl_distro_name(profile: &str) -> Option<&str> {
    profile
        .strip_prefix("wsl:")
        .map(str::trim)
        .filter(|distro| !distro.is_empty())
}

pub fn is_supported_profile(profile: &str) -> bool {
    supported_shell_ids().contains(&profile) || wsl_distro_name(profile).is_some()
}

impl TerminalUiState {
    pub fn panel_sessions(&self) -> impl Iterator<Item = &TerminalSessionInfo> {
        self.sessions.iter().filter(|session| {
            self.is_tab_root(&session.session_id)
                && !self.center_sessions.contains(&session.session_id)
        })
    }

    pub fn has_panel_sessions(&self) -> bool {
        self.panel_sessions().next().is_some()
    }

    pub fn is_center_session(&self, session_id: &str) -> bool {
        self.center_sessions.contains(session_id)
    }

    /// The tab root that owns `session_id`. Plain tabs are their own root.
    pub fn tab_id_for_session(&self, session_id: &str) -> String {
        self.tab_panes
            .iter()
            .find(|(_, panes)| panes.iter().any(|pane| pane == session_id))
            .map(|(tab, _)| tab.clone())
            .unwrap_or_else(|| session_id.to_string())
    }

    pub fn split_tab_root(&self, session_id: &str) -> Option<String> {
        self.tab_panes
            .iter()
            .find(|(_, panes)| panes.iter().any(|pane| pane == session_id))
            .map(|(tab, _)| tab.clone())
    }

    pub fn pane_ids(&self, tab_id: &str) -> Vec<String> {
        self.tab_panes
            .get(tab_id)
            .cloned()
            .unwrap_or_else(|| vec![tab_id.to_string()])
    }

    pub fn is_tab_root(&self, session_id: &str) -> bool {
        !self
            .tab_panes
            .iter()
            .any(|(tab, panes)| tab != session_id && panes.iter().any(|pane| pane == session_id))
    }

    pub fn active_pane_for_tab(&self, tab_id: &str) -> String {
        self.pane_active
            .get(tab_id)
            .filter(|pane| {
                self.tab_panes
                    .get(tab_id)
                    .map(|panes| panes.contains(*pane))
                    .unwrap_or(true)
            })
            .cloned()
            .unwrap_or_else(|| tab_id.to_string())
    }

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

    pub fn active_session(&self) -> Option<&TerminalSessionInfo> {
        let active = self
            .active_session_id
            .as_deref()
            .filter(|id| !self.center_sessions.contains(*id))
            .and_then(|id| {
                self.sessions
                    .iter()
                    .find(|session| session.session_id == id)
            });
        if active.is_some() {
            return active;
        }
        let root = self.panel_sessions().next()?;
        let pane = self.active_pane_for_tab(&root.session_id);
        self.sessions
            .iter()
            .find(|session| session.session_id == pane && !self.center_sessions.contains(&pane))
            .or(Some(root))
    }

    pub fn active_snapshot(&self) -> Option<&TerminalSnapshot> {
        self.active_session()
            .and_then(|session| self.snapshots.get(&session.session_id))
    }

    pub fn running(&self) -> bool {
        self.active_snapshot()
            .map(|snapshot| snapshot.running)
            .or_else(|| self.active_session().map(|session| session.running))
            .unwrap_or(false)
    }

    pub fn any_running(&self) -> bool {
        self.sessions.iter().any(|session| {
            self.snapshots
                .get(&session.session_id)
                .map(|snapshot| snapshot.running)
                .unwrap_or(session.running)
        })
    }

    pub fn session_id(&self) -> Option<&str> {
        self.active_session()
            .map(|session| session.session_id.as_str())
    }

    pub fn preferred_shell_label(&self) -> String {
        self.preferred_shell
            .as_deref()
            .map(shell_display_name)
            .unwrap_or_else(|| {
                if cfg!(windows) {
                    "PowerShell".to_string()
                } else {
                    "sh".to_string()
                }
            })
    }

    /// Profile used when the legacy navigator creates a terminal in a group.
    /// Unlike `preferred_shell` (the toolbar selector), this follows the old
    /// workspace-specific fallback chain and finally the platform default.
    pub fn effective_group_profile(&self, workspace_id: Option<&str>) -> String {
        workspace_id
            .and_then(|id| self.workspace_default_profiles.get(id).cloned())
            .or_else(|| self.default_terminal_profile.clone())
            .unwrap_or_else(|| shell_profiles()[0].0.to_string())
    }

    /// Profile used by the center terminal chooser. It is independent from the
    /// right panel selector and from per-workspace navigator defaults.
    pub fn center_effective_profile(&self) -> String {
        self.center_terminal_profile
            .clone()
            .or_else(|| self.default_terminal_profile.clone())
            .unwrap_or_else(|| shell_profiles()[0].0.to_string())
    }

    pub(crate) fn saved_profile_available(&self, shell: &str) -> bool {
        if shell.starts_with("wsl:") {
            self.profile_available(shell)
        } else {
            is_supported_profile(shell)
        }
    }

    pub fn profile_ids(&self) -> Vec<String> {
        let base = if self.profiles_loaded {
            self.available_profiles.clone()
        } else {
            shell_profiles()
                .iter()
                .map(|(profile, _)| (*profile).to_string())
                .collect()
        };
        let mut ids: Vec<String> = Vec::new();
        for profile in base {
            if profile.starts_with("wsl:") {
                continue;
            }
            if !ids.iter().any(|known| known == &profile) {
                ids.push(profile);
            }
        }
        for entry in &self.wsl_injected_profiles {
            if !entry.in_menus || entry.name.trim().is_empty() {
                continue;
            }
            let profile = format!("wsl:{}", entry.name);
            if !ids.iter().any(|known| known == &profile) {
                ids.push(profile);
            }
        }
        ids
    }

    pub fn profile_choices(&self) -> Vec<(String, String)> {
        self.profile_ids()
            .into_iter()
            .map(|profile| {
                let label = shell_display_name(&profile);
                (profile, label)
            })
            .collect()
    }

    pub fn profile_available(&self, profile: &str) -> bool {
        self.profile_ids()
            .iter()
            .any(|available| available == profile)
    }

    pub fn apply_detected_profiles(&mut self, profiles: Vec<String>) -> bool {
        self.available_profiles = profiles
            .into_iter()
            .filter(|profile| !profile.starts_with("wsl:"))
            .collect();
        self.profiles_loaded = true;
        self.profiles_loading = false;
        self.profiles_error = None;
        let reset = self
            .preferred_shell
            .as_deref()
            .is_some_and(|shell| !self.profile_available(shell));
        if reset {
            self.preferred_shell = None;
        }
        reset
    }

    pub fn session_label(&self, session_id: &str) -> Option<String> {
        if let Some(title) = self.session_titles.get(session_id) {
            return Some(title.clone());
        }
        let index = self
            .sessions
            .iter()
            .position(|session| session.session_id == session_id)?;
        let shell = self.sessions[index].shell.as_str();
        let ordinal = self.sessions[..=index]
            .iter()
            .filter(|session| session.shell.eq_ignore_ascii_case(shell))
            .count();
        let label = shell_display_name(shell);
        Some(if ordinal > 1 {
            format!("{label} {ordinal}")
        } else {
            label
        })
    }

    pub fn active_session_label(&self) -> Option<String> {
        self.session_id().and_then(|id| self.session_label(id))
    }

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

    pub fn wsl_entry(&self, name: &str) -> Option<&InjectedWslProfile> {
        self.wsl_injected_profiles
            .iter()
            .find(|entry| entry.name == name)
    }

    pub fn wsl_entry_is_active(&self, name: &str) -> bool {
        self.wsl_entry(name)
            .is_some_and(|entry| entry.status == WslProfileStatus::Active)
    }

    fn clear_wsl_profile_reference(&mut self, name: &str) {
        let profile = format!("wsl:{name}");
        if self.preferred_shell.as_deref() == Some(profile.as_str()) {
            self.preferred_shell = None;
        }
        if self.center_terminal_profile.as_deref() == Some(profile.as_str()) {
            self.center_terminal_profile = None;
        }
        if self.default_terminal_profile.as_deref() == Some(profile.as_str()) {
            self.default_terminal_profile = None;
        }
        self.workspace_default_profiles
            .retain(|_, shell| shell != &profile);
    }

    pub fn set_wsl_profile_injected(&mut self, name: &str, version: Option<u32>, injected: bool) {
        if injected {
            if let Some(entry) = self
                .wsl_injected_profiles
                .iter_mut()
                .find(|entry| entry.name == name)
            {
                entry.version = version.or(entry.version);
                entry.status = WslProfileStatus::Active;
                entry.in_menus = true;
            } else if !name.trim().is_empty() {
                self.wsl_injected_profiles.push(InjectedWslProfile {
                    name: name.to_string(),
                    version,
                    status: WslProfileStatus::Active,
                    in_menus: true,
                });
            }
        } else {
            self.wsl_injected_profiles
                .retain(|entry| entry.name != name);
            self.clear_wsl_profile_reference(name);
        }
    }

    /// Reconcile saved WSL entries with a successful supported detection.
    /// Deliberately leaves `in_menus` untouched: stale profiles stay in menus
    /// until selected/opened and caught by the guard, matching the legacy UX.
    pub fn reconcile_wsl_after_detection(&mut self, detected: &[WslDistroInfo]) {
        for entry in &mut self.wsl_injected_profiles {
            if let Some(hit) = detected.iter().find(|distro| distro.name == entry.name) {
                entry.version = Some(hit.version);
                entry.status = WslProfileStatus::Active;
            } else if entry.status == WslProfileStatus::Active {
                entry.status = WslProfileStatus::Deleted;
            }
        }
    }

    pub fn mark_wsl_profile_unavailable(&mut self, name: &str, status: WslProfileStatus) {
        if status == WslProfileStatus::Active {
            return;
        }
        if let Some(entry) = self
            .wsl_injected_profiles
            .iter_mut()
            .find(|entry| entry.name == name)
        {
            entry.status = status;
            entry.in_menus = false;
        } else {
            self.wsl_injected_profiles.push(InjectedWslProfile {
                name: name.to_string(),
                version: None,
                status,
                in_menus: false,
            });
        }
        self.clear_wsl_profile_reference(name);
    }

    pub fn remove_wsl_profile(&mut self, name: &str) {
        self.wsl_injected_profiles
            .retain(|entry| entry.name != name);
        self.clear_wsl_profile_reference(name);
    }

    pub fn reset_wsl_group(&mut self) {
        let was_wsl = self
            .preferred_shell
            .as_deref()
            .is_some_and(|shell| shell.starts_with("wsl:"));
        self.wsl_injected_profiles.clear();
        self.wsl_detection_result = None;
        self.wsl_detecting = false;
        self.wsl_detection_failed = false;
        self.wsl_detection_error = None;
        self.wsl_detection_generation = self.wsl_detection_generation.wrapping_add(1);
        self.wsl_probe = None;
        self.wsl_probe_serial = self.wsl_probe_serial.wrapping_add(1);
        if was_wsl {
            self.preferred_shell = None;
        }
        if self
            .center_terminal_profile
            .as_deref()
            .is_some_and(|shell| shell.starts_with("wsl:"))
        {
            self.center_terminal_profile = None;
        }
        if self
            .default_terminal_profile
            .as_deref()
            .is_some_and(|shell| shell.starts_with("wsl:"))
        {
            self.default_terminal_profile = None;
        }
        self.workspace_default_profiles
            .retain(|_, shell| !shell.starts_with("wsl:"));
    }

    pub fn wsl_settings_rows(&self) -> Vec<WslSettingsRow> {
        let mut seen = BTreeSet::new();
        let mut rows = Vec::new();
        let mut add = |name: String, detected: Option<&WslDistroInfo>| {
            if name.trim().is_empty() || !seen.insert(name.clone()) {
                return;
            }
            let saved = self.wsl_entry(&name);
            if let Some(saved) = saved.filter(|entry| entry.status != WslProfileStatus::Active) {
                rows.push(WslSettingsRow {
                    name,
                    version: saved
                        .version
                        .or_else(|| detected.map(|distro| distro.version)),
                    is_default: false,
                    duplicate_count: detected.map_or(1, |distro| distro.duplicate_count.max(1)),
                    injected: false,
                    stale_status: Some(saved.status),
                });
                return;
            }
            rows.push(WslSettingsRow {
                name,
                version: detected
                    .map(|distro| distro.version)
                    .or_else(|| saved.and_then(|entry| entry.version)),
                is_default: detected.is_some_and(|distro| distro.is_default),
                duplicate_count: detected.map_or(1, |distro| distro.duplicate_count.max(1)),
                injected: saved.is_some_and(|entry| {
                    entry.status == WslProfileStatus::Active && entry.in_menus
                }),
                stale_status: None,
            });
        };
        if let Some(result) = self
            .wsl_detection_result
            .as_ref()
            .filter(|result| result.supported)
        {
            for distro in &result.distros {
                add(distro.name.clone(), Some(distro));
            }
        }
        for entry in &self.wsl_injected_profiles {
            add(entry.name.clone(), None);
        }
        rows
    }

    pub fn more_menu_open_for(&self, prefix: &str) -> bool {
        self.more_menu_open && self.more_menu_host.as_deref() == Some(prefix)
    }

    pub fn close_more_menu(&mut self) {
        self.more_menu_open = false;
        self.more_menu_host = None;
    }

    pub fn add_pane_menu_open_for(&self, prefix: &str) -> bool {
        self.add_pane_menu_host.as_deref() == Some(prefix)
    }

    pub fn close_add_pane_menu(&mut self) {
        self.add_pane_menu_host = None;
    }

    pub fn close_tab_menu(&mut self) {
        self.tab_menu = None;
    }

    pub fn close_group_menu(&mut self) {
        self.group_menu = None;
    }

    pub fn search_open_for(&self, prefix: &str) -> bool {
        self.search_open && self.search_host.as_deref() == Some(prefix)
    }

    pub fn search_matches(&self) -> Vec<TerminalSearchMatch> {
        self.search_matches_with(self.active_snapshot())
    }

    pub fn search_matches_with(
        &self,
        snapshot: Option<&TerminalSnapshot>,
    ) -> Vec<TerminalSearchMatch> {
        snapshot
            .map(|snapshot| search_snapshot(snapshot, &self.search_input.text))
            .unwrap_or_default()
    }

    pub fn search_effective_current(&self) -> usize {
        self.search_effective_current_for(&self.search_matches())
    }

    pub fn search_effective_current_for(&self, matches: &[TerminalSearchMatch]) -> usize {
        if matches.is_empty() {
            return 0;
        }
        let current = if self.search_index_query == self.search_input.text {
            self.search_current
        } else {
            0
        };
        current.min(matches.len() - 1)
    }

    pub fn close_search(&mut self) {
        self.search_open = false;
        self.search_host = None;
        self.search_input = TextEdit::default();
        self.search_current = 0;
        self.search_index_query.clear();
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

    pub fn clear_session(&mut self) {
        self.sessions.clear();
        self.center_sessions.clear();
        self.saved_tabs.clear();
        self.restore_queue.clear();
        self.restore_active = None;
        self.saved_active_panel_root = None;
        self.saved_active_center_root = None;
        self.restore_target_panel = None;
        self.restore_target_center = None;
        self.tab_panes.clear();
        self.pane_active.clear();
        self.tab_layouts.clear();
        self.tab_layout_modes.clear();
        self.free_pane_rects.clear();
        self.split_rects.clear();
        self.free_drag = None;
        self.pane_labels.clear();
        self.pane_colors.clear();
        self.layout_card.close_all();
        self.split_pending = None;
        self.pane_rects.clear();
        self.pane_viewports.clear();
        self.pane_resize_pending.clear();
        self.maximized_pane = None;
        self.snapshots.clear();
        self.session_titles.clear();
        self.active_session_id = None;
        self.loading = false;
        self.error = None;
        self.pending_input = None;
        self.sending = false;
        self.input = TextEdit::default();
        self.center_input = TextEdit::default();
        self.renaming_session_id = None;
        self.rename_input = TextEdit::default();
        self.viewport = None;
        self.viewport_rect = None;
        self.resize_pending = None;
        self.close_more_menu();
        self.close_add_pane_menu();
        self.add_pane_hover = None;
        self.add_pane_focus_pending = None;
        self.close_tab_menu();
        self.close_group_menu();
        self.close_search();
        self.wsl_probe = None;
        self.wsl_probe_serial = self.wsl_probe_serial.wrapping_add(1);
        self.restarting = None;
        self.discard_next_create = false;
        self.center_create_pending = false;
        self.center_create_tab_id = None;
        self.next_poll_at = None;
    }
}
