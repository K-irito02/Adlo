//! Plugin panel state, pure tree/drag models and persisted UI preferences.
//! Server data is authoritative; icons are fetched lazily and decoded to pixels
//! for the detail header.

pub mod dnd;
pub mod model;
pub mod navigator;
pub mod view;

use std::collections::{BTreeMap, BTreeSet};

use adlo_protocol::{PluginBuiltin, PluginStatus, PluginSummary};
use rune::{Pixels, TextEdit};

pub use dnd::{
    PluginDndIndicatorKind, PluginDragKind, PluginDragPayload, PluginDragSession,
    PluginDropComputation, PluginDropGeometry, PluginDropRect, PluginDropZone, PluginGapRow,
    PluginTreeDndIndicator,
};
pub use model::{
    CATEGORY_NODE_KEY_PREFIX, CategoryDialogMode, CategoryDialogState, DEFAULT_PLUGIN_CATEGORY,
    DEFAULT_PLUGINS_NAVIGATOR_WIDTH, PLUGIN_NODE_KEY_PREFIX, PLUGINS_NAVIGATOR_WIDTH_MAX,
    PLUGINS_NAVIGATOR_WIDTH_MIN, PluginCategory, PluginCategoryDeleteError,
    PluginCategoryDeleteState, PluginCategoryMove, PluginCategoryMoveError,
    PluginCategoryMoveState, PluginNavigatorMode, PluginStatusFilter, PluginToolbarSurface,
    PluginToolbarVisibility, PluginUiPreferences,
};

pub const CAPABILITY_PANEL_UI: &str = "panel.ui";
pub const CAPABILITY_STORAGE: &str = "plugin.storage";
pub const CAPABILITY_CONTENT_SCRIPT: &str = "browser.contentScript";

pub struct PluginsUiState {
    pub plugins: Vec<PluginSummary>,
    pub builtins: Vec<PluginBuiltin>,
    pub loaded: bool,
    pub loading: bool,
    pub error: Option<String>,
    pub unavailable: Option<String>,
    pub list_generation: u64,
    pub selected: Option<String>,
    pub navigator_collapsed: bool,
    pub navigator_mode: PluginNavigatorMode,
    pub navigator_width: f32,
    pub import_pending: bool,
    pub detail_pending: Option<String>,
    pub action_error: Option<String>,
    pub confirm_clear: Option<String>,
    pub confirm_uninstall: Option<String>,
    pub confirm_restore: Option<String>,
    pub icons: BTreeMap<String, Pixels>,
    pub icon_requested: BTreeSet<String>,
    pub icon_failed: BTreeSet<String>,
    pub categories: Vec<PluginCategory>,
    pub category_by_plugin: BTreeMap<String, String>,
    pub category_expanded: BTreeMap<String, bool>,
    pub category_order: BTreeMap<String, Vec<String>>,
    pub status_filter: BTreeSet<PluginStatusFilter>,
    pub search_input: TextEdit,
    pub selected_category: Option<String>,
    pub toolbar_visible: BTreeMap<String, PluginToolbarVisibility>,
    pub category_menu: Option<String>,
    pub plugin_menu: Option<String>,
    pub category_dialog: Option<CategoryDialogState>,
    pub category_dialog_input: TextEdit,
    pub pending_delete_category: Option<String>,
    pub import_target: Option<String>,
    pub row_rects: BTreeMap<String, PluginDropRect>,
    pub tree_rect: Option<PluginDropRect>,
    pub drag: Option<PluginDragSession>,
}

impl Default for PluginsUiState {
    fn default() -> Self {
        Self {
            plugins: Vec::new(),
            builtins: Vec::new(),
            loaded: false,
            loading: false,
            error: None,
            unavailable: None,
            list_generation: 0,
            selected: None,
            navigator_collapsed: false,
            navigator_mode: PluginNavigatorMode::Tree,
            navigator_width: DEFAULT_PLUGINS_NAVIGATOR_WIDTH,
            import_pending: false,
            detail_pending: None,
            action_error: None,
            confirm_clear: None,
            confirm_uninstall: None,
            confirm_restore: None,
            icons: BTreeMap::new(),
            icon_requested: BTreeSet::new(),
            icon_failed: BTreeSet::new(),
            categories: Vec::new(),
            category_by_plugin: BTreeMap::new(),
            category_expanded: BTreeMap::new(),
            category_order: BTreeMap::new(),
            status_filter: BTreeSet::new(),
            search_input: TextEdit::default(),
            selected_category: None,
            toolbar_visible: BTreeMap::new(),
            category_menu: None,
            plugin_menu: None,
            category_dialog: None,
            category_dialog_input: TextEdit::default(),
            pending_delete_category: None,
            import_target: None,
            row_rects: BTreeMap::new(),
            tree_rect: None,
            drag: None,
        }
    }
}

impl PluginsUiState {
    pub fn plugin(&self, id: &str) -> Option<&PluginSummary> {
        self.plugins.iter().find(|plugin| plugin.id == id)
    }

    pub fn selected_plugin(&self) -> Option<&PluginSummary> {
        self.selected.as_deref().and_then(|id| self.plugin(id))
    }

    pub fn selected_tombstone(&self) -> Option<&PluginBuiltin> {
        let id = self.selected.as_deref()?;
        self.tombstones().into_iter().find(|entry| entry.id == id)
    }

    pub fn tombstones(&self) -> Vec<&PluginBuiltin> {
        self.builtins
            .iter()
            .filter(|entry| {
                entry.dismissed
                    && !entry.installed
                    && !self.plugins.iter().any(|plugin| plugin.id == entry.id)
            })
            .collect()
    }

    /// Plugins grouped by category, default group first, then alphabetical.
    /// Kept for the R7a flat-navigator contract and tests.
    pub fn grouped_plugins(&self) -> Vec<(String, Vec<&PluginSummary>)> {
        let mut groups: BTreeMap<String, Vec<&PluginSummary>> = BTreeMap::new();
        for plugin in &self.plugins {
            let category = plugin
                .category
                .as_deref()
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .unwrap_or(DEFAULT_PLUGIN_CATEGORY)
                .to_string();
            groups.entry(category).or_default().push(plugin);
        }
        let mut grouped: Vec<(String, Vec<&PluginSummary>)> = groups.into_iter().collect();
        grouped.sort_by(|(left, _), (right, _)| {
            let left_default = left == DEFAULT_PLUGIN_CATEGORY;
            let right_default = right == DEFAULT_PLUGIN_CATEGORY;
            right_default
                .cmp(&left_default)
                .then_with(|| left.cmp(right))
        });
        grouped
    }

    pub fn pending(&self, operation: &str) -> bool {
        self.detail_pending.as_deref() == Some(operation)
    }

    pub fn upsert(&mut self, plugin: PluginSummary) {
        if let Some(existing) = self
            .plugins
            .iter_mut()
            .find(|existing| existing.id == plugin.id)
        {
            *existing = plugin;
        } else {
            self.plugins.push(plugin);
        }
        self.plugins.sort_by(|left, right| left.id.cmp(&right.id));
    }

    pub fn remove(&mut self, id: &str) -> bool {
        let before = self.plugins.len();
        self.plugins.retain(|plugin| plugin.id != id);
        self.icons.remove(id);
        self.icon_requested.remove(id);
        self.icon_failed.remove(id);
        before != self.plugins.len()
    }

    pub fn has_grant(plugin: &PluginSummary, capability: &str) -> bool {
        plugin.grants.iter().any(|grant| grant == capability)
    }

    pub fn is_expanded(&self, category_id: &str) -> bool {
        self.category_expanded
            .get(category_id)
            .copied()
            .unwrap_or(true)
    }

    pub fn category_name(&self, category_id: &str, default_name: &str) -> Option<String> {
        if category_id == DEFAULT_PLUGIN_CATEGORY {
            return Some(default_name.to_string());
        }
        self.categories
            .iter()
            .find(|category| category.id == category_id)
            .map(|category| category.name.clone())
    }

    pub fn move_state(&self) -> PluginCategoryMoveState {
        PluginCategoryMoveState {
            plugin_categories: self.categories.clone(),
            plugin_category_by_plugin: self.category_by_plugin.clone(),
            plugin_category_order: self.category_order.clone(),
            plugin_ids: self
                .plugins
                .iter()
                .map(|plugin| plugin.id.clone())
                .collect(),
        }
    }

    pub fn apply_move_state(&mut self, state: PluginCategoryMoveState) {
        self.categories = state.plugin_categories;
        self.category_by_plugin = state.plugin_category_by_plugin;
        self.category_order = state.plugin_category_order;
    }

    pub fn preferences(&self) -> PluginUiPreferences {
        PluginUiPreferences {
            navigator_mode: self.navigator_mode,
            navigator_collapsed: self.navigator_collapsed,
            navigator_width: self.navigator_width,
            categories: self.categories.clone(),
            category_by_plugin: self.category_by_plugin.clone(),
            category_expanded: self.category_expanded.clone(),
            category_order: self.category_order.clone(),
            status_filter: self.status_filter.iter().copied().collect(),
            toolbar_visible: self.toolbar_visible.clone(),
        }
    }

    pub fn restore_preferences(&mut self, preferences: PluginUiPreferences) {
        let preferences = preferences.sanitized();
        self.navigator_mode = preferences.navigator_mode;
        self.navigator_collapsed = preferences.navigator_collapsed;
        self.navigator_width = preferences.navigator_width;
        self.categories = preferences.categories;
        self.category_by_plugin = preferences.category_by_plugin;
        self.category_expanded = preferences.category_expanded;
        self.category_order = preferences.category_order;
        self.status_filter = preferences.status_filter.into_iter().collect();
        self.toolbar_visible = preferences.toolbar_visible;
        let known = model::known_category_ids(&self.categories);
        if let Some(selected) = &self.selected_category
            && !known.contains(selected)
        {
            self.selected_category = None;
        }
        self.category_menu = None;
        self.plugin_menu = None;
        self.category_dialog = None;
        self.pending_delete_category = None;
        self.drag = None;
        self.row_rects.clear();
        self.tree_rect = None;
    }
}

pub fn status_label_key(status: PluginStatus) -> &'static str {
    match status {
        PluginStatus::Enabled => "plugins.status.enabled",
        PluginStatus::Stopped => "plugins.status.stopped",
        PluginStatus::Disabled => "plugins.status.disabled",
    }
}

pub fn capability_label_key(capability: &str) -> &'static str {
    match capability {
        CAPABILITY_PANEL_UI => "plugins.capability.panelUi",
        CAPABILITY_STORAGE => "plugins.capability.storage",
        CAPABILITY_CONTENT_SCRIPT => "plugins.capability.contentScript",
        _ => "plugins.capability.unknown",
    }
}

pub fn capability_description_key(capability: &str) -> &'static str {
    match capability {
        CAPABILITY_PANEL_UI => "plugins.capability.panelUi.desc",
        CAPABILITY_STORAGE => "plugins.capability.storage.desc",
        CAPABILITY_CONTENT_SCRIPT => "plugins.capability.contentScript.desc",
        _ => "plugins.capability.unknown.desc",
    }
}
