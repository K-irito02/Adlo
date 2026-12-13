use adl_server::engine::{init_server_state, serve};
use futures::{SinkExt, StreamExt};
use serde_json::Value;
use tokio_tungstenite::MaybeTlsStream;
use tokio_tungstenite::WebSocketStream;
use tokio_tungstenite::connect_async;
use tokio_tungstenite::tungstenite::Message as WsMessage;

type Sock = WebSocketStream<MaybeTlsStream<tokio::net::TcpStream>>;

async fn connect_pty_socket() -> (Sock, u16) {
    let dir = std::env::temp_dir().join(format!("adl-ptyws-{}", uuid::Uuid::new_v4()));
    let storage = adl_server::engine::storage_from_locator(
        &adl_kernel::storage::StorageLocator::default(),
        &dir,
    );
    let state = init_server_state(&dir, storage).await.expect("init_server_state should succeed");
    let state_clone = state.clone();
    tokio::spawn(async move { serve(state_clone, 0).await });
    // Wait for the server to bind and store its port
    let port = loop {
        let p = state.server_port.load(std::sync::atomic::Ordering::Relaxed);
        if p != 0 {
            break p;
        }
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    };
    let url = format!("ws://127.0.0.1:{port}/pty");
    let (sock, _) = connect_async(&url).await.expect("ws connect to /pty should succeed");
    let _ = std::fs::remove_dir_all(&dir);
    (sock, port)
}

async fn recv_kind(sock: &mut Sock, kind: &str) -> Value {
    tokio::time::timeout(std::time::Duration::from_secs(10), async {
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

async fn recv_output_containing(sock: &mut Sock, needle: &str) -> Value {
    tokio::time::timeout(std::time::Duration::from_secs(10), async {
        loop {
            let msg = sock.next().await.expect("ws stream should stay open").expect("frame ok");
            let text = match msg {
                WsMessage::Text(t) => t,
                _ => continue,
            };
            let v: Value = serde_json::from_str(&text).expect("frame should be valid JSON");
            if v.get("kind").and_then(|k| k.as_str()) == Some("output")
                && v.get("data").and_then(|d| d.as_str()).is_some_and(|d| d.contains(needle))
            {
                return v;
            }
        }
    })
    .await
    .expect("an output frame containing the needle should arrive within the timeout")
}

fn create_frame() -> &'static str {
    r#"{"kind":"create","cols":80,"rows":24}"#
}

#[tokio::test]
async fn pty_ws_invalid_json_yields_error_frame() {
    let (mut sock, _port) = connect_pty_socket().await;
    sock.send(WsMessage::Text("not-json".into())).await.expect("send garbage");
    let err = recv_kind(&mut sock, "error").await;
    assert!(err["message"].as_str().is_some(), "error frame carries a message: {err}");
}

#[tokio::test]
async fn pty_ws_unknown_kind_yields_error_frame() {
    let (mut sock, _port) = connect_pty_socket().await;
    sock.send(WsMessage::Text(r#"{"kind":"bogus"}"#.into())).await.expect("send unknown kind");
    let err = recv_kind(&mut sock, "error").await;
    assert!(err["message"].as_str().is_some(), "error frame carries a message: {err}");
}

#[tokio::test]
async fn pty_ws_input_on_unknown_session_yields_error_frame() {
    let (mut sock, _port) = connect_pty_socket().await;
    sock.send(WsMessage::Text(r#"{"kind":"input","sessionId":"nope","data":"ls\r"}"#.into()))
        .await
        .expect("send input for missing session");
    let err = recv_kind(&mut sock, "error").await;
    assert!(err["message"].as_str().is_some(), "error frame carries a message: {err}");
}

#[tokio::test]
#[ignore = "ConPTY CreatePseudoConsole returns ERROR_INVALID_HANDLE in the non-interactive test process (verified with rust-pty 0.6: 'failed to create pseudo console (code: 2147942406)'); OS env limitation — run manually in an interactive session"]
async fn pty_ws_create_returns_session_id() {
    let (mut sock, _port) = connect_pty_socket().await;
    sock.send(WsMessage::Text(create_frame().into())).await.expect("send create");
    let created = recv_kind(&mut sock, "created").await;
    let sid = created["sessionId"].as_str().expect("created frame carries a sessionId");
    assert!(!sid.is_empty(), "sessionId should be non-empty: {created}");
}

#[tokio::test]
#[ignore = "ConPTY CreatePseudoConsole returns ERROR_INVALID_HANDLE in the non-interactive test process (verified with rust-pty 0.6); OS env limitation — run manually in an interactive session"]
async fn pty_ws_echo_round_trip() {
    let (mut sock, _port) = connect_pty_socket().await;
    sock.send(WsMessage::Text(create_frame().into())).await.expect("send create");
    let created = recv_kind(&mut sock, "created").await;
    let sid = created["sessionId"].as_str().expect("sessionId").to_string();

    sock.send(WsMessage::Text(format!(
        r#"{{"kind":"input","sessionId":"{sid}","data":"echo PING_MARKER\r"}}"#
    )))
    .await
    .expect("send input");

    recv_output_containing(&mut sock, "PING_MARKER").await;
}

/// 输出合批 + EOF 尾批的回归保护。
///
/// 与上面两条同为 `#[ignore]`（需要交互式 ConPTY）。判据：
///   - 帧数与均值：去掉 `adl-pty::coalesce` 接线后逐行成帧，帧数接近行数、均值跌到数百字节；
///   - 尾行 sentinel：正常情况下 shell 退出的瞬间它仍在合批器里（8 ms 窗口内、未达 32 KiB），
///     删掉 `session_manager.rs` 的「EOF 前发尾批」后会丢，sentinel 断言判红。
///     已知边界：若机器慢到 8 ms 窗口先触发、或尾段恰好跨过 32 KiB 阈值，sentinel 可能
///     提前落地，此时该断言不再区分「有无尾批」——帧数/均值判据仍独立有效。
#[tokio::test]
#[ignore = "ConPTY CreatePseudoConsole returns ERROR_INVALID_HANDLE in the non-interactive test process (verified with rust-pty 0.6); OS env limitation — run manually in an interactive session"]
async fn pty_ws_coalesces_burst_output_and_flushes_tail_before_terminated() {
    let (mut sock, _port) = connect_pty_socket().await;
    sock.send(WsMessage::Text(r#"{"kind":"create","shell":"cmd","cols":100,"rows":30}"#.into()))
        .await
        .expect("send create");
    let created = recv_kind(&mut sock, "created").await;
    let sid = created["sessionId"].as_str().expect("sessionId").to_string();

    // 约 8000 行 × 70 列 ≈ 560 KiB，随后立即打印 sentinel 并退出：
    // 括号分组让 `& echo ... & exit` 在循环结束后执行，而不是进入循环体。
    sock.send(WsMessage::Text(format!(
        r#"{{"kind":"input","sessionId":"{sid}","data":"(for /L %i in (1,1,8000) do @echo 0123456789012345678901234567890123456789012345678901234567890123456789) & echo TAIL_SENTINEL_ADL & exit\r"}}"#
    )))
    .await
    .expect("send input");

    let deadline = tokio::time::Instant::now() + std::time::Duration::from_secs(60);
    let mut frames = 0usize;
    let mut bytes = 0usize;
    let mut saw_tail_after_burst = false;
    let mut saw_terminated = false;
    loop {
        let remaining = deadline.saturating_duration_since(tokio::time::Instant::now());
        if remaining.is_zero() {
            break;
        }
        match tokio::time::timeout(remaining, sock.next()).await {
            Ok(Some(Ok(WsMessage::Text(text)))) => {
                let value: Value = serde_json::from_str(&text).expect("frame should be valid JSON");
                match value.get("kind").and_then(|k| k.as_str()) {
                    Some("output") => {
                        frames += 1;
                        let data = value.get("data").and_then(|d| d.as_str()).unwrap_or("");
                        bytes += data.len();
                        // 命令回显也会包含 sentinel 文本，但发生在洪峰之前；
                        // 只有「洪峰之后」命中才证明尾批被发出来了。
                        if data.contains("TAIL_SENTINEL_ADL") && bytes > 400_000 {
                            saw_tail_after_burst = true;
                        }
                    },
                    Some("terminated") => {
                        saw_terminated = true;
                        break;
                    },
                    _ => {},
                }
            },
            Ok(Some(Ok(_))) => continue,
            Ok(Some(Err(_))) | Ok(None) => break,
            Err(_) => break,
        }
    }

    assert!(bytes > 400_000, "expected the burst output to arrive, got {bytes} bytes");
    // 合批后平均帧远大于「一行一帧」（实测约 13 KiB/帧、约 150 帧）；去掉合批接线后
    // 帧数会接近行数、均值跌到数百字节。
    let avg = bytes / frames.max(1);
    assert!(frames < 1000, "coalesced output should use few frames, got {frames}");
    assert!(avg > 2048, "coalesced frames should average > 2 KiB, got {avg} bytes/frame");
    assert!(saw_tail_after_burst, "the tail batch must be flushed after the burst");
    assert!(saw_terminated, "the session should report terminated after exit");
}
