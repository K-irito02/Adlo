//! R7a plugin panel state and pure helpers. Server data is authoritative;
//! icons are fetched lazily and decoded to pixels for the detail header.

pub mod view;

use std::collections::{BTreeMap, BTreeSet};

use adlo_protocol::{PluginBuiltin, PluginStatus, PluginSummary};
use rune::Pixels;

/// Default category used until R7b introduces persisted custom categories.
pub const DEFAULT_PLUGIN_CATEGORY: &str = "default";

pub const CAPABILITY_PANEL_UI: &str = "panel.ui";
pub const CAPABILITY_STORAGE: &str = "plugin.storage";
pub const CAPABILITY_CONTENT_SCRIPT: &str = "browser.contentScript";

#[derive(Default)]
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
    pub import_pending: bool,
    pub detail_pending: Option<String>,
    pub action_error: Option<String>,
    pub confirm_clear: Option<String>,
    pub confirm_uninstall: Option<String>,
    pub icons: BTreeMap<String, Pixels>,
    pub icon_requested: BTreeSet<String>,
    pub icon_failed: BTreeSet<String>,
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
        self.builtins
            .iter()
            .find(|entry| entry.id == id && entry.dismissed && !entry.installed)
    }

    pub fn tombstones(&self) -> Vec<&PluginBuiltin> {
        self.builtins
            .iter()
            .filter(|entry| entry.dismissed && !entry.installed)
            .collect()
    }

    /// Plugins grouped by category, default group first, then alphabetical.
    /// Row order within one group preserves the server's id ordering.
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
