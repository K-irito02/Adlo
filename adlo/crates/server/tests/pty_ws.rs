use adl_server::engine::init_server_state;
use futures::{SinkExt, StreamExt};
use serde_json::Value;
use std::time::Duration;
use tokio_tungstenite::tungstenite::Message as WsMessage;
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream, connect_async};

type Sock = WebSocketStream<MaybeTlsStream<tokio::net::TcpStream>>;

#[derive(Debug)]
struct DecodedFrame {
    cols: u16,
    rows: u16,
    full: bool,
    rows_text: Vec<(i32, String)>,
    selected_cells: usize,
}

impl DecodedFrame {
    fn contains(&self, needle: &str) -> bool {
        self.rows_text.iter().any(|(_, text)| text.contains(needle))
    }
}

fn read_u8(bytes: &[u8], cursor: &mut usize) -> u8 {
    let value = bytes[*cursor];
    *cursor += 1;
    value
}

fn read_u16(bytes: &[u8], cursor: &mut usize) -> u16 {
    let value = u16::from_le_bytes([bytes[*cursor], bytes[*cursor + 1]]);
    *cursor += 2;
    value
}

fn read_u32(bytes: &[u8], cursor: &mut usize) -> u32 {
    let value = u32::from_le_bytes([
        bytes[*cursor],
        bytes[*cursor + 1],
        bytes[*cursor + 2],
        bytes[*cursor + 3],
    ]);
    *cursor += 4;
    value
}

fn read_i32(bytes: &[u8], cursor: &mut usize) -> i32 {
    read_u32(bytes, cursor) as i32
}

fn read_bytes<'a>(bytes: &'a [u8], cursor: &mut usize, len: usize) -> &'a [u8] {
    let slice = &bytes[*cursor..*cursor + len];
    *cursor += len;
    slice
}

fn decode_frame(bytes: &[u8]) -> DecodedFrame {
    assert_eq!(bytes.first().copied(), Some(1), "binary frame type should be render frame");
    let mut cursor = 1usize;
    let sid_len = read_u16(bytes, &mut cursor) as usize;
    let _sid = read_bytes(bytes, &mut cursor, sid_len);
    let flags = read_u8(bytes, &mut cursor);
    let full = flags & 1 != 0;
    let cols = read_u16(bytes, &mut cursor);
    let rows = read_u16(bytes, &mut cursor);
    let _dirty = read_u8(bytes, &mut cursor);
    cursor += 6; // cursor: u16 x + i32 y
    cursor += 2; // cursor flags + style
    cursor += 10; // bg/fg/cursor rgb + cursor_has_value
    if full {
        cursor += 256 * 3;
    }
    let row_count = read_u16(bytes, &mut cursor) as usize;
    let mut rows_text = Vec::with_capacity(row_count);
    let mut selected_cells = 0usize;
    for _ in 0..row_count {
        let y = read_i32(bytes, &mut cursor);
        let _row_flags = read_u8(bytes, &mut cursor);
        cursor += 4; // selection start/end
        let cell_count = read_u16(bytes, &mut cursor) as usize;
        let mut text = String::new();
        for _ in 0..cell_count {
            let len = read_u16(bytes, &mut cursor) as usize;
            let raw = read_bytes(bytes, &mut cursor, len);
            let cell_text = String::from_utf8_lossy(raw);
            if cell_text.is_empty() {
                text.push(' ');
            } else {
                text.push_str(&cell_text);
            }
            cursor += 2; // flags
            cursor += 6; // fg + bg
            let underline_present = read_u8(bytes, &mut cursor);
            if underline_present != 0 {
                cursor += 3;
            }
            let selected = read_u8(bytes, &mut cursor);
            if selected != 0 {
                selected_cells += 1;
            }
        }
        rows_text.push((y, text.trim_end().to_string()));
    }
    DecodedFrame { cols, rows, full, rows_text, selected_cells }
}

async fn connect_pty_socket() -> Sock {
    let dir = std::env::temp_dir().join(format!("adl-ptyws-{}", uuid::Uuid::new_v4()));
    let storage = adl_server::engine::storage_from_locator(
        &adl_kernel::storage::StorageLocator::default(),
        &dir,
    );
    let state = init_server_state(&dir, storage).await.expect("init_server_state should succeed");
    // 只挂真实路由与真实 /pty handler；不调用 serve()，避免测试进程启动与断言无关的
    // 后台服务（dsh 预拉起子进程会继承测试 stdout 并拖住测试进程退出）。
    let app = adl_server::router::app_router(state.clone()).with_state(state.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.expect("bind test listener");
    let port = listener.local_addr().expect("listener local addr").port();
    tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });
    let url = format!("ws://127.0.0.1:{port}/pty");
    let (sock, _) = connect_async(&url).await.expect("ws connect to /pty should succeed");
    let _ = std::fs::remove_dir_all(&dir);
    sock
}

async fn recv_kind(sock: &mut Sock, kind: &str) -> Value {
    tokio::time::timeout(Duration::from_secs(10), async {
        loop {
            let msg = sock.next().await.expect("ws stream should stay open").expect("frame ok");
            let text = match msg {
                WsMessage::Text(t) => t,
                _ => continue,
            };
            let v: Value = serde_json::from_str(&text).expect("frame should be valid JSON");
            if v.get("kind").and_then(|k| k.as_str()) == Some(kind) {
                return v;
            }
        }
    })
    .await
    .expect("a frame of the requested kind should arrive within the timeout")
}

async fn create_session(sock: &mut Sock, shell: &str, cols: u16, rows: u16) -> String {
    let frame = serde_json::json!({
        "kind": "create",
        "shell": shell,
        "cols": cols,
        "rows": rows,
    });
    sock.send(WsMessage::Text(frame.to_string())).await.expect("send create");
    let created = recv_kind(sock, "created").await;
    created["sessionId"].as_str().expect("created frame carries a sessionId").to_string()
}

async fn recv_render_frame(sock: &mut Sock) -> DecodedFrame {
    tokio::time::timeout(Duration::from_secs(10), async {
        loop {
            let msg = sock.next().await.expect("ws stream should stay open").expect("frame ok");
            if let WsMessage::Binary(bytes) = msg {
                return decode_frame(&bytes);
            }
        }
    })
    .await
    .expect("a binary render frame should arrive within the timeout")
}

async fn recv_full_render_frame(sock: &mut Sock) -> DecodedFrame {
    tokio::time::timeout(Duration::from_secs(10), async {
        loop {
            let msg = sock.next().await.expect("ws stream should stay open").expect("frame ok");
            if let WsMessage::Binary(bytes) = msg {
                let frame = decode_frame(&bytes);
                if frame.full {
                    return frame;
                }
            }
        }
    })
    .await
    .expect("a full binary render frame should arrive within the timeout")
}

async fn recv_frame_containing(sock: &mut Sock, needle: &str) -> DecodedFrame {
    tokio::time::timeout(Duration::from_secs(15), async {
        loop {
            let msg = sock.next().await.expect("ws stream should stay open").expect("frame ok");
            if let WsMessage::Binary(bytes) = msg {
                let frame = decode_frame(&bytes);
                if frame.contains(needle) {
                    return frame;
                }
            }
        }
    })
    .await
    .unwrap_or_else(|_| panic!("a render frame containing {needle:?} should arrive"))
}

async fn recv_scrollbar(sock: &mut Sock, mut predicate: impl FnMut(&Value) -> bool) -> Value {
    tokio::time::timeout(Duration::from_secs(15), async {
        loop {
            let msg = sock.next().await.expect("ws stream should stay open").expect("frame ok");
            let WsMessage::Text(text) = msg else {
                continue;
            };
            let value: Value = serde_json::from_str(&text).expect("frame should be valid JSON");
            if value.get("kind").and_then(|k| k.as_str()) == Some("scrollbar") && predicate(&value)
            {
                return value;
            }
        }
    })
    .await
    .unwrap_or_else(|_| panic!("a matching scrollbar event should arrive"))
}

async fn recv_render_frame_with_size(sock: &mut Sock, cols: u16, rows: u16) -> DecodedFrame {
    tokio::time::timeout(Duration::from_secs(10), async {
        loop {
            let msg = sock.next().await.expect("ws stream should stay open").expect("frame ok");
            if let WsMessage::Binary(bytes) = msg {
                let frame = decode_frame(&bytes);
                if frame.cols == cols && frame.rows == rows {
                    return frame;
                }
            }
        }
    })
    .await
    .expect("a render frame with the requested grid size should arrive")
}

#[tokio::test]
async fn pty_ws_invalid_json_yields_error_frame() {
    let mut sock = connect_pty_socket().await;
    sock.send(WsMessage::Text("not-json".into())).await.expect("send garbage");
    let err = recv_kind(&mut sock, "error").await;
    assert!(err["message"].as_str().is_some(), "error frame carries a message: {err}");
}

#[tokio::test]
async fn pty_ws_unknown_kind_yields_error_frame() {
    let mut sock = connect_pty_socket().await;
    sock.send(WsMessage::Text(r#"{"kind":"bogus"}"#.into())).await.expect("send unknown kind");
    let err = recv_kind(&mut sock, "error").await;
    assert!(err["message"].as_str().is_some(), "error frame carries a message: {err}");
}

#[tokio::test]
async fn pty_ws_input_on_unknown_session_yields_error_frame() {
    let mut sock = connect_pty_socket().await;
    sock.send(WsMessage::Text(r#"{"kind":"input","sessionId":"nope","data":"ls\r"}"#.into()))
        .await
        .expect("send input for missing session");
    let err = recv_kind(&mut sock, "error").await;
    assert!(err["message"].as_str().is_some(), "error frame carries a message: {err}");
}

#[tokio::test]
async fn pty_ws_create_sends_created_then_full_render_frame() {
    let mut sock = connect_pty_socket().await;
    let sid = create_session(&mut sock, "cmd", 90, 28).await;
    assert!(!sid.is_empty());
    let frame = recv_render_frame(&mut sock).await;
    assert!(frame.full, "initial frame should be full");
    assert_eq!((frame.cols, frame.rows), (90, 28));
}

#[tokio::test]
async fn pty_ws_echo_round_trip_renders_into_binary_frame() {
    let mut sock = connect_pty_socket().await;
    let sid = create_session(&mut sock, "cmd", 100, 30).await;
    let _initial = recv_render_frame(&mut sock).await;
    sock.send(WsMessage::Text(
        serde_json::json!({
            "kind": "input",
            "sessionId": sid,
            "data": "echo PING_MARKER\r",
        })
        .to_string(),
    ))
    .await
    .expect("send input");
    let frame = recv_frame_containing(&mut sock, "PING_MARKER").await;
    assert!(frame.rows_text.iter().any(|(_, text)| text.contains("PING_MARKER")));
}

#[tokio::test]
async fn pty_ws_text_and_key_enter_close_the_input_loop() {
    let mut sock = connect_pty_socket().await;
    let sid = create_session(&mut sock, "cmd", 90, 24).await;
    let _initial = recv_render_frame(&mut sock).await;
    sock.send(WsMessage::Text(
        serde_json::json!({ "kind": "input", "sessionId": sid, "data": "echo KEY_LOOP_OK" })
            .to_string(),
    ))
    .await
    .expect("send text");
    sock.send(WsMessage::Text(
        serde_json::json!({
            "kind": "key",
            "sessionId": sid,
            "key": "Enter",
            "action": "press",
        })
        .to_string(),
    ))
    .await
    .expect("send key");
    recv_frame_containing(&mut sock, "KEY_LOOP_OK").await;
}

#[tokio::test]
async fn pty_ws_resize_updates_grid_and_emits_matching_frame() {
    // Regression: 在途同步 ReadFile 阻塞期间调用 PeekNamedPipe 会互锁；本用例覆盖 resize
    // 无探测地短暂等待读取落地并在超时后仍应用 resize / 回传确认。
    let mut sock = connect_pty_socket().await;
    let sid = create_session(&mut sock, "cmd", 80, 24).await;
    let _initial = recv_render_frame(&mut sock).await;
    sock.send(WsMessage::Text(
        serde_json::json!({
            "kind": "resize",
            "sessionId": sid,
            "cols": 110,
            "rows": 32,
            "cellWidth": 9,
            "cellHeight": 18,
        })
        .to_string(),
    ))
    .await
    .expect("send resize");
    let frame = recv_render_frame_with_size(&mut sock, 110, 32).await;
    assert_eq!((frame.cols, frame.rows), (110, 32));
}

#[tokio::test]
async fn pty_ws_hidden_then_visible_flushes_marker_frame() {
    let mut sock = connect_pty_socket().await;
    let sid = create_session(&mut sock, "cmd", 90, 24).await;
    let _initial = recv_render_frame(&mut sock).await;
    sock.send(WsMessage::Text(
        serde_json::json!({ "kind": "visibility", "sessionId": sid, "hidden": true }).to_string(),
    ))
    .await
    .expect("hide");
    sock.send(WsMessage::Text(
        serde_json::json!({
            "kind": "input",
            "sessionId": sid,
            "data": "echo HIDDEN_MARKER\r",
        })
        .to_string(),
    ))
    .await
    .expect("send input while hidden");
    // 隐藏节流的精确 200ms 下限由 terminal_engine 可控时钟单测覆盖；本用例验证恢复可见后收到 marker。
    sock.send(WsMessage::Text(
        serde_json::json!({ "kind": "visibility", "sessionId": sid, "hidden": false }).to_string(),
    ))
    .await
    .expect("show");
    recv_frame_containing(&mut sock, "HIDDEN_MARKER").await;
}

#[tokio::test]
async fn pty_ws_reset_and_rekey_force_full_frames_and_keep_session_alive() {
    let mut sock = connect_pty_socket().await;
    let sid = create_session(&mut sock, "cmd", 90, 24).await;
    let _initial = recv_render_frame(&mut sock).await;

    sock.send(WsMessage::Text(
        serde_json::json!({ "kind": "reset", "sessionId": sid }).to_string(),
    ))
    .await
    .expect("reset");
    let reset_frame = recv_full_render_frame(&mut sock).await;
    assert!(reset_frame.full, "reset should force a full frame");

    sock.send(WsMessage::Text(
        serde_json::json!({ "kind": "rekey", "sessionId": sid }).to_string(),
    ))
    .await
    .expect("rekey");
    let rekey_frame = recv_full_render_frame(&mut sock).await;
    assert!(rekey_frame.full, "rekey should force a full frame");

    sock.send(WsMessage::Text(
        serde_json::json!({
            "kind": "input",
            "sessionId": sid,
            "data": "echo AFTER_REKEY\r",
        })
        .to_string(),
    ))
    .await
    .expect("input after rekey");
    recv_frame_containing(&mut sock, "AFTER_REKEY").await;
}

#[tokio::test]
async fn pty_ws_exit_flushes_render_frame_before_terminated() {
    let mut sock = connect_pty_socket().await;
    let sid = create_session(&mut sock, "cmd", 100, 30).await;
    let _initial = recv_render_frame(&mut sock).await;
    sock.send(WsMessage::Text(
        serde_json::json!({
            "kind": "input",
            "sessionId": sid,
            "data": "echo BYE_MARKER & exit\r",
        })
        .to_string(),
    ))
    .await
    .expect("send exit command");
    let deadline = tokio::time::Instant::now() + Duration::from_secs(15);
    let mut saw_frame_with_marker = false;
    let mut terminated = false;
    loop {
        let remaining = deadline.saturating_duration_since(tokio::time::Instant::now());
        if remaining.is_zero() {
            break;
        }
        match tokio::time::timeout(remaining, sock.next()).await {
            Ok(Some(Ok(WsMessage::Binary(bytes)))) => {
                if decode_frame(&bytes).contains("BYE_MARKER") {
                    saw_frame_with_marker = true;
                }
            },
            Ok(Some(Ok(WsMessage::Text(text)))) => {
                let value: Value = serde_json::from_str(&text).expect("json");
                if value.get("kind").and_then(|k| k.as_str()) == Some("terminated") {
                    terminated = true;
                    break;
                }
            },
            Ok(Some(Ok(_))) => {},
            _ => break,
        }
    }
    assert!(saw_frame_with_marker, "frame with final output should arrive before terminated");
    assert!(terminated, "shell exit should emit terminated frame");
}

#[tokio::test]
async fn pty_ws_burst_output_coalesces_frames_and_flushes_tail_before_terminated() {
    let mut sock = connect_pty_socket().await;
    let sid = create_session(&mut sock, "cmd", 100, 30).await;
    let _initial = recv_render_frame(&mut sock).await;
    sock.send(WsMessage::Text(
        serde_json::json!({
            "kind": "input",
            "sessionId": sid,
            "data": "(for /L %i in (1,1,3000) do @echo 0123456789012345678901234567890123456789012345678901234567890123456789) & echo TAIL_SENTINEL_ADL & exit\r",
        })
        .to_string(),
    ))
    .await
    .expect("send burst command");

    let deadline = tokio::time::Instant::now() + Duration::from_secs(30);
    let mut frames = 0usize;
    let mut saw_tail = false;
    let mut terminated = false;
    loop {
        let remaining = deadline.saturating_duration_since(tokio::time::Instant::now());
        if remaining.is_zero() {
            break;
        }
        match tokio::time::timeout(remaining, sock.next()).await {
            Ok(Some(Ok(WsMessage::Binary(bytes)))) => {
                frames += 1;
                if frames > 1 && decode_frame(&bytes).contains("TAIL_SENTINEL_ADL") {
                    saw_tail = true;
                }
            },
            Ok(Some(Ok(WsMessage::Text(text)))) => {
                let value: Value = serde_json::from_str(&text).expect("json");
                if value.get("kind").and_then(|k| k.as_str()) == Some("terminated") {
                    terminated = true;
                    break;
                }
            },
            Ok(Some(Ok(_))) => {},
            _ => break,
        }
    }
    assert!(frames < 500, "engine should coalesce burst into few frames, got {frames}");
    assert!(saw_tail, "tail sentinel should be rendered before exit");
    assert!(terminated, "burst shell should exit and report terminated");
}

#[tokio::test]
async fn pty_ws_kill_removes_session_and_rejects_followup_input() {
    let mut sock = connect_pty_socket().await;
    let sid = create_session(&mut sock, "cmd", 80, 24).await;
    let _initial = recv_render_frame(&mut sock).await;
    sock.send(WsMessage::Text(serde_json::json!({ "kind": "kill", "sessionId": sid }).to_string()))
        .await
        .expect("kill");
    tokio::time::sleep(Duration::from_millis(150)).await;
    sock.send(WsMessage::Text(
        serde_json::json!({ "kind": "input", "sessionId": sid, "data": "echo X\r" }).to_string(),
    ))
    .await
    .expect("input after kill");
    let err = recv_kind(&mut sock, "error").await;
    assert!(err["message"].as_str().is_some(), "input after kill should error: {err}");
}

#[tokio::test]
async fn pty_ws_user_input_scrolls_history_back_to_bottom() {
    let mut sock = connect_pty_socket().await;
    let sid = create_session(&mut sock, "cmd", 80, 10).await;
    let _initial = recv_render_frame(&mut sock).await;
    sock.send(WsMessage::Text(
        serde_json::json!({
            "kind": "input",
            "sessionId": sid,
            "data": "for /L %i in (1,1,80) do @echo LINE_%i\r",
        })
        .to_string(),
    ))
    .await
    .expect("fill scrollback");
    recv_frame_containing(&mut sock, "LINE_80").await;
    let filled = recv_scrollbar(&mut sock, |v| {
        let total = v["total"].as_u64().unwrap_or(0);
        let len = v["len"].as_u64().unwrap_or(0);
        total > len && v["offset"].as_u64().unwrap_or(0).saturating_add(len) >= total
    })
    .await;
    assert!(filled["offset"].as_u64().unwrap_or(0) > 0, "scrollback should have offset: {filled}");

    sock.send(WsMessage::Text(
        serde_json::json!({ "kind": "scroll", "sessionId": sid, "action": "top" }).to_string(),
    ))
    .await
    .expect("scroll top");
    let top = recv_scrollbar(&mut sock, |v| v["offset"].as_u64() == Some(0)).await;
    assert!(
        top["total"].as_u64().unwrap_or(0) > top["len"].as_u64().unwrap_or(0),
        "seeded scrollback should exceed viewport: {top}"
    );

    // 焦点在历史视口时按 Enter：引擎在发送 PTY 输入的同时把视口拉回底部。
    sock.send(WsMessage::Text(
        serde_json::json!({ "kind": "key", "sessionId": sid, "key": "Enter" }).to_string(),
    ))
    .await
    .expect("send Enter");
    let bottom = recv_scrollbar(&mut sock, |v| v["offset"].as_u64().unwrap_or(0) > 0).await;
    assert_eq!(
        bottom["offset"].as_u64().unwrap_or(0) + bottom["len"].as_u64().unwrap_or(0),
        bottom["total"].as_u64().unwrap_or(0),
        "user input should snap viewport to bottom: {bottom}"
    );
}

#[tokio::test]
async fn pty_ws_search_refreshes_after_new_output() {
    let mut sock = connect_pty_socket().await;
    let sid = create_session(&mut sock, "cmd", 90, 24).await;
    let _initial = recv_render_frame(&mut sock).await;
    sock.send(WsMessage::Text(
        serde_json::json!({ "kind": "input", "sessionId": sid, "data": "echo ALPHA_ONE\r" })
            .to_string(),
    ))
    .await
    .expect("print first");
    recv_frame_containing(&mut sock, "ALPHA_ONE").await;

    sock.send(WsMessage::Text(
        serde_json::json!({ "kind": "search", "sessionId": sid, "query": "ALPHA" }).to_string(),
    ))
    .await
    .expect("search");
    let first = recv_kind(&mut sock, "search").await;
    assert!(first["total"].as_u64().unwrap_or(0) >= 1, "search response: {first}");

    // 新输出到达后，搜索命中/视口高亮应随输出刷新（Output 分支触发 refresh_search_viewport）。
    sock.send(WsMessage::Text(
        serde_json::json!({ "kind": "input", "sessionId": sid, "data": "echo ALPHA_TWO\r" })
            .to_string(),
    ))
    .await
    .expect("print second");
    let refreshed = recv_kind(&mut sock, "search").await;
    assert_eq!(refreshed["query"], "ALPHA");
    assert!(refreshed["total"].as_u64().unwrap_or(0) >= 1);
    assert!(refreshed["matches"].is_array());
    sock.send(WsMessage::Text(
        serde_json::json!({ "kind": "searchClear", "sessionId": sid }).to_string(),
    ))
    .await
    .expect("search clear");
    let cleared = recv_kind(&mut sock, "search").await;
    assert_eq!(cleared["total"], 0);
}

#[tokio::test]
async fn pty_ws_search_and_selection_commands_respond() {
    let mut sock = connect_pty_socket().await;
    let sid = create_session(&mut sock, "cmd", 90, 24).await;
    let _initial = recv_render_frame(&mut sock).await;
    sock.send(WsMessage::Text(
        serde_json::json!({
            "kind": "input",
            "sessionId": sid,
            "data": "echo ALPHA_ONE & echo ALPHA_TWO\r",
        })
        .to_string(),
    ))
    .await
    .expect("print text");
    recv_frame_containing(&mut sock, "ALPHA_TWO").await;
    sock.send(WsMessage::Text(
        serde_json::json!({ "kind": "selection", "sessionId": sid, "action": "all" }).to_string(),
    ))
    .await
    .expect("select all");
    let selected = tokio::time::timeout(Duration::from_secs(10), async {
        loop {
            let frame = recv_render_frame(&mut sock).await;
            if frame.selected_cells > 0 {
                return frame;
            }
        }
    })
    .await
    .expect("select all should produce a frame with selected cells");
    assert!(selected.selected_cells > 0);

    sock.send(WsMessage::Text(
        serde_json::json!({ "kind": "selection", "sessionId": sid, "action": "clear" }).to_string(),
    ))
    .await
    .expect("clear selection");
    let cleared = tokio::time::timeout(Duration::from_secs(10), async {
        loop {
            let frame = recv_render_frame(&mut sock).await;
            if frame.selected_cells == 0 {
                return frame;
            }
        }
    })
    .await
    .expect("clear should produce a frame without selected cells");
    assert_eq!(cleared.selected_cells, 0);

    sock.send(WsMessage::Text(
        serde_json::json!({ "kind": "search", "sessionId": sid, "query": "ALPHA" }).to_string(),
    ))
    .await
    .expect("search");
    let search = recv_kind(&mut sock, "search").await;
    assert!(search["total"].as_u64().unwrap_or(0) >= 1, "search response: {search}");
    assert!(search["matches"].is_array(), "search response should include matches: {search}");
    sock.send(WsMessage::Text(
        serde_json::json!({ "kind": "searchNext", "sessionId": sid }).to_string(),
    ))
    .await
    .expect("search next");
    let next = recv_kind(&mut sock, "search").await;
    assert_eq!(next["total"], search["total"], "next keeps match total: {next}");
    sock.send(WsMessage::Text(
        serde_json::json!({ "kind": "searchClear", "sessionId": sid }).to_string(),
    ))
    .await
    .expect("search clear");
    let cleared_search = recv_kind(&mut sock, "search").await;
    assert_eq!(
        cleared_search["total"], 0,
        "search clear should report no matches: {cleared_search}"
    );
    assert_eq!(cleared_search["query"], "", "search clear should empty query: {cleared_search}");
}
