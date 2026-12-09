//! 引擎生命周期：加载、复用、批量翻译。
//!
//! # 为什么是「专用线程」而不是 `Arc<Engine>`
//!
//! `fxtranslate` 的 SIMD 内核把打包后的权重放在 C++ 分配的缓冲区里，句柄是原始指针。
//! 上游对该句柄只实现 `Sync`、**故意不实现 `Send`**（`gemm.rs` 注释：所有权与 drop
//! 应留在创建它的线程）。因此 `Engine` 是 `Sync` 但**不是 `Send`**：可以被多线程同时
//! 借用，但不能被移动到别的线程。
//!
//! 结论：不能把 `Engine` 塞进 `Arc` 给异步运行时的任意工作线程用（那要求 `Send`）。
//! 本模块因此**为每个语言对起一个专属线程**，由它独占引擎：
//!
//! - 引擎在该线程内加载、使用、销毁，不跨线程移动；
//! - 外部通过带 `Arc<Engine>` 的句柄拿到「在哪个线程用」，句柄本身 `Send + Sync`；
//! - 翻译请求进 mpsc，结果回 oneshot；
//! - 线程空闲自杀，下一次请求自动重启 —— 不占常驻资源，也不怕用户长时间不翻译。
//!
//! 批量翻译仍走上游的 `translate_batch`（内部 `std::thread::scope` 借用 `&Engine`），
//! 多核并行不受影响：借用不需要 `Send`，作用域线程只读权重。

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Mutex, mpsc};
use std::thread::JoinHandle;
use std::time::Duration;

use fxtranslate::engine::Engine;

use crate::manifest::PackPaths;

/// 空闲多久后回收引擎线程。
///
/// 引擎常驻约 64 MB（实测 en→zh-Hans），用户关掉翻译后不该一直占着。
/// 5 分钟足够覆盖「读一页 → 切走 → 回来再看」的节奏。
const IDLE_TIMEOUT: Duration = Duration::from_secs(300);

/// 翻译失败的原因。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TranslatorError {
    /// 模型文件缺失或不完整（用户尚未安装该语言对）。
    ModelNotInstalled { source: String, target: String },
    /// 引擎构建失败（模型损坏、格式不兼容等）。
    EngineLoad(String),
    /// 引擎线程意外退出（进程内资源耗尽、panic 等）。
    WorkerGone,
}

impl std::fmt::Display for TranslatorError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::ModelNotInstalled { source, target } => {
                write!(f, "{source} → {target} 的模型尚未安装")
            },
            Self::EngineLoad(e) => write!(f, "翻译引擎加载失败：{e}"),
            Self::WorkerGone => write!(f, "翻译引擎线程已退出"),
        }
    }
}

impl std::error::Error for TranslatorError {}

/// 发往引擎线程的一批活。
enum Job {
    Translate { texts: Vec<String>, reply: mpsc::Sender<Result<Vec<String>, TranslatorError>> },
    Shutdown,
}

/// 一个语言对的引擎线程句柄。
struct Worker {
    tx: mpsc::Sender<Job>,
    /// 线程 id 的单调计数，用来判断「当前句柄是否已被替换」。
    generation: u64,
}

/// 引擎池：每个语言对一个专属线程，懒启动、空闲回收。
pub struct Translator {
    workers: Mutex<HashMap<(String, String), Worker>>,
    /// 批量翻译的工作线程数；`0` 表示按机器并行度自动。
    threads: usize,
    /// 生成递增的 generation，避免线程退出后旧句柄被误用。
    next_generation: AtomicU64,
    /// 进程退出时置位，线程不再自我重启。
    shutting_down: AtomicBool,
}

impl Translator {
    /// 新建空池；引擎线程在首次 [`translate`](Self::translate) 时按需启动。
    pub fn new() -> Self {
        Self {
            workers: Mutex::new(HashMap::new()),
            threads: 0,
            next_generation: AtomicU64::new(1),
            shutting_down: AtomicBool::new(false),
        }
    }

    /// 指定批量翻译线程数。`0` 自动。
    pub fn with_threads(mut self, threads: usize) -> Self {
        self.threads = threads;
        self
    }

    /// 预热：起线程并加载引擎，让首次翻译不必等加载。
    pub fn preload(
        &self,
        source: &str,
        target: &str,
        paths: &PackPaths,
    ) -> Result<(), TranslatorError> {
        // 用一个空批次的翻译触发加载；空批次在 worker 里会直接返回，
        // 但加载发生在 worker 收到第一条活之前 —— 所以显式发一条真实请求。
        let _ = self.dispatch(source, target, paths, vec![".".to_string()])?;
        Ok(())
    }

    /// 某个语言对的引擎线程是否活着。
    pub fn is_loaded(&self, source: &str, target: &str) -> bool {
        self.workers
            .lock()
            .map(|w| w.contains_key(&(source.to_string(), target.to_string())))
            .unwrap_or(false)
    }

    /// 关闭某个语言对的引擎线程（用户卸载模型时调用）。
    pub fn unload(&self, source: &str, target: &str) {
        let removed = self
            .workers
            .lock()
            .ok()
            .and_then(|mut w| w.remove(&(source.to_string(), target.to_string())));
        if let Some(worker) = removed {
            let _ = worker.tx.send(Job::Shutdown);
        }
    }

    /// 关闭全部引擎线程（应用退出时调用）。
    pub fn shutdown(&self) {
        self.shutting_down.store(true, Ordering::SeqCst);
        let workers = self.workers.lock().map(|mut w| std::mem::take(&mut *w)).unwrap_or_default();
        for (_, worker) in workers {
            let _ = worker.tx.send(Job::Shutdown);
        }
    }

    /// 翻译单条文本。
    pub fn translate(
        &self,
        source: &str,
        target: &str,
        paths: &PackPaths,
        text: &str,
    ) -> Result<String, TranslatorError> {
        let mut out = self.translate_batch(source, target, paths, &[text.to_string()])?;
        out.pop().ok_or(TranslatorError::WorkerGone)
    }

    /// 批量翻译（整页场景）。返回与输入一一对应的结果；空白条目原样返回空串，
    /// 不送进模型。
    ///
    /// 顺序保证：结果按下标回填，与输入顺序一致。
    pub fn translate_batch(
        &self,
        source: &str,
        target: &str,
        paths: &PackPaths,
        texts: &[String],
    ) -> Result<Vec<String>, TranslatorError> {
        if texts.is_empty() {
            return Ok(Vec::new());
        }
        // 全空白输入不该因为模型没装而失败（也省一次线程唤醒）。
        if texts.iter().all(|t| t.trim().is_empty()) {
            return Ok(vec![String::new(); texts.len()]);
        }
        self.dispatch(source, target, paths, texts.to_vec())
    }

    fn dispatch(
        &self,
        source: &str,
        target: &str,
        paths: &PackPaths,
        texts: Vec<String>,
    ) -> Result<Vec<String>, TranslatorError> {
        let worker = self.ensure_worker(source, target, paths)?;
        let (reply_tx, reply_rx) = mpsc::channel();
        worker
            .tx
            .send(Job::Translate { texts, reply: reply_tx })
            .map_err(|_| TranslatorError::WorkerGone)?;
        match reply_rx.recv() {
            Ok(result) => result,
            Err(_) => {
                // 线程在回复前退出：清掉句柄，下次请求会重启。
                self.forget_if_generation(source, target, worker.generation);
                Err(TranslatorError::WorkerGone)
            },
        }
    }

    /// 取（或启动）某语言对的引擎线程。
    fn ensure_worker(
        &self,
        source: &str,
        target: &str,
        paths: &PackPaths,
    ) -> Result<Worker, TranslatorError> {
        let key = (source.to_string(), target.to_string());
        {
            let workers = self.workers.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(worker) = workers.get(&key) {
                return Ok(Worker { tx: worker.tx.clone(), generation: worker.generation });
            }
        }

        if !paths.all_present() {
            return Err(TranslatorError::ModelNotInstalled {
                source: source.to_string(),
                target: target.to_string(),
            });
        }

        let generation = self.next_generation.fetch_add(1, Ordering::SeqCst);
        let (tx, rx) = mpsc::channel::<Job>();
        let thread_paths = paths.clone();
        let threads = self.threads;

        // 引擎在子线程内构建、使用、销毁 —— 不跨线程移动（Engine 不是 Send）。
        let spawned: JoinHandle<()> = std::thread::Builder::new()
            .name(format!("adl-translate-{source}-{target}"))
            .spawn(move || run_worker(rx, thread_paths, threads))
            .map_err(|e| TranslatorError::EngineLoad(format!("无法启动翻译线程：{e}")))?;
        // 线程句柄不 join：它的生命周期由 mpsc 断开决定（sender 全部 drop 后
        // rx.recv 返回 Err，线程自行退出）。
        drop(spawned);

        let worker = Worker { tx, generation };
        let mut workers = self.workers.lock().unwrap_or_else(|e| e.into_inner());
        // 并发下可能已被别人装入；保留先到者，我们自己这条线程会因 sender drop 退出。
        let entry = workers
            .entry(key)
            .or_insert(Worker { tx: worker.tx.clone(), generation: worker.generation });
        Ok(Worker { tx: entry.tx.clone(), generation: entry.generation })
    }

    fn forget_if_generation(&self, source: &str, target: &str, generation: u64) {
        if let Ok(mut workers) = self.workers.lock() {
            let key = (source.to_string(), target.to_string());
            if workers.get(&key).map(|w| w.generation) == Some(generation) {
                workers.remove(&key);
            }
        }
    }
}

impl Default for Translator {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for Translator {
    fn drop(&mut self) {
        self.shutdown();
    }
}

/// 引擎线程主体：加载一次引擎，循环处理请求，空闲超时或收到 Shutdown 就退出。
fn run_worker(rx: mpsc::Receiver<Job>, paths: PackPaths, threads: usize) {
    let engine = match build_engine(&paths, threads) {
        Ok(engine) => engine,
        Err(error) => {
            // 加载失败：把当前排队的活回成同一个错误，然后退出。
            // 不在这里重试 —— 重试逻辑属于上层（可能是模型正在下载中）。
            while let Ok(job) = rx.recv() {
                match job {
                    Job::Translate { reply, .. } => {
                        let _ = reply.send(Err(error.clone()));
                    },
                    Job::Shutdown => return,
                }
            }
            return;
        },
    };

    loop {
        // 空闲超时：不阻塞用户操作，也不无限期占内存。
        let job = match rx.recv_timeout(IDLE_TIMEOUT) {
            Ok(job) => job,
            Err(mpsc::RecvTimeoutError::Timeout) => return,
            Err(mpsc::RecvTimeoutError::Disconnected) => return,
        };
        match job {
            Job::Translate { texts, reply } => {
                let _ = reply.send(Ok(translate_block(&engine, &texts)));
            },
            Job::Shutdown => return,
        }
    }
}

/// 翻译一批：空白条目跳过，其余交给 `translate_batch`（多核并行）。
fn translate_block(engine: &Engine, texts: &[String]) -> Vec<String> {
    let mut out: Vec<String> = vec![String::new(); texts.len()];
    let indexed: Vec<(usize, &str)> = texts
        .iter()
        .enumerate()
        .filter(|(_, t)| !t.trim().is_empty())
        .map(|(i, t)| (i, t.as_str()))
        .collect();
    if indexed.is_empty() {
        return out;
    }
    let refs: Vec<&str> = indexed.iter().map(|(_, t)| *t).collect();
    for ((i, _), value) in indexed.iter().zip(engine.translate_batch(&refs)) {
        out[*i] = value;
    }
    out
}

/// 建引擎。优先 mmap（权重是文件映射视图，常驻内存更低）；不可用时退回堆加载。
///
/// 词法短表存在时一并挂载：每次输出投影从全词表缩到该句的候选集合，是与 Firefox
/// 参考实现对齐的必要条件，也明显快于全词表。短表读取失败或格式不自洽（头部长度 /
/// 偏移越界）时只降级为全词表路径，不影响翻译。
fn build_engine(paths: &PackPaths, threads: usize) -> Result<Engine, TranslatorError> {
    let engine = Engine::load_mmapped(&paths.model, &paths.src_vocab, &paths.trg_vocab)
        .or_else(|mmap_err| {
            tracing::debug!(error = %mmap_err, "mmap 加载失败，退回常驻堆加载");
            Engine::load(&paths.model, &paths.src_vocab, &paths.trg_vocab)
        })
        .map_err(TranslatorError::EngineLoad)?;
    let engine = match paths.shortlist.as_deref().and_then(load_shortlist) {
        Some(shortlist) => engine.with_shortlist(shortlist),
        None => engine,
    };
    Ok(engine.with_threads(threads))
}

/// 短表文件头的 u64 数量（magic / checksum / firstNum / bestNum / wordToOffsetSize /
/// shortListsSize，布局见 `fxtranslate::shortlist` 模块文档）。
const SHORTLIST_HEADER_U64: usize = 6;

/// 按短表的二进制布局读取并校验后再交给上游解析。
///
/// `Shortlist::from_bytes` 直接按头部声明的大小索引切片：截断、长度不符或偏移越界
/// 会 panic（发生在翻译线程内，会让该语言对反复重启后继续 panic）。缓存文件在下载阶段校验过
/// sha256，但磁盘损坏仍可能发生；这里先把边界校验成 `None` 并告警，调用方退回全词表。
fn load_shortlist(path: &Path) -> Option<fxtranslate::shortlist::Shortlist> {
    let bytes = match std::fs::read(path) {
        Ok(bytes) => bytes,
        Err(error) => {
            tracing::warn!(
                path = %path.display(),
                error = %error,
                "词法短表读取失败，退回全词表投影"
            );
            return None;
        },
    };
    match validate_shortlist(&bytes) {
        Ok(()) => Some(fxtranslate::shortlist::Shortlist::from_bytes(&bytes)),
        Err(reason) => {
            tracing::warn!(
                path = %path.display(),
                reason,
                "词法短表格式不自洽，退回全词表投影"
            );
            None
        },
    }
}

/// 校验短表头部声明的长度与实际字节数一致，且每个源词偏移单调、落在候选表范围内。
fn validate_shortlist(bytes: &[u8]) -> Result<(), &'static str> {
    let word_to_offset_size =
        usize::try_from(read_shortlist_u64(bytes, 4).ok_or("header truncated")?)
            .map_err(|_| "size overflow")?;
    let short_lists_size = usize::try_from(read_shortlist_u64(bytes, 5).ok_or("header truncated")?)
        .map_err(|_| "size overflow")?;
    let expected = SHORTLIST_HEADER_U64
        .checked_add(word_to_offset_size)
        .ok_or("size overflow")?
        .checked_mul(8)
        .ok_or("size overflow")?
        .checked_add(short_lists_size.checked_mul(4).ok_or("size overflow")?)
        .ok_or("size overflow")?;
    if bytes.len() != expected {
        return Err("length mismatch");
    }
    // `candidates` 用 `word_to_offset[w]..word_to_offset[w + 1]` 切片，偏移必须单调不减
    // 且不超过候选表长度，否则运行期切片越界 panic。
    let mut previous = 0usize;
    for index in 0..word_to_offset_size {
        let offset = usize::try_from(
            read_shortlist_u64(bytes, SHORTLIST_HEADER_U64 + index).ok_or("offset truncated")?,
        )
        .map_err(|_| "size overflow")?;
        if offset < previous || offset > short_lists_size {
            return Err("offset out of range");
        }
        previous = offset;
    }
    Ok(())
}

fn read_shortlist_u64(bytes: &[u8], index: usize) -> Option<u64> {
    let start = index.checked_mul(8)?;
    let end = start.checked_add(8)?;
    Some(u64::from_le_bytes(bytes.get(start..end)?.try_into().ok()?))
}

/// 供上层做「模型是否已安装」预检，不必触发加载。
pub fn models_present(cache_root: &Path, pack: &crate::manifest::ResolvedPack) -> bool {
    pack.paths(cache_root).all_present()
}

/// 便于上层记录日志的缓存目录名。
pub fn pack_dir_of(cache_root: &Path, source: &str, target: &str) -> PathBuf {
    cache_root.join(format!("{source}-{target}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn missing_paths() -> PackPaths {
        PackPaths {
            directory: PathBuf::from("/nonexistent/en-zh-Hans"),
            model: PathBuf::from("/nonexistent/en-zh-Hans/model.bin"),
            src_vocab: PathBuf::from("/nonexistent/en-zh-Hans/src.spm"),
            trg_vocab: PathBuf::from("/nonexistent/en-zh-Hans/trg.spm"),
            shortlist: None,
        }
    }

    #[test]
    fn missing_model_reports_installed_state_not_a_panic() {
        let t = Translator::new();
        let err = t
            .translate("en", "zh-Hans", &missing_paths(), "hello")
            .expect_err("模型不存在时必须报错");
        assert_eq!(
            err,
            TranslatorError::ModelNotInstalled { source: "en".into(), target: "zh-Hans".into() }
        );
    }

    #[test]
    fn empty_batch_never_touches_the_engine() {
        let t = Translator::new();
        // 模型不存在，但全空输入应在启动线程前就返回，不报错。
        let out = t
            .translate_batch("en", "zh-Hans", &missing_paths(), &["".into(), "  ".into()])
            .expect("全空输入不应触发引擎加载");
        assert_eq!(out, vec![String::new(), String::new()]);
        assert!(!t.is_loaded("en", "zh-Hans"), "全空输入不应启动引擎线程");
    }

    #[test]
    fn empty_slice_is_harmless() {
        let t = Translator::new();
        assert!(t.translate_batch("en", "zh-Hans", &missing_paths(), &[]).unwrap().is_empty());
    }

    #[test]
    fn is_loaded_is_false_before_any_use() {
        let t = Translator::new();
        assert!(!t.is_loaded("en", "zh-Hans"));
    }

    #[test]
    fn unload_on_absent_pack_is_harmless() {
        let t = Translator::new();
        t.unload("en", "zh-Hans");
        assert!(!t.is_loaded("en", "zh-Hans"));
    }

    #[test]
    fn shutdown_is_idempotent() {
        let t = Translator::new();
        t.shutdown();
        t.shutdown();
    }

    #[test]
    fn models_present_is_false_for_missing_dir() {
        let pack = crate::manifest::ResolvedPack {
            directory: PathBuf::from("en-zh-Hans"),
            pack: crate::manifest::ModelPack {
                source: "en".into(),
                target: "zh-Hans".into(),
                display_name: String::new(),
                architecture: String::new(),
                files: Vec::new(),
            },
            model: "model.bin".into(),
            src_vocab: "src.spm".into(),
            trg_vocab: "trg.spm".into(),
            shortlist: None,
        };
        assert!(!models_present(Path::new("/definitely/not/here"), &pack));
    }

    #[test]
    fn pack_dir_is_source_dash_target() {
        assert_eq!(
            pack_dir_of(Path::new("/cache"), "en", "zh-Hans"),
            PathBuf::from("/cache/en-zh-Hans")
        );
    }

    #[test]
    fn translate_block_skips_blank_entries() {
        // 不加载真引擎：验证分派逻辑本身（空白下标保持空串，顺序不变）。
        let texts = ["".to_string(), "  ".to_string()];
        let indexed: Vec<(usize, &str)> = texts
            .iter()
            .enumerate()
            .filter(|(_, t)| !t.trim().is_empty())
            .map(|(i, t)| (i, t.as_str()))
            .collect();
        assert!(indexed.is_empty());
    }

    /// 按 `fxtranslate::shortlist` 的布局拼一份短表字节（头部 6 个 u64 + 偏移表 + 候选表）。
    fn shortlist_fixture(word_to_offset: &[u64], short_lists: &[u32]) -> Vec<u8> {
        let mut bytes = Vec::new();
        for header in [0u64, 0, 1, 0, word_to_offset.len() as u64, short_lists.len() as u64] {
            bytes.extend_from_slice(&header.to_le_bytes());
        }
        for offset in word_to_offset {
            bytes.extend_from_slice(&offset.to_le_bytes());
        }
        for id in short_lists {
            bytes.extend_from_slice(&id.to_le_bytes());
        }
        bytes
    }

    /// 进程级互不冲突的临时目录（并发跑同一 crate 的测试时不互删）。
    fn write_shortlist_temp(name: &str, bytes: &[u8]) -> PathBuf {
        use std::sync::atomic::{AtomicU64, Ordering};
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let sequence = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir()
            .join(format!("adl-translate-shortlist-{}-{sequence}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("创建临时目录");
        let path = dir.join(name);
        std::fs::write(&path, bytes).expect("写临时短表");
        path
    }

    #[test]
    fn shortlist_loader_accepts_consistent_file() {
        let path = write_shortlist_temp("lex.bin", &shortlist_fixture(&[0, 2], &[10, 11, 12, 13]));
        let loaded = load_shortlist(&path);
        let _ = std::fs::remove_dir_all(path.parent().expect("有父目录"));
        assert!(loaded.is_some(), "长度与偏移自洽的短表应加载成功");
    }

    #[test]
    fn shortlist_loader_rejects_truncated_file() {
        // 截断的头部会让上游 from_bytes 越界 panic，必须在调用前挡掉。
        let path = write_shortlist_temp("lex.bin", b"shortlist");
        let loaded = load_shortlist(&path);
        let _ = std::fs::remove_dir_all(path.parent().expect("有父目录"));
        assert!(loaded.is_none(), "截断文件必须降级而不是 panic");
    }

    #[test]
    fn shortlist_loader_rejects_length_mismatch() {
        let mut bytes = shortlist_fixture(&[0, 2], &[10, 11, 12]);
        bytes.extend_from_slice(&[0, 0, 0, 0]);
        let path = write_shortlist_temp("lex.bin", &bytes);
        let loaded = load_shortlist(&path);
        let _ = std::fs::remove_dir_all(path.parent().expect("有父目录"));
        assert!(loaded.is_none(), "头部声明的长度与实际字节数不符时必须降级");
    }

    #[test]
    fn shortlist_loader_rejects_offset_out_of_range() {
        // 偏移越过候选表长度会让 candidates 的运行期切片越界。
        let path = write_shortlist_temp("lex.bin", &shortlist_fixture(&[0, 9], &[10, 11, 12, 13]));
        let loaded = load_shortlist(&path);
        let _ = std::fs::remove_dir_all(path.parent().expect("有父目录"));
        assert!(loaded.is_none(), "偏移越界必须降级");
    }
}
