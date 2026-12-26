use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::{Arc, Mutex, MutexGuard};

use adl_errors::AppError;

use crate::meta_merge::{
    existing_favicon_baseline, should_apply_exact_match_title, should_replace_favicon,
};
use crate::site_meta_cache::{SiteMetaCacheEntry, SiteMetaCacheStore, normalize_cache_key};

/// 成功条目默认容量（对齐前端 `SITE_META_MAX_ENTRIES`）。
const SITE_META_MAX_SUCCESS_ENTRIES: usize = 1200;
/// favicon data-URI 默认总字节容量（对齐前端 `SITE_META_MAX_FAVICON_CHARS`）。
/// data-URI 为 base64 ASCII，`.len()` 字节数与前端字符计数同口径。
const SITE_META_MAX_FAVICON_CHARS: usize = 16 * 1024 * 1024;
/// 失败墓碑条目默认容量。
const SITE_META_MAX_TOMBSTONES: usize = 1800;
/// 失败墓碑默认最长保留时长：90 天（按 `fetched_at` 到当前时间计算）。
const SITE_META_TOMBSTONE_MAX_AGE_MS: i64 = 90 * 24 * 3600 * 1000;

/// 内存镜像与 SQLite 共用的容量/过期约束。测试通过 `with_limits_and_clock`
/// 注入小值，避免构造上千条目。
#[derive(Debug, Clone, Copy)]
struct SiteMetaCacheLimits {
    pub max_success_entries: usize,
    pub max_favicon_chars: usize,
    pub max_tombstones: usize,
    pub tombstone_max_age_ms: i64,
}

impl Default for SiteMetaCacheLimits {
    fn default() -> Self {
        Self {
            max_success_entries: SITE_META_MAX_SUCCESS_ENTRIES,
            max_favicon_chars: SITE_META_MAX_FAVICON_CHARS,
            max_tombstones: SITE_META_MAX_TOMBSTONES,
            tombstone_max_age_ms: SITE_META_TOMBSTONE_MAX_AGE_MS,
        }
    }
}

type ClockFn = Arc<dyn Fn() -> i64 + Send + Sync>;

#[derive(Clone)]
pub struct PageMetaService {
    store: Arc<SiteMetaCacheStore>,
    pub(crate) memory: Arc<Mutex<HashMap<String, SiteMetaCacheEntry>>>,
    limits: SiteMetaCacheLimits,
    now_ms: ClockFn,
}

#[derive(Clone, Copy)]
struct EntryStats {
    fetched_at: i64,
    last_ok_at: i64,
    favicon_chars: usize,
}

impl EntryStats {
    fn from_entry(entry: &SiteMetaCacheEntry) -> Self {
        Self {
            fetched_at: entry.fetched_at,
            last_ok_at: entry.last_ok_at,
            favicon_chars: entry.favicon_data_uri.len(),
        }
    }
}

struct ReportBlockingOutcome {
    changed: bool,
    persist_error: Option<String>,
}

impl PageMetaService {
    pub fn new(store: Arc<SiteMetaCacheStore>) -> Self {
        Self::with_limits(store, SiteMetaCacheLimits::default())
    }

    fn with_limits(store: Arc<SiteMetaCacheStore>, limits: SiteMetaCacheLimits) -> Self {
        Self::with_limits_and_clock(store, limits, Arc::new(chrono_now_ms))
    }

    fn with_limits_and_clock(
        store: Arc<SiteMetaCacheStore>,
        limits: SiteMetaCacheLimits,
        now_ms: ClockFn,
    ) -> Self {
        Self { store, memory: Arc::new(Mutex::new(HashMap::new())), limits, now_ms }
    }

    pub async fn preload(&self) -> Result<(), AppError> {
        let store = self.store.clone();
        let memory = self.memory.clone();
        let limits = self.limits;
        let now = (self.now_ms)();
        // 同步 SQLite 读取与淘汰移入阻塞线程池；closure 内先持 memory 锁再读 store，
        // 与 clear/upsert/remove/report 串行化，避免 preload 读快照 → clear 清空 →
        // preload 把过期快照写回内存的竞态。锁内无 await。
        tokio::task::spawn_blocking(move || -> Result<(), AppError> {
            let mut mem = lock_memory(&memory);
            let all = store.get_all()?;
            let mut stats: HashMap<String, EntryStats> =
                HashMap::with_capacity(mem.len() + all.len());
            for (k, e) in mem.iter() {
                stats.insert(k.clone(), EntryStats::from_entry(e));
            }
            for (k, e) in all.iter() {
                stats.entry(k.clone()).or_insert_with(|| EntryStats::from_entry(e));
            }
            let evicted = compute_prune_keys(&stats, now, &limits);
            if !evicted.is_empty() {
                store.remove(&evicted)?;
            }
            let evicted_set: HashSet<&str> = evicted.iter().map(String::as_str).collect();
            for (k, v) in all {
                if !evicted_set.contains(k.as_str()) {
                    mem.entry(k).or_insert(v);
                }
            }
            for k in &evicted {
                mem.remove(k);
            }
            Ok(())
        })
        .await
        .map_err(join_error)??;
        Ok(())
    }

    pub fn peek(&self, url: &str) -> Option<SiteMetaCacheEntry> {
        let memory = lock_memory(&self.memory);
        memory.get(&normalize_cache_key(url)).cloned()
    }

    /// 清空全部缓存条目（内存 + 磁盘）。命令层 `browser_site_meta_clear` 使用：
    /// 仅清 store 会留下会话内 `peek`/get 仍命中陈旧内存条目的窗口。
    /// 全程持有 memory 锁：先写 store（写失败则不动内存，错误上抛），再清内存，
    /// 避免并发 `report()` 在 store 与内存提交之间插入后被清掉（内存/磁盘分叉）。
    pub fn clear(&self) -> Result<(), AppError> {
        let mut memory = lock_memory(&self.memory);
        self.store.clear()?;
        memory.clear();
        Ok(())
    }

    /// 批量写入缓存条目（前端写路径，与预览端 PUT /site-meta-cache 对齐）。
    /// 键经 `normalize_cache_key` 规范化；内存 + 磁盘同步写入，并按
    /// `SiteMetaCacheLimits` 在单个 store 事务内淘汰同批键。
    pub fn upsert(&self, entries: &HashMap<String, SiteMetaCacheEntry>) -> Result<(), AppError> {
        let mut normalized = HashMap::with_capacity(entries.len());
        for (url, entry) in entries {
            normalized.insert(normalize_cache_key(url), entry.clone());
        }
        let now = (self.now_ms)();
        let mut memory = lock_memory(&self.memory);
        let evicted = plan_mutation_prune(&memory, &normalized, &[], now, &self.limits);
        apply_store_and_memory(&self.store, &mut memory, &normalized, &[], &evicted, false)?;
        Ok(())
    }

    /// 批量删除缓存条目（前端写路径，与预览端 DELETE /site-meta-cache 对齐）。
    /// 全程持有 memory 锁：先写 store（写失败则不动内存，错误上抛），再删内存，
    /// 避免并发 `report()` 在窗口内写回的条目被内存侧漏删（store 残留）。
    pub fn remove(&self, urls: &[String]) -> Result<(), AppError> {
        let keys: Vec<String> = urls.iter().map(|u| normalize_cache_key(u)).collect();
        let now = (self.now_ms)();
        let mut memory = lock_memory(&self.memory);
        let evicted = plan_mutation_prune(&memory, &HashMap::new(), &keys, now, &self.limits);
        apply_store_and_memory(&self.store, &mut memory, &HashMap::new(), &keys, &evicted, false)?;
        Ok(())
    }

    /// 回填已抓取 favicon 的 data-URI（静默渲染路径生成后调用），持久化到内存 + 磁盘，
    /// 使重启后镜像/缓存仍携带 data-URI —— 否则防盗链站点（bilibili/runoob）重启后
    /// 只剩裸 favicon URL，前端跨域 <img> 命中防盗链重定向回兜底图标。
    /// 无该 URL 的既有条目时不写入（data-URI 仅在已有 favicon_url 的基础上补全）。
    /// 全程持有 memory 锁（读-改-写与 store 提交、内存提交同一临界区）：写失败则
    /// 不动内存，错误上抛；同时保证与并发 `report()` 串行化，不丢失其标题/图标更新。
    /// 更新后的 data-URI 若触达 favicon 总量约束，按同一淘汰规则处理（可能淘汰自身）。
    pub fn update_favicon_data_uri(&self, url: &str, data_uri: &str) -> Result<bool, AppError> {
        let key = normalize_cache_key(url);
        let now = (self.now_ms)();
        let mut memory = lock_memory(&self.memory);
        let Some(existing) = memory.get(&key).cloned() else {
            return Ok(false);
        };
        if existing.favicon_data_uri == data_uri {
            return Ok(false);
        }
        let mut updated = existing;
        updated.favicon_data_uri = data_uri.to_string();
        let mut map = HashMap::new();
        map.insert(key.clone(), updated);
        let evicted = plan_mutation_prune(&memory, &map, &[], now, &self.limits);
        // 写失败则不动内存，错误上抛，避免内存/磁盘 data-URI 分叉。
        apply_store_and_memory(&self.store, &mut memory, &map, &[], &evicted, false)?;
        Ok(true)
    }

    /// 失败退避基数（与预览端 `RETRY_BASE_MS` 同构）：5 分钟。
    const RETRY_BASE_MS: i64 = 5 * 60 * 1000;
    /// 失败退避上限（与预览端 `RETRY_MAX_MS` 同构）：2 小时。
    const RETRY_MAX_MS: i64 = 2 * 3600 * 1000;

    /// 抓取失败落「墓碑」：fail_count+1、`next_retry_at` 指数退避
    /// （`min(BASE * 2^min(fail_count,5), MAX)`，与预览端 `markFailure` 同构）。
    /// 双端墓碑均持久化（预览端 markFailure 经 schedulePersist 写 JSON 持久层），
    /// 跨重启仍生效。既有条目（含已有标题/图标）保留字段不清空；无成功记录
    /// （last_ok_at==0）的条目才受退避约束（backoff 判定侧负责）。全程持有
    /// memory 锁，与 report/upsert/clear/update_favicon_data_uri 串行化；
    /// store 写失败仅 warn（尽力持久化，尽力项失败不阻塞调用方）。
    pub fn note_failure(&self, url: &str) -> Result<(), AppError> {
        let key = normalize_cache_key(url);
        let now = (self.now_ms)();
        let mut memory = lock_memory(&self.memory);
        let existing = memory.get(&key).cloned();
        let fail_count =
            existing.as_ref().map(|e| e.fail_count.saturating_add(1)).unwrap_or(1).max(1);
        let shift = fail_count.clamp(1, 5);
        let delay = Self::RETRY_BASE_MS.saturating_mul(1_i64 << shift).min(Self::RETRY_MAX_MS);
        let entry = SiteMetaCacheEntry {
            title: existing.as_ref().map(|e| e.title.clone()).unwrap_or_default(),
            title_source: existing.as_ref().map(|e| e.title_source.clone()).unwrap_or_default(),
            favicon_url: existing.as_ref().map(|e| e.favicon_url.clone()).unwrap_or_default(),
            favicon_data_uri: existing
                .as_ref()
                .map(|e| e.favicon_data_uri.clone())
                .unwrap_or_default(),
            fetched_at: now,
            last_ok_at: existing.as_ref().map(|e| e.last_ok_at).unwrap_or(0),
            next_retry_at: now + delay,
            fail_count,
        };
        let mut map = HashMap::new();
        map.insert(key.clone(), entry);
        let evicted = plan_mutation_prune(&memory, &map, &[], now, &self.limits);
        let persist_err =
            apply_store_and_memory(&self.store, &mut memory, &map, &[], &evicted, true)?;
        if let Some(e) = persist_err {
            tracing::warn!(url = %key, error = %e, "persist site meta failure tombstone failed");
        }
        Ok(())
    }

    pub async fn report(
        &self,
        url: &str,
        title: &str,
        favicon: &str,
        source: &str,
    ) -> Result<bool, AppError> {
        let key = normalize_cache_key(url);
        let key_for_log = key.clone();
        let title = title.to_string();
        let favicon = favicon.to_string();
        let source = source.to_string();
        let store = self.store.clone();
        let memory = self.memory.clone();
        let limits = self.limits;
        let now = (self.now_ms)();
        let outcome =
            tokio::task::spawn_blocking(move || -> Result<ReportBlockingOutcome, AppError> {
                let mut mem = lock_memory(&memory);
                let existing = mem.get(&key).cloned();
                let cur_title = existing.as_ref().map(|e| e.title.as_str()).unwrap_or("");
                let cur_source = existing.as_ref().map(|e| e.title_source.as_str());
                let title_applied = !title.is_empty()
                    && should_apply_exact_match_title(cur_title, &key, &title, &source, cur_source);
                let existing_fav = existing
                    .as_ref()
                    .map(|e| existing_favicon_baseline(&e.favicon_data_uri, &e.favicon_url));
                let favicon_applied = should_replace_favicon(existing_fav.as_deref(), &favicon);
                if !title_applied && !favicon_applied {
                    return Ok(ReportBlockingOutcome { changed: false, persist_error: None });
                }
                let entry = SiteMetaCacheEntry {
                    title: if title_applied {
                        title.clone()
                    } else {
                        existing.as_ref().map(|e| e.title.clone()).unwrap_or_default()
                    },
                    title_source: if title_applied {
                        source.clone()
                    } else {
                        existing.as_ref().map(|e| e.title_source.clone()).unwrap_or_default()
                    },
                    favicon_url: if favicon_applied {
                        favicon.clone()
                    } else {
                        existing.as_ref().map(|e| e.favicon_url.clone()).unwrap_or_default()
                    },
                    favicon_data_uri: existing
                        .as_ref()
                        .map(|e| e.favicon_data_uri.clone())
                        .unwrap_or_default(),
                    fetched_at: now,
                    last_ok_at: now,
                    next_retry_at: 0,
                    fail_count: 0,
                };
                let mut map = HashMap::new();
                map.insert(key.clone(), entry.clone());
                let evicted = plan_mutation_prune(&mem, &map, &[], now, &limits);
                let persist_error =
                    apply_store_and_memory(&store, &mut mem, &map, &[], &evicted, true)?
                        .map(|e| e.to_string());
                tracing::debug!(
                    url = %key,
                    title_applied,
                    favicon_applied,
                    new_title = %entry.title,
                    new_title_len = entry.title.len(),
                    new_favicon = %entry.favicon_url,
                    new_favicon_len = entry.favicon_url.len(),
                    "page_meta.report: cache updated"
                );
                drop(mem);
                Ok(ReportBlockingOutcome { changed: true, persist_error })
            })
            .await
            .map_err(join_error)??;
        if let Some(err) = outcome.persist_error {
            tracing::warn!(url = %key_for_log, error = %err, "persist site meta upsert failed");
        }
        Ok(outcome.changed)
    }

    /// `note_failure` 的 offload 版本：命令 / 后台 async 路径应调用本方法，
    /// 把持 memory 锁的 SQLite 写入放到 blocking 线程池执行。
    pub async fn note_failure_async(&self, url: &str) -> Result<(), AppError> {
        let svc = self.clone();
        let url = url.to_string();
        tokio::task::spawn_blocking(move || svc.note_failure(&url)).await.map_err(join_error)?
    }

    /// `update_favicon_data_uri` 的 offload 版本：命令 / 后台 async 路径应调用本方法。
    pub async fn update_favicon_data_uri_async(
        &self,
        url: &str,
        data_uri: &str,
    ) -> Result<bool, AppError> {
        let svc = self.clone();
        let url = url.to_string();
        let data_uri = data_uri.to_string();
        tokio::task::spawn_blocking(move || svc.update_favicon_data_uri(&url, &data_uri))
            .await
            .map_err(join_error)?
    }
}

fn lock_memory(
    memory: &Mutex<HashMap<String, SiteMetaCacheEntry>>,
) -> MutexGuard<'_, HashMap<String, SiteMetaCacheEntry>> {
    memory.lock().unwrap_or_else(|e| e.into_inner())
}

fn join_error(err: tokio::task::JoinError) -> AppError {
    AppError::Internal(format!("spawn_blocking failed: {err}"))
}

/// 计算一次变更后的淘汰键列表（按 key 升序）。顺序：
/// 1. 过期墓碑：`last_ok_at == 0` 且 `fetched_at > 0` 且 `now - fetched_at > max_age`；
///    `fetched_at <= 0` 视为时间戳缺失，只参与条数约束不参与过期判定。
/// 2. 墓碑条数超出 `max_tombstones`：按 `(fetched_at, key)` 升序淘汰最旧。
/// 3. 成功条目条数超出 `max_success_entries`：按 `(fetched_at, key)` 升序淘汰最旧。
/// 4. favicon data-URI 总字节数超出 `max_favicon_chars`：优先按 `(fetched_at, key)`
///    升序淘汰成功条目；若仍超出再淘汰墓碑。单条自身超过容量时会在该循环中被淘汰。
fn compute_prune_keys(
    stats: &HashMap<String, EntryStats>,
    now: i64,
    limits: &SiteMetaCacheLimits,
) -> Vec<String> {
    let mut evicted: BTreeSet<String> = BTreeSet::new();
    for (key, s) in stats {
        if s.last_ok_at == 0
            && s.fetched_at > 0
            && now.saturating_sub(s.fetched_at) > limits.tombstone_max_age_ms
        {
            evicted.insert(key.clone());
        }
    }

    let tombstones = sorted_keys_by_age(stats, false);
    let remaining_tombstones: Vec<&(String, i64)> =
        tombstones.iter().filter(|(k, _)| !evicted.contains(k)).collect();
    let excess_tombstones = remaining_tombstones.len().saturating_sub(limits.max_tombstones);
    for (k, _) in remaining_tombstones.into_iter().take(excess_tombstones) {
        evicted.insert(k.clone());
    }

    let success = sorted_keys_by_age(stats, true);
    let remaining_success: Vec<&(String, i64)> =
        success.iter().filter(|(k, _)| !evicted.contains(k)).collect();
    let excess_success = remaining_success.len().saturating_sub(limits.max_success_entries);
    for (k, _) in remaining_success.into_iter().take(excess_success) {
        evicted.insert(k.clone());
    }

    let mut total: usize = stats
        .iter()
        .filter(|(k, _)| !evicted.contains(*k))
        .fold(0usize, |acc, (_, s)| acc.saturating_add(s.favicon_chars));
    if total > limits.max_favicon_chars {
        for (k, _) in &success {
            if total <= limits.max_favicon_chars {
                break;
            }
            if !evicted.contains(k) && evicted.insert(k.clone()) {
                total = total.saturating_sub(stats[k].favicon_chars);
            }
        }
    }
    if total > limits.max_favicon_chars {
        for (k, _) in &tombstones {
            if total <= limits.max_favicon_chars {
                break;
            }
            if !evicted.contains(k) && evicted.insert(k.clone()) {
                total = total.saturating_sub(stats[k].favicon_chars);
            }
        }
    }
    evicted.into_iter().collect()
}

fn sorted_keys_by_age(stats: &HashMap<String, EntryStats>, is_success: bool) -> Vec<(String, i64)> {
    let mut keys: Vec<(String, i64)> = stats
        .iter()
        .filter(|(_, s)| (s.last_ok_at > 0) == is_success)
        .map(|(k, s)| (k.clone(), s.fetched_at))
        .collect();
    keys.sort_unstable_by(|a, b| a.1.cmp(&b.1).then_with(|| a.0.cmp(&b.0)));
    keys
}

fn plan_mutation_prune(
    memory: &HashMap<String, SiteMetaCacheEntry>,
    upserts: &HashMap<String, SiteMetaCacheEntry>,
    removes: &[String],
    now: i64,
    limits: &SiteMetaCacheLimits,
) -> Vec<String> {
    let mut stats: HashMap<String, EntryStats> =
        HashMap::with_capacity(memory.len() + upserts.len());
    for (k, e) in memory {
        stats.insert(k.clone(), EntryStats::from_entry(e));
    }
    for k in removes {
        stats.remove(k);
    }
    for (k, e) in upserts {
        stats.insert(k.clone(), EntryStats::from_entry(e));
    }
    compute_prune_keys(&stats, now, limits)
}

/// 先在同一 store 事务提交 upserts + deletes，再提交内存投影；strict 模式下 store
/// 失败直接返回错误且内存不变，best_effort 模式返回持久化错误并照常更新内存。
fn apply_store_and_memory(
    store: &SiteMetaCacheStore,
    memory: &mut HashMap<String, SiteMetaCacheEntry>,
    upserts: &HashMap<String, SiteMetaCacheEntry>,
    removes: &[String],
    evicted: &[String],
    best_effort: bool,
) -> Result<Option<AppError>, AppError> {
    let mut delete_keys: Vec<String> = removes.to_vec();
    let mut seen: HashSet<String> = removes.iter().cloned().collect();
    for k in evicted {
        if seen.insert(k.clone()) {
            delete_keys.push(k.clone());
        }
    }
    match store.apply(upserts, &delete_keys) {
        Ok(()) => {
            apply_memory_projection(memory, upserts, removes, evicted);
            Ok(None)
        },
        Err(e) if best_effort => {
            apply_memory_projection(memory, upserts, removes, evicted);
            Ok(Some(e))
        },
        Err(e) => Err(e),
    }
}

fn apply_memory_projection(
    memory: &mut HashMap<String, SiteMetaCacheEntry>,
    upserts: &HashMap<String, SiteMetaCacheEntry>,
    removes: &[String],
    evicted: &[String],
) {
    let evicted_set: HashSet<&str> = evicted.iter().map(String::as_str).collect();
    let removes_set: HashSet<&str> = removes.iter().map(String::as_str).collect();
    for (k, v) in upserts {
        if !evicted_set.contains(k.as_str()) && !removes_set.contains(k.as_str()) {
            memory.insert(k.clone(), v.clone());
        }
    }
    for k in removes {
        memory.remove(k);
    }
    for k in evicted {
        memory.remove(k);
    }
}

fn chrono_now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::meta_merge::{META_SOURCE_COM, META_SOURCE_HTTP};
    use crate::site_meta_cache::SiteMetaCacheStore;
    use std::env::temp_dir;
    use std::path::Path;
    use std::sync::atomic::{AtomicI64, Ordering};

    fn open_service(name: &str) -> (Arc<PageMetaService>, std::path::PathBuf) {
        let dir = temp_dir().join(format!("adl-pms-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let store = SiteMetaCacheStore::open(&dir).unwrap();
        (Arc::new(PageMetaService::new(store)), dir)
    }

    fn make_dir(name: &str) -> std::path::PathBuf {
        let dir = temp_dir().join(format!("adl-pms-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn open_service_with_clock(
        name: &str,
        limits: SiteMetaCacheLimits,
        now: Arc<AtomicI64>,
    ) -> (Arc<PageMetaService>, std::path::PathBuf) {
        let dir = make_dir(name);
        let store = SiteMetaCacheStore::open(&dir).unwrap();
        let clock_now = now.clone();
        let svc = PageMetaService::with_limits_and_clock(
            store,
            limits,
            Arc::new(move || clock_now.load(Ordering::SeqCst)),
        );
        (Arc::new(svc), dir)
    }

    fn wide_limits() -> SiteMetaCacheLimits {
        SiteMetaCacheLimits {
            max_success_entries: 10,
            max_favicon_chars: usize::MAX,
            max_tombstones: 10,
            tombstone_max_age_ms: i64::MAX,
        }
    }

    fn cache_entry(
        title: &str,
        fetched_at: i64,
        last_ok_at: i64,
        favicon_data_uri: &str,
    ) -> SiteMetaCacheEntry {
        SiteMetaCacheEntry {
            title: title.into(),
            title_source: META_SOURCE_HTTP.into(),
            favicon_url: format!("https://{title}.example/favicon.ico"),
            favicon_data_uri: favicon_data_uri.into(),
            fetched_at,
            last_ok_at,
            next_retry_at: 0,
            fail_count: 0,
        }
    }

    fn assert_memory_matches_store(svc: &PageMetaService, dir: &Path) {
        let memory = svc.memory.lock().unwrap();
        let store = SiteMetaCacheStore::open(dir).unwrap();
        let stored = store.get_all().unwrap();
        let mem_keys: std::collections::HashSet<String> = memory.keys().cloned().collect();
        let store_keys: std::collections::HashSet<String> = stored.keys().cloned().collect();
        assert_eq!(mem_keys, store_keys, "内存与 store 的键集合应一致");
        for (k, v) in memory.iter() {
            let s = stored.get(k).expect("store missing memory key");
            assert_eq!(s.title, v.title);
            assert_eq!(s.title_source, v.title_source);
            assert_eq!(s.favicon_url, v.favicon_url);
            assert_eq!(s.favicon_data_uri, v.favicon_data_uri);
            assert_eq!(s.fetched_at, v.fetched_at);
            assert_eq!(s.last_ok_at, v.last_ok_at);
            assert_eq!(s.next_retry_at, v.next_retry_at);
            assert_eq!(s.fail_count, v.fail_count);
        }
    }

    fn memory_keys(svc: &PageMetaService) -> std::collections::BTreeSet<String> {
        svc.memory.lock().unwrap().keys().cloned().collect()
    }

    #[tokio::test]
    async fn peek_returns_memory_entry() {
        let (svc, _) = open_service("peek");
        let entry = SiteMetaCacheEntry {
            title: "T".into(),
            title_source: "http".into(),
            favicon_url: "".into(),
            favicon_data_uri: "".into(),
            fetched_at: 0,
            last_ok_at: 0,
            next_retry_at: 0,
            fail_count: 0,
        };
        svc.memory.lock().unwrap().insert("https://a.com/".into(), entry.clone());
        assert_eq!(svc.peek("https://a.com/#x").unwrap().title, "T");
    }

    #[tokio::test]
    async fn clear_empties_memory_and_store() {
        // 清空必须同时覆盖内存缓存与磁盘缓存：仅清 store 会留下会话内 peek 命中
        // 陈旧内存条目的窗口。
        let (svc, dir) = open_service("clear");
        svc.report("https://a.example/", "标题", "", META_SOURCE_COM).await.unwrap();
        assert!(svc.peek("https://a.example/").is_some());
        svc.clear().unwrap();
        assert!(svc.peek("https://a.example/").is_none(), "clear 必须清空内存缓存");
        let store = SiteMetaCacheStore::open(&dir).unwrap();
        assert!(store.get_all().unwrap().is_empty(), "clear 必须清空磁盘缓存");
    }

    #[tokio::test]
    async fn upsert_and_remove_update_memory_and_store() {
        // 前端写路径（tauri/preview 双端一致）：upsert 写内存 + 磁盘且键归一化，
        // remove 同步删除。
        let (svc, dir) = open_service("upsert-remove");
        let mut entries = HashMap::new();
        entries.insert(
            "https://a.example/".into(),
            SiteMetaCacheEntry {
                title: "A".into(),
                title_source: META_SOURCE_COM.into(),
                favicon_url: "".into(),
                favicon_data_uri: "".into(),
                fetched_at: 0,
                last_ok_at: 0,
                next_retry_at: 0,
                fail_count: 0,
            },
        );
        svc.upsert(&entries).unwrap();
        assert_eq!(svc.peek("https://a.example/#frag").unwrap().title, "A", "键应归一化");
        svc.remove(&["https://a.example/".into()]).unwrap();
        assert!(svc.peek("https://a.example/").is_none());
        let store = SiteMetaCacheStore::open(&dir).unwrap();
        assert!(store.get_all().unwrap().is_empty(), "remove 必须同步磁盘");
    }

    #[tokio::test]
    async fn update_favicon_data_uri_persists_and_preserves_fields() {
        // 静默路径回填 data-URI：必须写内存 + 磁盘，且保留既有的 title/favicon_url。
        let (svc, dir) = open_service("data-uri");
        svc.report("https://b.example/", "B站", "https://cdn.b.example/icon.ico", META_SOURCE_COM)
            .await
            .unwrap();
        // 更新 data-URI → 返回 changed=true
        assert!(
            svc.update_favicon_data_uri("https://b.example/", "data:image/x-icon;base64,AA")
                .unwrap()
        );
        let e = svc.peek("https://b.example/").unwrap();
        assert_eq!(e.favicon_data_uri, "data:image/x-icon;base64,AA");
        assert_eq!(e.title, "B站", "回填 data-URI 不得覆盖标题");
        assert_eq!(e.favicon_url, "https://cdn.b.example/icon.ico", "回填不得覆盖 favicon URL");
        // 相同值再更新 → changed=false 且不报错
        assert!(
            !svc.update_favicon_data_uri("https://b.example/", "data:image/x-icon;base64,AA")
                .unwrap()
        );
        // 磁盘持久化（新建服务从 store 预载能取回 data-URI）
        let store = crate::site_meta_cache::SiteMetaCacheStore::open(&dir).unwrap();
        let svc2 = PageMetaService::new(store);
        svc2.preload().await.unwrap();
        assert_eq!(
            svc2.peek("https://b.example/").unwrap().favicon_data_uri,
            "data:image/x-icon;base64,AA"
        );
        // 无既有条目 → no-op（返回 false，不新增）
        assert!(
            !svc.update_favicon_data_uri("https://missing.example/", "data:image/png;base64,BB")
                .unwrap()
        );
        assert!(svc.peek("https://missing.example/").is_none());
    }

    #[tokio::test]
    async fn report_com_does_not_clobber_http_title() {
        let (svc, _) = open_service("report");
        svc.report("https://a.com/", "真实标题", "", META_SOURCE_HTTP).await.unwrap();
        svc.report("https://a.com/", "陈旧标题", "", META_SOURCE_COM).await.unwrap();
        assert_eq!(svc.peek("https://a.com/").unwrap().title, "真实标题");
    }

    #[tokio::test]
    async fn report_com_fills_placeholder_title() {
        let (svc, _) = open_service("report-placeholder");
        // 占位标题无法经 report 写入（占位门控拒绝 incoming 占位），
        // 故直接构造内存条目，模拟"当前为占位标题"（与 JS 侧经 JSON 持久层预载等价）。
        svc.memory.lock().unwrap().insert(
            "https://a.com/".into(),
            SiteMetaCacheEntry {
                title: "a.com".into(),
                title_source: META_SOURCE_HTTP.into(),
                favicon_url: String::new(),
                favicon_data_uri: String::new(),
                fetched_at: 0,
                last_ok_at: 0,
                next_retry_at: 0,
                fail_count: 0,
            },
        );
        // com 上报真实标题 → 占位当前标题可被覆盖（should_apply_exact_match_title 占位分支）
        assert!(svc.report("https://a.com/", "真实标题", "", META_SOURCE_COM).await.unwrap());
        let e = svc.peek("https://a.com/").unwrap();
        assert_eq!(e.title, "真实标题");
        assert_eq!(e.title_source, META_SOURCE_COM);
    }

    /// 最小测试订阅者：捕获 WARN/ERROR 事件消息（⑬a 断言 upsert 失败被记录日志）。
    #[derive(Clone)]
    struct CapturingSubscriber {
        warns: std::sync::Arc<std::sync::Mutex<Vec<String>>>,
    }
    impl tracing::Subscriber for CapturingSubscriber {
        fn enabled(&self, _: &tracing::Metadata<'_>) -> bool {
            true
        }
        fn new_span(&self, _: &tracing::span::Attributes<'_>) -> tracing::span::Id {
            tracing::span::Id::from_u64(1)
        }
        fn record(&self, _: &tracing::span::Id, _: &tracing::span::Record<'_>) {}
        fn record_follows_from(&self, _: &tracing::span::Id, _: &tracing::span::Id) {}
        fn event(&self, event: &tracing::Event<'_>) {
            if event.metadata().level() <= &tracing::Level::WARN {
                let mut out = String::new();
                let mut v = CollectFields(&mut out);
                event.record(&mut v);
                self.warns.lock().unwrap().push(out);
            }
        }
        fn enter(&self, _: &tracing::span::Id) {}
        fn exit(&self, _: &tracing::span::Id) {}
    }
    struct CollectFields<'a>(&'a mut String);
    impl tracing::field::Visit for CollectFields<'_> {
        fn record_str(&mut self, field: &tracing::field::Field, value: &str) {
            self.0.push_str(&format!("{}={} ", field.name(), value));
        }
        fn record_debug(&mut self, field: &tracing::field::Field, value: &dyn std::fmt::Debug) {
            self.0.push_str(&format!("{}={:?} ", field.name(), value));
        }
        fn record_i64(&mut self, field: &tracing::field::Field, value: i64) {
            self.0.push_str(&format!("{}={} ", field.name(), value));
        }
        fn record_u64(&mut self, field: &tracing::field::Field, value: u64) {
            self.0.push_str(&format!("{}={} ", field.name(), value));
        }
        fn record_bool(&mut self, field: &tracing::field::Field, value: bool) {
            self.0.push_str(&format!("{}={} ", field.name(), value));
        }
    }

    #[tokio::test]
    async fn upsert_failure_logs_warning() {
        // ⑬a：report 的 upsert 失败此前被 `let _ =` 静默吞掉，磁盘持久化丢失无任何痕迹。
        // 必须通过 tracing::warn! 记录。
        let dir = temp_dir().join(format!("adl-pms-upsert-warn-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        // 用只读连接制造 upsert 必然失败（query_only 阻止写入）。
        let conn = rusqlite::Connection::open(dir.join("db.sqlite")).unwrap();
        conn.execute_batch("PRAGMA query_only = ON;").unwrap();
        let store = Arc::new(crate::site_meta_cache::from_connection_for_test(conn));
        let svc = Arc::new(PageMetaService::new(store));

        let warns = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let sub = CapturingSubscriber { warns: warns.clone() };
        // with_default 只影响当前线程；report 是 async，须在独立线程的 runtime 上执行，
        // 且该线程的默认订阅者指向捕获器（tokio::test 内部不能再次 block_on）。
        let svc2 = svc.clone();
        std::thread::spawn(move || {
            let rt = tokio::runtime::Runtime::new().unwrap();
            tracing::subscriber::with_default(sub, || {
                rt.block_on(async {
                    svc2.report("https://a.com/", "标题", "", META_SOURCE_HTTP).await.unwrap();
                });
            });
        })
        .join()
        .unwrap();
        assert!(
            !warns.lock().unwrap().is_empty(),
            "upsert 失败必须记录 warn 日志（当前被静默吞掉）"
        );
    }

    #[tokio::test]
    async fn note_failure_backs_off_and_persists_across_restart() {
        // 静默抓取全空（超时/登录墙/反爬）时落「墓碑」条目：fail_count+1、
        // next_retry_at 指数退避，并持久化到 store —— 重启后（preload 载入）
        // 仍处于退避态，失败站点不再每次启动都重抓。
        let (svc, dir) = open_service("note-failure-persist");
        svc.note_failure("https://fail.example/").unwrap();
        let e = svc.peek("https://fail.example/").unwrap();
        assert_eq!(e.fail_count, 1);
        assert_eq!(e.last_ok_at, 0, "失败不得伪造成功");
        assert_eq!(e.title, "");
        assert!(e.next_retry_at > chrono_now_ms(), "退避期必须在未来");
        // 跨重启：新实例从同一目录 preload，墓碑仍在
        let store = crate::site_meta_cache::SiteMetaCacheStore::open(&dir).unwrap();
        let svc2 = PageMetaService::new(store);
        svc2.preload().await.unwrap();
        let e2 = svc2.peek("https://fail.example/").unwrap();
        assert_eq!(e2.fail_count, 1);
        assert!(e2.next_retry_at > 0);
        // 再次失败：退避时长不下降、fail_count 递增
        svc2.note_failure("https://fail.example/").unwrap();
        let e3 = svc2.peek("https://fail.example/").unwrap();
        assert_eq!(e3.fail_count, 2);
        assert!(e3.next_retry_at >= e2.next_retry_at);
    }

    #[tokio::test]
    async fn note_failure_preserves_good_entry_and_report_resets() {
        // 已有成功条目（last_ok_at>0）被失败不清空标题/图标；退避仅约束无成功记录的条目。
        // 之后一次成功 report 清零 fail_count / next_retry_at。
        let (svc, _) = open_service("note-failure-preserve");
        svc.report(
            "https://ok.example/",
            "真实标题",
            "https://cdn.ok.example/i.ico",
            META_SOURCE_COM,
        )
        .await
        .unwrap();
        svc.note_failure("https://ok.example/").unwrap();
        let e = svc.peek("https://ok.example/").unwrap();
        assert_eq!(e.fail_count, 1);
        assert_eq!(e.title, "真实标题", "失败不得清空既有标题");
        assert_eq!(e.favicon_url, "https://cdn.ok.example/i.ico");
        assert!(e.last_ok_at > 0);
        svc.report("https://ok.example/", "新标题", "", META_SOURCE_COM).await.unwrap();
        let e = svc.peek("https://ok.example/").unwrap();
        assert_eq!(e.fail_count, 0, "成功后退避清零");
        assert_eq!(e.next_retry_at, 0);
    }

    #[tokio::test]
    async fn report_captcha_title_is_rejected() {
        // report 来源（iframe 渲染期）携带验证码标题 → should_apply_exact_match_title 拒绝，
        // 不会覆盖现有占位/真实标题。
        let (svc, _) = open_service("report-captcha");
        let changed = svc
            .report("https://www.bilibili.com/", "验证码_哔哩哔哩", "", META_SOURCE_HTTP)
            .await
            .unwrap();
        // 无既有条目时 report 返回 false 且不新增内存条目（验证码标题绝不落库/落缓存）。
        assert!(!changed);
        assert!(svc.peek("https://www.bilibili.com/").is_none(), "验证码标题不得写入缓存");
    }

    #[tokio::test]
    async fn success_entry_cap_evicts_oldest_fetched_at() {
        let limits = SiteMetaCacheLimits { max_success_entries: 2, ..wide_limits() };
        let now = Arc::new(AtomicI64::new(100));
        let (svc, dir) = open_service_with_clock("cap-success", limits, now.clone());
        now.store(100, Ordering::SeqCst);
        svc.report("https://a.example/", "标题A", "", META_SOURCE_COM).await.unwrap();
        now.store(200, Ordering::SeqCst);
        svc.report("https://b.example/", "标题B", "", META_SOURCE_COM).await.unwrap();
        now.store(300, Ordering::SeqCst);
        svc.report("https://c.example/", "标题C", "", META_SOURCE_COM).await.unwrap();
        assert!(svc.peek("https://a.example/").is_none());
        assert!(svc.peek("https://b.example/").is_some());
        assert!(svc.peek("https://c.example/").is_some());
        assert_memory_matches_store(&svc, &dir);
    }

    #[tokio::test]
    async fn success_entry_cap_breaks_fetched_at_ties_by_key() {
        let limits = SiteMetaCacheLimits { max_success_entries: 2, ..wide_limits() };
        let now = Arc::new(AtomicI64::new(500));
        let (svc, dir) = open_service_with_clock("cap-success-tie", limits, now);
        for (url, title) in [
            ("https://c.example/", "标题C"),
            ("https://a.example/", "标题A"),
            ("https://b.example/", "标题B"),
        ] {
            svc.report(url, title, "", META_SOURCE_COM).await.unwrap();
        }
        assert!(svc.peek("https://a.example/").is_none());
        assert!(svc.peek("https://b.example/").is_some());
        assert!(svc.peek("https://c.example/").is_some());
        assert_memory_matches_store(&svc, &dir);
    }

    #[tokio::test]
    async fn favicon_cap_evicts_oldest_success_until_under() {
        let limits = SiteMetaCacheLimits { max_favicon_chars: 10, ..wide_limits() };
        let now = Arc::new(AtomicI64::new(100));
        let (svc, dir) = open_service_with_clock("cap-favicon", limits, now);
        let mut entries = HashMap::new();
        entries.insert("https://a.example/".into(), cache_entry("a", 100, 100, "aaaaaa"));
        entries.insert("https://b.example/".into(), cache_entry("b", 200, 200, "bbbbbb"));
        svc.upsert(&entries).unwrap();
        assert!(svc.peek("https://a.example/").is_none());
        assert!(svc.peek("https://b.example/").is_some());
        assert_memory_matches_store(&svc, &dir);
    }

    #[tokio::test]
    async fn oversized_favicon_evicts_entry_on_update_and_upsert() {
        let limits = SiteMetaCacheLimits { max_favicon_chars: 10, ..wide_limits() };
        let now = Arc::new(AtomicI64::new(100));
        let (svc, dir) = open_service_with_clock("cap-favicon-oversized", limits, now);
        svc.report("https://big.example/", "标题", "", META_SOURCE_COM).await.unwrap();
        let huge = "x".repeat(20);
        assert!(svc.update_favicon_data_uri("https://big.example/", &huge).unwrap());
        assert!(svc.peek("https://big.example/").is_none());
        assert_memory_matches_store(&svc, &dir);
        let mut entries = HashMap::new();
        entries.insert("https://big2.example/".into(), cache_entry("big2", 200, 200, &huge));
        svc.upsert(&entries).unwrap();
        assert!(svc.peek("https://big2.example/").is_none());
        assert_memory_matches_store(&svc, &dir);
        assert!(memory_keys(&svc).is_empty());
    }

    #[tokio::test]
    async fn tombstone_cap_evicts_oldest_fetched_at() {
        let limits = SiteMetaCacheLimits { max_tombstones: 2, ..wide_limits() };
        let now = Arc::new(AtomicI64::new(100));
        let (svc, dir) = open_service_with_clock("cap-tombstone", limits, now.clone());
        now.store(100, Ordering::SeqCst);
        svc.note_failure("https://t1.example/").unwrap();
        now.store(200, Ordering::SeqCst);
        svc.note_failure("https://t2.example/").unwrap();
        now.store(300, Ordering::SeqCst);
        svc.note_failure("https://t3.example/").unwrap();
        assert!(svc.peek("https://t1.example/").is_none());
        assert!(svc.peek("https://t2.example/").is_some());
        assert!(svc.peek("https://t3.example/").is_some());
        assert_memory_matches_store(&svc, &dir);
    }

    #[tokio::test]
    async fn tombstone_age_expiry_uses_injected_clock() {
        let limits = SiteMetaCacheLimits {
            max_success_entries: 10,
            max_favicon_chars: usize::MAX,
            max_tombstones: 10,
            tombstone_max_age_ms: 1000,
        };
        let now = Arc::new(AtomicI64::new(100_000));
        let (svc, dir) = open_service_with_clock("tombstone-age", limits, now.clone());
        svc.note_failure("https://old.example/").unwrap();
        now.store(100_999, Ordering::SeqCst);
        svc.report("https://ok1.example/", "标题1", "", META_SOURCE_COM).await.unwrap();
        assert!(svc.peek("https://old.example/").is_some());
        now.store(101_001, Ordering::SeqCst);
        svc.report("https://ok2.example/", "标题2", "", META_SOURCE_COM).await.unwrap();
        assert!(svc.peek("https://old.example/").is_none());
        assert_memory_matches_store(&svc, &dir);
    }

    #[tokio::test]
    async fn preload_applies_limits_and_prunes_store() {
        let dir = make_dir("preload-limits");
        let store = SiteMetaCacheStore::open(&dir).unwrap();
        let mut initial = HashMap::new();
        initial.insert("https://old-success.example/".into(), cache_entry("old", 1, 1, "aaaa"));
        initial.insert("https://new-success.example/".into(), cache_entry("new", 2, 2, "bbbb"));
        initial.insert("https://old-tomb.example/".into(), cache_entry("t1", 920, 0, ""));
        initial.insert("https://new-tomb.example/".into(), cache_entry("t2", 950, 0, ""));
        initial.insert("https://expired-tomb.example/".into(), cache_entry("exp", 800, 0, ""));
        store.upsert(&initial).unwrap();
        let limits = SiteMetaCacheLimits {
            max_success_entries: 1,
            max_favicon_chars: 10,
            max_tombstones: 1,
            tombstone_max_age_ms: 100,
        };
        let now = Arc::new(AtomicI64::new(1000));
        let clock_now = now.clone();
        let svc = Arc::new(PageMetaService::with_limits_and_clock(
            store,
            limits,
            Arc::new(move || clock_now.load(Ordering::SeqCst)),
        ));
        svc.preload().await.unwrap();
        assert_eq!(
            memory_keys(&svc),
            std::collections::BTreeSet::from([
                "https://new-success.example/".to_string(),
                "https://new-tomb.example/".to_string(),
            ])
        );
        assert_memory_matches_store(&svc, &dir);
    }

    #[tokio::test]
    async fn mutations_keep_memory_and_store_consistent_under_eviction() {
        let limits = SiteMetaCacheLimits {
            max_success_entries: 2,
            max_favicon_chars: usize::MAX,
            max_tombstones: 1,
            tombstone_max_age_ms: i64::MAX,
        };
        let now = Arc::new(AtomicI64::new(100));
        let (svc, dir) = open_service_with_clock("mutation-consistency", limits, now.clone());
        now.store(100, Ordering::SeqCst);
        svc.report("https://a.example/", "标题A", "", META_SOURCE_COM).await.unwrap();
        now.store(200, Ordering::SeqCst);
        svc.report("https://b.example/", "标题B", "", META_SOURCE_COM).await.unwrap();
        now.store(300, Ordering::SeqCst);
        svc.report("https://c.example/", "标题C", "", META_SOURCE_COM).await.unwrap();
        assert_eq!(
            memory_keys(&svc),
            std::collections::BTreeSet::from([
                "https://b.example/".to_string(),
                "https://c.example/".to_string(),
            ])
        );
        assert_memory_matches_store(&svc, &dir);

        now.store(400, Ordering::SeqCst);
        svc.note_failure("https://gap1.example/").unwrap();
        now.store(500, Ordering::SeqCst);
        svc.note_failure("https://gap2.example/").unwrap();
        assert_eq!(
            memory_keys(&svc),
            std::collections::BTreeSet::from([
                "https://b.example/".to_string(),
                "https://c.example/".to_string(),
                "https://gap2.example/".to_string(),
            ])
        );
        assert_memory_matches_store(&svc, &dir);

        let mut entries = HashMap::new();
        entries.insert(
            "https://d.example/".into(),
            cache_entry("d", 600, 600, "data:image/png;base64,AA"),
        );
        svc.upsert(&entries).unwrap();
        assert_eq!(
            memory_keys(&svc),
            std::collections::BTreeSet::from([
                "https://c.example/".to_string(),
                "https://d.example/".to_string(),
                "https://gap2.example/".to_string(),
            ])
        );
        assert_memory_matches_store(&svc, &dir);

        svc.remove(&["https://c.example/".to_string()]).unwrap();
        assert!(svc.peek("https://c.example/").is_none());
        assert_memory_matches_store(&svc, &dir);

        assert!(
            svc.update_favicon_data_uri("https://d.example/", "data:image/png;base64,BBBB")
                .unwrap()
        );
        assert_memory_matches_store(&svc, &dir);

        now.store(700, Ordering::SeqCst);
        svc.note_failure("https://d.example/").unwrap();
        let d = svc.peek("https://d.example/").unwrap();
        assert_eq!(d.last_ok_at, 600);
        assert_eq!(d.title, "d");
        assert_memory_matches_store(&svc, &dir);

        svc.clear().unwrap();
        assert!(memory_keys(&svc).is_empty());
        assert_memory_matches_store(&svc, &dir);
    }

    #[test]
    fn memory_projection_deletes_win_when_upserts_and_removes_overlap() {
        let (svc, dir) = open_service("overlap");
        let key = "https://overlap.example/".to_string();
        let mut upserts = HashMap::new();
        upserts.insert(key.clone(), cache_entry("overlap", 100, 100, ""));
        let mut memory = lock_memory(&svc.memory);
        apply_store_and_memory(
            &svc.store,
            &mut memory,
            &upserts,
            std::slice::from_ref(&key),
            &[],
            false,
        )
        .unwrap();
        assert!(!memory.contains_key(&key));
        drop(memory);
        assert!(svc.peek(&key).is_none());
        assert_memory_matches_store(&svc, &dir);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn async_cache_mutations_persist_like_sync_ones() {
        let (svc, dir) = open_service("async-mutations");
        let mut entries = HashMap::new();
        entries.insert(
            "https://async.example/".into(),
            cache_entry("async", 100, 100, "data:image/png;base64,AA"),
        );
        svc.upsert(&entries).unwrap();
        assert!(
            svc.update_favicon_data_uri_async(
                "https://async.example/",
                "data:image/png;base64,BBBB"
            )
            .await
            .unwrap()
        );
        assert_eq!(
            svc.peek("https://async.example/").unwrap().favicon_data_uri,
            "data:image/png;base64,BBBB"
        );
        svc.note_failure_async("https://async.example/").await.unwrap();
        assert_memory_matches_store(&svc, &dir);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn note_failure_async_offloads_blocking_sqlite_work() {
        use std::sync::atomic::AtomicBool;
        use std::sync::mpsc;
        use std::time::Duration;

        let dir = make_dir("async-offload");
        let store = SiteMetaCacheStore::open(&dir).unwrap();
        let entered = Arc::new(AtomicBool::new(false));
        let released = Arc::new(AtomicBool::new(false));
        let (release_tx, release_rx) = mpsc::channel::<()>();
        let release_rx = Arc::new(Mutex::new(release_rx));
        let entered_clock = entered.clone();
        let released_clock = released.clone();
        let svc = Arc::new(PageMetaService::with_limits_and_clock(
            store,
            wide_limits(),
            Arc::new(move || {
                entered_clock.store(true, Ordering::SeqCst);
                // If note_failure_async runs this clock inline on the runtime thread, the
                // receiver times out before the test future can send the release signal.
                let signaled =
                    release_rx.lock().unwrap().recv_timeout(Duration::from_secs(1)).is_ok();
                released_clock.store(signaled, Ordering::SeqCst);
                chrono_now_ms()
            }),
        ));
        let worker = svc.clone();
        let task = tokio::spawn(async move {
            worker.note_failure_async("https://async-offload.example/").await
        });
        while !entered.load(Ordering::SeqCst) {
            tokio::task::yield_now().await;
        }
        let _ = release_tx.send(());
        task.await.unwrap().unwrap();
        assert!(
            released.load(Ordering::SeqCst),
            "note_failure_async blocked the async runtime instead of offloading to spawn_blocking"
        );
        assert!(svc.peek("https://async-offload.example/").is_some());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
