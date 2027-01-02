//! Inactive-tab suspension scheduler for the browser runtime.
//!
//! When `browserInactiveTabSuspendMs` is non-zero, inactive tabs that are not
//! protected (active tab, active/paused download, suspend whitelist) are
//! hibernated by closing their CEF browser while keeping the logical tab
//! metadata. Selecting or navigating the tab recreates the real engine browser
//! with the saved URL/size, so suspended tabs still render real pages on return.

use super::*;
use std::collections::BTreeSet;
use std::sync::Weak;

const SUSPEND_TICK: Duration = Duration::from_millis(200);

#[derive(Clone, Debug, Default)]
pub(super) struct SuspendPolicy {
    pub idle_ms: u64,
    pub whitelist_enabled: bool,
    pub whitelist: Vec<String>,
}

fn normalize_origin(value: &str) -> Option<String> {
    let lower = value.trim().to_ascii_lowercase();
    if lower.is_empty() {
        return None;
    }
    let (scheme, rest) = lower.split_once("://")?;
    if scheme != "http" && scheme != "https" {
        return None;
    }
    let authority = rest.split('/').next().unwrap_or_default();
    if authority.is_empty() {
        return None;
    }
    Some(
        format!("{scheme}://{authority}")
            .trim_end_matches('/')
            .to_string(),
    )
}

impl SuspendPolicy {
    pub(super) fn sanitize(mut self) -> Self {
        self.whitelist = self
            .whitelist
            .into_iter()
            .filter_map(|entry| normalize_origin(&entry))
            .collect();
        self
    }

    pub(super) fn whitelists(&self, url: &str) -> bool {
        if !self.whitelist_enabled || self.whitelist.is_empty() {
            return false;
        }
        let Some(origin) = normalize_origin(url) else {
            return false;
        };
        self.whitelist.iter().any(|entry| entry == &origin)
    }
}

fn active_download_tabs(shared: &Shared) -> BTreeSet<String> {
    match shared.downloads.lock() {
        Ok(mut store) => store
            .list()
            .into_iter()
            .filter(|record| {
                matches!(
                    record.state,
                    BrowserDownloadState::InProgress | BrowserDownloadState::Paused
                )
            })
            .filter_map(|record| record.tab_id)
            .collect(),
        Err(_) => BTreeSet::new(),
    }
}

pub(super) fn suspend_loop(shared: Weak<Shared>) {
    loop {
        thread::sleep(SUSPEND_TICK);
        let Some(shared) = shared.upgrade() else {
            return;
        };
        suspend_tick(&shared);
    }
}

fn suspend_tick(shared: &Arc<Shared>) {
    let policy = match shared.suspend_policy.lock() {
        Ok(guard) => guard.clone(),
        Err(_) => return,
    };
    if policy.idle_ms == 0 {
        return;
    }
    let downloads = active_download_tabs(shared);
    let now = Instant::now();
    let to_close: Vec<u64> = {
        let Ok(mut core) = shared.core.lock() else {
            return;
        };
        if !core.connected {
            return;
        }
        let active = core.active_tab_id.clone();
        let mut to_close = Vec::new();
        let tabs = core.tabs.clone();
        for tab in &tabs {
            if core.suspended.contains(&tab.id) {
                continue;
            }
            let protected = active.as_deref() == Some(tab.id.as_str())
                || downloads.contains(&tab.id)
                || policy.whitelists(&tab.url);
            if protected {
                core.last_active.insert(tab.id.clone(), now);
                continue;
            }
            let last = match core.last_active.get(&tab.id).copied() {
                Some(last) => last,
                None => {
                    core.last_active.insert(tab.id.clone(), now);
                    continue;
                }
            };
            if now.duration_since(last).as_millis() >= u128::from(policy.idle_ms) {
                core.suspended.insert(tab.id.clone());
                core.frames.remove(&tab.id);
                if let Some(engine_id) = tab.engine_id {
                    to_close.push(engine_id);
                }
            }
        }
        to_close
    };
    for engine_id in to_close {
        let _ = shared.write_raw(&wire::close_tab_message(engine_id));
    }
}

impl BrowserRuntime {
    /// Update the inactive-tab suspension policy from preferences. `0` turns
    /// suspension off; otherwise inactive tabs idle past `idle_ms` hibernate.
    pub fn set_suspend_policy(
        &self,
        idle_ms: u64,
        whitelist_enabled: bool,
        whitelist: Vec<String>,
    ) {
        let policy = SuspendPolicy {
            idle_ms,
            whitelist_enabled,
            whitelist,
        }
        .sanitize();
        if let Ok(mut guard) = self.shared.suspend_policy.lock() {
            *guard = policy;
        }
    }

    /// Whether a logical tab is currently hibernated (CEF browser closed,
    /// metadata retained; returns a real page on focus/navigate).
    pub fn is_suspended(&self, tab_id: &str) -> bool {
        self.shared
            .core
            .lock()
            .map(|core| core.suspended.contains(tab_id))
            .unwrap_or(false)
    }

    /// Recreate the engine browser for a suspended tab before an action that
    /// needs a real page (focus/navigate/history).
    pub(super) fn ensure_resumed(&self, tab_id: &str) -> Result<u64, BrowserError> {
        let (engine_id, message) = {
            let mut core = self
                .shared
                .core
                .lock()
                .map_err(|_| BrowserError::internal("browser runtime lock poisoned"))?;
            if !core.connected {
                let message = core
                    .error
                    .clone()
                    .unwrap_or_else(|| "browser engine is not connected".into());
                return Err(BrowserError::unavailable(message));
            }
            let engine_id = core
                .find(tab_id)
                .and_then(|tab| tab.engine_id)
                .ok_or_else(|| {
                    BrowserError::not_found(format!("browser tab not found: {tab_id}"))
                })?;
            if !core.suspended.contains(tab_id) {
                return Ok(engine_id);
            }
            let tab = core.find(tab_id).cloned().ok_or_else(|| {
                BrowserError::not_found(format!("browser tab not found: {tab_id}"))
            })?;
            core.suspended.remove(tab_id);
            core.last_active.insert(tab_id.to_string(), Instant::now());
            let message = wire::open_tab_message(
                engine_id,
                &tab.url,
                tab.width_pt,
                tab.height_pt,
                tab.scale,
                false,
            );
            (engine_id, message)
        };
        if let Err(error) = self.shared.send_host(&message) {
            if let Ok(mut core) = self.shared.core.lock() {
                core.suspended.insert(tab_id.to_string());
            }
            return Err(error);
        }
        Ok(engine_id)
    }
}
