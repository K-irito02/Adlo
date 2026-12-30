//! Local-socket line-protocol service and HostMsg::Hello → EngineMsg::Ready
//! handshake (ported shape from OpenCode `apps/browser-engine`, MIT).
//!
//! Transport binding (AF_UNIX / Windows UDS) and the CEF OSR host loop share
//! this transport-agnostic line handler with the real sidecar and tests.
#![allow(dead_code)] // dead-code-allow: transport helpers used by CEF host loop and tests

use std::io::{self, BufRead, BufReader, Write};
use std::path::Path;

use tokio::io::{AsyncBufReadExt, AsyncRead, AsyncWrite, AsyncWriteExt};

#[cfg(not(feature = "cef"))]
use crate::engine_state::EngineState;
use crate::protocol::encode_line;
use crate::wire::{EngineMsg, HostMsg};

#[cfg(unix)]
use std::os::unix::net::{UnixListener as SocketListener, UnixStream as SocketStream};
#[cfg(windows)]
use uds_windows::{UnixListener as SocketListener, UnixStream as SocketStream};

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

/// Current engine capabilities: CEF builds advertise the implemented download,
/// extension, frame and CDP features; unimplemented lifecycle/permission/agent
/// capabilities stay off.
pub fn ready_message(info: EngineInfo) -> EngineMsg {
    let cef = cfg!(feature = "cef");
    EngineMsg::Ready {
        chromium_major: info.chromium_major,
        pid: info.pid,
        downloads: cef,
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
        extensions: cef,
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
        software_frames: cef,
        cpu_shm_version: 0,
    }
}

/// Handle one decoded `HostMsg` line. Returns `Some(reply_line)` when the
/// engine must answer; `None` for commands handled only on the CEF socket path.
pub fn handle_line(line: &str, info: EngineInfo) -> Result<Option<String>, String> {
    let msg = HostMsg::from_json_str(line).map_err(|e| e.to_string())?;
    match msg {
        HostMsg::Hello { .. } => {
            encode_line(&ready_message(info)).map(Some).map_err(|e| e.to_string())
        },
        _ => Ok(None),
    }
}

/// Blocking newline-delimited JSON handler over a buffered reader + writer
/// (used by the AF_UNIX / Windows UDS listener; shares `handle_line`).
pub fn serve_blocking_stream<R: BufRead, W: Write>(
    mut reader: R,
    mut writer: W,
    info: EngineInfo,
) -> io::Result<()> {
    let mut line = String::new();
    #[cfg(feature = "cef")]
    let mut session = crate::cef_runtime::CefSession::new();
    #[cfg(not(feature = "cef"))]
    let mut session = EngineState::new();
    loop {
        line.clear();
        if reader.read_line(&mut line)? == 0 {
            return Ok(());
        }
        if line.trim().is_empty() {
            continue;
        }
        match session.handle_line(line.trim_end_matches(['\r', '\n']), info) {
            Ok(replies) => {
                for reply in replies {
                    writer.write_all(reply.as_bytes())?;
                }
                writer.flush()?;
            },
            Err(error) => {
                let reply =
                    format!("{}\n", serde_json::json!({ "type": "error", "message": error }));
                writer.write_all(reply.as_bytes())?;
                writer.flush()?;
            },
        }
    }
}

/// Bind a local socket path (Windows uses AF_UNIX via `uds_windows`). Any
/// existing entry at `path` is removed before binding the listener.
pub fn bind_listener(path: &Path) -> io::Result<SocketListener> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    #[cfg(unix)]
    {
        let _ = std::fs::remove_file(path);
        SocketListener::bind(path)
    }
    #[cfg(windows)]
    {
        let _ = std::fs::remove_file(path);
        SocketListener::bind(path)
    }
}

/// Accept connections forever on `path`; each connection runs on its own thread.
pub fn serve_socket(path: &Path, info: EngineInfo) -> io::Result<()> {
    let listener = bind_listener(path)?;
    for incoming in listener.incoming() {
        match incoming {
            Ok(stream) => {
                std::thread::spawn(move || {
                    let _ = serve_one_stream(stream, info);
                });
            },
            Err(error) => {
                eprintln!("browser-engine: accept failed: {error}");
            },
        }
    }
    Ok(())
}

fn serve_one_stream(stream: SocketStream, info: EngineInfo) -> io::Result<()> {
    let writer = stream.try_clone()?;
    serve_blocking_stream(BufReader::new(stream), writer, info)
}

/// Accept exactly one connection and serve it until EOF (tests / single-shot).
pub fn serve_one(listener: &SocketListener, info: EngineInfo) -> io::Result<()> {
    let (stream, _) = listener.accept()?;
    serve_one_stream(stream, info)
}

/// Connect to a local socket path (tests and host adapter helper).
pub fn connect_socket(path: &Path) -> io::Result<SocketStream> {
    SocketStream::connect(path)
}

/// Serve newline-delimited JSON messages on one connection until EOF.
pub async fn serve_connection<S>(stream: S, info: EngineInfo) -> io::Result<()>
where
    S: AsyncRead + AsyncWrite + Unpin,
{
    let (read_half, mut write_half) = tokio::io::split(stream);
    let mut lines = tokio::io::BufReader::new(read_half).lines();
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
    use std::path::PathBuf;

    #[test]
    fn ready_message_reports_cef_capabilities_when_enabled() {
        let EngineMsg::Ready {
            downloads,
            extensions,
            software_frames,
            tab_lifecycle,
            permission_sync,
            agent_tools,
            frame_authority,
            ..
        } = ready_message(EngineInfo { chromium_major: 158, pid: 1 })
        else {
            panic!("expected Ready");
        };
        let cef = cfg!(feature = "cef");
        assert_eq!(downloads, cef);
        assert_eq!(extensions, cef);
        assert_eq!(software_frames, cef);
        assert!(!tab_lifecycle);
        assert!(!permission_sync);
        assert!(!agent_tools);
        assert!(!frame_authority);
    }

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

    #[test]
    fn socket_listener_serves_hello_handshake() {
        let path: PathBuf = std::env::temp_dir().join(format!(
            "adl-engine-{}-{}.sock",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or_default()
        ));
        let listener = bind_listener(&path).expect("bind socket");
        let info = EngineInfo { chromium_major: 158, pid: 11 };
        let handle = std::thread::spawn(move || serve_one(&listener, info));
        let mut client = connect_socket(&path).expect("connect socket");
        client.write_all(b"{\"type\":\"hello\",\"mach_service\":null,\"pid\":1}\n").unwrap();
        client.flush().unwrap();
        let mut reader = BufReader::new(client.try_clone().unwrap());
        let mut line = String::new();
        reader.read_line(&mut line).unwrap();
        let value: serde_json::Value = serde_json::from_str(line.trim()).unwrap();
        assert_eq!(value["type"], "ready");
        assert_eq!(value["pid"], 11);
        client
            .write_all(
                b"{\"type\":\"open_tab\",\"tab_id\":3,\"url\":\"https://socket.test\",\"width_pt\":800,\"height_pt\":600,\"scale\":1.0,\"focused\":true}\n",
            )
            .unwrap();
        client.flush().unwrap();
        line.clear();
        reader.read_line(&mut line).unwrap();
        let tab: serde_json::Value = serde_json::from_str(line.trim()).unwrap();
        assert_eq!(tab["type"], "tab_update");
        assert_eq!(tab["tab"]["url"], "https://socket.test");
        drop(reader);
        drop(client);
        handle.join().unwrap().unwrap();
        let _ = std::fs::remove_file(&path);
    }

    #[tokio::test]
    async fn serve_connection_replies_to_hello_over_duplex_stream() {
        let (client, server) = tokio::io::duplex(4096);
        let info = EngineInfo { chromium_major: 158, pid: 5 };
        let task = tokio::spawn(serve_connection(server, info));
        let (reader, mut writer) = tokio::io::split(client);
        writer.write_all(b"{\"type\":\"hello\",\"mach_service\":null,\"pid\":1}\n").await.unwrap();
        writer.flush().await.unwrap();
        let mut lines = tokio::io::BufReader::new(reader).lines();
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
