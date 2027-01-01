//! Cross-restart browser tab descriptors. Only tab metadata (URL, title,
//! center-tab binding and active flag) is persisted; CEF tabs are recreated
//! against the real engine on startup, never reused as fake pages.

use std::collections::VecDeque;

use serde::{Deserialize, Serialize};

use crate::app::state::ShellState;

use super::BrowserUiState;

/// One browser tab restored on the next launch.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedBrowserTab {
    /// Server tab id at the time of persistence (used to remap center tabs).
    #[serde(default)]
    pub id: String,
    /// Last known URL (empty for a blank new tab).
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub title: String,
    /// Center tab that owned this browser tab; `None` for right-panel tabs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub center_tab_id: Option<String>,
    /// Whether this tab was the engine-active tab before restart.
    #[serde(default)]
    pub active: bool,
}

impl BrowserUiState {
    /// Tabs to persist into the shell snapshot. While a restore is in flight the
    /// saved descriptors are kept verbatim so partial recreation never drops
    /// the remaining tabs.
    pub fn persisted_saved_tabs(&self, shell: &ShellState) -> Vec<SavedBrowserTab> {
        if self.restore_active.is_some() || !self.restore_queue.is_empty() {
            return self.saved_tabs.clone();
        }
        self.tabs
            .iter()
            .map(|tab| SavedBrowserTab {
                id: tab.id.clone(),
                url: tab.url.clone(),
                title: tab.title.clone(),
                center_tab_id: shell
                    .center_tabs
                    .iter()
                    .find(|center| {
                        center.kind == crate::app::state::CenterTabKind::Browser
                            && center.ref_id.as_deref() == Some(tab.id.as_str())
                    })
                    .map(|center| center.id.clone()),
                active: self.active_tab_id.as_deref() == Some(tab.id.as_str()),
            })
            .collect()
    }

    /// Seed the startup restore queue from persisted descriptors, filtering
    /// duplicates/blank ids.
    pub fn restore_saved_tabs(&mut self, tabs: Vec<SavedBrowserTab>) {
        let mut seen = std::collections::BTreeSet::new();
        let filtered: Vec<SavedBrowserTab> = tabs
            .into_iter()
            .filter(|tab| !tab.id.trim().is_empty() && seen.insert(tab.id.clone()))
            .collect();
        self.saved_tabs = filtered.clone();
        self.restore_queue = VecDeque::from(filtered);
        self.restore_active = None;
    }

    pub fn browser_restoring(&self) -> bool {
        self.restore_active.is_some() || !self.restore_queue.is_empty()
    }

    pub fn clear_saved_tabs(&mut self) {
        self.saved_tabs.clear();
        self.restore_queue.clear();
        self.restore_active = None;
    }
}
