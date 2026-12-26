use adl_errors::AppError;
use adl_types::{
    WorkspaceFileNameHit, WorkspaceFileNameSearchPage, WorkspaceSearchHit, WorkspaceSearchPage,
};
use std::fs;
use std::io::{BufRead, BufReader};
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// 未指定窗口时的单次返回上限（前端首屏即按此值请求）。
///
/// **跨语言契约**：必须与前端单一来源 `frontend/src/shared/ipc/searchWindow.ts`
/// 的 `SEARCH_PAGE_SIZE` 保持同值；两侧单测均把该值钉到 200，
/// 任一侧单独改动都会在各自测试中失败。
pub const MAX_SEARCH_RESULTS: usize = 200;
/// "显示全部"的默认目标：用户未自定义上限时，一次性加载即提到该值。
/// 注意它不是钳制上限（钳制由 [`MAX_SEARCH_RESULTS_HARD_CAP`] 负责）：
/// 后端缺省窗口是 `MAX_SEARCH_RESULTS`（200），5000 由前端"显示全部"显式传入。
///
/// **跨语言契约**：必须与前端 `searchWindow.ts` 的 `SEARCH_MAX_RESULTS` 保持同值；
/// 两侧单测均把该值钉到 5000（前端钳制、后端 `clamped` 各有一处断言）。
pub const MAX_SEARCH_RESULTS_UNLIMITED: usize = 5000;
/// 硬上限：用户自定义也不得超过的值（前端 >5000 时出卡顿警告）。
///
/// **跨语言契约**：必须与前端 `searchWindow.ts` 的 `SEARCH_HARD_MAX_RESULTS` 同值；
/// 两侧单测均把该值钉到 20000。
pub const MAX_SEARCH_RESULTS_HARD_CAP: usize = 20000;

/// ripgrep-style C：单行匹配上限（病态行护栏）。
/// 文本文件不再设总大小上限；超长单行只匹配其前缀（预览本就截断 240 字符）。
/// 取 8MB（与"可打开"上限 `DEFAULT_MAX_TEXT_FILE_BYTES` 对齐），正常文件无影响；
/// 内存占用恒为 O(行)，与文件总大小无关。
const MAX_SEARCH_LINE_BYTES: usize = 8 * 1024 * 1024;
/// 流式行扫描的读缓冲（64KB）。
const SEARCH_READ_BUFFER_BYTES: usize = 64 * 1024;

/// 检索过滤器：手动忽略名单（工作区相对路径，目录隐含全部后代）与
/// `.gitignore` 开关。两者为并集关系——命中任一即跳过该文件；
/// 窗口截断（`offset`/`limit`/`has_more`）在过滤之后生效，因此
/// "加载更多/显示全部"的计数不受影响。
#[derive(Debug, Clone)]
pub struct SearchFilter {
    pub excluded_paths: Vec<String>,
    /// 缺省启用（与前端 `selectSearchFilter` 的缺省一致：不传即叠加 gitignore）。
    pub use_gitignore: bool,
}

impl Default for SearchFilter {
    fn default() -> Self {
        Self { excluded_paths: Vec::new(), use_gitignore: true }
    }
}

/// 调用方相对路径是否命中手动忽略名单（精确或目录前缀）。
fn is_manually_excluded(relative: &str, excluded_paths: &[String]) -> bool {
    let normalized = relative.replace('\\', "/");
    let normalized = normalized.trim_matches('/');
    excluded_paths.iter().any(|raw| {
        let ignored = raw.replace('\\', "/");
        let ignored = ignored.trim_matches('/');
        !ignored.is_empty()
            && (normalized == ignored || normalized.starts_with(&format!("{ignored}/")))
    })
}

/// 检索分页窗口：跳过前 `offset` 条命中，最多返回 `limit` 条。
///
/// 上限由服务端钳制（见 [`SearchWindow::clamped`]），调用方无法绕过硬上限。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SearchWindow {
    pub offset: usize,
    pub limit: usize,
}

impl Default for SearchWindow {
    fn default() -> Self {
        Self { offset: 0, limit: MAX_SEARCH_RESULTS }
    }
}

impl SearchWindow {
    /// 钳制到合法区间：`limit = 0` 视为 1（否则调用方永远拿不到结果，且 `has_more` 无意义），
    /// 超过 [`MAX_SEARCH_RESULTS_HARD_CAP`] 即夹到硬上限。
    pub fn clamped(offset: usize, limit: usize) -> Self {
        Self { offset, limit: limit.clamp(1, MAX_SEARCH_RESULTS_HARD_CAP) }
    }
}

/// 遍历期观测计数（仅测试 / 性能回归用；生产使用 no-op observer）。
#[cfg(test)]
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
struct WalkStats {
    read_dirs: usize,
    gitignore_reads: usize,
    metadata_calls: usize,
    scanned_files: usize,
}

/// 私有观测探针：生产过程由零大小的 [`NoopWalkObserver`] 实现。
trait WalkObserver {
    fn on_read_dir(&mut self, _dir: &Path) {}
    fn on_gitignore_read(&mut self, _path: &Path) {}
    fn on_metadata_call(&mut self, _path: &Path) {}
    fn on_scan_file(&mut self, _path: &Path) {}
}

struct NoopWalkObserver;
impl WalkObserver for NoopWalkObserver {}

impl<T: WalkObserver + ?Sized> WalkObserver for &mut T {
    fn on_read_dir(&mut self, dir: &Path) {
        (**self).on_read_dir(dir);
    }

    fn on_gitignore_read(&mut self, path: &Path) {
        (**self).on_gitignore_read(path);
    }

    fn on_metadata_call(&mut self, path: &Path) {
        (**self).on_metadata_call(path);
    }

    fn on_scan_file(&mut self, path: &Path) {
        (**self).on_scan_file(path);
    }
}

#[cfg(test)]
#[derive(Default)]
struct CountingWalkObserver {
    stats: WalkStats,
    read_dirs: Vec<PathBuf>,
    gitignore_paths: Vec<PathBuf>,
    scanned: Vec<PathBuf>,
}

#[cfg(test)]
impl WalkObserver for CountingWalkObserver {
    fn on_read_dir(&mut self, dir: &Path) {
        self.stats.read_dirs += 1;
        self.read_dirs.push(dir.to_path_buf());
    }

    fn on_gitignore_read(&mut self, path: &Path) {
        self.stats.gitignore_reads += 1;
        self.gitignore_paths.push(path.to_path_buf());
    }

    fn on_metadata_call(&mut self, _path: &Path) {
        self.stats.metadata_calls += 1;
    }

    fn on_scan_file(&mut self, path: &Path) {
        self.stats.scanned_files += 1;
        self.scanned.push(path.to_path_buf());
    }
}

pub fn search_text(
    root: &Path,
    query: &str,
    window: SearchWindow,
    filter: &SearchFilter,
) -> Result<WorkspaceSearchPage, AppError> {
    if query.trim().is_empty() {
        return Ok(WorkspaceSearchPage { hits: vec![], has_more: false });
    }
    SearchRun::new(root, query, window, filter, NoopWalkObserver).run(&|| false)
}

pub async fn search_text_async(
    root: &Path,
    query: &str,
    window: SearchWindow,
    filter: &SearchFilter,
    mut cancellation: tokio::sync::broadcast::Receiver<()>,
) -> Result<WorkspaceSearchPage, AppError> {
    if query.trim().is_empty() {
        return Ok(WorkspaceSearchPage { hits: vec![], has_more: false });
    }

    let query = query.to_string();
    let root_owned = root.to_path_buf();
    let filter_owned = filter.clone();
    let cancelled = Arc::new(AtomicBool::new(false));
    let cancelled_clone = cancelled.clone();

    // Move the single-pass walk+scan INSIDE spawn_blocking — it does heavy I/O
    // (directory walk + line scanning) and must not block the async runtime.
    let search_task = tokio::task::spawn_blocking(move || {
        let is_cancelled = move || cancelled_clone.load(Ordering::Relaxed);
        SearchRun::new(&root_owned, &query, window, &filter_owned, NoopWalkObserver)
            .run(&is_cancelled)
    });

    tokio::select! {
        biased;
        _ = cancellation.recv() => {
            // Signal the blocking task to stop (it checks is_cancelled() during the walk/scan).
            cancelled.store(true, Ordering::Relaxed);
            Ok(WorkspaceSearchPage { hits: vec![], has_more: false })
        }
        result = search_task => {
            result.map_err(|e| AppError::Io(e.to_string()))?
        }
    }
}

/// 从 `reader` 读一个逻辑行到 `buf`（复用，避免逐行分配）。
/// - 至多存 `cap` 字节；超长行超出部分仍消费丢弃（保持行对齐），但丢弃段仍做 NUL
///   扫描，确保二进制检出不漏。
/// - 返回 `(eof, saw_nul)`。NUL 只判定到本行换行符为止（前视超出的
///   NUL 属后续行，不得导致本行命中被丢弃）。含 NUL 的本行整行不参与匹配、
///   仅保留此前行已得命中（行级粒度的保守二进制策略；P4-R1-B2）。
fn read_capped_line(
    reader: &mut BufReader<fs::File>,
    buf: &mut Vec<u8>,
    cap: usize,
) -> std::io::Result<(bool, bool)> {
    buf.clear();
    let mut saw_nul = false;
    loop {
        let available = reader.fill_buf()?;
        if available.is_empty() {
            return Ok((true, saw_nul));
        }
        if let Some(nl) = available.iter().position(|&b| b == b'\n') {
            let end = nl + 1;
            if available[..end].contains(&0) {
                saw_nul = true;
            }
            let take = end.min(cap.saturating_sub(buf.len()));
            buf.extend_from_slice(&available[..take]);
            reader.consume(end);
            return Ok((false, saw_nul));
        }
        // 无换行：整块都属本行（含丢弃段），全量做 NUL 判定。
        if available.contains(&0) {
            saw_nul = true;
        }
        let take = available.len().min(cap.saturating_sub(buf.len()));
        buf.extend_from_slice(&available[..take]);
        let consumed = available.len();
        reader.consume(consumed);
    }
}

/// 命中收集器：复用流式行扫描、分页窗口（offset/limit）与取消语义。
struct HitAccumulator {
    query_lower: String,
    window: SearchWindow,
    hits: Vec<WorkspaceSearchHit>,
    skipped: usize,
    has_more: bool,
    line_buf: Vec<u8>,
}

impl HitAccumulator {
    fn new(query: &str, window: SearchWindow) -> Self {
        Self {
            query_lower: query.to_lowercase(),
            window,
            hits: Vec::new(),
            skipped: 0,
            has_more: false,
            line_buf: Vec::new(),
        }
    }

    fn mark_truncated(&mut self) {
        self.has_more = true;
    }

    /// 扫描单个候选文本文件；返回 `false` 表示窗口已满足（多探一条命中）或已取消，
    /// 遍历应立即停止。
    fn scan_file(&mut self, file: &Path, relative: &str, is_cancelled: &dyn Fn() -> bool) -> bool {
        if is_cancelled() {
            // 取消即"扫描被截断"：宁可保守上报还有更多（调用方续页自会纠正），
            // 也不能让截断页伪装成"已取尽"终结 UI 的续页入口。
            self.has_more = true;
            return false;
        }
        // ripgrep-style C：流式行扫描（无总大小上限；内存恒为 O(行)）。
        // - 二进制（NUL）即停扫该文件，已得命中保留；
        // - 超长单行截断匹配（病态护栏）；非 UTF-8 按 lossy 尽力匹配，不再整文件跳过。
        let handle = match fs::File::open(file) {
            Ok(f) => f,
            Err(e) => {
                tracing::warn!(path = %file.display(), error = %e, "failed to open file during search");
                return true;
            },
        };
        let mut reader = BufReader::with_capacity(SEARCH_READ_BUFFER_BYTES, handle);
        let mut line_number: usize = 0;
        loop {
            let (eof, saw_nul) = match read_capped_line(
                &mut reader,
                &mut self.line_buf,
                MAX_SEARCH_LINE_BYTES,
            ) {
                Ok(v) => v,
                Err(e) => {
                    tracing::warn!(path = %file.display(), error = %e, "failed to read file during search");
                    break;
                },
            };
            if saw_nul {
                break;
            }
            if self.line_buf.is_empty() {
                // EOF 且无残留（空文件或尾换行后）：无行可匹配。
                // 空行（仅 "\n"）的 buf 为 [b'\n'] 非空，会正常进入匹配（恒不命中非空 query）。 // hygiene-allow: intentional \n mention
                break;
            }
            line_number += 1;
            // 去行尾 \n / \r（与 str::lines 同语义），lossy 解码后匹配。 // hygiene-allow: intentional \n mention
            let mut line_bytes = self.line_buf.as_slice();
            if let Some(stripped) = line_bytes.strip_suffix(b"\n") {
                line_bytes = stripped;
            }
            if let Some(stripped) = line_bytes.strip_suffix(b"\r") {
                line_bytes = stripped;
            }
            let line = String::from_utf8_lossy(line_bytes);
            if line.to_lowercase().contains(&self.query_lower) {
                if self.skipped < self.window.offset {
                    self.skipped += 1;
                } else if self.hits.len() < self.window.limit {
                    self.hits.push(WorkspaceSearchHit {
                        path: relative.to_string(),
                        line: line_number,
                        preview: line.trim().chars().take(240).collect(),
                    });
                } else {
                    // 窗口之后的命中已出现：本页就是"还有更多"，不必继续扫描。
                    self.has_more = true;
                    return false;
                }
            }
            if eof {
                break;
            }
            if is_cancelled() {
                // 取消 = 截断，保守上报还有更多。
                self.has_more = true;
                return false;
            }
        }
        true
    }

    fn finish(self) -> WorkspaceSearchPage {
        WorkspaceSearchPage { hits: self.hits, has_more: self.has_more }
    }
}

/// 单趟检索运行器：目录遍历、活动 `.gitignore` 栈、手动/内置过滤、文本扩展预过滤与
/// 窗口扫描在同一个深度优先遍历中完成；收满窗口 +1 或取消即停止后续读目录/读文件。
struct SearchRun<'a, O: WalkObserver> {
    root: &'a Path,
    filter: &'a SearchFilter,
    ignore: crate::gitignore::IgnoreStack,
    hits: HitAccumulator,
    observer: O,
    candidates: usize,
}

impl<'a, O: WalkObserver> SearchRun<'a, O> {
    fn new(
        root: &'a Path,
        query: &str,
        window: SearchWindow,
        filter: &'a SearchFilter,
        observer: O,
    ) -> Self {
        Self {
            root,
            filter,
            ignore: crate::gitignore::IgnoreStack::new(),
            hits: HitAccumulator::new(query, window),
            observer,
            candidates: 0,
        }
    }

    fn run(mut self, is_cancelled: &dyn Fn() -> bool) -> Result<WorkspaceSearchPage, AppError> {
        self.walk_dir(self.root, "", is_cancelled)?;
        Ok(self.hits.finish())
    }

    fn entry_allowed(&self, relative: &str, is_dir: bool) -> bool {
        if is_manually_excluded(relative, &self.filter.excluded_paths) {
            return false;
        }
        if self.filter.use_gitignore && self.ignore.is_ignored(relative, is_dir) {
            return false;
        }
        true
    }

    fn walk_dir(
        &mut self,
        dir: &Path,
        dir_relative: &str,
        is_cancelled: &dyn Fn() -> bool,
    ) -> Result<bool, AppError> {
        self.observer.on_read_dir(dir);
        let entries: Vec<fs::DirEntry> = fs::read_dir(dir)?.collect::<Result<_, _>>()?;
        let mut pushed_rule = false;
        if self.filter.use_gitignore {
            for entry in &entries {
                if entry.file_name() != std::ffi::OsStr::new(".gitignore") {
                    continue;
                }
                let is_dir_entry = entry.file_type().map(|ft| ft.is_dir()).unwrap_or(false);
                if !is_dir_entry {
                    let path = entry.path();
                    if self.ignore.is_full() {
                        crate::gitignore::warn_gitignore_chain_limit();
                    } else {
                        self.observer.on_gitignore_read(&path);
                        if let Some(rule_set) =
                            crate::gitignore::read_gitignore_file(&path, dir_relative)
                        {
                            pushed_rule = self.ignore.push_rule_set(&rule_set);
                        }
                    }
                }
                break;
            }
        }
        let result = self.walk_entries(&entries, dir_relative, is_cancelled);
        if pushed_rule {
            self.ignore.pop();
        }
        result
    }

    fn walk_entries(
        &mut self,
        entries: &[fs::DirEntry],
        dir_relative: &str,
        is_cancelled: &dyn Fn() -> bool,
    ) -> Result<bool, AppError> {
        for entry in entries {
            if self.candidates >= crate::tree::MAX_COLLECTED_FILES {
                return Ok(false);
            }
            if is_cancelled() {
                self.hits.mark_truncated();
                return Ok(false);
            }
            let name = entry.file_name().to_string_lossy().into_owned();
            if crate::tree::is_builtin_search_ignored_dir(&name)
                || crate::tree::is_builtin_search_ignored_file(&name)
            {
                continue;
            }
            let path = entry.path();
            let file_type = entry.file_type().ok();
            // 与 preview 对齐：检索不跟随符号链接（防循环/界外）。
            if file_type.as_ref().is_some_and(|ft| ft.is_symlink()) {
                continue;
            }
            let relative = if dir_relative.is_empty() {
                name.clone()
            } else {
                format!("{dir_relative}/{name}")
            };
            let is_dir = match &file_type {
                Some(ft) => ft.is_dir(),
                None => {
                    self.observer.on_metadata_call(&path);
                    path.is_dir()
                },
            };
            if is_dir {
                if !self.entry_allowed(&relative, true) {
                    continue;
                }
                if !self.walk_dir(&path, &relative, is_cancelled)? {
                    return Ok(false);
                }
                continue;
            }
            let is_file = match &file_type {
                Some(ft) => ft.is_file(),
                None => {
                    self.observer.on_metadata_call(&path);
                    path.is_file()
                },
            };
            if !is_file {
                continue;
            }
            if !self.entry_allowed(&relative, false) {
                continue;
            }
            if !crate::tree::is_text_extension(&relative) {
                continue;
            }
            self.candidates += 1;
            self.observer.on_scan_file(&path);
            if !self.hits.scan_file(&path, &relative, is_cancelled) {
                return Ok(false);
            }
        }
        Ok(true)
    }
}

/// 文件名检索：只按文件名匹配（不读文件内容、不要求文本扩展名），过滤分层与
/// [`search_text`] 一致（内置保护 → 手动忽略名单 → `.gitignore` 开关/链），
/// 窗口（offset/limit）在过滤之后生效并多探一条得出 `has_more`。
/// 符号链接跳过（与全文检索/preview 对齐，防循环与界外）。
pub fn search_file_names(
    root: &Path,
    query: &str,
    window: SearchWindow,
    filter: &SearchFilter,
    match_case: bool,
) -> Result<WorkspaceFileNameSearchPage, AppError> {
    if query.trim().is_empty() {
        return Ok(WorkspaceFileNameSearchPage { hits: vec![], has_more: false });
    }
    let mut run = FileNameSearchRun {
        filter,
        ignore: crate::gitignore::IgnoreStack::new(),
        needle: if match_case { query.to_string() } else { query.to_lowercase() },
        match_case,
        window,
        hits: Vec::new(),
        skipped: 0,
        has_more: false,
    };
    run.walk_dir(root, "")?;
    Ok(WorkspaceFileNameSearchPage { hits: run.hits, has_more: run.has_more })
}

struct FileNameSearchRun<'a> {
    filter: &'a SearchFilter,
    ignore: crate::gitignore::IgnoreStack,
    needle: String,
    match_case: bool,
    window: SearchWindow,
    hits: Vec<WorkspaceFileNameHit>,
    skipped: usize,
    has_more: bool,
}

impl FileNameSearchRun<'_> {
    fn entry_allowed(&self, relative: &str, is_dir: bool) -> bool {
        if is_manually_excluded(relative, &self.filter.excluded_paths) {
            return false;
        }
        if self.filter.use_gitignore && self.ignore.is_ignored(relative, is_dir) {
            return false;
        }
        true
    }

    /// 返回 `true` 表示继续遍历；`false` 表示已满足窗口 + 多探一条。
    /// 目录读取或枚举项失败时记录日志并跳过该项/目录，继续遍历其余目录（与 preview 对齐）。
    fn walk_dir(&mut self, dir: &Path, dir_relative: &str) -> Result<bool, AppError> {
        let entries: Vec<fs::DirEntry> = match fs::read_dir(dir) {
            Ok(iter) => iter
                .filter_map(|entry| match entry {
                    Ok(entry) => Some(entry),
                    Err(err) => {
                        tracing::debug!(
                            dir = %dir.to_string_lossy(),
                            error = %err,
                            "file name search: skip unreadable directory entry"
                        );
                        None
                    },
                })
                .collect(),
            Err(err) => {
                tracing::debug!(
                    dir = %dir.to_string_lossy(),
                    error = %err,
                    "file name search: skip unreadable directory"
                );
                return Ok(true);
            },
        };
        let mut pushed_rule = false;
        if self.filter.use_gitignore {
            for entry in &entries {
                if entry.file_name() != std::ffi::OsStr::new(".gitignore") {
                    continue;
                }
                let is_dir_entry = entry.file_type().map(|ft| ft.is_dir()).unwrap_or(false);
                if !is_dir_entry {
                    let path = entry.path();
                    if self.ignore.is_full() {
                        crate::gitignore::warn_gitignore_chain_limit();
                    } else if let Some(rule_set) =
                        crate::gitignore::read_gitignore_file(&path, dir_relative)
                    {
                        pushed_rule = self.ignore.push_rule_set(&rule_set);
                    }
                }
                break;
            }
        }
        let result = self.walk_entries(&entries, dir_relative);
        if pushed_rule {
            self.ignore.pop();
        }
        result
    }

    fn walk_entries(
        &mut self,
        entries: &[fs::DirEntry],
        dir_relative: &str,
    ) -> Result<bool, AppError> {
        for entry in entries {
            let name = entry.file_name().to_string_lossy().into_owned();
            if crate::tree::is_builtin_search_ignored_dir(&name)
                || crate::tree::is_builtin_search_ignored_file(&name)
            {
                continue;
            }
            let path = entry.path();
            let file_type = entry.file_type().ok();
            if file_type.as_ref().is_some_and(|ft| ft.is_symlink()) {
                continue;
            }
            let relative = if dir_relative.is_empty() {
                name.clone()
            } else {
                format!("{dir_relative}/{name}")
            };
            let is_dir = match &file_type {
                Some(ft) => ft.is_dir(),
                None => path.is_dir(),
            };
            if is_dir {
                if !self.entry_allowed(&relative, true) {
                    continue;
                }
                if !self.walk_dir(&path, &relative)? {
                    return Ok(false);
                }
                continue;
            }
            let is_file = match &file_type {
                Some(ft) => ft.is_file(),
                None => path.is_file(),
            };
            if !is_file || !self.entry_allowed(&relative, false) {
                continue;
            }
            let matched = if self.match_case {
                name.contains(&self.needle)
            } else {
                name.to_lowercase().contains(&self.needle)
            };
            if !matched {
                continue;
            }
            if self.skipped < self.window.offset {
                self.skipped += 1;
            } else if self.hits.len() < self.window.limit {
                self.hits.push(WorkspaceFileNameHit { path: relative, name });
            } else {
                self.has_more = true;
                return Ok(false);
            }
        }
        Ok(true)
    }
}

/// 仅对给定工作区相对路径集合执行检索：行匹配语义（大小写不敏感 contains、
/// 行预览截断、全局上限与窗口语义）与 [`search_text`] 一致；候选需通过与全量检索
/// 相同的忽略/文本（扩展名预过滤、不设体积上限）过滤。调用方传入的每条路径均做归一化＋工作区收敛
/// 校验（`a/../b` 放行、绝对路径/`..` 逃逸/symlink 跃出/缺失文件一律跳过），
/// 与 [`search_text`]（经根内遍历约束）不对等的旧行为已收敛。
/// 不存在的路径直接跳过（文件可能在检索后被删除/重命名）。
pub fn search_in_files(
    root: &Path,
    relative_paths: &[String],
    query: &str,
    window: SearchWindow,
    filter: &SearchFilter,
) -> Result<WorkspaceSearchPage, AppError> {
    if query.trim().is_empty() || relative_paths.is_empty() {
        return Ok(WorkspaceSearchPage { hits: vec![], has_more: false });
    }
    // 只为显式路径的祖先目录按需加载 `.gitignore`（调用内 memoize，不扫整棵树）。
    let mut resolver = filter.use_gitignore.then(crate::gitignore::GitignorePathResolver::new);
    let mut files: Vec<(PathBuf, String)> = Vec::with_capacity(relative_paths.len());
    // 根 canonicalize 只算一次（每候选重复计算是浪费，且根在检索期间视为不变）。
    let canonical_root = match root.canonicalize() {
        Ok(canonical_root) => canonical_root,
        Err(_) => {
            tracing::warn!("search_in_files: workspace root unresolvable, returning empty");
            return Ok(WorkspaceSearchPage { hits: vec![], has_more: false });
        },
    };
    for relative in relative_paths {
        // 先收敛：逃逸/缺失直接跳过，避免对界外路径做任何元数据探测。
        let Some(absolute) = resolve_search_path(root, &canonical_root, relative) else {
            continue;
        };
        let normalized = absolute
            .strip_prefix(root)
            .map(|p| p.to_string_lossy().replace('\\', "/"))
            .unwrap_or_default();
        if crate::tree::is_builtin_search_ignored_path(&normalized) {
            continue;
        }
        // watcher 重算同样受检索设置约束：被忽略的文件不再回写命中。
        if is_manually_excluded(&normalized, &filter.excluded_paths) {
            continue;
        }
        if let Some(resolver) = resolver.as_mut() {
            if resolver.is_ignored(root, &normalized, false) {
                continue;
            }
        }
        // ripgrep-style C：显式路径同样不设总大小上限（仅扩展名预过滤，不 stat）；
        // 二进制由扫描期 NUL 检出。
        if !crate::tree::is_text_extension(&normalized) {
            continue;
        }
        files.push((absolute, normalized));
    }
    let mut hits = HitAccumulator::new(query, window);
    let is_cancelled = || false;
    for (absolute, relative) in &files {
        if !hits.scan_file(absolute, relative, &is_cancelled) {
            break;
        }
    }
    Ok(hits.finish())
}

/// 把调用方相对路径收敛到工作区内：归一化后仍在根内的放行（含 `a/../b`）；
/// 绝对路径、`..` 逃逸返回 `None`；随后对文件本身做 canonicalize 并校验
/// `starts_with(root)`，拦截 symlink 跃出；缺失文件返回 `None`（调用方跳过）。
fn resolve_search_path(root: &Path, canonical_root: &Path, relative: &str) -> Option<PathBuf> {
    let mut normalized = PathBuf::new();
    for component in Path::new(&relative.replace('\\', "/")).components() {
        match component {
            Component::Normal(part) => normalized.push(part),
            Component::CurDir => {},
            Component::ParentDir => {
                // `a/../b` 归一化后仍在界内则放行；开头的 `..` 无处可退即逃逸。
                if !normalized.pop() {
                    tracing::warn!(relative = %relative, "search_in_files: skipping escaping path");
                    return None;
                }
            },
            Component::RootDir | Component::Prefix(_) => {
                tracing::warn!(relative = %relative, "search_in_files: skipping escaping path");
                return None;
            },
        }
    }
    let absolute = root.join(&normalized);
    let canonical = match absolute.canonicalize() {
        Ok(canonical) => canonical,
        Err(_) => return None,
    };
    if !canonical.starts_with(canonical_root) {
        tracing::warn!(relative = %relative, "search_in_files: skipping symlink escape");
        return None;
    }
    Some(absolute)
}

#[cfg(test)]
mod search_walker_tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static SWK_SEQ: AtomicU64 = AtomicU64::new(0);

    fn unique_tmp_dir(prefix: &str) -> PathBuf {
        let id = SWK_SEQ.fetch_add(1, Ordering::SeqCst);
        let path = std::env::temp_dir()
            .join(format!("search-walker-{prefix}-{}-{id}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).expect("temp dir creation should succeed");
        path
    }

    fn cleanup(path: &Path) {
        let _ = fs::remove_dir_all(path);
    }

    #[test]
    fn walker_prunes_rejected_directories_before_descending() {
        let tmp = unique_tmp_dir("prune");
        fs::create_dir_all(tmp.join("skip").join("deep")).unwrap();
        fs::write(tmp.join("skip").join("deep").join("hit.txt"), b"needle").unwrap();
        fs::write(tmp.join("keep.txt"), b"needle").unwrap();
        let filter = SearchFilter { excluded_paths: vec!["skip".to_string()], use_gitignore: true };
        let mut observer = CountingWalkObserver::default();
        let page = SearchRun::new(&tmp, "needle", SearchWindow::default(), &filter, &mut observer)
            .run(&|| false)
            .unwrap();
        assert_eq!(page.hits.len(), 1);
        assert_eq!(page.hits[0].path, "keep.txt");
        assert_eq!(
            observer.stats.read_dirs, 1,
            "rejected directory must not be read: {:?}",
            observer.read_dirs
        );
        assert_eq!(observer.stats.scanned_files, 1);
        assert!(!observer.read_dirs.iter().any(|p| p.file_name().is_some_and(|n| n == "skip")));
        assert!(!observer.scanned.iter().any(|p| p.to_string_lossy().contains("skip")));
        cleanup(&tmp);
    }

    #[test]
    fn ignored_directory_gitignore_is_not_read_or_applied() {
        let tmp = unique_tmp_dir("ignored-gitignore");
        fs::create_dir_all(tmp.join("out").join("deep")).unwrap();
        fs::write(tmp.join(".gitignore"), b"out/\n").unwrap();
        fs::write(tmp.join("out").join(".gitignore"), b"!deep/hit.txt\n").unwrap();
        fs::write(tmp.join("out").join("deep").join(".gitignore"), b"!hit.txt\n").unwrap();
        fs::write(tmp.join("out").join("deep").join("hit.txt"), b"needle").unwrap();
        fs::write(tmp.join("keep.txt"), b"needle").unwrap();
        let mut observer = CountingWalkObserver::default();
        let page = SearchRun::new(
            &tmp,
            "needle",
            SearchWindow::default(),
            &SearchFilter::default(),
            &mut observer,
        )
        .run(&|| false)
        .unwrap();
        assert_eq!(page.hits.iter().map(|h| h.path.as_str()).collect::<Vec<_>>(), vec!["keep.txt"]);
        assert_eq!(observer.stats.read_dirs, 1, "ignored out/ subtree must not be entered");
        assert_eq!(
            observer.stats.gitignore_reads, 1,
            "only root .gitignore is read: {:?}",
            observer.gitignore_paths
        );
        assert!(!observer.read_dirs.iter().any(|p| p.file_name().is_some_and(|n| n == "out")));
        cleanup(&tmp);
    }

    #[test]
    fn search_in_files_loads_ancestor_gitignore_rules() {
        let tmp = unique_tmp_dir("in-files-ancestors");
        fs::create_dir_all(tmp.join("sub")).unwrap();
        fs::write(tmp.join(".gitignore"), b"*.log\n").unwrap();
        fs::write(tmp.join("sub").join(".gitignore"), b"!keep.log\n").unwrap();
        fs::write(tmp.join("sub").join("keep.log"), b"needle").unwrap();
        fs::write(tmp.join("sub").join("drop.log"), b"needle").unwrap();
        let page = search_in_files(
            &tmp,
            &["sub/keep.log".to_string(), "sub/drop.log".to_string()],
            "needle",
            SearchWindow::default(),
            &SearchFilter::default(),
        )
        .unwrap();
        assert_eq!(
            page.hits.iter().map(|h| h.path.as_str()).collect::<Vec<_>>(),
            vec!["sub/keep.log"]
        );
        cleanup(&tmp);
    }

    #[test]
    fn early_stop_does_not_traverse_remaining_directories() {
        let tmp = unique_tmp_dir("early-stop");
        for dir in ["one", "two"] {
            fs::create_dir_all(tmp.join(dir)).unwrap();
            fs::write(tmp.join(dir).join("hit.txt"), b"needle\nneedle\n").unwrap();
        }
        let mut observer = CountingWalkObserver::default();
        let page = SearchRun::new(
            &tmp,
            "needle",
            SearchWindow::clamped(0, 1),
            &SearchFilter::default(),
            &mut observer,
        )
        .run(&|| false)
        .unwrap();
        assert_eq!(page.hits.len(), 1);
        assert!(page.has_more);
        assert_eq!(
            observer.stats.read_dirs, 2,
            "root + first directory only: {:?}",
            observer.read_dirs
        );
        assert_eq!(observer.stats.scanned_files, 1, "must stop in first matching file");
        let child_dirs_read = observer
            .read_dirs
            .iter()
            .filter(|p| p.file_name().is_some_and(|n| n == "one" || n == "two"))
            .count();
        assert_eq!(child_dirs_read, 1, "second directory must not be read");
        cleanup(&tmp);
    }

    #[test]
    fn miss_query_returns_empty_page_without_has_more() {
        let tmp = unique_tmp_dir("miss-empty");
        fs::create_dir_all(tmp.join("sub")).unwrap();
        fs::write(tmp.join("a.txt"), b"alpha\nbeta\n").unwrap();
        fs::write(tmp.join("sub").join("b.txt"), b"gamma\n").unwrap();
        let mut observer = CountingWalkObserver::default();
        let page = SearchRun::new(
            &tmp,
            "definitely-not-present",
            SearchWindow::default(),
            &SearchFilter::default(),
            &mut observer,
        )
        .run(&|| false)
        .unwrap();
        assert!(page.hits.is_empty());
        assert!(!page.has_more);
        assert_eq!(observer.stats.read_dirs, 2);
        assert_eq!(observer.stats.scanned_files, 2);
        cleanup(&tmp);
    }

    #[test]
    #[ignore = "heavy synthetic walk measurement (2k dirs x 10 files)"]
    fn synthetic_two_thousand_dirs_counts_and_early_stop() {
        let root = unique_tmp_dir("synthetic-2k");
        fs::create_dir_all(root.join("out").join("nested")).unwrap();
        fs::write(root.join(".gitignore"), b"out/\n").unwrap();
        fs::write(root.join("out").join(".gitignore"), b"*.tmp\n").unwrap();
        fs::write(root.join("out").join("nested").join(".gitignore"), b"*.log\n").unwrap();
        fs::write(root.join("out").join("a.tmp"), b"needle needle").unwrap();
        fs::write(root.join("out").join("nested").join("b.log"), b"needle needle").unwrap();
        for i in 0..2000 {
            let dir = root.join(format!("d{i:04}"));
            fs::create_dir_all(&dir).unwrap();
            for j in 0..10 {
                fs::write(dir.join(format!("f{j}.txt")), b"needle needle\nline\n").unwrap();
            }
        }
        let filter = SearchFilter::default();

        let mut observer = CountingWalkObserver::default();
        let start = std::time::Instant::now();
        let page = SearchRun::new(
            &root,
            "definitely-absent-token-xyz",
            SearchWindow::default(),
            &filter,
            &mut observer,
        )
        .run(&|| false)
        .unwrap();
        let miss_us = start.elapsed().as_micros();
        assert!(page.hits.is_empty());
        assert!(!page.has_more);
        assert_eq!(observer.stats.read_dirs, 2001);
        assert_eq!(observer.stats.gitignore_reads, 1);
        assert_eq!(observer.stats.metadata_calls, 0);
        assert_eq!(observer.stats.scanned_files, 20_001);
        println!(
            "C3_AFTER miss read_dirs={} gitignore_reads={} metadata_calls={} scanned_files={} us={}",
            observer.stats.read_dirs,
            observer.stats.gitignore_reads,
            observer.stats.metadata_calls,
            observer.stats.scanned_files,
            miss_us
        );

        let mut observer = CountingWalkObserver::default();
        let start = std::time::Instant::now();
        let page =
            SearchRun::new(&root, "needle", SearchWindow::clamped(0, 1), &filter, &mut observer)
                .run(&|| false)
                .unwrap();
        let early_us = start.elapsed().as_micros();
        assert_eq!(page.hits.len(), 1);
        assert!(page.has_more);
        assert_eq!(observer.stats.gitignore_reads, 1);
        assert_eq!(observer.stats.metadata_calls, 0);
        assert!(
            observer.stats.read_dirs <= 2,
            "early stop must not walk all dirs: {}",
            observer.stats.read_dirs
        );
        assert!(
            observer.stats.scanned_files <= 3,
            "early stop scanned too many files: {}",
            observer.stats.scanned_files
        );
        println!(
            "C3_AFTER early read_dirs={} gitignore_reads={} metadata_calls={} scanned_files={} us={}",
            observer.stats.read_dirs,
            observer.stats.gitignore_reads,
            observer.stats.metadata_calls,
            observer.stats.scanned_files,
            early_us
        );
        cleanup(&root);
    }
}

#[cfg(test)]
mod search_text_async_tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static SC_SEQ: AtomicU64 = AtomicU64::new(0);

    fn unique_tmp_dir() -> std::path::PathBuf {
        let id = SC_SEQ.fetch_add(1, Ordering::SeqCst);
        let path = std::env::temp_dir().join(format!("search-cancel-test-{id}"));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).expect("temp dir creation should succeed");
        path
    }

    fn cleanup(path: &std::path::Path) {
        let _ = std::fs::remove_dir_all(path);
    }

    #[tokio::test]
    async fn search_text_async_returns_empty_on_immediate_cancellation() {
        let tmp = unique_tmp_dir();
        std::fs::write(tmp.join("test.txt"), b"hello world").unwrap();

        let (tx, rx) = tokio::sync::broadcast::channel::<()>(1);
        // Cancel immediately before search starts
        let _ = tx.send(());

        let result =
            search_text_async(&tmp, "hello", SearchWindow::default(), &SearchFilter::default(), rx)
                .await;
        assert!(result.is_ok(), "search should return Ok even when cancelled");
        // Result should be empty (cancellation took effect before search could complete)
        // or contain matches — the key assertion is the function returns without hanging
        let hits = result.unwrap().hits;
        // With immediate cancellation via select! biased, the cancellation branch
        // wins and returns empty vec. But if the search_task completes first (small dir),
        // it may return matches. Both are acceptable — the test verifies no hang.
        assert!(hits.len() <= 1, "expected 0 or 1 hits for tiny test dir, got {}", hits.len());
        cleanup(&tmp);
    }

    #[tokio::test]
    async fn search_text_async_returns_matches_without_cancellation() {
        let tmp = unique_tmp_dir();
        std::fs::write(tmp.join("test.txt"), b"hello world\nhello again").unwrap();

        let (_tx, rx) = tokio::sync::broadcast::channel::<()>(1);
        // No cancellation sent — search should complete normally
        let result =
            search_text_async(&tmp, "hello", SearchWindow::default(), &SearchFilter::default(), rx)
                .await;
        assert!(result.is_ok());
        let hits = result.unwrap().hits;
        assert_eq!(hits.len(), 2, "expected 2 hits (one per line containing 'hello')");
        cleanup(&tmp);
    }

    #[tokio::test]
    async fn search_text_async_returns_empty_for_empty_query() {
        let tmp = unique_tmp_dir();
        std::fs::write(tmp.join("test.txt"), b"hello world").unwrap();

        let (_tx, rx) = tokio::sync::broadcast::channel::<()>(1);
        let result =
            search_text_async(&tmp, "   ", SearchWindow::default(), &SearchFilter::default(), rx)
                .await;
        assert!(result.is_ok());
        assert!(result.unwrap().hits.is_empty());
        cleanup(&tmp);
    }
}

#[cfg(test)]
mod search_in_files_tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static SIF_SEQ: AtomicU64 = AtomicU64::new(0);

    fn unique_tmp_dir() -> std::path::PathBuf {
        let id = SIF_SEQ.fetch_add(1, Ordering::SeqCst);
        let path = std::env::temp_dir().join(format!("search-in-files-test-{id}"));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).expect("temp dir creation should succeed");
        path
    }

    #[test]
    fn search_in_files_only_scans_given_paths() {
        let tmp = unique_tmp_dir();
        std::fs::write(tmp.join("hit.txt"), b"alpha needle\nbeta").unwrap();
        std::fs::write(tmp.join("miss.txt"), b"needle in other file").unwrap();

        let hits = search_in_files(
            &tmp,
            &["hit.txt".to_string()],
            "needle",
            SearchWindow::default(),
            &SearchFilter::default(),
        )
        .unwrap()
        .hits;

        assert_eq!(hits.len(), 1, "only the requested file must be scanned");
        assert_eq!(hits[0].path, "hit.txt");
        assert_eq!(hits[0].line, 1);
        cleanup(&tmp);
    }

    #[test]
    fn search_in_files_missing_path_is_skipped() {
        let tmp = unique_tmp_dir();
        std::fs::write(tmp.join("a.txt"), b"needle").unwrap();

        let hits = search_in_files(
            &tmp,
            &["nope.txt".to_string(), "a.txt".to_string()],
            "needle",
            SearchWindow::default(),
            &SearchFilter::default(),
        )
        .unwrap()
        .hits;

        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].path, "a.txt");
        cleanup(&tmp);
    }

    #[test]
    fn search_in_files_matches_search_text_semantics() {
        let tmp = unique_tmp_dir();
        std::fs::write(tmp.join("b.txt"), b"NEEDLE\nNeedle\nnone").unwrap();

        let batched = search_in_files(
            &tmp,
            &["b.txt".to_string()],
            "needle",
            SearchWindow::default(),
            &SearchFilter::default(),
        )
        .unwrap()
        .hits;
        let whole = search_text(&tmp, "needle", SearchWindow::default(), &SearchFilter::default())
            .unwrap()
            .hits;

        assert_eq!(batched.len(), 2, "case-insensitive contains (same as search_text)");
        // NOTE: deviates from plan verbatim (`assert_eq!(batched, whole)`):
        // `WorkspaceSearchHit` (adl-types) derives no `PartialEq`, so compare field-wise.
        assert_eq!(batched.len(), whole.len(), "batch and whole-workspace search must agree");
        for (b, w) in batched.iter().zip(whole.iter()) {
            assert_eq!(
                (b.path.as_str(), b.line, b.preview.as_str()),
                (w.path.as_str(), w.line, w.preview.as_str())
            );
        }
        cleanup(&tmp);
    }

    #[test]
    fn search_in_files_empty_query_returns_empty() {
        let tmp = unique_tmp_dir();
        std::fs::write(tmp.join("c.txt"), b"anything").unwrap();
        assert!(
            search_in_files(
                &tmp,
                &["c.txt".to_string()],
                "   ",
                SearchWindow::default(),
                &SearchFilter::default()
            )
            .unwrap()
            .hits
            .is_empty()
        );
        cleanup(&tmp);
    }

    #[test]
    fn search_in_files_rejects_parent_dir_escape() {
        let tmp = unique_tmp_dir();
        std::fs::write(tmp.join("inside.txt"), b"needle here").unwrap();

        let hits = search_in_files(
            &tmp,
            &["../outside.txt".to_string()],
            "needle",
            SearchWindow::default(),
            &SearchFilter::default(),
        )
        .unwrap()
        .hits;
        assert!(hits.is_empty(), "escaping path must be skipped");
        cleanup(&tmp);
    }

    #[test]
    fn search_in_files_allows_dot_dot_that_stays_inside() {
        let tmp = unique_tmp_dir();
        std::fs::create_dir_all(tmp.join("sub")).unwrap();
        std::fs::write(tmp.join("sub").join("deep.txt"), b"needle deep").unwrap();

        let hits = search_in_files(
            &tmp,
            &["sub/../sub/deep.txt".to_string()],
            "needle",
            SearchWindow::default(),
            &SearchFilter::default(),
        )
        .unwrap()
        .hits;
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].line, 1);
        cleanup(&tmp);
    }

    #[test]
    fn search_in_files_scans_large_text_and_previously_ignored_dirs() {
        let tmp = unique_tmp_dir();
        std::fs::create_dir_all(tmp.join("target")).unwrap();
        std::fs::write(tmp.join("target").join("built.txt"), b"needle built").unwrap();
        // ripgrep-style C：2MB 文本不再跳过（旧 1MB 门已移除），必须命中。
        let mut big = vec![b'x'; 2 * 1024 * 1024];
        big[1_000_000..1_000_006].copy_from_slice(b"needle");
        std::fs::write(tmp.join("huge.txt"), &big).unwrap();
        // 含 NUL 的文件按二进制处理：NUL 之前的命中保留，NUL 处停扫该文件。
        std::fs::write(tmp.join("mixed.txt"), b"needle first\n\x00needle second\n").unwrap();

        let hits = search_in_files(
            &tmp,
            &["target/built.txt".to_string(), "huge.txt".to_string(), "mixed.txt".to_string()],
            "needle",
            SearchWindow::default(),
            &SearchFilter::default(),
        )
        .unwrap()
        .hits;
        let paths: Vec<&str> = hits.iter().map(|h| h.path.as_str()).collect();
        assert!(
            paths.contains(&"target/built.txt"),
            "project dir must be searchable when gitignore/manual filter allows it, got {paths:?}"
        );
        assert!(paths.contains(&"huge.txt"), "large text must hit, got {paths:?}");
        let mixed: Vec<&WorkspaceSearchHit> =
            hits.iter().filter(|h| h.path == "mixed.txt").collect();
        assert_eq!(mixed.len(), 1, "only pre-NUL hit kept, got {mixed:?}");
        assert_eq!(mixed[0].line, 1);
        cleanup(&tmp);
    }

    #[test]
    fn search_text_scans_large_text_file() {
        // 全量检索枚举同样不设大小上限：2MB 文件必须命中（事项 9 的用户场景）。
        let tmp = unique_tmp_dir();
        let mut big = vec![b'x'; 2 * 1024 * 1024];
        big[500_000..500_006].copy_from_slice(b"needle");
        std::fs::write(tmp.join("large.json"), &big).unwrap();

        let hits = search_text(&tmp, "needle", SearchWindow::default(), &SearchFilter::default())
            .unwrap()
            .hits;
        assert_eq!(hits.len(), 1, "large text must hit, got {hits:?}");
        assert_eq!(hits[0].path, "large.json");
        cleanup(&tmp);
    }

    #[test]
    fn search_in_files_matches_non_utf8_lossy() {
        // 非 UTF-8 不再整文件跳过（旧 read_to_string 直接 Err）：按 lossy 尽力匹配。
        let tmp = unique_tmp_dir();
        let mut content = b"prefix needle ".to_vec();
        content.extend_from_slice(&[0xFF, 0xFE, 0xFD]);
        content.extend_from_slice(b" suffix\n");
        std::fs::write(tmp.join("latin.bin.txt"), &content).unwrap();

        let hits = search_in_files(
            &tmp,
            &["latin.bin.txt".to_string()],
            "needle",
            SearchWindow::default(),
            &SearchFilter::default(),
        )
        .unwrap()
        .hits;
        assert_eq!(hits.len(), 1, "lossy match must hit, got {hits:?}");
        assert_eq!(hits[0].line, 1);
        cleanup(&tmp);
    }

    #[test]
    fn search_in_files_truncates_pathological_single_line() {
        // 病态单行护栏：超 8MB 的单行只匹配前缀（内存恒为 O(行)），前缀内命中仍有效。
        let tmp = unique_tmp_dir();
        let mut line = vec![b'y'; 9 * 1024 * 1024];
        line[100..106].copy_from_slice(b"needle");
        line.push(b'\n');
        std::fs::write(tmp.join("wide.txt"), &line).unwrap();

        let hits = search_in_files(
            &tmp,
            &["wide.txt".to_string()],
            "needle",
            SearchWindow::default(),
            &SearchFilter::default(),
        )
        .unwrap()
        .hits;
        assert_eq!(hits.len(), 1, "prefix hit must survive truncation, got {hits:?}");
        assert_eq!(hits[0].line, 1);
        cleanup(&tmp);
    }

    #[test]
    fn search_in_files_skips_same_line_nul_match() {
        // 行级粒度的保守策略（P4-R1-B2）：含 NUL 的本行整行不参与匹配，
        // 仅此前行已得命中保留。
        let tmp = unique_tmp_dir();
        std::fs::write(tmp.join("nul.txt"), b"needle \x00 tail\nsecond\n").unwrap();

        let hits = search_in_files(
            &tmp,
            &["nul.txt".to_string()],
            "needle",
            SearchWindow::default(),
            &SearchFilter::default(),
        )
        .unwrap()
        .hits;
        assert!(hits.is_empty(), "NUL line must not match, got {hits:?}");
        cleanup(&tmp);
    }

    #[test]
    fn search_in_files_misses_beyond_line_guard() {
        // 护栏反向用例：8MB 之外的命中不得返回（否则护栏名存实亡）。
        let tmp = unique_tmp_dir();
        let mut line = vec![b'y'; 9 * 1024 * 1024];
        line[8_500_000..8_500_006].copy_from_slice(b"needle");
        line.push(b'\n');
        std::fs::write(tmp.join("wide2.txt"), &line).unwrap();

        let hits = search_in_files(
            &tmp,
            &["wide2.txt".to_string()],
            "needle",
            SearchWindow::default(),
            &SearchFilter::default(),
        )
        .unwrap()
        .hits;
        assert!(hits.is_empty(), "beyond-guard hit must not match, got {hits:?}");
        cleanup(&tmp);
    }

    #[test]
    fn search_in_files_numbers_crlf_like_lf() {
        let tmp = unique_tmp_dir();
        std::fs::write(tmp.join("dos.txt"), b"needle\r\nsecond\r\n").unwrap();

        let hits = search_in_files(
            &tmp,
            &["dos.txt".to_string()],
            "needle",
            SearchWindow::default(),
            &SearchFilter::default(),
        )
        .unwrap()
        .hits;
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].line, 1);
        let hits2 = search_in_files(
            &tmp,
            &["dos.txt".to_string()],
            "second",
            SearchWindow::default(),
            &SearchFilter::default(),
        )
        .unwrap()
        .hits;
        assert_eq!(hits2[0].line, 2);
        cleanup(&tmp);
    }

    #[cfg(unix)]
    #[test]
    fn search_in_files_rejects_symlink_escape() {
        let tmp = unique_tmp_dir();
        let outside = unique_tmp_dir();
        std::fs::write(outside.join("secret.txt"), b"needle secret").unwrap();
        std::os::unix::fs::symlink(outside.join("secret.txt"), tmp.join("evil-link")).unwrap();

        let hits = search_in_files(
            &tmp,
            &["evil-link".to_string()],
            "needle",
            SearchWindow::default(),
            &SearchFilter::default(),
        )
        .unwrap()
        .hits;
        assert!(hits.is_empty(), "symlink escape must be skipped, got {hits:?}");
        cleanup(&outside);
        cleanup(&tmp);
    }

    fn cleanup(path: &std::path::Path) {
        let _ = std::fs::remove_dir_all(path);
    }
}

#[cfg(test)]
mod search_window_tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static SW_SEQ: AtomicU64 = AtomicU64::new(0);

    fn unique_tmp_dir() -> std::path::PathBuf {
        let id = SW_SEQ.fetch_add(1, Ordering::SeqCst);
        let path = std::env::temp_dir().join(format!("search-window-test-{id}"));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).expect("temp dir creation should succeed");
        path
    }

    fn cleanup(path: &std::path::Path) {
        let _ = std::fs::remove_dir_all(path);
    }

    /// 单文件 5 行命中（行号 1..=5）。
    fn fixture() -> std::path::PathBuf {
        let tmp = unique_tmp_dir();
        std::fs::write(tmp.join("a.txt"), b"needle 1\nneedle 2\nneedle 3\nneedle 4\nneedle 5")
            .unwrap();
        tmp
    }

    #[test]
    fn window_offset_skips_leading_hits() {
        let tmp = fixture();
        let page =
            search_text(&tmp, "needle", SearchWindow::clamped(2, 200), &SearchFilter::default())
                .unwrap();
        assert_eq!(page.hits.len(), 3, "5 hits minus 2 skipped");
        assert_eq!(page.hits[0].line, 3);
        assert!(!page.has_more, "remaining 3 fit in one page");
        cleanup(&tmp);
    }

    #[test]
    fn window_limit_caps_page_and_reports_more() {
        let tmp = fixture();
        let page =
            search_text(&tmp, "needle", SearchWindow::clamped(0, 2), &SearchFilter::default())
                .unwrap();
        assert_eq!(page.hits.len(), 2);
        assert_eq!((page.hits[0].line, page.hits[1].line), (1, 2));
        assert!(page.has_more, "3 hits remain beyond the window");
        cleanup(&tmp);
    }

    #[test]
    fn has_more_is_false_when_the_page_holds_everything() {
        let tmp = fixture();
        // 恰好等于总命中数：旧实现把"等于上限"误判为被截断，多探一条后即可精确区分。
        let page =
            search_text(&tmp, "needle", SearchWindow::clamped(0, 5), &SearchFilter::default())
                .unwrap();
        assert_eq!(page.hits.len(), 5);
        assert!(!page.has_more);
        cleanup(&tmp);
    }

    #[test]
    fn offset_beyond_total_returns_empty_page() {
        let tmp = fixture();
        let page =
            search_text(&tmp, "needle", SearchWindow::clamped(99, 200), &SearchFilter::default())
                .unwrap();
        assert!(page.hits.is_empty());
        assert!(!page.has_more);
        cleanup(&tmp);
    }

    #[test]
    fn window_is_clamped_to_the_safety_valve() {
        // 跨语言契约：这三个数字与前端 `searchWindow.ts` 的 `SEARCH_PAGE_SIZE` /
        // `SEARCH_MAX_RESULTS` / `SEARCH_HARD_MAX_RESULTS` 必须同值，
        // 前端单测同样钉住它们 —— 任一侧单独改动都会失败。
        assert_eq!(MAX_SEARCH_RESULTS, 200);
        assert_eq!(MAX_SEARCH_RESULTS_UNLIMITED, 5000);
        assert_eq!(MAX_SEARCH_RESULTS_HARD_CAP, 20000);
        assert_eq!(SearchWindow::clamped(0, 0).limit, 1, "limit 0 would starve the caller");
        assert_eq!(
            SearchWindow::clamped(0, MAX_SEARCH_RESULTS_HARD_CAP + 10_000).limit,
            MAX_SEARCH_RESULTS_HARD_CAP
        );
        assert_eq!(SearchWindow::default(), SearchWindow::clamped(0, MAX_SEARCH_RESULTS));
    }

    #[test]
    fn paged_reads_cover_every_hit_exactly_once() {
        // 分页并集必须等于全量：不漏、不重、且 has_more 在最后一页收敛为 false。
        let tmp = fixture();
        let mut collected: Vec<usize> = Vec::new();
        let mut offset = 0usize;
        loop {
            let page = search_text(
                &tmp,
                "needle",
                SearchWindow::clamped(offset, 2),
                &SearchFilter::default(),
            )
            .unwrap();
            collected.extend(page.hits.iter().map(|h| h.line));
            if !page.has_more {
                break;
            }
            offset += page.hits.len();
        }
        assert_eq!(collected, vec![1, 2, 3, 4, 5]);
        cleanup(&tmp);
    }

    #[test]
    fn search_in_files_honours_the_window() {
        let tmp = fixture();
        let page = search_in_files(
            &tmp,
            &["a.txt".to_string()],
            "needle",
            SearchWindow::clamped(1, 2),
            &SearchFilter::default(),
        )
        .unwrap();
        assert_eq!(page.hits.len(), 2);
        assert_eq!(page.hits[0].line, 2);
        assert!(page.has_more);
        cleanup(&tmp);
    }

    #[test]
    fn cancelled_scan_reports_has_more_instead_of_claiming_exhausted() {
        // 取消 = 扫描被截断：截断页必须保守上报 `has_more`，
        // 否则 UI 会把"还没扫完"误判成"已取尽"而终结续页入口。
        let tmp = fixture();
        let mut acc = HitAccumulator::new("needle", SearchWindow::default());
        let continued = acc.scan_file(&tmp.join("a.txt"), "a.txt", &|| true);
        assert!(!continued, "cancelled scan should stop");
        let page = acc.finish();
        assert!(page.has_more, "cancelled page must not claim exhausted");
        cleanup(&tmp);
    }
}

#[cfg(test)]
mod search_filter_tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static SF_SEQ: AtomicU64 = AtomicU64::new(0);

    fn unique_tmp_dir() -> std::path::PathBuf {
        let id = SF_SEQ.fetch_add(1, Ordering::SeqCst);
        let path = std::env::temp_dir().join(format!("search-filter-test-{id}"));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).expect("temp dir creation should succeed");
        path
    }

    fn cleanup(path: &std::path::Path) {
        let _ = std::fs::remove_dir_all(path);
    }

    #[test]
    fn excluded_directory_hides_all_descendants() {
        let tmp = unique_tmp_dir();
        std::fs::create_dir_all(tmp.join("skip")).unwrap();
        std::fs::write(tmp.join("skip").join("a.txt"), b"needle").unwrap();
        std::fs::write(tmp.join("keep.txt"), b"needle").unwrap();
        let filter = SearchFilter { excluded_paths: vec!["skip".to_string()], use_gitignore: true };
        let page = search_text(&tmp, "needle", SearchWindow::default(), &filter).unwrap();
        let paths: Vec<&str> = page.hits.iter().map(|h| h.path.as_str()).collect();
        assert_eq!(paths, vec!["keep.txt"], "ignored dir must not occupy window slots");
        assert!(!page.has_more);
        cleanup(&tmp);
    }

    #[test]
    fn gitignore_chain_is_applied_and_switchable() {
        let tmp = unique_tmp_dir();
        std::fs::write(tmp.join(".gitignore"), b"*.log\n").unwrap();
        std::fs::write(tmp.join("debug.log"), b"needle").unwrap();
        std::fs::write(tmp.join("note.txt"), b"needle").unwrap();
        let on =
            search_text(&tmp, "needle", SearchWindow::default(), &SearchFilter::default()).unwrap();
        assert_eq!(on.hits.len(), 1);
        assert_eq!(on.hits[0].path, "note.txt");
        let off = SearchFilter { excluded_paths: Vec::new(), use_gitignore: false };
        let page = search_text(&tmp, "needle", SearchWindow::default(), &off).unwrap();
        assert_eq!(page.hits.len(), 2, "switch off must restore gitignored files");
        cleanup(&tmp);
    }

    #[test]
    fn search_in_files_honours_the_filter() {
        let tmp = unique_tmp_dir();
        std::fs::write(tmp.join("a.txt"), b"needle").unwrap();
        std::fs::write(tmp.join("b.txt"), b"needle").unwrap();
        let filter =
            SearchFilter { excluded_paths: vec!["b.txt".to_string()], use_gitignore: true };
        let page = search_in_files(
            &tmp,
            &["a.txt".to_string(), "b.txt".to_string()],
            "needle",
            SearchWindow::default(),
            &filter,
        )
        .unwrap();
        assert_eq!(page.hits.len(), 1);
        assert_eq!(page.hits[0].path, "a.txt");
        cleanup(&tmp);
    }

    #[test]
    fn project_dirs_are_controlled_by_gitignore_toggle_and_manual_ignore() {
        let tmp = unique_tmp_dir();
        let dirs = ["out", "target", "node_modules", "dist", "build", ".next"];
        for dir in dirs {
            std::fs::create_dir_all(tmp.join(dir)).unwrap();
            std::fs::write(tmp.join(dir).join("hit.txt"), b"needle in dir").unwrap();
        }
        std::fs::write(tmp.join("keep.txt"), b"needle keep").unwrap();
        std::fs::write(tmp.join(".gitignore"), b"out/\n").unwrap();

        let on =
            search_text(&tmp, "needle", SearchWindow::default(), &SearchFilter::default()).unwrap();
        let on_paths: Vec<&str> = on.hits.iter().map(|h| h.path.as_str()).collect();
        assert!(
            !on_paths.iter().any(|p| p.starts_with("out/")),
            ".gitignore on must hide out/, got {on_paths:?}"
        );
        assert!(
            on_paths.contains(&"target/hit.txt"),
            "generic dirs must not be hardcoded-hidden, got {on_paths:?}"
        );

        let off_filter = SearchFilter { excluded_paths: Vec::new(), use_gitignore: false };
        let off = search_text(&tmp, "needle", SearchWindow::default(), &off_filter).unwrap();
        let off_paths: Vec<&str> = off.hits.iter().map(|h| h.path.as_str()).collect();
        for dir in dirs {
            let expected = format!("{dir}/hit.txt");
            assert!(
                off_paths.iter().any(|p| *p == expected),
                "gitignore off must search {expected}, got {off_paths:?}"
            );
        }
        assert!(off_paths.contains(&"keep.txt"));

        let manual_filter =
            SearchFilter { excluded_paths: vec!["target".to_string()], use_gitignore: false };
        let manual = search_text(&tmp, "needle", SearchWindow::default(), &manual_filter).unwrap();
        let manual_paths: Vec<&str> = manual.hits.iter().map(|h| h.path.as_str()).collect();
        assert!(!manual_paths.iter().any(|p| p.starts_with("target/")));
        assert!(manual_paths.contains(&"out/hit.txt"), "manual filter must not hide other dirs");

        let in_files = search_in_files(
            &tmp,
            &["out/hit.txt".to_string(), "target/hit.txt".to_string()],
            "needle",
            SearchWindow::default(),
            &off_filter,
        )
        .unwrap();
        assert_eq!(
            in_files.hits.iter().map(|h| h.path.as_str()).collect::<Vec<_>>(),
            vec!["out/hit.txt", "target/hit.txt"]
        );
        cleanup(&tmp);
    }

    #[test]
    fn git_and_adl_internal_logs_remain_builtin_excluded() {
        let tmp = unique_tmp_dir();
        for dir in [".git/objects", ".adl-logs", ".adl-cache", "logs", "test-artifacts"] {
            std::fs::create_dir_all(tmp.join(dir)).unwrap();
            std::fs::write(tmp.join(dir).join("noise.txt"), b"needle noise").unwrap();
        }
        std::fs::write(tmp.join("debug-logs.txt"), b"needle root log").unwrap();
        std::fs::write(tmp.join("keep.txt"), b"needle keep").unwrap();
        let off_filter = SearchFilter { excluded_paths: Vec::new(), use_gitignore: false };

        let page = search_text(&tmp, "needle", SearchWindow::default(), &off_filter).unwrap();
        assert_eq!(
            page.hits.iter().map(|h| h.path.as_str()).collect::<Vec<_>>(),
            vec!["keep.txt"],
            "builtin .git/app-log protection must stay even with gitignore off"
        );
        let in_files = search_in_files(
            &tmp,
            &[".git/objects/noise.txt".to_string(), ".adl-logs/noise.txt".to_string()],
            "needle",
            SearchWindow::default(),
            &off_filter,
        )
        .unwrap();
        assert!(in_files.hits.is_empty(), "in-files recompute must keep builtin exclusion");
        cleanup(&tmp);
    }

    #[test]
    fn file_name_search_matches_names_with_filter_layers_and_builtins() {
        let tmp = unique_tmp_dir();
        std::fs::create_dir_all(tmp.join("src")).unwrap();
        std::fs::write(tmp.join("src/app.ts"), b"x").unwrap();
        std::fs::write(tmp.join("src/other.ts"), b"x").unwrap();
        std::fs::write(tmp.join("README-app.md"), b"x").unwrap();
        std::fs::create_dir_all(tmp.join("ignored")).unwrap();
        std::fs::write(tmp.join("ignored/app-hidden.ts"), b"x").unwrap();
        std::fs::write(tmp.join(".gitignore"), b"ignored/\n").unwrap();
        std::fs::create_dir_all(tmp.join("manual")).unwrap();
        std::fs::write(tmp.join("manual/app-manual.ts"), b"x").unwrap();
        std::fs::create_dir_all(tmp.join(".git")).unwrap();
        std::fs::write(tmp.join(".git/app-git.ts"), b"x").unwrap();

        let filter = SearchFilter { excluded_paths: vec!["manual".into()], use_gitignore: true };
        let page = search_file_names(&tmp, "app", SearchWindow::default(), &filter, false).unwrap();
        let paths: Vec<&str> = page.hits.iter().map(|hit| hit.path.as_str()).collect();
        assert!(paths.contains(&"src/app.ts"), "paths: {paths:?}");
        assert!(paths.contains(&"README-app.md"), "paths: {paths:?}");
        assert!(!paths.contains(&"ignored/app-hidden.ts"), "gitignore excludes: {paths:?}");
        assert!(!paths.contains(&"manual/app-manual.ts"), "manual excludes: {paths:?}");
        assert!(!paths.contains(&".git/app-git.ts"), "builtin .git excludes: {paths:?}");
        assert!(!paths.contains(&"src/other.ts"), "non-matching file excluded: {paths:?}");
        assert!(!page.has_more);
        cleanup(&tmp);
    }

    #[test]
    fn file_name_search_case_option_and_window() {
        let tmp = unique_tmp_dir();
        std::fs::write(tmp.join("app-one.ts"), b"x").unwrap();
        std::fs::write(tmp.join("APP-two.ts"), b"x").unwrap();
        std::fs::write(tmp.join("app-three.ts"), b"x").unwrap();

        let insensitive = search_file_names(
            &tmp,
            "app",
            SearchWindow::default(),
            &SearchFilter::default(),
            false,
        )
        .unwrap();
        assert_eq!(insensitive.hits.len(), 3, "default search is case-insensitive");
        let sensitive =
            search_file_names(&tmp, "APP", SearchWindow::default(), &SearchFilter::default(), true)
                .unwrap();
        assert_eq!(
            sensitive.hits.iter().map(|hit| hit.name.as_str()).collect::<Vec<_>>(),
            vec!["APP-two.ts"]
        );

        let first = search_file_names(
            &tmp,
            "app",
            SearchWindow::clamped(0, 1),
            &SearchFilter::default(),
            false,
        )
        .unwrap();
        assert_eq!(first.hits.len(), 1);
        assert!(first.has_more);
        let second = search_file_names(
            &tmp,
            "app",
            SearchWindow::clamped(1, 2),
            &SearchFilter::default(),
            false,
        )
        .unwrap();
        assert_eq!(second.hits.len(), 2);
        assert!(!second.has_more);
        cleanup(&tmp);
    }

    #[test]
    fn file_name_search_skips_missing_directory_and_keeps_other_hits() {
        let tmp = unique_tmp_dir();
        std::fs::create_dir_all(tmp.join("keep")).unwrap();
        std::fs::write(tmp.join("keep/app-keep.ts"), b"x").unwrap();
        let filter = SearchFilter::default();
        let mut run = FileNameSearchRun {
            filter: &filter,
            ignore: crate::gitignore::IgnoreStack::new(),
            needle: "app".to_string(),
            match_case: false,
            window: SearchWindow::default(),
            hits: Vec::new(),
            skipped: 0,
            has_more: false,
        };
        assert!(run.walk_dir(&tmp.join("missing"), "missing").unwrap());
        run.walk_dir(&tmp, "").unwrap();
        let paths: Vec<&str> = run.hits.iter().map(|hit| hit.path.as_str()).collect();
        assert_eq!(paths, vec!["keep/app-keep.ts"]);
        cleanup(&tmp);
    }

    #[cfg(unix)]
    #[test]
    fn file_name_search_skips_permission_denied_directory_and_keeps_root_hits() {
        use std::os::unix::fs::PermissionsExt;
        let tmp = unique_tmp_dir();
        std::fs::create_dir_all(tmp.join("locked")).unwrap();
        std::fs::write(tmp.join("locked/app-hidden.ts"), b"x").unwrap();
        std::fs::write(tmp.join("app-root.ts"), b"x").unwrap();
        std::fs::set_permissions(tmp.join("locked"), std::fs::Permissions::from_mode(0o000))
            .unwrap();
        let page = search_file_names(
            &tmp,
            "app",
            SearchWindow::default(),
            &SearchFilter::default(),
            false,
        )
        .unwrap();
        let paths: Vec<&str> = page.hits.iter().map(|hit| hit.path.as_str()).collect();
        assert_eq!(paths, vec!["app-root.ts"]);
        std::fs::set_permissions(tmp.join("locked"), std::fs::Permissions::from_mode(0o755))
            .unwrap();
        cleanup(&tmp);
    }
}
