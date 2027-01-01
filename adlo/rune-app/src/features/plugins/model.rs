//! R7b plugin categories, tree/list/search models and persisted preference
//! snapshot. Pure data transformations; no rendering or transport.

use std::collections::{BTreeMap, BTreeSet};

use adlo_protocol::{PluginBuiltin, PluginStatus, PluginSummary};
use serde::{Deserialize, Serialize, Serializer};

pub const DEFAULT_PLUGIN_CATEGORY: &str = "default";
pub const CATEGORY_NODE_KEY_PREFIX: &str = "category:";
pub const PLUGIN_NODE_KEY_PREFIX: &str = "plugin:";
pub const PLUGINS_NAVIGATOR_WIDTH_MIN: f32 = 180.0;
pub const PLUGINS_NAVIGATOR_WIDTH_MAX: f32 = 300.0;
pub const DEFAULT_PLUGINS_NAVIGATOR_WIDTH: f32 = PLUGINS_NAVIGATOR_WIDTH_MIN;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PluginNavigatorMode {
    #[default]
    Tree,
    List,
    Search,
}

impl PluginNavigatorMode {
    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "tree" => Some(Self::Tree),
            "list" => Some(Self::List),
            "search" => Some(Self::Search),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Tree => "tree",
            Self::List => "list",
            Self::Search => "search",
        }
    }

    pub fn label_key(self) -> &'static str {
        match self {
            Self::Tree => "plugins.mode.tree",
            Self::List => "plugins.mode.list",
            Self::Search => "plugins.mode.search",
        }
    }
}

impl Serialize for PluginNavigatorMode {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.as_str())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PluginStatusFilter {
    Enabled,
    Stopped,
    Disabled,
}

impl PluginStatusFilter {
    pub const ALL: [Self; 3] = [Self::Enabled, Self::Stopped, Self::Disabled];

    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "enabled" => Some(Self::Enabled),
            "stopped" => Some(Self::Stopped),
            "disabled" => Some(Self::Disabled),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Enabled => "enabled",
            Self::Stopped => "stopped",
            Self::Disabled => "disabled",
        }
    }

    pub fn from_status(status: PluginStatus) -> Self {
        match status {
            PluginStatus::Enabled => Self::Enabled,
            PluginStatus::Stopped => Self::Stopped,
            PluginStatus::Disabled => Self::Disabled,
        }
    }

    pub fn matches(self, status: PluginStatus) -> bool {
        Self::from_status(status) == self
    }

    pub fn label_key(self) -> &'static str {
        match self {
            Self::Enabled => "plugins.status.enabled",
            Self::Stopped => "plugins.status.stopped",
            Self::Disabled => "plugins.status.disabled",
        }
    }
}

impl Serialize for PluginStatusFilter {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.as_str())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PluginToolbarSurface {
    Center,
    Panel,
}

impl PluginToolbarSurface {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Center => "center",
            Self::Panel => "panel",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginToolbarVisibility {
    #[serde(default)]
    pub center: bool,
    #[serde(default)]
    pub panel: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginCategory {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub parent: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CategoryDialogMode {
    /// Outer `None` follows the selected category; `Some(None)` is an explicit
    /// top-level category; `Some(Some(id))` is an explicit parent category.
    Create {
        parent: Option<Option<String>>,
    },
    Rename {
        category_id: String,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CategoryDialogState {
    pub mode: CategoryDialogMode,
}

/// Persisted plugin-navigator preferences stored under `UiState.plugins`.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginUiPreferences {
    pub navigator_mode: PluginNavigatorMode,
    pub navigator_collapsed: bool,
    pub navigator_width: f32,
    pub categories: Vec<PluginCategory>,
    pub category_by_plugin: BTreeMap<String, String>,
    pub category_expanded: BTreeMap<String, bool>,
    pub category_order: BTreeMap<String, Vec<String>>,
    pub status_filter: Vec<PluginStatusFilter>,
    pub toolbar_visible: BTreeMap<String, PluginToolbarVisibility>,
}

impl Default for PluginUiPreferences {
    fn default() -> Self {
        Self {
            navigator_mode: PluginNavigatorMode::Tree,
            navigator_collapsed: false,
            navigator_width: DEFAULT_PLUGINS_NAVIGATOR_WIDTH,
            categories: Vec::new(),
            category_by_plugin: BTreeMap::new(),
            category_expanded: BTreeMap::new(),
            category_order: BTreeMap::new(),
            status_filter: Vec::new(),
            toolbar_visible: BTreeMap::new(),
        }
    }
}

impl<'de> Deserialize<'de> for PluginUiPreferences {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = serde_json::Value::deserialize(deserializer)?;
        Ok(Self::from_value(&value))
    }
}

impl PluginUiPreferences {
    /// Tolerant decoder: malformed fields fall back individually, then the
    /// whole preference set is validated for stale ids/categories.
    pub fn from_value(value: &serde_json::Value) -> Self {
        let Some(object) = value.as_object() else {
            return Self::default();
        };
        let navigator_mode = object
            .get("navigatorMode")
            .and_then(serde_json::Value::as_str)
            .and_then(PluginNavigatorMode::parse)
            .unwrap_or_default();
        let navigator_collapsed = object
            .get("navigatorCollapsed")
            .and_then(serde_json::Value::as_bool)
            .unwrap_or(false);
        let navigator_width = object
            .get("navigatorWidth")
            .and_then(serde_json::Value::as_f64)
            .map(|value| value as f32)
            .unwrap_or(DEFAULT_PLUGINS_NAVIGATOR_WIDTH);
        let mut categories = Vec::new();
        if let Some(items) = object
            .get("categories")
            .and_then(serde_json::Value::as_array)
        {
            for item in items {
                let Some(entry) = item.as_object() else {
                    continue;
                };
                let Some(id) = entry.get("id").and_then(serde_json::Value::as_str) else {
                    continue;
                };
                let Some(name) = entry.get("name").and_then(serde_json::Value::as_str) else {
                    continue;
                };
                let parent = entry
                    .get("parent")
                    .and_then(serde_json::Value::as_str)
                    .map(str::to_string);
                categories.push(PluginCategory {
                    id: id.to_string(),
                    name: name.to_string(),
                    parent,
                });
            }
        }
        let mut category_by_plugin = BTreeMap::new();
        if let Some(map) = object
            .get("categoryByPlugin")
            .and_then(serde_json::Value::as_object)
        {
            for (plugin_id, category_id) in map {
                if let Some(category_id) = category_id.as_str() {
                    category_by_plugin.insert(plugin_id.clone(), category_id.to_string());
                }
            }
        }
        let mut category_expanded = BTreeMap::new();
        if let Some(map) = object
            .get("categoryExpanded")
            .and_then(serde_json::Value::as_object)
        {
            for (category_id, expanded) in map {
                if let Some(expanded) = expanded.as_bool() {
                    category_expanded.insert(category_id.clone(), expanded);
                }
            }
        }
        let mut category_order = BTreeMap::new();
        if let Some(map) = object
            .get("categoryOrder")
            .and_then(serde_json::Value::as_object)
        {
            for (category_id, keys) in map {
                let Some(items) = keys.as_array() else {
                    continue;
                };
                let list: Vec<String> = items
                    .iter()
                    .filter_map(serde_json::Value::as_str)
                    .map(str::to_string)
                    .collect();
                category_order.insert(category_id.clone(), list);
            }
        }
        let mut status_filter = Vec::new();
        if let Some(items) = object
            .get("statusFilter")
            .and_then(serde_json::Value::as_array)
        {
            for item in items {
                if let Some(filter) = item.as_str().and_then(PluginStatusFilter::parse) {
                    status_filter.push(filter);
                }
            }
        }
        let mut toolbar_visible = BTreeMap::new();
        if let Some(map) = object
            .get("toolbarVisible")
            .and_then(serde_json::Value::as_object)
        {
            for (plugin_id, flags) in map {
                let Some(flags) = flags.as_object() else {
                    continue;
                };
                let center = flags
                    .get("center")
                    .and_then(serde_json::Value::as_bool)
                    .unwrap_or(false);
                let panel = flags
                    .get("panel")
                    .and_then(serde_json::Value::as_bool)
                    .unwrap_or(false);
                toolbar_visible
                    .insert(plugin_id.clone(), PluginToolbarVisibility { center, panel });
            }
        }
        Self {
            navigator_mode,
            navigator_collapsed,
            navigator_width,
            categories,
            category_by_plugin,
            category_expanded,
            category_order,
            status_filter,
            toolbar_visible,
        }
        .sanitized()
    }

    pub fn sanitized(mut self) -> Self {
        self.navigator_width = if self.navigator_width.is_finite() && self.navigator_width > 0.0 {
            self.navigator_width
                .clamp(PLUGINS_NAVIGATOR_WIDTH_MIN, PLUGINS_NAVIGATOR_WIDTH_MAX)
        } else {
            DEFAULT_PLUGINS_NAVIGATOR_WIDTH
        };
        self.categories = sanitize_categories(self.categories);
        let known = known_category_ids(&self.categories);
        self.category_by_plugin.retain(|plugin_id, category_id| {
            !plugin_id.trim().is_empty()
                && category_id != DEFAULT_PLUGIN_CATEGORY
                && known.contains(category_id)
        });
        self.category_expanded
            .retain(|category_id, _| known.contains(category_id));
        self.category_order = sanitize_order(self.category_order, &known);
        self.toolbar_visible
            .retain(|plugin_id, _| !plugin_id.trim().is_empty());
        let mut seen = BTreeSet::new();
        self.status_filter.retain(|filter| seen.insert(*filter));
        self
    }
}

pub fn category_node_key(category_id: &str) -> String {
    format!("{CATEGORY_NODE_KEY_PREFIX}{category_id}")
}

pub fn plugin_node_key(plugin_id: &str) -> String {
    format!("{PLUGIN_NODE_KEY_PREFIX}{plugin_id}")
}

pub fn known_category_ids(categories: &[PluginCategory]) -> BTreeSet<String> {
    let mut known = BTreeSet::new();
    known.insert(DEFAULT_PLUGIN_CATEGORY.to_string());
    known.extend(categories.iter().map(|category| category.id.clone()));
    known
}

fn sanitize_categories(categories: Vec<PluginCategory>) -> Vec<PluginCategory> {
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    for category in categories {
        let id = category.id.trim().to_string();
        let name = category.name.trim().to_string();
        if id.is_empty()
            || id == DEFAULT_PLUGIN_CATEGORY
            || name.is_empty()
            || !seen.insert(id.clone())
        {
            continue;
        }
        let parent = category
            .parent
            .map(|parent| parent.trim().to_string())
            .filter(|parent| !parent.is_empty() && parent != &id);
        out.push(PluginCategory { id, name, parent });
    }
    let custom_ids: BTreeSet<String> = out.iter().map(|category| category.id.clone()).collect();
    for category in &mut out {
        if let Some(parent) = &category.parent {
            if parent != DEFAULT_PLUGIN_CATEGORY && !custom_ids.contains(parent) {
                category.parent = None;
            }
        }
    }
    for index in 0..out.len() {
        let id = out[index].id.clone();
        let mut cursor = out[index].parent.clone();
        let mut guard = BTreeSet::new();
        let mut cyclic = false;
        while let Some(parent) = cursor {
            if parent == id || !guard.insert(parent.clone()) {
                cyclic = true;
                break;
            }
            if parent == DEFAULT_PLUGIN_CATEGORY {
                break;
            }
            cursor = out
                .iter()
                .find(|category| category.id == parent)
                .and_then(|category| category.parent.clone());
        }
        if cyclic {
            out[index].parent = None;
        }
    }
    out
}

fn sanitize_order(
    order: BTreeMap<String, Vec<String>>,
    known: &BTreeSet<String>,
) -> BTreeMap<String, Vec<String>> {
    let mut next = BTreeMap::new();
    for (category_id, keys) in order {
        if !known.contains(&category_id) {
            continue;
        }
        let mut seen = BTreeSet::new();
        let mut list = Vec::new();
        for key in keys {
            if let Some(id) = key.strip_prefix(CATEGORY_NODE_KEY_PREFIX) {
                if id == DEFAULT_PLUGIN_CATEGORY || !known.contains(id) {
                    continue;
                }
            } else if let Some(id) = key.strip_prefix(PLUGIN_NODE_KEY_PREFIX) {
                if id.trim().is_empty() {
                    continue;
                }
            } else {
                continue;
            }
            if seen.insert(key.clone()) {
                list.push(key);
            }
        }
        next.insert(category_id, list);
    }
    next
}

/// Remove plugin keys that no longer belong to an installed plugin. Called
/// after the authoritative plugin list arrives.
pub fn prune_preferences_against_plugins(
    category_by_plugin: &mut BTreeMap<String, String>,
    category_order: &mut BTreeMap<String, Vec<String>>,
    _toolbar_visible: &mut BTreeMap<String, PluginToolbarVisibility>,
    plugin_ids: &BTreeSet<String>,
) {
    category_by_plugin.retain(|plugin_id, _| plugin_ids.contains(plugin_id));
    for keys in category_order.values_mut() {
        keys.retain(|key| {
            key.strip_prefix(PLUGIN_NODE_KEY_PREFIX)
                .is_none_or(|plugin_id| plugin_ids.contains(plugin_id))
        });
    }
}

/// Resolve a new category's parent. `explicit`: outer `None` follows the
/// current selection; `Some(None)` forces top level; `Some(Some(id))` uses the
/// explicit parent when it still exists.
pub fn resolve_new_category_parent(
    categories: &[PluginCategory],
    selected: Option<&str>,
    explicit: Option<Option<String>>,
) -> Option<String> {
    let candidate = match explicit {
        Some(parent) => parent,
        None => selected.map(str::to_string),
    }?;
    if candidate == DEFAULT_PLUGIN_CATEGORY
        || categories.iter().any(|category| category.id == candidate)
    {
        Some(candidate)
    } else {
        None
    }
}

pub fn allocate_category_id(categories: &[PluginCategory]) -> String {
    for index in 1.. {
        let candidate = format!("cat-{index}");
        if !categories.iter().any(|category| category.id == candidate) {
            return candidate;
        }
    }
    "cat-1".to_string()
}

pub fn create_category(
    categories: &mut Vec<PluginCategory>,
    name: &str,
    parent: Option<String>,
) -> Option<PluginCategory> {
    let name = name.trim();
    if name.is_empty() {
        return None;
    }
    let parent = parent.filter(|parent| {
        parent == DEFAULT_PLUGIN_CATEGORY
            || categories.iter().any(|category| &category.id == parent)
    });
    let category = PluginCategory {
        id: allocate_category_id(categories),
        name: name.to_string(),
        parent,
    };
    categories.push(category.clone());
    Some(category)
}

pub fn rename_category(categories: &mut [PluginCategory], category_id: &str, name: &str) -> bool {
    let name = name.trim();
    if name.is_empty() || category_id == DEFAULT_PLUGIN_CATEGORY {
        return false;
    }
    let Some(category) = categories
        .iter_mut()
        .find(|category| category.id == category_id)
    else {
        return false;
    };
    category.name = name.to_string();
    true
}

#[derive(Clone, Debug, PartialEq)]
pub struct PluginCategoryMoveState {
    pub plugin_categories: Vec<PluginCategory>,
    pub plugin_category_by_plugin: BTreeMap<String, String>,
    pub plugin_category_order: BTreeMap<String, Vec<String>>,
    pub plugin_ids: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PluginCategoryMove {
    PluginInto {
        id: String,
        category_id: String,
    },
    PluginInsert {
        id: String,
        category_id: String,
        index: usize,
    },
    CategoryInto {
        id: String,
        category_id: String,
    },
    CategoryInsert {
        id: String,
        parent: Option<String>,
        index: usize,
    },
    CategoryNewRoot {
        id: String,
        index: usize,
    },
}

impl PluginCategoryMove {
    pub fn id(&self) -> &str {
        match self {
            Self::PluginInto { id, .. }
            | Self::PluginInsert { id, .. }
            | Self::CategoryInto { id, .. }
            | Self::CategoryInsert { id, .. }
            | Self::CategoryNewRoot { id, .. } => id,
        }
    }

    fn is_plugin(&self) -> bool {
        matches!(self, Self::PluginInto { .. } | Self::PluginInsert { .. })
    }

    fn target_category(&self) -> &str {
        match self {
            Self::PluginInto { category_id, .. } | Self::PluginInsert { category_id, .. } => {
                category_id
            }
            _ => unreachable!("category move has no target category"),
        }
    }

    fn next_parent(&self) -> Option<String> {
        match self {
            Self::CategoryInto { category_id, .. } => Some(category_id.clone()),
            Self::CategoryInsert { parent, .. } => parent.clone(),
            Self::CategoryNewRoot { .. } => None,
            _ => unreachable!("plugin move has no parent category"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PluginCategoryMoveError {
    PluginNotFound,
    CategoryNotFound,
    CategoryIntoSelf,
    CategoryIntoDescendant,
    TargetMissing,
}

fn effective_categories(categories: &[PluginCategory]) -> Vec<PluginCategory> {
    let mut all = vec![PluginCategory {
        id: DEFAULT_PLUGIN_CATEGORY.to_string(),
        name: "default".to_string(),
        parent: None,
    }];
    all.extend(
        categories
            .iter()
            .filter(|category| category.id != DEFAULT_PLUGIN_CATEGORY)
            .cloned(),
    );
    all
}

pub fn is_known_plugin_category(state: &PluginCategoryMoveState, category_id: &str) -> bool {
    effective_categories(&state.plugin_categories)
        .iter()
        .any(|category| category.id == category_id)
}

pub fn plugin_category_parent_of(
    state: &PluginCategoryMoveState,
    category_id: &str,
) -> Option<String> {
    state
        .plugin_categories
        .iter()
        .find(|category| category.id == category_id)
        .and_then(|category| category.parent.clone())
}

pub fn is_descendant(categories: &[PluginCategory], id: &str, ancestor_id: &str) -> bool {
    let mut cursor = categories
        .iter()
        .find(|category| category.id == id)
        .and_then(|category| category.parent.clone());
    let mut guard = BTreeSet::new();
    while let Some(parent) = cursor {
        if !guard.insert(parent.clone()) {
            return false;
        }
        if parent == ancestor_id {
            return true;
        }
        cursor = categories
            .iter()
            .find(|category| category.id == parent)
            .and_then(|category| category.parent.clone());
    }
    false
}

pub fn index_after_removing(sequence: &[String], moving_key: &str, index: usize) -> usize {
    if let Some(moving_index) = sequence.iter().position(|key| key == moving_key)
        && moving_index < index
    {
        index - 1
    } else {
        index
    }
}

fn reinsert(list: Vec<String>, id: &str, index: usize) -> Vec<String> {
    let mut without: Vec<String> = list.into_iter().filter(|entry| entry != id).collect();
    let clamped = index.min(without.len());
    without.insert(clamped, id.to_string());
    without
}

pub fn plugin_parent_of(state: &PluginCategoryMoveState, plugin_id: &str) -> String {
    let assigned = state
        .plugin_category_by_plugin
        .get(plugin_id)
        .cloned()
        .unwrap_or_else(|| DEFAULT_PLUGIN_CATEGORY.to_string());
    if is_known_plugin_category(state, &assigned) {
        assigned
    } else {
        DEFAULT_PLUGIN_CATEGORY.to_string()
    }
}

fn default_sibling_keys(state: &PluginCategoryMoveState, category_id: &str) -> Vec<String> {
    let mut keys: Vec<String> = state
        .plugin_categories
        .iter()
        .filter(|category| category.parent.as_deref() == Some(category_id))
        .map(|category| category_node_key(&category.id))
        .collect();
    keys.extend(
        state
            .plugin_ids
            .iter()
            .filter(|plugin_id| plugin_parent_of(state, plugin_id) == category_id)
            .map(|plugin_id| plugin_node_key(plugin_id)),
    );
    keys
}

fn merge_custom_order(fallback: Vec<String>, stored_keys: Option<&Vec<String>>) -> Vec<String> {
    let Some(stored_keys) = stored_keys.filter(|keys| !keys.is_empty()) else {
        return fallback;
    };
    let kind_rank = |key: &str| -> u8 {
        if key.starts_with(CATEGORY_NODE_KEY_PREFIX) {
            0
        } else {
            1
        }
    };
    let mut by_key: BTreeMap<String, (String, usize)> = BTreeMap::new();
    for (rank, key) in fallback.iter().enumerate() {
        by_key
            .entry(key.clone())
            .or_insert_with(|| (key.clone(), rank));
    }
    let mut listed = BTreeSet::new();
    let mut result: Vec<(String, usize)> = Vec::new();
    for key in stored_keys {
        if listed.contains(key) {
            continue;
        }
        let Some(hit) = by_key.get(key) else {
            continue;
        };
        listed.insert(key.clone());
        result.push(hit.clone());
    }
    if result.is_empty() {
        return fallback;
    }
    let unlisted: Vec<(String, usize)> = fallback
        .iter()
        .enumerate()
        .filter(|(_, key)| !listed.contains(*key))
        .map(|(rank, key)| (key.clone(), rank))
        .collect();
    for (key, rank) in unlisted {
        let next_kind = kind_rank(&key);
        let mut last_lower_kind_index: Option<usize> = None;
        let mut same_kind_indices = Vec::new();
        for (index, (item, _)) in result.iter().enumerate() {
            let kind = kind_rank(item);
            if kind < next_kind {
                last_lower_kind_index = Some(index);
            } else if kind == next_kind {
                same_kind_indices.push(index);
            }
        }
        let mut insert_at;
        if !same_kind_indices.is_empty() {
            let mut anchor_index: Option<usize> = None;
            for index in same_kind_indices {
                if result[index].1 < rank {
                    anchor_index = Some(index);
                }
            }
            insert_at = anchor_index.map(|index| index + 1).unwrap_or_else(|| {
                result
                    .iter()
                    .position(|(item, _)| kind_rank(item) == next_kind)
                    .unwrap_or(0)
            });
        } else {
            insert_at = result.len();
            for (index, (item, _)) in result.iter().enumerate() {
                if kind_rank(item) > next_kind {
                    insert_at = index;
                    break;
                }
            }
        }
        if let Some(last) = last_lower_kind_index {
            insert_at = insert_at.max(last + 1);
        }
        result.insert(insert_at.min(result.len()), (key, rank));
    }
    result.into_iter().map(|(key, _)| key).collect()
}

pub fn sibling_keys_for(state: &PluginCategoryMoveState, category_id: &str) -> Vec<String> {
    let fallback = default_sibling_keys(state, category_id);
    merge_custom_order(fallback, state.plugin_category_order.get(category_id))
}

pub fn validate_plugin_category_move(
    state: &PluginCategoryMoveState,
    movement: &PluginCategoryMove,
) -> Option<PluginCategoryMoveError> {
    if movement.is_plugin() {
        if !state.plugin_ids.iter().any(|id| id == movement.id()) {
            return Some(PluginCategoryMoveError::PluginNotFound);
        }
        if !is_known_plugin_category(state, movement.target_category()) {
            return Some(PluginCategoryMoveError::TargetMissing);
        }
        return None;
    }
    let moving = state
        .plugin_categories
        .iter()
        .find(|category| category.id == movement.id());
    if moving.is_none() {
        return Some(PluginCategoryMoveError::CategoryNotFound);
    }
    let next_parent = movement.next_parent();
    if next_parent.as_deref() == Some(movement.id()) {
        return Some(PluginCategoryMoveError::CategoryIntoSelf);
    }
    if let Some(parent) = next_parent {
        if !is_known_plugin_category(state, &parent) {
            return Some(PluginCategoryMoveError::TargetMissing);
        }
        if is_descendant(&state.plugin_categories, &parent, movement.id()) {
            return Some(PluginCategoryMoveError::CategoryIntoDescendant);
        }
    }
    None
}

fn without_key_everywhere(
    order: &BTreeMap<String, Vec<String>>,
    key: &str,
) -> BTreeMap<String, Vec<String>> {
    order
        .iter()
        .map(|(category_id, list)| {
            (
                category_id.clone(),
                list.iter()
                    .filter(|entry| entry.as_str() != key)
                    .cloned()
                    .collect(),
            )
        })
        .collect()
}

pub fn apply_plugin_category_move(
    state: &PluginCategoryMoveState,
    movement: &PluginCategoryMove,
) -> Result<PluginCategoryMoveState, PluginCategoryMoveError> {
    if let Some(error) = validate_plugin_category_move(state, movement) {
        return Err(error);
    }
    match movement {
        PluginCategoryMove::PluginInto { id, category_id }
        | PluginCategoryMove::PluginInsert {
            id,
            category_id,
            index: _,
        } => {
            let key = plugin_node_key(id);
            let target_list = sibling_keys_for(state, category_id);
            let index = match movement {
                PluginCategoryMove::PluginInto { .. } => target_list.len(),
                PluginCategoryMove::PluginInsert { index, .. } => *index,
                _ => unreachable!(),
            };
            let mut next_order = without_key_everywhere(&state.plugin_category_order, &key);
            next_order.insert(category_id.clone(), reinsert(target_list, &key, index));
            let mut next_by_plugin = state.plugin_category_by_plugin.clone();
            next_by_plugin.insert(id.clone(), category_id.clone());
            Ok(PluginCategoryMoveState {
                plugin_categories: state.plugin_categories.clone(),
                plugin_category_by_plugin: next_by_plugin,
                plugin_category_order: next_order,
                plugin_ids: state.plugin_ids.clone(),
            })
        }
        PluginCategoryMove::CategoryInto { id, .. }
        | PluginCategoryMove::CategoryInsert { id, .. }
        | PluginCategoryMove::CategoryNewRoot { id, .. } => {
            let Some(moved) = state
                .plugin_categories
                .iter()
                .find(|category| &category.id == id)
            else {
                return Err(PluginCategoryMoveError::CategoryNotFound);
            };
            let key = category_node_key(id);
            let next_parent = movement.next_parent();
            if next_parent.is_none() {
                let with_parent = PluginCategory {
                    parent: None,
                    ..moved.clone()
                };
                let rest: Vec<PluginCategory> = state
                    .plugin_categories
                    .iter()
                    .filter(|category| &category.id != id)
                    .cloned()
                    .collect();
                let sibling_ids: Vec<String> = rest
                    .iter()
                    .filter(|category| category.parent.is_none())
                    .map(|category| category.id.clone())
                    .collect();
                let index = match movement {
                    PluginCategoryMove::CategoryInsert {
                        parent: None,
                        index,
                        ..
                    } => *index,
                    PluginCategoryMove::CategoryNewRoot { index, .. } => *index,
                    _ => sibling_ids.len(),
                };
                let ordered_siblings = reinsert(sibling_ids, id, index);
                let mut by_id: BTreeMap<String, PluginCategory> = rest
                    .iter()
                    .cloned()
                    .map(|category| (category.id.clone(), category))
                    .collect();
                by_id.insert(id.clone(), with_parent);
                let sibling_set: BTreeSet<String> = ordered_siblings.iter().cloned().collect();
                let others: Vec<PluginCategory> = rest
                    .iter()
                    .filter(|category| !sibling_set.contains(&category.id))
                    .cloned()
                    .collect();
                let ordered_group: Vec<PluginCategory> = ordered_siblings
                    .into_iter()
                    .filter_map(|id| by_id.get(&id).cloned())
                    .collect();
                let mut next_categories = others;
                next_categories.extend(ordered_group);
                return Ok(PluginCategoryMoveState {
                    plugin_categories: next_categories,
                    plugin_category_by_plugin: state.plugin_category_by_plugin.clone(),
                    plugin_category_order: without_key_everywhere(
                        &state.plugin_category_order,
                        &key,
                    ),
                    plugin_ids: state.plugin_ids.clone(),
                });
            }
            let parent = next_parent.expect("checked above");
            let mut next_order = without_key_everywhere(&state.plugin_category_order, &key);
            let target_list = sibling_keys_for(state, &parent);
            let index = match movement {
                PluginCategoryMove::CategoryInsert { index, .. } => *index,
                _ => target_list.len(),
            };
            next_order.insert(parent.clone(), reinsert(target_list, &key, index));
            let next_categories = state
                .plugin_categories
                .iter()
                .map(|category| {
                    if category.id == *id {
                        PluginCategory {
                            parent: Some(parent.clone()),
                            ..category.clone()
                        }
                    } else {
                        category.clone()
                    }
                })
                .collect();
            Ok(PluginCategoryMoveState {
                plugin_categories: next_categories,
                plugin_category_by_plugin: state.plugin_category_by_plugin.clone(),
                plugin_category_order: next_order,
                plugin_ids: state.plugin_ids.clone(),
            })
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PluginCategoryDeleteError {
    DefaultCategory,
    CategoryNotFound,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PluginCategoryDeleteState {
    pub plugin_categories: Vec<PluginCategory>,
    pub plugin_category_by_plugin: BTreeMap<String, String>,
    pub plugin_category_order: BTreeMap<String, Vec<String>>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PluginCategoryDeleteOutcome {
    pub state: PluginCategoryDeleteState,
    pub removed_category_ids: Vec<String>,
}

pub fn plugin_category_descendants(
    categories: &[PluginCategory],
    category_id: &str,
) -> Vec<String> {
    let mut out = Vec::new();
    let mut guard = BTreeSet::new();
    guard.insert(category_id.to_string());
    let mut queue = std::collections::VecDeque::new();
    queue.push_back(category_id.to_string());
    while let Some(current) = queue.pop_front() {
        for category in categories {
            if category.parent.as_deref() != Some(current.as_str()) || guard.contains(&category.id)
            {
                continue;
            }
            guard.insert(category.id.clone());
            out.push(category.id.clone());
            queue.push_back(category.id.clone());
        }
    }
    out
}

pub fn plugin_category_cascade_ids(
    categories: &[PluginCategory],
    category_id: &str,
) -> Vec<String> {
    let mut ids = vec![category_id.to_string()];
    ids.extend(plugin_category_descendants(categories, category_id));
    ids
}

pub fn delete_plugin_category(
    state: &PluginCategoryDeleteState,
    category_id: &str,
) -> Result<PluginCategoryDeleteOutcome, PluginCategoryDeleteError> {
    if category_id == DEFAULT_PLUGIN_CATEGORY {
        return Err(PluginCategoryDeleteError::DefaultCategory);
    }
    if !state
        .plugin_categories
        .iter()
        .any(|category| category.id == category_id)
    {
        return Err(PluginCategoryDeleteError::CategoryNotFound);
    }
    let removed_category_ids = plugin_category_cascade_ids(&state.plugin_categories, category_id);
    let removed: BTreeSet<String> = removed_category_ids.iter().cloned().collect();
    let plugin_categories: Vec<PluginCategory> = state
        .plugin_categories
        .iter()
        .filter(|category| !removed.contains(&category.id))
        .cloned()
        .collect();
    let mut plugin_category_by_plugin = BTreeMap::new();
    for (plugin_id, assigned) in &state.plugin_category_by_plugin {
        if !removed.contains(assigned) {
            plugin_category_by_plugin.insert(plugin_id.clone(), assigned.clone());
        }
    }
    let removed_category_keys: BTreeSet<String> = removed_category_ids
        .iter()
        .map(|id| category_node_key(id))
        .collect();
    let removed_plugin_keys: BTreeSet<String> = state
        .plugin_category_by_plugin
        .iter()
        .filter(|(_, assigned)| removed.contains(*assigned))
        .map(|(plugin_id, _)| plugin_node_key(plugin_id))
        .collect();
    let mut plugin_category_order = BTreeMap::new();
    for (key, list) in &state.plugin_category_order {
        if removed.contains(key) {
            continue;
        }
        let filtered: Vec<String> = list
            .iter()
            .filter(|entry| {
                !removed_category_keys.contains(*entry) && !removed_plugin_keys.contains(*entry)
            })
            .cloned()
            .collect();
        plugin_category_order.insert(key.clone(), filtered);
    }
    Ok(PluginCategoryDeleteOutcome {
        state: PluginCategoryDeleteState {
            plugin_categories,
            plugin_category_by_plugin,
            plugin_category_order,
        },
        removed_category_ids,
    })
}

#[derive(Clone, Debug, PartialEq)]
pub struct PluginNavigationInput<'a> {
    pub categories: &'a [PluginCategory],
    pub plugins: &'a [PluginSummary],
    pub category_by_plugin: &'a BTreeMap<String, String>,
    pub category_order: &'a BTreeMap<String, Vec<String>>,
    pub default_category_name: &'a str,
    pub removed_builtins: &'a [PluginBuiltin],
}

struct NavigationContext {
    all_categories: Vec<PluginCategory>,
    known: BTreeSet<String>,
    category_by_plugin: BTreeMap<String, String>,
    category_order: BTreeMap<String, Vec<String>>,
    plugin_ids: Vec<String>,
}

impl NavigationContext {
    fn new(input: &PluginNavigationInput<'_>) -> Self {
        let mut all_categories = vec![PluginCategory {
            id: DEFAULT_PLUGIN_CATEGORY.to_string(),
            name: input.default_category_name.to_string(),
            parent: None,
        }];
        all_categories.extend(
            input
                .categories
                .iter()
                .filter(|category| category.id != DEFAULT_PLUGIN_CATEGORY)
                .cloned(),
        );
        let known = known_category_ids(input.categories);
        let plugin_ids: Vec<String> = input
            .plugins
            .iter()
            .map(|plugin| plugin.id.clone())
            .collect();
        Self {
            all_categories,
            known,
            category_by_plugin: input.category_by_plugin.clone(),
            category_order: input.category_order.clone(),
            plugin_ids,
        }
    }

    fn move_state(&self) -> PluginCategoryMoveState {
        PluginCategoryMoveState {
            plugin_categories: self
                .all_categories
                .iter()
                .filter(|category| category.id != DEFAULT_PLUGIN_CATEGORY)
                .cloned()
                .collect(),
            plugin_category_by_plugin: self.category_by_plugin.clone(),
            plugin_category_order: self.category_order.clone(),
            plugin_ids: self.plugin_ids.clone(),
        }
    }

    fn category_of(&self, plugin_id: &str) -> String {
        let assigned = self
            .category_by_plugin
            .get(plugin_id)
            .cloned()
            .unwrap_or_else(|| DEFAULT_PLUGIN_CATEGORY.to_string());
        if self.known.contains(&assigned) {
            assigned
        } else {
            DEFAULT_PLUGIN_CATEGORY.to_string()
        }
    }

    fn sibling_keys(&self, category_id: &str) -> Vec<String> {
        sibling_keys_for(&self.move_state(), category_id)
    }

    fn plugins_in_category<'a>(
        &self,
        input: &'a PluginNavigationInput<'a>,
        category_id: &str,
    ) -> Vec<&'a PluginSummary> {
        let members: Vec<&PluginSummary> = input
            .plugins
            .iter()
            .filter(|plugin| self.category_of(&plugin.id) == category_id)
            .collect();
        if members.is_empty() {
            return members;
        }
        let rank: BTreeMap<String, usize> = self
            .sibling_keys(category_id)
            .into_iter()
            .filter(|key| key.starts_with(PLUGIN_NODE_KEY_PREFIX))
            .enumerate()
            .map(|(index, key)| (key, index))
            .collect();
        let mut sorted = members;
        sorted.sort_by_key(|plugin| {
            rank.get(&plugin_node_key(&plugin.id))
                .copied()
                .unwrap_or(usize::MAX)
        });
        sorted
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PluginNodeType {
    Category,
    Plugin,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PluginTreeNode {
    pub path: String,
    pub name: String,
    pub node_type: PluginNodeType,
    pub category_id: Option<String>,
    pub plugin_id: Option<String>,
    pub plugin_count: Option<usize>,
    pub status: Option<PluginStatus>,
    pub version: Option<String>,
    pub removed: bool,
    pub children: Vec<PluginTreeNode>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PluginSection {
    pub id: String,
    pub name: String,
    pub plugin_count: usize,
    pub nodes: Vec<PluginTreeNode>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PluginListGroup {
    pub category_id: String,
    pub path: String,
    pub plugins: Vec<PluginSummary>,
    pub removed_builtins: Vec<PluginBuiltin>,
}

fn category_name_chain(
    by_id: &BTreeMap<String, &PluginCategory>,
    category_id: &str,
    guard: &mut BTreeSet<String>,
) -> Vec<String> {
    let Some(category) = by_id.get(category_id) else {
        return Vec::new();
    };
    if !guard.insert(category_id.to_string()) {
        return Vec::new();
    }
    let mut chain = match category.parent.as_deref() {
        Some(parent) => category_name_chain(by_id, parent, guard),
        None => Vec::new(),
    };
    chain.push(category.name.clone());
    chain
}

fn category_path_of(
    categories: &[PluginCategory],
    category_id: &str,
    default_name: &str,
) -> String {
    if category_id == DEFAULT_PLUGIN_CATEGORY {
        return default_name.to_string();
    }
    let by_id: BTreeMap<String, &PluginCategory> = categories
        .iter()
        .map(|category| (category.id.clone(), category))
        .collect();
    if !by_id.contains_key(category_id) {
        return default_name.to_string();
    }
    let mut guard = BTreeSet::new();
    let chain = category_name_chain(&by_id, category_id, &mut guard);
    if chain.is_empty() {
        default_name.to_string()
    } else {
        chain.join(" / ")
    }
}

pub fn plugin_category_path(
    categories: &[PluginCategory],
    category_by_plugin: &BTreeMap<String, String>,
    plugin_id: &str,
    default_name: &str,
) -> String {
    let known = known_category_ids(categories);
    let assigned = category_by_plugin
        .get(plugin_id)
        .cloned()
        .unwrap_or_else(|| DEFAULT_PLUGIN_CATEGORY.to_string());
    let category_id = if known.contains(&assigned) {
        assigned
    } else {
        DEFAULT_PLUGIN_CATEGORY.to_string()
    };
    category_path_of(categories, &category_id, default_name)
}

pub fn restorable_removed_builtins(
    builtins: &[PluginBuiltin],
    plugins: &[PluginSummary],
) -> Vec<PluginBuiltin> {
    let registered: BTreeSet<&str> = plugins.iter().map(|plugin| plugin.id.as_str()).collect();
    builtins
        .iter()
        .filter(|entry| {
            entry.dismissed && !entry.installed && !registered.contains(entry.id.as_str())
        })
        .cloned()
        .collect()
}

fn build_plugin_tree_from_context(
    input: &PluginNavigationInput<'_>,
    context: &NavigationContext,
    category: &PluginCategory,
    visited: &BTreeSet<String>,
    removed_builtins: &[PluginBuiltin],
) -> PluginTreeNode {
    let mut next_visited = visited.clone();
    next_visited.insert(category.id.clone());
    let child_categories: Vec<&PluginCategory> = context
        .all_categories
        .iter()
        .filter(|candidate| candidate.parent.as_deref() == Some(category.id.as_str()))
        .collect();
    let plugins = context.plugins_in_category(input, &category.id);
    let child_groups: Vec<PluginTreeNode> = child_categories
        .iter()
        .filter(|candidate| !next_visited.contains(&candidate.id))
        .map(|candidate| {
            build_plugin_tree_from_context(
                input,
                context,
                candidate,
                &next_visited,
                removed_builtins,
            )
        })
        .collect();
    let category_nodes: BTreeMap<String, &PluginTreeNode> = child_groups
        .iter()
        .map(|node| {
            (
                category_node_key(node.category_id.as_deref().unwrap_or("")),
                node,
            )
        })
        .collect();
    let mut plugin_nodes: BTreeMap<String, PluginTreeNode> = BTreeMap::new();
    for plugin in &plugins {
        plugin_nodes.insert(
            plugin_node_key(&plugin.id),
            PluginTreeNode {
                path: format!("{PLUGIN_NODE_KEY_PREFIX}{}", plugin.id),
                name: plugin.name.clone(),
                node_type: PluginNodeType::Plugin,
                category_id: None,
                plugin_id: Some(plugin.id.clone()),
                plugin_count: None,
                status: Some(plugin.status),
                version: Some(plugin.version.clone()),
                removed: false,
                children: Vec::new(),
            },
        );
    }
    let mut children: Vec<PluginTreeNode> = Vec::new();
    for key in context.sibling_keys(&category.id) {
        if let Some(node) = category_nodes.get(&key) {
            children.push((*node).clone());
        } else if let Some(node) = plugin_nodes.get(&key) {
            children.push(node.clone());
        }
    }
    let removed_nodes: Vec<PluginTreeNode> = if category.id == DEFAULT_PLUGIN_CATEGORY {
        removed_builtins
            .iter()
            .map(|entry| PluginTreeNode {
                path: format!("{PLUGIN_NODE_KEY_PREFIX}{}", entry.id),
                name: entry.name.clone(),
                node_type: PluginNodeType::Plugin,
                category_id: None,
                plugin_id: Some(entry.id.clone()),
                plugin_count: None,
                status: None,
                version: Some(entry.version.clone()),
                removed: true,
                children: Vec::new(),
            })
            .collect()
    } else {
        Vec::new()
    };
    let plugin_count = plugins.len() + removed_nodes.len();
    children.extend(removed_nodes);
    PluginTreeNode {
        path: format!("{CATEGORY_NODE_KEY_PREFIX}{}", category.id),
        name: category.name.clone(),
        node_type: PluginNodeType::Category,
        category_id: Some(category.id.clone()),
        plugin_id: None,
        plugin_count: Some(plugin_count),
        status: None,
        version: None,
        removed: false,
        children,
    }
}

pub fn build_plugin_tree(input: &PluginNavigationInput<'_>) -> Vec<PluginTreeNode> {
    let context = NavigationContext::new(input);
    let top_categories: Vec<&PluginCategory> = context
        .all_categories
        .iter()
        .filter(|category| {
            category.parent.is_none()
                || !context
                    .known
                    .contains(category.parent.as_deref().unwrap_or_default())
        })
        .collect();
    top_categories
        .into_iter()
        .map(|category| {
            build_plugin_tree_from_context(
                input,
                &context,
                category,
                &BTreeSet::new(),
                input.removed_builtins,
            )
        })
        .collect()
}

pub fn build_plugin_sections(input: &PluginNavigationInput<'_>) -> Vec<PluginSection> {
    build_plugin_tree(input)
        .into_iter()
        .map(|node| PluginSection {
            id: node.category_id.unwrap_or_else(|| {
                node.path
                    .trim_start_matches(CATEGORY_NODE_KEY_PREFIX)
                    .to_string()
            }),
            name: node.name,
            plugin_count: node.plugin_count.unwrap_or(0),
            nodes: node.children,
        })
        .collect()
}

fn ordered_category_ids(context: &NavigationContext) -> Vec<String> {
    let mut ordered = Vec::new();
    let mut visited = BTreeSet::new();
    fn visit(
        context: &NavigationContext,
        category_id: &str,
        ordered: &mut Vec<String>,
        visited: &mut BTreeSet<String>,
    ) {
        if !visited.insert(category_id.to_string()) {
            return;
        }
        ordered.push(category_id.to_string());
        for key in context.sibling_keys(category_id) {
            if let Some(id) = key.strip_prefix(CATEGORY_NODE_KEY_PREFIX) {
                visit(context, id, ordered, visited);
            }
        }
    }
    visit(context, DEFAULT_PLUGIN_CATEGORY, &mut ordered, &mut visited);
    for category in &context.all_categories {
        if category.id == DEFAULT_PLUGIN_CATEGORY {
            continue;
        }
        if category.parent.is_none()
            || !context
                .known
                .contains(category.parent.as_deref().unwrap_or_default())
        {
            visit(context, &category.id, &mut ordered, &mut visited);
        }
    }
    ordered
}

pub fn build_plugin_list_groups(
    input: &PluginNavigationInput<'_>,
    include_empty_groups: bool,
) -> Vec<PluginListGroup> {
    let context = NavigationContext::new(input);
    ordered_category_ids(&context)
        .into_iter()
        .filter_map(|category_id| {
            let plugins: Vec<PluginSummary> = context
                .plugins_in_category(input, &category_id)
                .into_iter()
                .cloned()
                .collect();
            let removed_builtins: Vec<PluginBuiltin> = if category_id == DEFAULT_PLUGIN_CATEGORY {
                input.removed_builtins.to_vec()
            } else {
                Vec::new()
            };
            if !include_empty_groups && plugins.is_empty() && removed_builtins.is_empty() {
                return None;
            }
            Some(PluginListGroup {
                category_id: category_id.clone(),
                path: category_path_of(input.categories, &category_id, input.default_category_name),
                plugins,
                removed_builtins,
            })
        })
        .collect()
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PluginStatusCounts {
    pub enabled: usize,
    pub stopped: usize,
    pub disabled: usize,
}

impl PluginStatusCounts {
    pub fn get(self, filter: PluginStatusFilter) -> usize {
        match filter {
            PluginStatusFilter::Enabled => self.enabled,
            PluginStatusFilter::Stopped => self.stopped,
            PluginStatusFilter::Disabled => self.disabled,
        }
    }
}

pub fn plugin_status_counts(plugins: &[PluginSummary]) -> PluginStatusCounts {
    let mut counts = PluginStatusCounts::default();
    for plugin in plugins {
        match plugin.status {
            PluginStatus::Enabled => counts.enabled += 1,
            PluginStatus::Stopped => counts.stopped += 1,
            PluginStatus::Disabled => counts.disabled += 1,
        }
    }
    counts
}

pub fn filter_plugin_search_results<'a>(
    plugins: &'a [PluginSummary],
    query: &str,
    status_filter: &BTreeSet<PluginStatusFilter>,
) -> Vec<&'a PluginSummary> {
    let needle = query.trim().to_lowercase();
    if needle.is_empty() {
        return Vec::new();
    }
    plugins
        .iter()
        .filter(|plugin| {
            let matches_query = plugin.name.to_lowercase().contains(&needle)
                || plugin.id.to_lowercase().contains(&needle)
                || plugin
                    .description
                    .as_deref()
                    .is_some_and(|description| description.to_lowercase().contains(&needle))
                || plugin
                    .author
                    .as_deref()
                    .is_some_and(|author| author.to_lowercase().contains(&needle));
            let matches_status = status_filter.is_empty()
                || status_filter.contains(&PluginStatusFilter::from_status(plugin.status));
            matches_query && matches_status
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use adlo_protocol::{PluginBuiltin, PluginSummary};

    fn plugin(id: &str, name: &str, status: PluginStatus) -> PluginSummary {
        PluginSummary {
            id: id.into(),
            name: name.into(),
            version: "1.0.0".into(),
            description: Some(format!("{name} description")),
            author: Some("Adlo".into()),
            status,
            capabilities: Vec::new(),
            grants: Vec::new(),
            consented: true,
            origins: Vec::new(),
            category: None,
            panel_entry: None,
            icon: None,
            source_path: format!("E:/sources/{id}"),
            installed_path: format!("E:/data/plugins/{id}"),
            builtin: false,
            tombstone: false,
            installed_at: "1".into(),
            error: None,
        }
    }

    fn category(id: &str, name: &str, parent: Option<&str>) -> PluginCategory {
        PluginCategory {
            id: id.into(),
            name: name.into(),
            parent: parent.map(str::to_string),
        }
    }

    #[test]
    fn move_nested_category_and_plugin_into_and_after_anchor() {
        let state = PluginCategoryMoveState {
            plugin_categories: vec![
                category("work", "Work", None),
                category("sub", "Sub", Some("work")),
            ],
            plugin_category_by_plugin: BTreeMap::from([("a".into(), "work".into())]),
            plugin_category_order: BTreeMap::new(),
            plugin_ids: vec!["a".into(), "b".into()],
        };
        let moved = apply_plugin_category_move(
            &state,
            &PluginCategoryMove::CategoryInto {
                id: "sub".into(),
                category_id: "default".into(),
            },
        )
        .unwrap();
        assert_eq!(
            moved
                .plugin_categories
                .iter()
                .find(|c| c.id == "sub")
                .unwrap()
                .parent
                .as_deref(),
            Some("default")
        );
        let nested = apply_plugin_category_move(
            &state,
            &PluginCategoryMove::PluginInto {
                id: "b".into(),
                category_id: "sub".into(),
            },
        )
        .unwrap();
        assert_eq!(
            nested
                .plugin_category_by_plugin
                .get("b")
                .map(String::as_str),
            Some("sub")
        );
        let ordered = apply_plugin_category_move(
            &state,
            &PluginCategoryMove::PluginInsert {
                id: "b".into(),
                category_id: "work".into(),
                index: 0,
            },
        )
        .unwrap();
        let keys = sibling_keys_for(&ordered, "work");
        assert_eq!(keys.first().map(String::as_str), Some("plugin:b"));
        assert_eq!(
            validate_plugin_category_move(
                &state,
                &PluginCategoryMove::CategoryInto {
                    id: "work".into(),
                    category_id: "sub".into(),
                }
            ),
            Some(PluginCategoryMoveError::CategoryIntoDescendant)
        );
        assert_eq!(
            validate_plugin_category_move(
                &state,
                &PluginCategoryMove::CategoryInto {
                    id: "work".into(),
                    category_id: "work".into(),
                }
            ),
            Some(PluginCategoryMoveError::CategoryIntoSelf)
        );
    }

    #[test]
    fn delete_category_cascades_and_moves_plugins_to_default() {
        let state = PluginCategoryDeleteState {
            plugin_categories: vec![
                category("a", "A", None),
                category("b", "B", Some("a")),
                category("c", "C", None),
            ],
            plugin_category_by_plugin: BTreeMap::from([
                ("p1".into(), "a".into()),
                ("p2".into(), "b".into()),
                ("p3".into(), "c".into()),
            ]),
            plugin_category_order: BTreeMap::from([
                ("a".into(), vec!["category:b".into(), "plugin:p1".into()]),
                (
                    "default".into(),
                    vec!["category:a".into(), "plugin:p2".into()],
                ),
            ]),
        };
        let outcome = delete_plugin_category(&state, "a").unwrap();
        assert_eq!(outcome.removed_category_ids, ["a", "b"]);
        assert_eq!(outcome.state.plugin_categories.len(), 1);
        assert!(!outcome.state.plugin_category_by_plugin.contains_key("p1"));
        assert!(!outcome.state.plugin_category_by_plugin.contains_key("p2"));
        assert_eq!(
            outcome
                .state
                .plugin_category_by_plugin
                .get("p3")
                .map(String::as_str),
            Some("c")
        );
        assert!(!outcome.state.plugin_category_order.contains_key("a"));
        assert!(outcome.state.plugin_category_order["default"].is_empty());
        assert_eq!(
            delete_plugin_category(&state, "default").unwrap_err(),
            PluginCategoryDeleteError::DefaultCategory
        );
    }

    #[test]
    fn tree_list_and_search_follow_same_ordering() {
        let plugins = vec![
            plugin("p1", "Alpha", PluginStatus::Enabled),
            plugin("p2", "Beta", PluginStatus::Stopped),
            plugin("p3", "Gamma", PluginStatus::Disabled),
        ];
        let categories = vec![
            category("work", "Work", None),
            category("empty", "Empty", None),
        ];
        let by_plugin = BTreeMap::from([("p2".into(), "work".into())]);
        let order = BTreeMap::new();
        let removed = vec![PluginBuiltin {
            id: "adlo.builtin".into(),
            name: "Builtin".into(),
            version: "0.1.0".into(),
            installed: false,
            dismissed: true,
        }];
        let input = PluginNavigationInput {
            categories: &categories,
            plugins: &plugins,
            category_by_plugin: &by_plugin,
            category_order: &order,
            default_category_name: "Default",
            removed_builtins: &removed,
        };
        let sections = build_plugin_sections(&input);
        assert_eq!(
            sections.iter().map(|s| s.id.as_str()).collect::<Vec<_>>(),
            ["default", "work", "empty"]
        );
        assert_eq!(sections[0].plugin_count, 3);
        let groups = build_plugin_list_groups(&input, false);
        assert_eq!(
            groups
                .iter()
                .map(|g| g.category_id.as_str())
                .collect::<Vec<_>>(),
            ["default", "work"]
        );
        let searched = filter_plugin_search_results(&plugins, "desc", &BTreeSet::new());
        assert_eq!(searched.len(), 3);
        let filtered = filter_plugin_search_results(
            &plugins,
            "alpha",
            &BTreeSet::from([PluginStatusFilter::Enabled]),
        );
        assert_eq!(filtered.len(), 1);
        assert!(
            filter_plugin_search_results(
                &plugins,
                "alpha",
                &BTreeSet::from([PluginStatusFilter::Disabled])
            )
            .is_empty()
        );
        assert!(filter_plugin_search_results(&plugins, "  ", &BTreeSet::new()).is_empty());
    }

    #[test]
    fn preferences_restore_validates_stale_categories_and_ids() {
        let raw = serde_json::json!({
            "navigatorMode": "bogus",
            "navigatorWidth": 9999,
            "categories": [
                {"id": "default", "name": "x", "parent": null},
                {"id": "a", "name": "A", "parent": "missing"},
                {"id": "b", "name": "B", "parent": "a"},
                {"id": "a", "name": "Duplicate", "parent": null},
                {"id": "loop1", "name": "L1", "parent": "loop2"},
                {"id": "loop2", "name": "L2", "parent": "loop1"}
            ],
            "categoryByPlugin": {"p1": "a", "p2": "stale", "p3": "default"},
            "categoryOrder": {"a": ["category:b", "category:ghost", "junk"], "ghost": []},
            "categoryExpanded": {"a": false, "ghost": true},
            "statusFilter": ["enabled", "bogus"],
            "toolbarVisible": {"p1": {"center": true, "panel": false}}
        });
        let prefs = PluginUiPreferences::from_value(&raw);
        assert_eq!(prefs.navigator_mode, PluginNavigatorMode::Tree);
        assert_eq!(prefs.navigator_width, PLUGINS_NAVIGATOR_WIDTH_MAX);
        assert_eq!(
            prefs
                .categories
                .iter()
                .map(|c| c.id.as_str())
                .collect::<Vec<_>>(),
            ["a", "b", "loop1", "loop2"]
        );
        let a = prefs.categories.iter().find(|c| c.id == "a").unwrap();
        assert_eq!(a.parent, None);
        assert!(!prefs.category_by_plugin.contains_key("p2"));
        assert!(!prefs.category_by_plugin.contains_key("p3"));
        assert_eq!(
            prefs.category_by_plugin.get("p1").map(String::as_str),
            Some("a")
        );
        assert_eq!(prefs.category_order["a"], ["category:b"]);
        assert_eq!(prefs.category_expanded.get("a"), Some(&false));
        assert_eq!(prefs.status_filter, [PluginStatusFilter::Enabled]);
        assert!(prefs.toolbar_visible["p1"].center);
    }
}
