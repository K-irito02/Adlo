//! 系统剪贴板变化监听器。
//!
//! 基于 `clipboard-win` 的 `monitor` feature（`AddClipboardFormatListener` 消息窗口）。
//! `Monitor` 必须在其自身线程中创建并消费（不可跨线程移动），因此 `spawn` 在后台线程
//! 内新建 `Monitor`，并把 `Shutdown` 句柄经通道回传给外部用于优雅停止。变化事件到达时
//! 调用 `crate::read::read_current` 读取并入库，新条目对外广播 `Some(id)`，去重合并广播
//! `None`。
//!
//! 通知到达瞬间读通道可能处于瞬态（`GetClipboardData` 报「线程没有打开的剪贴板」，
//! `read_current` 归为 `Ok(None)`）。因此一次通知会按退避重读几次，仍为空才判定真空；
//! 并用剪贴板序号做一致性判据：首读成功但序号在通知与读取之间变化时只跳过本次广播
//! （条目已入库，内容当时确实在剪贴板上），避免把已被下一次复制取代的旧 id 当作当前条目广播。

use std::sync::{Arc, mpsc};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use adl_errors::AppError;
use adl_types::types::clipboard::ClipboardItem;
use clipboard_win::monitor::{Monitor, Shutdown};
use tokio::sync::broadcast;

use crate::read::{current_seq, read_current};
use crate::store::ClipboardStore;

/// 监听系统剪贴板变化；变化时入库，并通过 broadcast 对外发布新条目 id。
pub struct ClipboardMonitor {
    tx: broadcast::Sender<Option<String>>,
}

impl ClipboardMonitor {
    /// 创建监听器（尚未启动）。`broadcast` 容量取 128，落后消费者会被 `Lagged` 跳过。
    pub fn new() -> Self {
        let (tx, _rx) = broadcast::channel(128);
        Self { tx }
    }

    /// 订阅剪贴板变化事件：`Some(id)` 表示新条目，`None` 表示去重合并。
    pub fn subscribe(&self) -> broadcast::Receiver<Option<String>> {
        self.tx.subscribe()
    }

    /// 在后台线程启动监听。`store` 需可跨线程共享（`adl-storage::Database` 为 r2d2 连接池，
    /// `ClipboardStore` 是 `Send + Sync`）。
    ///
    /// 返回句柄；调用 `ClipboardMonitorHandle::stop()`（或让其 Drop）可请求停止并回收线程。
    pub fn spawn(self, store: Arc<ClipboardStore>) -> ClipboardMonitorHandle {
        let tx = self.tx;
        let (stop_tx, stop_rx) = mpsc::channel::<Shutdown>();

        let handle = thread::spawn(move || {
            tracing::info!("clipboard monitor: listener thread started");
            // Monitor 必须在创建它的线程中消费；无法创建则记录后退出（剪贴板监听不可用）。
            let mut monitor = match Monitor::new() {
                Ok(m) => {
                    tracing::info!("clipboard monitor: format listener created");
                    m
                },
                Err(error) => {
                    tracing::error!(
                        error = %error,
                        "clipboard monitor: failed to create format listener"
                    );
                    return;
                },
            };
            // 把 Shutdown 句柄交给外部，便于外部 drop 触发优雅停止。
            if stop_tx.send(monitor.shutdown_channel()).is_err() {
                tracing::warn!("clipboard monitor: shutdown channel dropped before start");
                return;
            }
            loop {
                match monitor.recv() {
                    // Ok(true)：收到新的剪贴板变化事件 → 读取入库并广播。
                    Ok(true) => {
                        tracing::debug!("clipboard monitor: change received");
                        handle_change(&tx, &store);
                    },
                    // Ok(false)：Shutdown 已触发，退出循环。
                    Ok(false) => {
                        tracing::debug!("clipboard monitor: shutdown received");
                        break;
                    },
                    // 监听错误：记录后退出，避免空转。
                    Err(error) => {
                        tracing::error!(error = %error, "clipboard monitor: recv failed");
                        break;
                    },
                }
            }
        });

        ClipboardMonitorHandle { stop_rx: Some(stop_rx), handle: Some(handle) }
    }
}

impl Default for ClipboardMonitor {
    fn default() -> Self {
        Self::new()
    }
}

/// 一次通知的重读计划：首次读取 + 最多 4 次重试（共 5 次读取）。
/// 首次不等待，其余四次读取前依次睡眠 50 / 100 / 200 / 400ms，总退避约 750ms。
const READ_RETRY_DELAYS: [u64; 4] = [50, 100, 200, 400];

/// 一次通知的读取：读到空（`Ok(None)`，含被 `read_current` 归为空的瞬态读失败）
/// 时按退避重读，仍为空才判定真空。`Err` 是真正的读取/入库错误，不重试，只告警一次。
///
/// `seq_at_notify` 是通知到达时的剪贴板序号：若读取期间序号又变了，说明内容已被
/// 下一次复制覆盖，本次条目已过期——不广播旧 id，交给下一条通知处理。
///
/// 读取函数 / 睡眠 / 序号查询全部由参数注入，便于用假实现锁住重试与一致性语义。
fn read_after_notification<F, S, Q>(
    seq_at_notify: Option<u32>,
    mut read: F,
    mut sleep: S,
    seq_now: Q,
) -> Option<(ClipboardItem, bool)>
where
    F: FnMut() -> Result<Option<(ClipboardItem, bool)>, AppError>,
    S: FnMut(Duration),
    Q: Fn() -> Option<u32>,
{
    for attempt in 0..=READ_RETRY_DELAYS.len() {
        if attempt > 0 {
            sleep(Duration::from_millis(READ_RETRY_DELAYS[attempt - 1]));
        }
        match read() {
            Ok(Some(found)) => {
                // 只对「首读即成功」的路径做一致性判据：此时序号变化意味着内容在
                // 通知与读取之间又被覆盖了，这条已入库的条目已过期，不广播旧 id。
                // 重试路径读到的就是当前内容（序号本可能因等待而正常前进），不再判旧。
                if attempt == 0 {
                    if let (Some(before), Some(after)) = (seq_at_notify, seq_now()) {
                        if before != after {
                            tracing::debug!(
                                seq_before = before,
                                seq_after = after,
                                "clipboard monitor: content changed during read, skipping stale item"
                            );
                            return None;
                        }
                    }
                }
                return Some(found);
            },
            Ok(None) => {
                // 最后一次空读后循环随即结束，用 will_retry 如实标注是否还会重试，
                // 避免同一次通知先报「retrying」再报「exhausted」。
                let will_retry = attempt < READ_RETRY_DELAYS.len();
                tracing::debug!(attempt = attempt + 1, will_retry, "clipboard monitor: empty read");
            },
            Err(error) => {
                // 读取/入库失败不中断监听，但必须留下可诊断的痕迹。
                tracing::warn!(error = %error, "clipboard monitor: read/store failed");
                return None;
            },
        }
    }
    tracing::debug!(
        attempts = READ_RETRY_DELAYS.len() + 1,
        seq = ?seq_at_notify,
        "clipboard monitor: read exhausted, treating clipboard as empty"
    );
    None
}

/// 处理一次剪贴板变化：读取入库并按新/旧广播。
fn handle_change(tx: &broadcast::Sender<Option<String>>, store: &ClipboardStore) {
    let outcome =
        read_after_notification(current_seq(), || read_current(store), thread::sleep, current_seq);
    match outcome {
        Some((item, true)) => {
            let _ = tx.send(Some(item.id));
        },
        Some((_, false)) => {
            let _ = tx.send(None);
        },
        None => {},
    }
}

/// 监听线程句柄：持有 `Shutdown` 接收端与 `JoinHandle`，用于优雅停止与回收。
pub struct ClipboardMonitorHandle {
    stop_rx: Option<mpsc::Receiver<Shutdown>>,
    handle: Option<JoinHandle<()>>,
}

impl ClipboardMonitorHandle {
    /// 请求停止监听并等待线程退出。
    pub fn stop(mut self) {
        self.request_stop();
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }

    fn request_stop(&mut self) {
        // 取出外发的 Shutdown 并 drop：drop 会 PostMessage 触发监听窗停止。
        if let Some(rx) = self.stop_rx.take() {
            if let Ok(shutdown) = rx.recv() {
                drop(shutdown);
            }
        }
    }
}

impl Drop for ClipboardMonitorHandle {
    fn drop(&mut self) {
        // 有线程存活时非阻塞尝试触发停止，避免监听线程遗留。
        if self.handle.as_ref().is_some_and(JoinHandle::is_finished) {
            return;
        }
        self.request_stop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    /// 构造一个可安全丢弃的临时 `ClipboardStore`（复用 store::tests 的建库逻辑）。
    fn temp_store(name: &str) -> ClipboardStore {
        let db_path = std::env::temp_dir().join(format!("clip-monitor-{name}.db"));
        let _ = std::fs::remove_file(&db_path);
        let db = adl_storage::Database::open(&db_path).unwrap();
        db.init_schema().unwrap();
        let dir = std::env::temp_dir().join(format!("clip-monitor-data-{name}"));
        let _ = std::fs::remove_dir_all(&dir);
        ClipboardStore::new(db, &dir)
    }

    #[test]
    fn subscribe_returns_a_receiver() {
        let m = ClipboardMonitor::new();
        let mut rx = m.subscribe();
        // 尚无事件广播 → 空。
        assert!(matches!(rx.try_recv(), Err(broadcast::error::TryRecvError::Empty)));
    }

    #[test]
    fn spawn_can_be_stopped_without_hanging() {
        let store = temp_store("stop");
        let monitor = ClipboardMonitor::new();
        let handle = monitor.spawn(Arc::new(store));
        // 给监听线程一点时间创建消息窗口并进入 recv。
        thread::sleep(Duration::from_millis(50));
        handle.stop(); // 不应挂起（存在收敛的 Shutdown / join）
        let dir = std::env::temp_dir().join("clip-monitor-data-stop");
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_file(std::env::temp_dir().join("clip-monitor-stop.db"));
    }

    #[test]
    fn handle_drop_signals_shutdown() {
        let store = temp_store("drop");
        let monitor = ClipboardMonitor::new();
        let handle = monitor.spawn(Arc::new(store));
        thread::sleep(Duration::from_millis(30));
        drop(handle); // Drop 应触发 request_stop，不挂起
        let dir = std::env::temp_dir().join("clip-monitor-data-drop");
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_file(std::env::temp_dir().join("clip-monitor-drop.db"));
    }

    #[test]
    fn store_is_send_sync() {
        // 编译期确认 ClipboardStore 可跨线程共享（监听线程持有其引用）。
        fn assert_send<T: Send>() {}
        fn assert_sync<T: Sync>() {}
        assert_send::<Arc<ClipboardStore>>();
        assert_sync::<Arc<ClipboardStore>>();
    }

    fn test_item(id: &str) -> ClipboardItem {
        use adl_types::types::clipboard::ClipboardKind;
        ClipboardItem {
            id: id.into(),
            kind: ClipboardKind::Text,
            content: Some(id.into()),
            digest: None,
            image_path: None,
            thumb_path: None,
            image_width: None,
            image_height: None,
            image_bytes: None,
            html_path: None,
            rtf_path: None,
            source_app: None,
            created_at: 0,
        }
    }

    /// 前两次读到空、第三次成功：必须重读到内容，且只睡眠两次（50/100ms）。
    #[test]
    fn retries_empty_reads_until_content_arrives() {
        let calls = std::cell::Cell::new(0);
        let sleeps = std::cell::RefCell::new(Vec::new());
        let outcome = read_after_notification(
            Some(7),
            || {
                calls.set(calls.get() + 1);
                if calls.get() < 3 { Ok(None) } else { Ok(Some((test_item("ok"), true))) }
            },
            |d| sleeps.borrow_mut().push(d),
            || Some(7),
        );
        assert_eq!(outcome.map(|(item, is_new)| (item.id, is_new)), Some(("ok".to_string(), true)));
        assert_eq!(calls.get(), 3);
        assert_eq!(*sleeps.borrow(), vec![Duration::from_millis(50), Duration::from_millis(100)]);
    }

    /// 五次读取全空：判定真空并返回 None；读 5 次，退避依次 50/100/200/400ms。
    #[test]
    fn exhausts_retries_and_treats_as_empty() {
        let calls = std::cell::Cell::new(0);
        let sleeps = std::cell::RefCell::new(Vec::new());
        let outcome = read_after_notification(
            None,
            || {
                calls.set(calls.get() + 1);
                Ok(None)
            },
            |d| sleeps.borrow_mut().push(d),
            || None,
        );
        assert!(outcome.is_none());
        // 首次读取 + 4 次重试（共 5 次读取），退避序列由下面一行精确断言。
        assert_eq!(calls.get(), READ_RETRY_DELAYS.len() + 1);
        assert_eq!(
            *sleeps.borrow(),
            vec![
                Duration::from_millis(50),
                Duration::from_millis(100),
                Duration::from_millis(200),
                Duration::from_millis(400),
            ]
        );
    }

    /// 真正的读取/入库错误不重试：读 1 次、不睡眠、返回 None。
    #[test]
    fn does_not_retry_real_errors() {
        let calls = std::cell::Cell::new(0);
        let sleeps = std::cell::Cell::new(0);
        let outcome = read_after_notification(
            Some(1),
            || {
                calls.set(calls.get() + 1);
                Err(AppError::Io("boom".into()))
            },
            |_| sleeps.set(sleeps.get() + 1),
            || Some(1),
        );
        assert!(outcome.is_none());
        assert_eq!(calls.get(), 1);
        assert_eq!(sleeps.get(), 0);
    }

    /// 首读期间剪贴板序号变化：内容已被下一次复制覆盖，跳过旧条目不广播。
    #[test]
    fn skips_stale_item_when_sequence_changed_during_read() {
        let outcome = read_after_notification(
            Some(10),
            || Ok(Some((test_item("stale"), true))),
            |_| {},
            || Some(11),
        );
        assert!(outcome.is_none());
    }

    /// 重试路径不判旧：等待期间序号正常前进，读到的当前内容必须保留。
    #[test]
    fn retry_path_keeps_current_item_even_if_sequence_advanced() {
        let calls = std::cell::Cell::new(0);
        let outcome = read_after_notification(
            Some(10),
            || {
                calls.set(calls.get() + 1);
                if calls.get() == 1 { Ok(None) } else { Ok(Some((test_item("current"), true))) }
            },
            |_| {},
            || Some(11),
        );
        assert_eq!(outcome.map(|(item, _)| item.id), Some("current".to_string()));
    }
}
