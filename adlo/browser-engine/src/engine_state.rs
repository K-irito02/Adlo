//! Pure tab lifecycle/session state for the engine (no CEF dependency).
//!
//! Mirrors the command handling shape of OpenCode `apps/browser-engine` for the
//! host loop slice: `HostMsg` tab commands update a tab table and emit
//! `EngineMsg::TabUpdate` / `TabClosed` replies. The CEF-backed renderer will
//! consume the same state.

#![allow(dead_code)]

use std::collections::BTreeMap;

use crate::protocol::encode_line;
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
}

impl TabModel {
    fn snapshot(&self) -> TabSnapshot {
        TabSnapshot {
            tab_id: self.tab_id,
            url: self.url.clone(),
            title: self.title.clone(),
            loading: false,
            can_go_back: false,
            can_go_forward: false,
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
            muted: false,
        }
    }
}

#[derive(Debug, Default)]
pub struct EngineState {
    pub tabs: BTreeMap<u64, TabModel>,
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
