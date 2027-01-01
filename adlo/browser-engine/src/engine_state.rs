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
}

/// Tab-scoped events emitted by the CEF render/load/display/lifespan callbacks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TabEvent {
    Loading(bool),
    Title(String),
    Address(String),
    History {
        can_go_back: bool,
        can_go_forward: bool,
    },
    Closed,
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
mod tests {
    use super::*;

    fn info() -> EngineInfo {
        EngineInfo {
            chromium_major: 158,
            pid: 42,
        }
    }

    fn decode(line: &str) -> serde_json::Value {
        serde_json::from_str(line.trim()).unwrap()
    }

    #[test]
    fn open_navigate_resize_close_emit_tab_lifecycle_messages() {
        let mut state = EngineState::new();
        let lines = state
            .handle_line(
                r#"{"type":"open_tab","tab_id":7,"url":"https://a.test","width_pt":800,"height_pt":600,"scale":1.0,"focused":true}"#,
                info(),
            )
            .unwrap();
        assert_eq!(lines.len(), 1);
        assert_eq!(decode(&lines[0])["type"], "tab_update");
        assert_eq!(decode(&lines[0])["tab"]["url"], "https://a.test");
        assert_eq!(state.tabs.len(), 1);

        let lines = state
            .handle_line(
                r#"{"type":"navigate","tab_id":7,"url":"https://b.test"}"#,
                info(),
            )
            .unwrap();
        assert_eq!(decode(&lines[0])["tab"]["url"], "https://b.test");

        let lines = state
            .handle_line(
                r#"{"type":"resize","tab_id":7,"width_pt":1024,"height_pt":768,"scale":1.5}"#,
                info(),
            )
            .unwrap();
        assert_eq!(lines.len(), 1);
        assert_eq!(state.tabs[&7].width_pt, 1024.0);

        let lines = state
            .handle_line(r#"{"type":"close_tab","tab_id":7}"#, info())
            .unwrap();
        assert_eq!(decode(&lines[0])["type"], "tab_closed");
        assert_eq!(decode(&lines[0])["tab_id"], 7);
        assert!(state.tabs.is_empty());
    }

    #[test]
    fn set_audio_muted_updates_tab_snapshot() {
        let mut state = EngineState::new();
        let _ = state
            .handle_line(
                r#"{"type":"open_tab","tab_id":2,"url":"https://a.test","width_pt":800,"height_pt":600,"scale":1.0,"focused":true}"#,
                info(),
            )
            .unwrap();
        let lines = state
            .handle_line(
                r#"{"type":"set_audio_muted","tab_id":2,"muted":true}"#,
                info(),
            )
            .unwrap();
        assert_eq!(decode(&lines[0])["type"], "tab_update");
        assert_eq!(decode(&lines[0])["tab"]["muted"], true);
        let lines = state
            .handle_line(
                r#"{"type":"set_audio_muted","tab_id":99,"muted":true}"#,
                info(),
            )
            .unwrap();
        assert!(lines.is_empty());
    }

    #[test]
    fn apply_tab_event_updates_title_address_and_history_snapshot() {
        let mut state = EngineState::new();
        let _ = state
            .handle_line(
                r#"{"type":"open_tab","tab_id":4,"url":"https://a.test","width_pt":800,"height_pt":600,"scale":1.0,"focused":true}"#,
                info(),
            )
            .unwrap();
        let lines = state.apply_tab_event(4, TabEvent::Title("Page A".into()));
        assert_eq!(decode(&lines[0])["tab"]["title"], "Page A");
        assert!(
            state
                .apply_tab_event(4, TabEvent::Title("Page A".into()))
                .is_empty()
        );
        let lines = state.apply_tab_event(4, TabEvent::Address("https://b.test/".into()));
        assert_eq!(decode(&lines[0])["tab"]["url"], "https://b.test/");
        let lines = state.apply_tab_event(
            4,
            TabEvent::History {
                can_go_back: true,
                can_go_forward: false,
            },
        );
        assert_eq!(decode(&lines[0])["tab"]["can_go_back"], true);
        assert!(state.tabs[&4].can_go_back);
        assert!(
            state
                .apply_tab_event(
                    4,
                    TabEvent::History {
                        can_go_back: true,
                        can_go_forward: false
                    }
                )
                .is_empty()
        );
        assert!(
            state
                .apply_tab_event(99, TabEvent::Title("missing".into()))
                .is_empty()
        );
    }

    #[test]
    fn address_records_empty_title_and_ignores_unknown_tabs() {
        let root =
            std::env::temp_dir().join(format!("adlo-address-history-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let mut state = EngineState::new();
        state.set_profile_root(&root);
        let _ = state
            .handle_line(
                r#"{"type":"open_tab","tab_id":7,"url":"https://a.test/","width_pt":800,"height_pt":600,"scale":1.0,"focused":true}"#,
                info(),
            )
            .unwrap();
        state.apply_tab_event(7, TabEvent::Title("Page A".into()));
        state.apply_tab_event(7, TabEvent::Address("https://b.test/".into()));
        assert_eq!(state.tabs[&7].title, "");
        assert_eq!(state.data.history.last().unwrap().url, "https://b.test/");
        assert_eq!(state.data.history.last().unwrap().title, "");
        let count = state.data.history.len();
        state.apply_tab_event(99, TabEvent::Address("https://ghost.test/".into()));
        assert_eq!(state.data.history.len(), count);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn browser_data_and_cdp_ledger_wire_commands_roundtrip() {
        let root = std::env::temp_dir().join(format!("adlo-engine-data-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let mut state = EngineState::new();
        state.set_profile_root(&root);

        let lines = state
            .handle_line(
                r#"{"type":"add_bookmark","request_id":1,"url":"https://a.test/","title":"A"}"#,
                info(),
            )
            .unwrap();
        let value = decode(&lines[0]);
        assert_eq!(value["type"], "bookmarks_state");
        assert_eq!(value["request_id"], 1);
        assert_eq!(value["bookmarks"][0]["url"], "https://a.test/");
        let lines = state
            .handle_line(r#"{"type":"list_bookmarks","request_id":2}"#, info())
            .unwrap();
        assert_eq!(decode(&lines[0])["bookmarks"].as_array().unwrap().len(), 1);
        let lines = state
            .handle_line(
                r#"{"type":"remove_bookmark","request_id":3,"id":1}"#,
                info(),
            )
            .unwrap();
        assert_eq!(decode(&lines[0])["bookmarks"].as_array().unwrap().len(), 0);

        let _ = state
            .handle_line(
                r#"{"type":"open_tab","tab_id":1,"url":"https://start.test/","width_pt":800,"height_pt":600,"scale":1.0,"focused":true}"#,
                info(),
            )
            .unwrap();
        state.apply_tab_event(1, TabEvent::Address("https://a.test/".into()));
        state.apply_tab_event(1, TabEvent::Title("Page A".into()));
        let lines = state
            .handle_line(
                r#"{"type":"list_history","request_id":4,"limit":5}"#,
                info(),
            )
            .unwrap();
        let value = decode(&lines[0]);
        assert_eq!(value["type"], "history_state");
        assert_eq!(value["entries"][0]["url"], "https://a.test/");
        assert_eq!(value["entries"][0]["title"], "Page A");
        let lines = state
            .handle_line(r#"{"type":"clear_history","request_id":5}"#, info())
            .unwrap();
        assert_eq!(decode(&lines[0])["entries"].as_array().unwrap().len(), 0);

        let lines = state
            .handle_line(
                r#"{"type":"set_site_rule","request_id":6,"entry":{"origin":"https://a.test","kind":"location","allow":true}}"#,
                info(),
            )
            .unwrap();
        let value = decode(&lines[0]);
        assert_eq!(value["type"], "site_rules_state");
        assert_eq!(value["entries"][0]["origin"], "https://a.test");
        assert_eq!(value["entries"][0]["kind"], "location");
        let lines = state
            .handle_line(r#"{"type":"list_site_rules","request_id":7}"#, info())
            .unwrap();
        assert_eq!(decode(&lines[0])["entries"].as_array().unwrap().len(), 1);
        let lines = state
            .handle_line(
                r#"{"type":"remove_site_rule","request_id":8,"origin":"https://a.test","kind":"location"}"#,
                info(),
            )
            .unwrap();
        assert_eq!(decode(&lines[0])["entries"].as_array().unwrap().len(), 0);
        let lines = state
            .handle_line(
                r#"{"type":"sync_site_permissions","entries":[{"origin":"https://b.test","kind":"notifications","allow":false}]}"#,
                info(),
            )
            .unwrap();
        let value = decode(&lines[0]);
        assert_eq!(value["type"], "site_rules_state");
        assert!(value["request_id"].is_null());
        assert_eq!(value["entries"][0]["origin"], "https://b.test");
        let lines = state
            .handle_line(
                r#"{"type":"reset_permission","origin":"https://b.test","kind":"notifications"}"#,
                info(),
            )
            .unwrap();
        assert_eq!(decode(&lines[0])["entries"].as_array().unwrap().len(), 0);

        let _ = state
            .handle_line(
                r#"{"type":"cdp_call","tab_id":1,"request_id":11,"method":"Page.navigate","params":{},"session_id":null}"#,
                info(),
            )
            .unwrap();
        let _ = state
            .handle_line(
                r#"{"type":"typed_cdp_call","tab_id":1,"request_id":12,"method":"Runtime.evaluate","params":{},"session_id":"s1","frame_id":"f1"}"#,
                info(),
            )
            .unwrap();
        let lines = state
            .handle_line(r#"{"type":"cdp_ledger","request_id":9}"#, info())
            .unwrap();
        let value = decode(&lines[0]);
        assert_eq!(value["type"], "cdp_ledger_state");
        assert_eq!(value["pending"].as_array().unwrap().len(), 2);
        assert_eq!(value["pending"][1]["typed"], true);
        let _ = state
            .handle_line(
                r#"{"type":"open_tab","tab_id":1,"url":"https://reopen.test/","width_pt":1024,"height_pt":768,"scale":1.5,"focused":true}"#,
                info(),
            )
            .unwrap();
        let lines = state
            .handle_line(r#"{"type":"cdp_ledger","request_id":10}"#, info())
            .unwrap();
        assert_eq!(decode(&lines[0])["pending"].as_array().unwrap().len(), 0);
        let _ = state
            .handle_line(r#"{"type":"close_tab","tab_id":1}"#, info())
            .unwrap();
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn cdp_results_and_events_update_ledger_and_emit_wire_lines() {
        let mut state = EngineState::new();
        let _ = state
            .handle_line(
                r#"{"type":"typed_cdp_call","tab_id":3,"request_id":8,"method":"Runtime.evaluate","params":{},"session_id":null,"frame_id":null}"#,
                info(),
            )
            .unwrap();
        assert_eq!(state.cdp.pending_count(), 1);
        let lines = state.apply_cdp_result(3, 8, true, serde_json::json!({"result":{"value":2}}));
        let value = decode(&lines[0]);
        assert_eq!(value["type"], "cdp_response");
        assert_eq!(value["tab_id"], 3);
        assert_eq!(value["request_id"], 8);
        assert_eq!(value["ok"], true);
        assert_eq!(value["result"]["result"]["value"], 2);
        assert_eq!(state.cdp.pending_count(), 0);
        let lines = state.apply_cdp_event(
            3,
            "Runtime.consoleAPICalled".into(),
            serde_json::json!({"type":"log"}),
            None,
        );
        let value = decode(&lines[0]);
        assert_eq!(value["type"], "cdp_event");
        assert_eq!(value["method"], "Runtime.consoleAPICalled");
        assert_eq!(value["params"]["type"], "log");
        assert_eq!(state.cdp.event_count(), 1);
    }

    #[test]
    fn load_verified_extension_rejects_invalid_crx_without_registering() {
        let mut state = EngineState::new();
        let manifest = crate::extensions::ExtensionManifest {
            id: "abcdefghijklmnopabcdefghijklmnop".into(),
            name: "Bad".into(),
            version: "1.0.0".into(),
            permissions: vec![],
            action: None,
        };
        assert!(
            state
                .load_verified_extension(b"not-a-crx", manifest)
                .is_err()
        );
        assert!(state.extensions.is_empty());
    }

    fn zip_with_manifest(version: &str) -> Vec<u8> {
        zip_with_permissions(version, r#"["tabs","storage"]"#)
    }

    fn zip_with_permissions(version: &str, permissions: &str) -> Vec<u8> {
        use std::io::Write;
        let cursor = std::io::Cursor::new(Vec::new());
        let mut writer = zip::ZipWriter::new(cursor);
        let options = zip::write::SimpleFileOptions::default();
        writer.start_file("manifest.json", options).unwrap();
        writer
            .write_all(
                format!(
                    r#"{{"manifest_version":3,"name":"Demo Ext","version":"{version}","permissions":{permissions},"action":{{"default_title":"Demo","default_popup":"popup.html","default_icon":{{"16":"icon16.png"}}}}}}"#
                )
                .as_bytes(),
            )
            .unwrap();
        writer.start_file("popup.html", options).unwrap();
        writer
            .write_all(b"<html><body>popup</body></html>")
            .unwrap();
        writer.finish().unwrap().into_inner()
    }

    fn signed_crx_with_permissions(version: &str, permissions: &str) -> (Vec<u8>, String) {
        signed_crx_inner(version, permissions)
    }

    fn signed_crx_with_version(version: &str) -> (Vec<u8>, String) {
        signed_crx_with_permissions(version, r#"["tabs","storage"]"#)
    }

    fn signed_crx_inner(version: &str, permissions: &str) -> (Vec<u8>, String) {
        use p256::ecdsa::signature::Signer;
        use p256::ecdsa::{SigningKey, VerifyingKey};
        use p256::pkcs8::EncodePublicKey;
        use sha2::{Digest, Sha256};
        let signing = SigningKey::from_slice(&[11u8; 32]).unwrap();
        let verifying = VerifyingKey::from(&signing);
        let public_key_der = verifying.to_public_key_der().unwrap().as_bytes().to_vec();
        let digest = Sha256::digest(&public_key_der);
        let crx_id = &digest[..16];
        let archive = zip_with_permissions(version, permissions);
        let signed_header_data = {
            let mut out = vec![(1u8 << 3) | 2, crx_id.len() as u8];
            out.extend_from_slice(crx_id);
            out
        };
        let mut message = Vec::from(*b"CRX3 SignedData\0");
        message.extend_from_slice(&(signed_header_data.len() as u32).to_le_bytes());
        message.extend_from_slice(&signed_header_data);
        message.extend_from_slice(&archive);
        let sig: p256::ecdsa::DerSignature = signing.sign(&message);
        let mut proof = vec![(1u8 << 3) | 2, public_key_der.len() as u8];
        proof.extend_from_slice(&public_key_der);
        proof.extend_from_slice(&[(2u8 << 3) | 2, sig.as_bytes().len() as u8]);
        proof.extend_from_slice(sig.as_bytes());
        let mut header = vec![(3u8 << 3) | 2];
        let mut len = proof.len();
        loop {
            let mut byte = (len & 0x7f) as u8;
            len >>= 7;
            if len > 0 {
                byte |= 0x80;
            }
            header.push(byte);
            if len == 0 {
                break;
            }
        }
        header.extend_from_slice(&proof);
        header.extend_from_slice(&[0x82, 0xf1, 0x04, signed_header_data.len() as u8]);
        header.extend_from_slice(&signed_header_data);
        let mut crx = Vec::from(*b"Cr24");
        crx.extend_from_slice(&3u32.to_le_bytes());
        crx.extend_from_slice(&(header.len() as u32).to_le_bytes());
        crx.extend_from_slice(&header);
        crx.extend_from_slice(&archive);
        let id = crate::extensions::extension_id_from_public_key(&public_key_der);
        (crx, id)
    }

    fn signed_crx_with_payload() -> (Vec<u8>, String) {
        signed_crx_with_version("1.2.3")
    }

    #[test]
    fn reload_extension_crx_reverifies_swaps_files_and_updates_manifest() {
        let root =
            std::env::temp_dir().join(format!("adlo-engine-ext-reload-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let (v1, id) = signed_crx_with_version("1.0.0");
        let (v2, id2) = signed_crx_with_version("1.1.0");
        assert_eq!(id, id2);
        let mut state = EngineState::new();
        assert_eq!(state.install_extension_crx(&v1, &root).unwrap(), id);
        assert_eq!(state.extensions.get(&id).unwrap().version, "1.0.0");
        state.reload_extension_crx(&id, &v2, &root).unwrap();
        assert_eq!(state.extensions.get(&id).unwrap().version, "1.1.0");
        let unpacked: serde_json::Value =
            serde_json::from_slice(&std::fs::read(root.join(&id).join("manifest.json")).unwrap())
                .unwrap();
        assert_eq!(unpacked["version"], "1.1.0");
        assert!(unpacked.get("key").and_then(|v| v.as_str()).is_some());
        assert!(!root.join(format!("{id}.staging")).exists());
        assert!(!root.join(format!("{id}.old")).exists());

        assert!(
            state
                .reload_extension_crx("abcdefghijklmnopabcdefghijklmnop", &v2, &root)
                .is_err()
        );
        assert!(
            state
                .reload_extension_crx(&id, b"not-a-crx", &root)
                .is_err()
        );
        assert_eq!(state.extensions.get(&id).unwrap().version, "1.1.0");
        let (bad_perm, bad_id) = signed_crx_with_permissions("1.2.0", r#"["bogus_permission"]"#);
        assert_eq!(bad_id, id);
        assert!(state.reload_extension_crx(&id, &bad_perm, &root).is_err());
        assert_eq!(state.extensions.get(&id).unwrap().version, "1.1.0");
        let unpacked: serde_json::Value =
            serde_json::from_slice(&std::fs::read(root.join(&id).join("manifest.json")).unwrap())
                .unwrap();
        assert_eq!(unpacked["version"], "1.1.0");
        assert!(!root.join(format!("{id}.staging")).exists());
        assert!(!root.join(format!("{id}.old")).exists());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn install_extension_crx_verifies_unpacks_and_registers() {
        let (crx, expected_id) = signed_crx_with_payload();
        let root =
            std::env::temp_dir().join(format!("adlo-engine-ext-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let mut state = EngineState::new();
        let id = state.install_extension_crx(&crx, &root).unwrap();
        assert_eq!(id, expected_id);
        let manifest = state.extensions.get(&id).unwrap();
        assert_eq!(manifest.name, "Demo Ext");
        assert_eq!(manifest.version, "1.2.3");
        assert_eq!(
            manifest.permissions,
            vec!["tabs".to_string(), "storage".to_string()]
        );
        let action = manifest.action.as_ref().unwrap();
        assert_eq!(action.popup.as_deref(), Some("popup.html"));
        assert_eq!(action.icon.as_deref(), Some("icon16.png"));
        assert!(root.join(&id).join("manifest.json").is_file());
        let unpacked: serde_json::Value =
            serde_json::from_slice(&std::fs::read(root.join(&id).join("manifest.json")).unwrap())
                .unwrap();
        assert!(
            unpacked
                .get("key")
                .and_then(|v| v.as_str())
                .is_some_and(|key| !key.is_empty()),
            "unpacked manifest.json carries the CRX public key"
        );
        assert_eq!(
            std::fs::read_to_string(root.join(&id).join("popup.html")).unwrap(),
            "<html><body>popup</body></html>"
        );
        assert!(state.install_extension_crx(&crx, &root).is_err());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn install_extension_crx_rejects_bad_payload_without_extracting() {
        let (crx, _) = signed_crx_with_payload();
        let header_size = u32::from_le_bytes([crx[8], crx[9], crx[10], crx[11]]) as usize;
        let mut bad = crx[..12 + header_size].to_vec();
        bad.extend_from_slice(b"not-a-zip");
        let root = std::env::temp_dir().join(format!("adlo-engine-ext-bad-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let mut state = EngineState::new();
        assert!(state.install_extension_crx(&bad, &root).is_err());
        assert!(!root.exists());
        assert!(state.extensions.is_empty());
    }

    #[test]
    fn list_extensions_returns_registered_actions() {
        let mut state = EngineState::new();
        let ext_id = "abcdefghijklmnopabcdefghijklmnop";
        let manifest = crate::extensions::ExtensionManifest {
            id: ext_id.into(),
            name: "Ext".into(),
            version: "1.0.0".into(),
            permissions: vec!["tabs".into()],
            action: Some(crate::extensions::ExtensionActionSnapshot {
                ext_id: ext_id.into(),
                name: "Ext".into(),
                version: "1.0.0".into(),
                title: "Ext".into(),
                popup: Some("popup.html".into()),
                options: None,
                icon: None,
                badge_text: String::new(),
                badge_color: None,
                badge_text_color: None,
                enabled: true,
            }),
        };
        assert!(state.extensions.register(manifest));
        let lines = state
            .handle_line(r#"{"type":"list_extensions","request_id":12}"#, info())
            .unwrap();
        let value = decode(&lines[0]);
        assert_eq!(value["type"], "extensions_state");
        assert_eq!(value["request_id"], 12);
        assert_eq!(value["extensions"][0]["ext_id"], ext_id);
        assert_eq!(value["extensions"][0]["popup"], "popup.html");

        let click = format!(r#"{{"type":"click_extension","ext_id":"{ext_id}"}}"#);
        let lines = state.handle_line(&click, info()).unwrap();
        assert_eq!(decode(&lines[0])["type"], "extension_action");
        assert_eq!(decode(&lines[0])["action"]["ext_id"], ext_id);
        assert_eq!(decode(&lines[1])["type"], "extension_popup_requested");
        assert_eq!(decode(&lines[1])["ext_id"], ext_id);
        assert_eq!(decode(&lines[1])["url"], "popup.html");
        let lines = state
            .handle_line(r#"{"type":"click_extension","ext_id":"missing"}"#, info())
            .unwrap();
        assert!(lines.is_empty());

        let metrics = state
            .handle_line(r#"{"type":"extension_metrics","request_id":3}"#, info())
            .unwrap();
        assert_eq!(decode(&metrics[0])["type"], "extension_metrics");
        assert_eq!(decode(&metrics[0])["request_id"], 3);
        let reload = format!(r#"{{"type":"reload_extension","ext_id":"{ext_id}"}}"#);
        let lines = state.handle_line(&reload, info()).unwrap();
        assert_eq!(decode(&lines[0])["type"], "extension_reloaded");
        assert_eq!(decode(&lines[0])["ok"], true);
        let uninstall = format!(r#"{{"type":"uninstall_extension","ext_id":"{ext_id}"}}"#);
        let lines = state.handle_line(&uninstall, info()).unwrap();
        assert_eq!(decode(&lines[0])["type"], "extension_uninstalled");
        assert_eq!(decode(&lines[0])["ok"], true);
        assert!(state.extensions.is_empty());
        let lines = state.handle_line(&uninstall, info()).unwrap();
        assert_eq!(decode(&lines[0])["ok"], false);
    }

    #[test]
    fn cpu_frame_line_validates_dimensions_and_encodes_bgra() {
        let line = cpu_frame_line(2, 9, 1, 1, &[1, 2, 3, 4]).expect("frame line");
        let value = decode(&line);
        assert_eq!(value["type"], "cpu_frame");
        assert_eq!(value["tab_id"], 2);
        assert_eq!(value["frame_id"], 9);
        assert_eq!(value["width"], 1);
        assert_eq!(value["height"], 1);
        assert_eq!(value["bgra_b64"], "AQIDBA==");
        assert!(cpu_frame_line(2, 10, 2, 2, &[1, 2, 3]).is_none());
    }

    #[test]
    fn cef_callback_events_update_loading_and_close_tabs() {
        let mut state = EngineState::new();
        let _ = state
            .handle_line(
                r#"{"type":"open_tab","tab_id":5,"url":"https://a.test","width_pt":800,"height_pt":600,"scale":1.0,"focused":true}"#,
                info(),
            )
            .unwrap();
        let lines = state.apply_tab_event(5, TabEvent::Loading(true));
        assert_eq!(decode(&lines[0])["type"], "tab_update");
        assert_eq!(decode(&lines[0])["tab"]["loading"], true);
        // duplicate loading state does not emit another update
        assert!(state.apply_tab_event(5, TabEvent::Loading(true)).is_empty());
        let lines = state.apply_tab_event(5, TabEvent::Closed);
        assert_eq!(decode(&lines[0])["type"], "tab_closed");
        assert!(state.tabs.is_empty());
        assert!(state.apply_tab_event(99, TabEvent::Closed).is_empty());
    }

    #[test]
    fn hello_and_unknown_tab_commands_are_safe() {
        let mut state = EngineState::new();
        let lines = state
            .handle_line(r#"{"type":"hello","mach_service":null,"pid":1}"#, info())
            .unwrap();
        assert_eq!(decode(&lines[0])["type"], "ready");
        assert!(state.hello_received);
        let lines = state
            .handle_line(
                r#"{"type":"navigate","tab_id":99,"url":"https://x.test"}"#,
                info(),
            )
            .unwrap();
        assert!(lines.is_empty());
        assert!(state.handle_line(r#"{"type":"bogus"}"#, info()).is_err());
    }
}
