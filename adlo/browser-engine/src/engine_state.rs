//! Pure tab lifecycle/session state for the engine (no CEF dependency).
//!
//! Mirrors the command handling shape of OpenCode `apps/browser-engine` for the
//! host loop slice: `HostMsg` tab commands update a tab table and emit
//! `EngineMsg::TabUpdate` / `TabClosed` replies. The CEF-backed renderer will
//! consume the same state.
#![allow(dead_code)] // dead-code-allow: line-protocol handlers exercised by tests and CEF session

use std::collections::BTreeMap;
use std::path::Path;

use crate::browser_data::{BrowserData, CdpCallEntry, CdpEventEntry, CdpLedger};
use crate::extensions::ExtensionRegistry;
use crate::protocol::{base64_encode, encode_line};
use crate::server::{EngineInfo, ready_message};
use crate::wire::{CursorKind, EngineMsg, HostMsg, TabSnapshot};

#[derive(Clone, Debug, PartialEq)]
pub struct TabModel {
    pub tab_id: u64,
    pub url: String,
    pub title: String,
    pub width_pt: f32,
    pub height_pt: f32,
    pub scale: f32,
    pub focused: bool,
    pub zoom: f64,
    pub agent_driven: bool,
    pub loading: bool,
    pub muted: bool,
    pub can_go_back: bool,
    pub can_go_forward: bool,
    pub favicon_urls: Vec<String>,
}

/// Tab-scoped events emitted by the CEF render/load/display/lifespan callbacks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TabEvent {
    Loading(bool),
    Title(String),
    Address(String),
    FaviconUrls(Vec<String>),
    History {
        can_go_back: bool,
        can_go_forward: bool,
    },
    Closed,
}

/// Coarse scheme/host origin used to drop stale favicon URLs on cross-origin navigation.
fn coarse_origin(url: &str) -> String {
    let lower = url.trim().to_ascii_lowercase();
    let Some((scheme, rest)) = lower.split_once("://") else {
        return lower;
    };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    format!("{scheme}://{authority}")
}

impl TabModel {
    fn snapshot(&self) -> TabSnapshot {
        TabSnapshot {
            tab_id: self.tab_id,
            url: self.url.clone(),
            title: self.title.clone(),
            loading: self.loading,
            can_go_back: self.can_go_back,
            can_go_forward: self.can_go_forward,
            zoom: self.zoom,
            cursor: CursorKind::Default,
            load_error: None,
            favicon: None,
            favicon_urls: self.favicon_urls.clone(),
            context: Default::default(),
            preview: None,
            agent_driven: self.agent_driven,
            document: 1,
            audible: false,
            playback: Default::default(),
            muted: self.muted,
        }
    }
}

#[derive(Debug, Default)]
pub struct EngineState {
    pub tabs: BTreeMap<u64, TabModel>,
    pub extensions: ExtensionRegistry,
    pub hello_received: bool,
    pub data: BrowserData,
    pub cdp: CdpLedger,
}

impl EngineState {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_profile_root(&mut self, profile_root: &Path) {
        self.data.set_root(profile_root.join("browser"));
    }

    /// Handle one decoded wire message; returns outbound newline-JSON lines.
    pub fn handle(&mut self, msg: HostMsg, info: EngineInfo) -> Vec<String> {
        let mut out = Vec::new();
        match msg {
            HostMsg::Hello {
                software_frames, ..
            } => {
                self.hello_received = true;
                push_msg(&mut out, &ready_message(info, software_frames));
            }
            HostMsg::OpenTab {
                tab_id,
                url,
                width_pt,
                height_pt,
                scale,
                focused,
                agent_driven,
                ..
            } => {
                if self.tabs.contains_key(&tab_id) {
                    self.cdp.clear_tab(tab_id);
                }
                let tab = TabModel {
                    tab_id,
                    url,
                    title: String::new(),
                    width_pt,
                    height_pt,
                    scale,
                    focused,
                    zoom: 1.0,
                    agent_driven,
                    loading: false,
                    muted: false,
                    can_go_back: false,
                    can_go_forward: false,
                    favicon_urls: Vec::new(),
                };
                push_msg(
                    &mut out,
                    &EngineMsg::TabUpdate {
                        tab: tab.snapshot(),
                    },
                );
                self.tabs.insert(tab_id, tab);
            }
            HostMsg::FocusTab { tab_id, focused } => {
                if let Some(tab) = self.tabs.get_mut(&tab_id) {
                    tab.focused = focused;
                }
            }
            HostMsg::Navigate { tab_id, url } => {
                if let Some(tab) = self.tabs.get_mut(&tab_id) {
                    if coarse_origin(&tab.url) != coarse_origin(&url) {
                        tab.favicon_urls.clear();
                    }
                    tab.url = url;
                    push_msg(
                        &mut out,
                        &EngineMsg::TabUpdate {
                            tab: tab.snapshot(),
                        },
                    );
                }
            }
            HostMsg::Resize {
                tab_id,
                width_pt,
                height_pt,
                scale,
            } => {
                if let Some(tab) = self.tabs.get_mut(&tab_id) {
                    tab.width_pt = width_pt;
                    tab.height_pt = height_pt;
                    tab.scale = scale;
                    push_msg(
                        &mut out,
                        &EngineMsg::TabUpdate {
                            tab: tab.snapshot(),
                        },
                    );
                }
            }
            HostMsg::CloseTab { tab_id } => {
                self.cdp.clear_tab(tab_id);
                if self.tabs.remove(&tab_id).is_some() {
                    push_msg(&mut out, &EngineMsg::TabClosed { tab_id });
                }
            }
            HostMsg::ClickExtension { ext_id } => {
                if let Some(manifest) = self.extensions.get(&ext_id)
                    && let Some(action) = manifest.action.clone()
                {
                    let popup = action.popup.clone();
                    push_msg(&mut out, &EngineMsg::ExtensionAction { action });
                    if let Some(url) = popup {
                        push_msg(
                            &mut out,
                            &EngineMsg::ExtensionPopupRequested { ext_id, url },
                        );
                    }
                }
            }
            HostMsg::UninstallExtension { ext_id } => {
                let ok = self.extensions.unregister(&ext_id);
                push_msg(
                    &mut out,
                    &EngineMsg::ExtensionUninstalled {
                        ext_id,
                        ok,
                        error: (!ok).then(|| "not installed".to_string()),
                    },
                );
            }
            HostMsg::ReloadExtension { ext_id } => {
                let ok = self.extensions.get(&ext_id).is_some();
                push_msg(
                    &mut out,
                    &EngineMsg::ExtensionReloaded {
                        ext_id,
                        ok,
                        error: (!ok).then(|| "not installed".to_string()),
                    },
                );
            }
            HostMsg::ExtensionMetrics { request_id } => {
                push_msg(
                    &mut out,
                    &EngineMsg::ExtensionMetrics {
                        request_id,
                        metrics: crate::extensions::ShimMetrics::default(),
                    },
                );
            }
            HostMsg::ListBookmarks { request_id } => {
                push_msg(
                    &mut out,
                    &EngineMsg::BookmarksState {
                        request_id: Some(request_id),
                        bookmarks: self.data.bookmarks.clone(),
                    },
                );
            }
            HostMsg::AddBookmark {
                request_id,
                url,
                title,
            } => {
                let bookmarks = self.data.add_bookmark(&url, &title);
                push_msg(
                    &mut out,
                    &EngineMsg::BookmarksState {
                        request_id: Some(request_id),
                        bookmarks,
                    },
                );
            }
            HostMsg::RemoveBookmark { request_id, id } => {
                let bookmarks = self.data.remove_bookmark(id);
                push_msg(
                    &mut out,
                    &EngineMsg::BookmarksState {
                        request_id: Some(request_id),
                        bookmarks,
                    },
                );
            }
            HostMsg::ListHistory { request_id, limit } => {
                push_msg(
                    &mut out,
                    &EngineMsg::HistoryState {
                        request_id: Some(request_id),
                        entries: self.data.history_recent(limit),
                    },
                );
            }
            HostMsg::ClearHistory { request_id } => {
                self.data.clear_history();
                push_msg(
                    &mut out,
                    &EngineMsg::HistoryState {
                        request_id: Some(request_id),
                        entries: Vec::new(),
                    },
                );
            }
            HostMsg::ListSiteRules { request_id } => {
                push_msg(
                    &mut out,
                    &EngineMsg::SiteRulesState {
                        request_id: Some(request_id),
                        entries: self.data.site_permissions.clone(),
                    },
                );
            }
            HostMsg::SetSiteRule { request_id, entry } => {
                let entries = self.data.set_site_rule(entry);
                push_msg(
                    &mut out,
                    &EngineMsg::SiteRulesState {
                        request_id: Some(request_id),
                        entries,
                    },
                );
            }
            HostMsg::RemoveSiteRule {
                request_id,
                origin,
                kind,
            } => {
                let entries = self.data.remove_site_rule(&origin, kind);
                push_msg(
                    &mut out,
                    &EngineMsg::SiteRulesState {
                        request_id: Some(request_id),
                        entries,
                    },
                );
            }
            HostMsg::SyncSitePermissions { entries } => {
                let entries = self.data.sync_site_permissions(entries);
                push_msg(
                    &mut out,
                    &EngineMsg::SiteRulesState {
                        request_id: None,
                        entries,
                    },
                );
            }
            HostMsg::ResetPermission { origin, kind } => {
                let entries = self.data.remove_site_rule(&origin, kind);
                push_msg(
                    &mut out,
                    &EngineMsg::SiteRulesState {
                        request_id: None,
                        entries,
                    },
                );
            }
            HostMsg::CdpCall {
                tab_id,
                request_id,
                method,
                session_id,
                ..
            } => {
                self.cdp.begin(CdpCallEntry {
                    tab_id,
                    request_id,
                    method,
                    session_id,
                    typed: false,
                    frame_id: None,
                });
            }
            HostMsg::TypedCdpCall {
                tab_id,
                request_id,
                method,
                session_id,
                frame_id,
                ..
            } => {
                self.cdp.begin(CdpCallEntry {
                    tab_id,
                    request_id,
                    method,
                    session_id,
                    typed: true,
                    frame_id,
                });
            }
            HostMsg::CdpLedger { request_id } => {
                push_msg(
                    &mut out,
                    &EngineMsg::CdpLedgerState {
                        request_id: Some(request_id),
                        pending: self.cdp.pending(),
                        recent_events: self.cdp.recent_events(),
                    },
                );
            }
            HostMsg::ListExtensions { request_id } => {
                push_msg(
                    &mut out,
                    &EngineMsg::ExtensionsState {
                        request_id: Some(request_id),
                        extensions: self.extensions.actions(),
                    },
                );
            }
            HostMsg::SetAudioMuted { tab_id, muted } => {
                if let Some(tab) = self.tabs.get_mut(&tab_id) {
                    tab.muted = muted;
                    push_msg(
                        &mut out,
                        &EngineMsg::TabUpdate {
                            tab: tab.snapshot(),
                        },
                    );
                }
            }
            HostMsg::SetZoom { tab_id, factor } => {
                if let Some(tab) = self.tabs.get_mut(&tab_id) {
                    tab.zoom = factor;
                    push_msg(
                        &mut out,
                        &EngineMsg::TabUpdate {
                            tab: tab.snapshot(),
                        },
                    );
                }
            }
            _ => {}
        }
        out
    }

    /// Handle one raw JSON line (used by the socket server).
    pub fn handle_line(&mut self, line: &str, info: EngineInfo) -> Result<Vec<String>, String> {
        let msg = HostMsg::from_json_str(line).map_err(|e| e.to_string())?;
        Ok(self.handle(msg, info))
    }

    /// Verify a CRX3 archive with the production verifier and register its manifest.
    pub fn load_verified_extension(
        &mut self,
        crx_bytes: &[u8],
        manifest: crate::extensions::ExtensionManifest,
    ) -> Result<String, String> {
        crate::extensions::verify_and_register_extension(&mut self.extensions, crx_bytes, manifest)
    }

    /// Verify a CRX3 archive, unpack it under `extension_root/<id>`, parse its
    /// Chrome manifest and register it. Returns the trusted extension id.
    pub fn install_extension_crx(
        &mut self,
        crx_bytes: &[u8],
        extension_root: &std::path::Path,
    ) -> Result<String, String> {
        let id = crate::extensions::verify_crx3_production(crx_bytes)?;
        if self.extensions.get(&id).is_some() {
            return Err(format!("extension already registered: {id}"));
        }
        let manifest_json = crate::extensions::crx_manifest_bytes(crx_bytes)?;
        let manifest = crate::extensions::manifest_from_chrome_json(&id, &manifest_json)?;
        let public_key = crate::extensions::crx3_public_key(crx_bytes)?;
        let dest = extension_root.join(&id);
        if dest.exists() {
            std::fs::remove_dir_all(&dest)
                .map_err(|e| format!("remove existing extension dir: {e}"))?;
        }
        if let Err(error) = crate::extensions::unpack_crx_payload(crx_bytes, &dest) {
            let _ = std::fs::remove_dir_all(&dest);
            return Err(error);
        }
        if let Err(error) =
            crate::extensions::ensure_manifest_key(&dest.join("manifest.json"), &public_key)
        {
            let _ = std::fs::remove_dir_all(&dest);
            return Err(error);
        }
        if !self.extensions.register(manifest) {
            let _ = std::fs::remove_dir_all(&dest);
            return Err("extension manifest rejected".into());
        }
        Ok(id)
    }

    /// Re-verify a persisted CRX for an installed extension, unpack it into a
    /// staging directory, swap it into place and replace the registry manifest.
    pub fn reload_extension_crx(
        &mut self,
        ext_id: &str,
        crx_bytes: &[u8],
        extension_root: &std::path::Path,
    ) -> Result<(), String> {
        if self.extensions.get(ext_id).is_none() {
            return Err(format!("extension not installed: {ext_id}"));
        }
        let derived = crate::extensions::verify_crx3_production(crx_bytes)?;
        if derived != ext_id {
            return Err("CRX extension id does not match reloaded extension".into());
        }
        let manifest_json = crate::extensions::crx_manifest_bytes(crx_bytes)?;
        let manifest = crate::extensions::manifest_from_chrome_json(&derived, &manifest_json)?;
        crate::extensions::validate_permissions(&manifest.permissions)?;
        let public_key = crate::extensions::crx3_public_key(crx_bytes)?;
        let staging = extension_root.join(format!("{ext_id}.staging"));
        if staging.exists() {
            let _ = std::fs::remove_dir_all(&staging);
        }
        if let Err(error) = crate::extensions::unpack_crx_payload(crx_bytes, &staging) {
            let _ = std::fs::remove_dir_all(&staging);
            return Err(error);
        }
        if let Err(error) =
            crate::extensions::ensure_manifest_key(&staging.join("manifest.json"), &public_key)
        {
            let _ = std::fs::remove_dir_all(&staging);
            return Err(error);
        }
        let target = extension_root.join(ext_id);
        let backup = extension_root.join(format!("{ext_id}.old"));
        if backup.exists() {
            let _ = std::fs::remove_dir_all(&backup);
        }
        let had_target = target.exists();
        if had_target && let Err(error) = std::fs::rename(&target, &backup) {
            let _ = std::fs::remove_dir_all(&staging);
            return Err(format!("backup existing extension dir: {error}"));
        }
        if let Err(error) = std::fs::rename(&staging, &target) {
            if had_target {
                let _ = std::fs::rename(&backup, &target);
            }
            let _ = std::fs::remove_dir_all(&staging);
            return Err(format!("swap reloaded extension dir: {error}"));
        }
        if !self.extensions.replace(manifest) {
            let _ = std::fs::remove_dir_all(&target);
            if had_target {
                let _ = std::fs::rename(&backup, &target);
            }
            return Err("reloaded extension manifest rejected".into());
        }
        if had_target {
            let _ = std::fs::remove_dir_all(&backup);
        }
        Ok(())
    }

    /// Complete a pending CDP call and emit its wire response.
    pub fn apply_cdp_result(
        &mut self,
        tab_id: u64,
        request_id: u64,
        ok: bool,
        result: serde_json::Value,
    ) -> Vec<String> {
        self.cdp.complete(tab_id, request_id);
        let mut out = Vec::new();
        push_msg(
            &mut out,
            &EngineMsg::CdpResponse {
                tab_id,
                request_id,
                ok,
                result,
            },
        );
        out
    }

    /// Record a CDP event in the ledger and emit it to the host.
    pub fn apply_cdp_event(
        &mut self,
        tab_id: u64,
        method: String,
        params: serde_json::Value,
        session_id: Option<String>,
    ) -> Vec<String> {
        self.cdp.record_event(CdpEventEntry {
            tab_id,
            method: method.clone(),
            session_id: session_id.clone(),
        });
        let mut out = Vec::new();
        push_msg(
            &mut out,
            &EngineMsg::CdpEvent {
                tab_id,
                method,
                params,
                session_id,
            },
        );
        out
    }

    /// Apply a tab-scoped CEF callback event and return outbound wire lines.
    pub fn apply_tab_event(&mut self, tab_id: u64, event: TabEvent) -> Vec<String> {
        let mut out = Vec::new();
        match event {
            TabEvent::Loading(loading) => {
                if let Some(tab) = self.tabs.get_mut(&tab_id)
                    && tab.loading != loading
                {
                    tab.loading = loading;
                    push_msg(
                        &mut out,
                        &EngineMsg::TabUpdate {
                            tab: tab.snapshot(),
                        },
                    );
                }
            }
            TabEvent::Title(title) => {
                let mut history_update = None;
                if let Some(tab) = self.tabs.get_mut(&tab_id)
                    && tab.title != title
                {
                    tab.title = title;
                    history_update = Some((tab.url.clone(), tab.title.clone()));
                    push_msg(
                        &mut out,
                        &EngineMsg::TabUpdate {
                            tab: tab.snapshot(),
                        },
                    );
                }
                if let Some((url, title)) = history_update {
                    self.data.update_latest_title(&url, &title);
                }
            }
            TabEvent::Address(url) => {
                let mut navigated = false;
                if let Some(tab) = self.tabs.get_mut(&tab_id)
                    && tab.url != url
                {
                    if coarse_origin(&tab.url) != coarse_origin(&url) {
                        tab.favicon_urls.clear();
                    }
                    tab.url = url.clone();
                    tab.title.clear();
                    navigated = true;
                    push_msg(
                        &mut out,
                        &EngineMsg::TabUpdate {
                            tab: tab.snapshot(),
                        },
                    );
                }
                if navigated {
                    self.data.record_visit(&url, "");
                }
            }
            TabEvent::FaviconUrls(urls) => {
                if let Some(tab) = self.tabs.get_mut(&tab_id)
                    && tab.favicon_urls != urls
                {
                    tab.favicon_urls = urls;
                    push_msg(
                        &mut out,
                        &EngineMsg::TabUpdate {
                            tab: tab.snapshot(),
                        },
                    );
                }
            }
            TabEvent::History {
                can_go_back,
                can_go_forward,
            } => {
                if let Some(tab) = self.tabs.get_mut(&tab_id)
                    && (tab.can_go_back != can_go_back || tab.can_go_forward != can_go_forward)
                {
                    tab.can_go_back = can_go_back;
                    tab.can_go_forward = can_go_forward;
                    push_msg(
                        &mut out,
                        &EngineMsg::TabUpdate {
                            tab: tab.snapshot(),
                        },
                    );
                }
            }
            TabEvent::Closed => {
                self.cdp.clear_tab(tab_id);
                if self.tabs.remove(&tab_id).is_some() {
                    push_msg(&mut out, &EngineMsg::TabClosed { tab_id });
                }
            }
        }
        out
    }
}

/// Build one `EngineMsg::CpuFrame` wire line from a BGRA paint buffer.
pub fn cpu_frame_line(
    tab_id: u64,
    frame_id: u64,
    width: u32,
    height: u32,
    bgra: &[u8],
) -> Option<String> {
    let expected = (width as usize)
        .checked_mul(height as usize)
        .and_then(|n| n.checked_mul(4))?;
    if bgra.len() != expected {
        return None;
    }
    encode_line(&EngineMsg::CpuFrame {
        tab_id,
        frame_id,
        width,
        height,
        bgra_b64: base64_encode(bgra),
        downscaled: false,
    })
    .ok()
}

fn push_msg(out: &mut Vec<String>, msg: &EngineMsg) {
    if let Ok(line) = encode_line(msg) {
        out.push(line);
    }
}

#[cfg(test)]
mod tests;
