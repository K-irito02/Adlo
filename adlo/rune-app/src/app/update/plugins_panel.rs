//! R7c plugin panel launch actions.

use super::plugins::reject_offline;
use super::shared::*;
use super::*;

pub(super) fn reduce(state: &mut AppState, action: Action) -> Vec<Effect> {
    match action {
        Action::PluginOpenPanel(id) => {
            if state.base_url.is_none() {
                return reject_offline(state);
            }
            let Some(plugin) = state.plugins.plugin(&id).cloned() else {
                return Vec::new();
            };
            if plugin.status != PluginStatus::Enabled
                || plugin.panel_entry.is_none()
                || !plugin
                    .grants
                    .iter()
                    .any(|grant| grant == crate::features::plugins::CAPABILITY_PANEL_UI)
            {
                return Vec::new();
            }
            let Some(base) = state.base_url.clone() else {
                return reject_offline(state);
            };
            let url = format!(
                "{}/api/v1/plugin/panel-host?id={}",
                base.trim_end_matches('/'),
                id
            );
            super::browser::center_open_browser_url(state, Some(url))
        }
        _ => Vec::new(),
    }
}
