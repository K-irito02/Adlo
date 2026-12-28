//! Pure tab lifecycle/session state for the engine (no CEF dependency).
//!
//! Mirrors the command handling shape of OpenCode `apps/browser-engine` for the
//! host loop slice: `HostMsg` tab commands update a tab table and emit
//! `EngineMsg::TabUpdate` / `TabClosed` replies. The CEF-backed renderer will
//! consume the same state.

#![allow(dead_code)]

use std::collections::BTreeMap;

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
    History { can_go_back: bool, can_go_forward: bool },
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
}

impl EngineState {
    pub fn new() -> Self {
        Self::default()
    }

    /// Handle one decoded wire message; returns outbound newline-JSON lines.
    pub fn handle(&mut self, msg: HostMsg, info: EngineInfo) -> Vec<String> {
        let mut out = Vec::new();
        match msg {
            HostMsg::Hello { .. } => {
                self.hello_received = true;
                push_msg(&mut out, &ready_message(info));
            },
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
                push_msg(&mut out, &EngineMsg::TabUpdate { tab: tab.snapshot() });
                self.tabs.insert(tab_id, tab);
            },
            HostMsg::Navigate { tab_id, url } => {
                if let Some(tab) = self.tabs.get_mut(&tab_id) {
                    tab.url = url;
                    push_msg(&mut out, &EngineMsg::TabUpdate { tab: tab.snapshot() });
                }
            },
            HostMsg::Resize { tab_id, width_pt, height_pt, scale } => {
                if let Some(tab) = self.tabs.get_mut(&tab_id) {
                    tab.width_pt = width_pt;
                    tab.height_pt = height_pt;
                    tab.scale = scale;
                    push_msg(&mut out, &EngineMsg::TabUpdate { tab: tab.snapshot() });
                }
            },
            HostMsg::CloseTab { tab_id } => {
                if self.tabs.remove(&tab_id).is_some() {
                    push_msg(&mut out, &EngineMsg::TabClosed { tab_id });
                }
            },
            HostMsg::ClickExtension { ext_id } => {
                if let Some(manifest) = self.extensions.get(&ext_id)
                    && let Some(action) = manifest.action.clone()
                {
                    let popup = action.popup.clone();
                    push_msg(&mut out, &EngineMsg::ExtensionAction { action });
                    if let Some(url) = popup {
                        push_msg(&mut out, &EngineMsg::ExtensionPopupRequested { ext_id, url });
                    }
                }
            },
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
            },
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
            },
            HostMsg::ExtensionMetrics { request_id } => {
                push_msg(
                    &mut out,
                    &EngineMsg::ExtensionMetrics {
                        request_id,
                        metrics: crate::extensions::ShimMetrics::default(),
                    },
                );
            },
            HostMsg::ListExtensions { request_id } => {
                push_msg(
                    &mut out,
                    &EngineMsg::ExtensionsState {
                        request_id: Some(request_id),
                        extensions: self.extensions.actions(),
                    },
                );
            },
            HostMsg::SetAudioMuted { tab_id, muted } => {
                if let Some(tab) = self.tabs.get_mut(&tab_id) {
                    tab.muted = muted;
                    push_msg(&mut out, &EngineMsg::TabUpdate { tab: tab.snapshot() });
                }
            },
            HostMsg::SetZoom { tab_id, factor } => {
                if let Some(tab) = self.tabs.get_mut(&tab_id) {
                    tab.zoom = factor;
                    push_msg(&mut out, &EngineMsg::TabUpdate { tab: tab.snapshot() });
                }
            },
            _ => {},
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
        if had_target {
            if let Err(error) = std::fs::rename(&target, &backup) {
                let _ = std::fs::remove_dir_all(&staging);
                return Err(format!("backup existing extension dir: {error}"));
            }
        }
        if let Err(error) = std::fs::rename(&staging, &target) {
            if had_target {
                let _ = std::fs::rename(&backup, &target);
            }
            let _ = std::fs::remove_dir_all(&staging);
            return Err(format!("swap reloaded extension dir: {error}"));
        }
        if had_target {
            let _ = std::fs::remove_dir_all(&backup);
        }
        if !self.extensions.replace(manifest) {
            return Err("reloaded extension manifest rejected".into());
        }
        Ok(())
    }

    /// Apply a tab-scoped CEF callback event and return outbound wire lines.
    pub fn apply_tab_event(&mut self, tab_id: u64, event: TabEvent) -> Vec<String> {
        let mut out = Vec::new();
        match event {
            TabEvent::Loading(loading) => {
                if let Some(tab) = self.tabs.get_mut(&tab_id) {
                    if tab.loading != loading {
                        tab.loading = loading;
                        push_msg(&mut out, &EngineMsg::TabUpdate { tab: tab.snapshot() });
                    }
                }
            },
            TabEvent::Title(title) => {
                if let Some(tab) = self.tabs.get_mut(&tab_id) {
                    if tab.title != title {
                        tab.title = title;
                        push_msg(&mut out, &EngineMsg::TabUpdate { tab: tab.snapshot() });
                    }
                }
            },
            TabEvent::Address(url) => {
                if let Some(tab) = self.tabs.get_mut(&tab_id) {
                    if tab.url != url {
                        tab.url = url;
                        push_msg(&mut out, &EngineMsg::TabUpdate { tab: tab.snapshot() });
                    }
                }
            },
            TabEvent::History { can_go_back, can_go_forward } => {
                if let Some(tab) = self.tabs.get_mut(&tab_id) {
                    if tab.can_go_back != can_go_back || tab.can_go_forward != can_go_forward {
                        tab.can_go_back = can_go_back;
                        tab.can_go_forward = can_go_forward;
                        push_msg(&mut out, &EngineMsg::TabUpdate { tab: tab.snapshot() });
                    }
                }
            },
            TabEvent::Closed => {
                if self.tabs.remove(&tab_id).is_some() {
                    push_msg(&mut out, &EngineMsg::TabClosed { tab_id });
                }
            },
        }
        out
    }
}

/// Build one `EngineMsg::SharedFrame` wire line for a D3D11 shared texture frame.
pub fn shared_frame_line(
    tab_id: u64,
    frame_id: u64,
    width: u32,
    height: u32,
    texture: &str,
    release_fence: &str,
) -> Option<String> {
    if width == 0 || height == 0 || texture.is_empty() {
        return None;
    }
    encode_line(&EngineMsg::SharedFrame {
        tab_id,
        frame_id,
        width,
        height,
        texture: texture.to_string(),
        release_fence: release_fence.to_string(),
    })
    .ok()
}

/// Build one `EngineMsg::CpuFrame` wire line from a BGRA paint buffer.
pub fn cpu_frame_line(
    tab_id: u64,
    frame_id: u64,
    width: u32,
    height: u32,
    bgra: &[u8],
) -> Option<String> {
    let expected = (width as usize).checked_mul(height as usize).and_then(|n| n.checked_mul(4))?;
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
        EngineInfo { chromium_major: 158, pid: 42 }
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
            .handle_line(r#"{"type":"navigate","tab_id":7,"url":"https://b.test"}"#, info())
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

        let lines = state.handle_line(r#"{"type":"close_tab","tab_id":7}"#, info()).unwrap();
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
            .handle_line(r#"{"type":"set_audio_muted","tab_id":2,"muted":true}"#, info())
            .unwrap();
        assert_eq!(decode(&lines[0])["type"], "tab_update");
        assert_eq!(decode(&lines[0])["tab"]["muted"], true);
        let lines = state
            .handle_line(r#"{"type":"set_audio_muted","tab_id":99,"muted":true}"#, info())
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
        assert!(state.apply_tab_event(4, TabEvent::Title("Page A".into())).is_empty());
        let lines = state.apply_tab_event(4, TabEvent::Address("https://b.test/".into()));
        assert_eq!(decode(&lines[0])["tab"]["url"], "https://b.test/");
        let lines = state
            .apply_tab_event(4, TabEvent::History { can_go_back: true, can_go_forward: false });
        assert_eq!(decode(&lines[0])["tab"]["can_go_back"], true);
        assert!(state.tabs[&4].can_go_back);
        assert!(
            state
                .apply_tab_event(4, TabEvent::History { can_go_back: true, can_go_forward: false })
                .is_empty()
        );
        assert!(state.apply_tab_event(99, TabEvent::Title("missing".into())).is_empty());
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
        assert!(state.load_verified_extension(b"not-a-crx", manifest).is_err());
        assert!(state.extensions.is_empty());
    }

    fn zip_with_manifest(version: &str) -> Vec<u8> {
        use std::io::Write;
        let cursor = std::io::Cursor::new(Vec::new());
        let mut writer = zip::ZipWriter::new(cursor);
        let options = zip::write::SimpleFileOptions::default();
        writer.start_file("manifest.json", options).unwrap();
        writer
            .write_all(
                format!(
                    r#"{{"manifest_version":3,"name":"Demo Ext","version":"{version}","permissions":["tabs","storage"],"action":{{"default_title":"Demo","default_popup":"popup.html","default_icon":{{"16":"icon16.png"}}}}}}"#
                )
                .as_bytes(),
            )
            .unwrap();
        writer.start_file("popup.html", options).unwrap();
        writer.write_all(b"<html><body>popup</body></html>").unwrap();
        writer.finish().unwrap().into_inner()
    }

    fn signed_crx_with_version(version: &str) -> (Vec<u8>, String) {
        use p256::ecdsa::signature::Signer;
        use p256::ecdsa::{SigningKey, VerifyingKey};
        use p256::pkcs8::EncodePublicKey;
        use sha2::{Digest, Sha256};
        let signing = SigningKey::from_slice(&[11u8; 32]).unwrap();
        let verifying = VerifyingKey::from(&signing);
        let public_key_der = verifying.to_public_key_der().unwrap().as_bytes().to_vec();
        let digest = Sha256::digest(&public_key_der);
        let crx_id = &digest[..16];
        let signed_header_data = {
            let mut out = vec![(1u8 << 3) | 2, crx_id.len() as u8];
            out.extend_from_slice(crx_id);
            out
        };
        let sig: p256::ecdsa::DerSignature = signing.sign(&signed_header_data);
        let mut proof = vec![(1u8 << 3) | 2, public_key_der.len() as u8];
        proof.extend_from_slice(&public_key_der);
        proof.extend_from_slice(&[(2u8 << 3) | 2, sig.as_bytes().len() as u8]);
        proof.extend_from_slice(sig.as_bytes());
        let mut header = vec![(2u8 << 3) | 2];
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
        header.push((3u8 << 3) | 2);
        header.push(signed_header_data.len() as u8);
        header.extend_from_slice(&signed_header_data);
        let mut crx = Vec::from(*b"Cr24");
        crx.extend_from_slice(&3u32.to_le_bytes());
        crx.extend_from_slice(&(header.len() as u32).to_le_bytes());
        crx.extend_from_slice(&header);
        crx.extend_from_slice(&zip_with_manifest(version));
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
            state.reload_extension_crx("abcdefghijklmnopabcdefghijklmnop", &v2, &root).is_err()
        );
        assert!(state.reload_extension_crx(&id, b"not-a-crx", &root).is_err());
        assert_eq!(state.extensions.get(&id).unwrap().version, "1.1.0");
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
        assert_eq!(manifest.permissions, vec!["tabs".to_string(), "storage".to_string()]);
        let action = manifest.action.as_ref().unwrap();
        assert_eq!(action.popup.as_deref(), Some("popup.html"));
        assert_eq!(action.icon.as_deref(), Some("icon16.png"));
        assert!(root.join(&id).join("manifest.json").is_file());
        let unpacked: serde_json::Value =
            serde_json::from_slice(&std::fs::read(root.join(&id).join("manifest.json")).unwrap())
                .unwrap();
        assert!(
            unpacked.get("key").and_then(|v| v.as_str()).is_some_and(|key| !key.is_empty()),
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
        let lines =
            state.handle_line(r#"{"type":"list_extensions","request_id":12}"#, info()).unwrap();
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
        let lines =
            state.handle_line(r#"{"type":"click_extension","ext_id":"missing"}"#, info()).unwrap();
        assert!(lines.is_empty());

        let metrics =
            state.handle_line(r#"{"type":"extension_metrics","request_id":3}"#, info()).unwrap();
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
    fn shared_frame_line_validates_and_serializes_texture_metadata() {
        let line = shared_frame_line(3, 4, 800, 600, "tex-1", "fence-2").unwrap();
        let value = decode(&line);
        assert_eq!(value["type"], "shared_frame");
        assert_eq!(value["tab_id"], 3);
        assert_eq!(value["frame_id"], 4);
        assert_eq!(value["width"], 800);
        assert_eq!(value["texture"], "tex-1");
        assert_eq!(value["release_fence"], "fence-2");
        assert!(shared_frame_line(3, 4, 0, 600, "tex", "").is_none());
        assert!(shared_frame_line(3, 4, 1, 1, "", "").is_none());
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
        let lines =
            state.handle_line(r#"{"type":"hello","mach_service":null,"pid":1}"#, info()).unwrap();
        assert_eq!(decode(&lines[0])["type"], "ready");
        assert!(state.hello_received);
        let lines = state
            .handle_line(r#"{"type":"navigate","tab_id":99,"url":"https://x.test"}"#, info())
            .unwrap();
        assert!(lines.is_empty());
        assert!(state.handle_line(r#"{"type":"bogus"}"#, info()).is_err());
    }
}
