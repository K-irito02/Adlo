use super::*;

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

pub(super) fn sanitize_categories(categories: Vec<PluginCategory>) -> Vec<PluginCategory> {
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

pub(super) fn sanitize_order(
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

#[derive(Clone, Debug, PartialEq)]
pub struct PluginCategoryMoveState {
    pub plugin_categories: Vec<PluginCategory>,
    pub plugin_category_by_plugin: BTreeMap<String, String>,
    pub plugin_category_order: BTreeMap<String, Vec<String>>,
    pub plugin_ids: Vec<String>,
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
