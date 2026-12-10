//! 端到端回归：外部 `clip.exe` 连续复制 N 次，断言全部进入剪贴板历史。
//!
//! 会改写系统剪贴板，故默认 `#[ignore]`；仅在明确触发时运行：
//!   cargo test -p adl-clipboard --test clipboard_capture -- --ignored --nocapture

use std::io::Write;
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use adl_clipboard::{ClipboardMonitor, ClipboardStore};

fn temp_store(tag: &str) -> ClipboardStore {
    let db_path = std::env::temp_dir().join(format!("adl-clip-e2e-{tag}.db"));
    let _ = std::fs::remove_file(&db_path);
    let db = adl_storage::Database::open(&db_path).expect("打开临时剪贴板数据库");
    db.init_schema().expect("初始化剪贴板 schema");
    let dir = std::env::temp_dir().join(format!("adl-clip-e2e-data-{tag}"));
    let _ = std::fs::remove_dir_all(&dir);
    ClipboardStore::new(db, &dir)
}

#[test]
#[ignore = "writes to the real system clipboard; run explicitly with --ignored"]
fn consecutive_clip_exe_copies_all_land_in_history() {
    let n_override = std::env::var("ADL_CLIP_E2E_N").ok().and_then(|v| v.parse().ok());
    let n = n_override.unwrap_or(40usize);
    // 大于一次通知的最大重试窗口（约 750ms），避免重读跨进下一次复制。
    const STEP_MS: u64 = 800;
    let tag = std::process::id().to_string();

    let store = Arc::new(temp_store(&tag));
    let monitor = ClipboardMonitor::new();
    let handle = monitor.spawn(store.clone());
    // 等待监听线程创建消息窗口并进入 recv。
    thread::sleep(Duration::from_millis(100));

    for i in 0..n {
        let text = format!("adl-e2e-{tag}-{i:03}");
        let mut child =
            Command::new("clip.exe").stdin(Stdio::piped()).spawn().expect("clip.exe 可用");
        child
            .stdin
            .take()
            .expect("stdin 已 pipe")
            .write_all(text.as_bytes())
            .expect("写入 clip.exe");
        assert!(child.wait().expect("等待 clip.exe").success());
        thread::sleep(Duration::from_millis(STEP_MS));
    }
    // 等最后一次复制可能触发的重试收敛。
    thread::sleep(Duration::from_millis(2000));

    let count = store.list(n + 10).expect("读取历史").len();
    assert_eq!(count, n, "连续 {n} 次复制应入库 {n} 条，实际 {count} 条");

    handle.stop();
    let dir = std::env::temp_dir().join(format!("adl-clip-e2e-data-{tag}"));
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_file(std::env::temp_dir().join(format!("adl-clip-e2e-{tag}.db")));
}
