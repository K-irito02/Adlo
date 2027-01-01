//! Network settings actions (download source + proxy).

use super::shared::*;
use super::*;
use crate::features::network::{NetworkDraft, NetworkPendingSave};

fn offline_message(state: &AppState) -> String {
    i18n::t(state.language, "network.offline").to_string()
}

pub(crate) fn ensure_loaded(state: &mut AppState) -> Vec<Effect> {
    if state.base_url.is_none() {
        state.network.loaded = true;
        state.network.loading = false;
        if state.network.error.is_none() {
            state.network.error = Some(offline_message(state));
        }
        return Vec::new();
    }
    if state.network.loading || state.network.loaded {
        return Vec::new();
    }
    refresh(state)
}

fn refresh(state: &mut AppState) -> Vec<Effect> {
    if state.base_url.is_none() {
        state.network.loaded = true;
        state.network.loading = false;
        state.network.error = Some(offline_message(state));
        return Vec::new();
    }
    state.network.load_generation = state.network.load_generation.wrapping_add(1);
    state.network.loading = true;
    state.network.error = None;
    vec![Effect::FetchDownloadSourceStatus {
        generation: state.network.load_generation,
    }]
}

fn rollback_after_failure(state: &mut AppState, pending: &NetworkPendingSave) {
    if state.network.draft() == pending.submitted {
        state.network.apply_draft(&pending.previous);
    }
}

pub(super) fn reduce(state: &mut AppState, action: Action) -> Vec<Effect> {
    match action {
        Action::NetworkEnsureLoaded => ensure_loaded(state),
        Action::NetworkRefresh => refresh(state),
        Action::NetworkSelectSource(choice) => {
            state.network.source_choice = choice;
            state.network.save_error = None;
            state.network.test_result = None;
            state.network.test_error = None;
            Vec::new()
        }
        Action::NetworkSelectProxyMode(mode) => {
            state.network.proxy_mode = mode;
            state.network.save_error = None;
            Vec::new()
        }
        Action::NetworkSave => {
            if state.base_url.is_none() {
                let message = offline_message(state);
                state.network.save_error = Some(message);
                return Vec::new();
            }
            if state.network.saving {
                return Vec::new();
            }
            let config = match state.network.build_config() {
                Ok(config) => config,
                Err(key) => {
                    state.network.save_error = Some(i18n::t(state.language, key).to_string());
                    return Vec::new();
                }
            };
            let draft = state.network.draft();
            let saved_draft = state
                .network
                .status
                .as_ref()
                .map(|status| NetworkDraft::from_config(&status.config))
                .unwrap_or_else(|| draft.clone());
            state.network.pending_save = Some(NetworkPendingSave {
                previous: saved_draft,
                submitted: draft,
            });
            state.network.saving = true;
            state.network.save_error = None;
            state.network.error = None;
            vec![Effect::SaveDownloadSourceConfig(config)]
        }
        Action::NetworkReset(kind) => {
            if state.base_url.is_none() {
                let message = offline_message(state);
                state.network.save_error = Some(message);
                return Vec::new();
            }
            if state.network.saving {
                return Vec::new();
            }
            let previous = state.network.draft();
            state.network.reset_draft(kind);
            let submitted = state.network.draft();
            let config = state.network.reset_config(kind);
            state.network.pending_save = Some(NetworkPendingSave {
                previous,
                submitted,
            });
            state.network.saving = true;
            state.network.save_error = None;
            state.network.error = None;
            state.network.test_result = None;
            state.network.test_error = None;
            vec![Effect::SaveDownloadSourceConfig(config)]
        }
        Action::NetworkStatusLoaded { status, generation } => {
            if generation != state.network.load_generation {
                return Vec::new();
            }
            let preserve_draft = state.network.status.is_some() && state.network.is_dirty();
            state.network.status = Some(status);
            state.network.loaded = true;
            state.network.loading = false;
            state.network.error = None;
            if !preserve_draft {
                state.network.seed_from_status();
            }
            Vec::new()
        }
        Action::NetworkStatusFailed {
            message,
            generation,
        } => {
            if generation != state.network.load_generation {
                return Vec::new();
            }
            state.network.loading = false;
            state.network.loaded = true;
            state.network.error = Some(message);
            Vec::new()
        }
        Action::NetworkConfigSaved(status) => {
            state.network.saving = false;
            state.network.pending_save = None;
            state.network.save_error = None;
            state.network.error = None;
            state.network.loaded = true;
            state.network.loading = false;
            state.network.status = Some(status);
            state.network.seed_from_status();
            toast(
                state,
                ToastKind::Success,
                i18n::t(state.language, "network.saved"),
            );
            Vec::new()
        }
        Action::NetworkSaveFailed(message) => {
            state.network.saving = false;
            if let Some(pending) = state.network.pending_save.take() {
                rollback_after_failure(state, &pending);
            }
            state.network.save_error = Some(message.clone());
            toast(state, ToastKind::Error, message);
            Vec::new()
        }
        Action::NetworkTestConnection => {
            if state.network.testing {
                return Vec::new();
            }
            if state.base_url.is_none() {
                state.network.test_error = Some(offline_message(state));
                return Vec::new();
            }
            let url = match state.network.test_url() {
                Ok(url) => url,
                Err(key) => {
                    state.network.test_error = Some(i18n::t(state.language, key).to_string());
                    state.network.test_result = None;
                    return Vec::new();
                }
            };
            state.network.testing = true;
            state.network.test_result = None;
            state.network.test_error = None;
            vec![Effect::TestDownloadSource { url }]
        }
        Action::NetworkTestLoaded(result) => {
            state.network.testing = false;
            state.network.test_result = Some(result);
            state.network.test_error = None;
            Vec::new()
        }
        Action::NetworkTestFailed(message) => {
            state.network.testing = false;
            state.network.test_result = None;
            state.network.test_error = Some(message);
            Vec::new()
        }
        _ => unreachable!("network received an action outside its domain"),
    }
}
