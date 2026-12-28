//! Local-socket line-protocol service and HostMsg::Hello → EngineMsg::Ready
//! handshake (ported shape from OpenCode `apps/browser-engine`, MIT).
//!
//! Transport binding (AF_UNIX / Windows UDS) and the CEF OSR host loop are
//! ported in the next slice; this module owns the transport-agnostic line
//! handler so both the real sidecar and tests exercise the same handshake.

#![allow(dead_code)]

use std::io;

use tokio::io::{AsyncBufReadExt, AsyncRead, AsyncWrite, AsyncWriteExt, BufReader};

use crate::protocol::encode_line;
use crate::wire::{EngineMsg, HostMsg};

/// Engine identity reported in `EngineMsg::Ready`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EngineInfo {
    pub chromium_major: u32,
    pub pid: u32,
}

impl Default for EngineInfo {
    fn default() -> Self {
        Self { chromium_major: 158, pid: std::process::id() }
    }
}

/// Current engine capabilities. The CEF OSR host loop fills these once ported;
/// the skeleton advertises no browser features yet.
pub fn ready_message(info: EngineInfo) -> EngineMsg {
    EngineMsg::Ready {
        chromium_major: info.chromium_major,
        pid: info.pid,
        downloads: false,
        policy: false,
        prompts: false,
        popups: false,
        find: false,
        context_menu: false,
        partitions: false,
        remote_proxy: false,
        agent_tools: false,
        preview: false,
        permission_sync: false,
        preview_credit: false,
        frame_authority: false,
        extensions: false,
        cookies: false,
        agent_files: false,
        passkeys: false,
        trace_isolation: false,
        menu_extras: false,
        tab_lifecycle: false,
        tab_hibernation: false,
        host_clipboard: false,
        x11_clipboard: false,
        retain_hidden_frame: false,
        os_sandbox: false,
        software_frames: false,
        cpu_shm_version: 0,
    }
}

/// Handle one decoded `HostMsg` line. Returns `Some(reply_line)` when the
/// engine must answer; `None` for commands the skeleton does not implement yet.
pub fn handle_line(line: &str, info: EngineInfo) -> Result<Option<String>, String> {
    let msg = HostMsg::from_json_str(line).map_err(|e| e.to_string())?;
    match msg {
        HostMsg::Hello { .. } => encode_line(&ready_message(info))
            .map(Some)
            .map_err(|e| e.to_string()),
        _ => Ok(None),
    }
}

/// Serve newline-delimited JSON messages on one connection until EOF.
pub async fn serve_connection<S>(stream: S, info: EngineInfo) -> io::Result<()>
where
    S: AsyncRead + AsyncWrite + Unpin,
{
    let (read_half, mut write_half) = tokio::io::split(stream);
    let mut lines = BufReader::new(read_half).lines();
    while let Some(line) = lines.next_line().await? {
        if line.trim().is_empty() {
            continue;
        }
        match handle_line(&line, info) {
            Ok(Some(reply)) => {
                write_half.write_all(reply.as_bytes()).await?;
                write_half.flush().await?;
            },
            Ok(None) => {},
            Err(error) => {
                let reply = serde_json::json!({ "type": "error", "message": error }).to_string();
                write_half.write_all(reply.as_bytes()).await?;
                write_half.write_all(b"\n").await?;
                write_half.flush().await?;
            },
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hello_returns_ready_with_identity() {
        let info = EngineInfo { chromium_major: 158, pid: 99 };
        let reply = handle_line(r#"{"type":"hello","mach_service":null,"pid":7}"#, info)
            .expect("handshake ok")
            .expect("reply");
        let value: serde_json::Value = serde_json::from_str(reply.trim()).unwrap();
        assert_eq!(value["type"], "ready");
        assert_eq!(value["chromium_major"], 158);
        assert_eq!(value["pid"], 99);
        assert_eq!(value["cpu_shm_version"], 0);
    }

    #[test]
    fn unknown_type_is_an_error_and_unimplemented_command_has_no_reply() {
        assert!(handle_line(r#"{"type":"bogus"}"#, EngineInfo::default()).is_err());
        let reply = handle_line(
            r#"{"type":"navigate","tab_id":1,"url":"https://example.test"}"#,
            EngineInfo::default(),
        )
        .expect("valid message");
        assert!(reply.is_none());
    }

    #[tokio::test]
    async fn serve_connection_replies_to_hello_over_duplex_stream() {
        let (client, server) = tokio::io::duplex(4096);
        let info = EngineInfo { chromium_major: 158, pid: 5 };
        let task = tokio::spawn(serve_connection(server, info));
        let (reader, mut writer) = tokio::io::split(client);
        writer
            .write_all(b"{\"type\":\"hello\",\"mach_service\":null,\"pid\":1}\n")
            .await
            .unwrap();
        writer.flush().await.unwrap();
        let mut lines = BufReader::new(reader).lines();
        let line = lines.next_line().await.unwrap().expect("ready line");
        let value: serde_json::Value = serde_json::from_str(&line).unwrap();
        assert_eq!(value["type"], "ready");
        assert_eq!(value["pid"], 5);
        lines.into_inner();
        drop(writer);
        tokio::time::timeout(std::time::Duration::from_secs(2), task)
            .await
            .expect("serve_connection must finish on EOF")
            .unwrap()
            .unwrap();
    }
}
