use crate::tree_cache_store::TreeCacheStore;
use adl_errors::AppError;
use adl_types::{
    RepoMapEntry, RetrievalFileTypeCount, RetrievalSnapshot, RetrievalStatusV1, WorkspaceTreeNode,
    now_ms,
};
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::{Mutex, OnceLock};
use tracing::{debug, info};

const MAX_TREE_DEPTH: usize = 64;
/// 普通文本候选文件总数上限（与检索历史预算一致）。
pub(crate) const MAX_COLLECTED_FILES: usize = 50_000;

/// 进程内文件树缓存（方案 C）：避免对同一工作区目录在短时间内重复全量扫描。
///
/// - 键：规范化后的工作区 root 路径
/// - 命中条件：缓存存在且未超过 `TREE_CACHE_TTL_MS`
/// - 失效：文件系统写操作（create/rename/delete/duplicate/move）通过
///   `invalidate_tree_cache` 显式清除对应条目；缓存本身也带 TTL 兜底，
///   避免外部改动（IDE 外部编辑、git checkout 等）导致的过期数据长期残留。
const TREE_CACHE_TTL_MS: i64 = 10_000;
const TREE_CACHE_MAX_ENTRIES: usize = 64;

struct CachedTree {
    tree: Vec<WorkspaceTreeNode>,
    captured_at: i64,
}

static TREE_CACHE: OnceLock<Mutex<HashMap<String, CachedTree>>> = OnceLock::new();

/// 每个 root 的失效代际计数器：`invalidate_tree_cache` 自增，扫描开始时读取，
/// 扫描结束写入前校验是否一致，避免"扫描与写操作并发"导致的过期数据回填缓存。
static TREE_CACHE_GENERATIONS: OnceLock<Mutex<HashMap<String, u64>>> = OnceLock::new();

fn tree_cache() -> &'static Mutex<HashMap<String, CachedTree>> {
    TREE_CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

fn tree_generations() -> &'static Mutex<HashMap<String, u64>> {
    TREE_CACHE_GENERATIONS.get_or_init(|| Mutex::new(HashMap::new()))
}

fn normalize_cache_key(root: &Path) -> String {
    let normalized = root.to_string_lossy().replace('\\', "/");
    // 尾斜杠归一：`C:/ws/` 与 `C:/ws` 同键，避免僵尸行（调用方传形不一仍收敛）。
    let trimmed = normalized.trim_end_matches('/').to_string();
    let key = if trimmed.is_empty() { normalized } else { trimmed };
    // Windows 路径大小写不敏感：同目录大小写变体收敛到同一行。
    #[cfg(windows)]
    {
        key.to_lowercase()
    }
    #[cfg(not(windows))]
    {
        key
    }
}

/// 读取 root 的当前失效代际。
fn generation_get(key: &str) -> u64 {
    tree_generations().lock().unwrap_or_else(|e| e.into_inner()).get(key).copied().unwrap_or(0)
}

/// root 的失效代际自增。
fn generation_bump(key: &str) {
    let mut gens = tree_generations().lock().unwrap_or_else(|e| e.into_inner());
    *gens.entry(key.to_string()).or_insert(0) += 1;
}

/// 返回 root 对应的缓存树与捕获时间（若命中且未过期）。过期条目会被移除。
fn tree_cache_get(root: &Path) -> Option<(Vec<WorkspaceTreeNode>, i64)> {
    let key = normalize_cache_key(root);
    let now = now_ms();
    let mut cache = tree_cache().lock().unwrap_or_else(|e| e.into_inner());
    match cache.get(&key) {
        Some(entry) if now.saturating_sub(entry.captured_at) < TREE_CACHE_TTL_MS => {
            Some((entry.tree.clone(), entry.captured_at))
        },
        Some(_) => {
            // 过期：移除旧条目，返回 None 触发重扫
            cache.remove(&key);
            None
        },
        None => None,
    }
}

/// 写入缓存。若 `expected_generation` 与当前代际不一致（期间发生过失效），
/// 说明扫描结果已过期，丢弃本次写入，避免并发写操作的回填竞态。
/// `captured_at` 由调用方传入：L1 时间与返回/落盘时间同一值，
/// 同内容的三次调用（miss → L2 命中 → L1 命中）返同一时间戳。
fn tree_cache_put(
    root: &Path,
    tree: Vec<WorkspaceTreeNode>,
    expected_generation: u64,
    captured_at: i64,
) {
    let key = normalize_cache_key(root);
    if generation_get(&key) != expected_generation {
        debug!(root = %key, "workspace tree scan stale, cache put dropped");
        return;
    }
    let mut cache = tree_cache().lock().unwrap_or_else(|e| e.into_inner());
    if cache.len() >= TREE_CACHE_MAX_ENTRIES {
        // 简单淘汰：移除任意一条以控制内存上限（HashMap 迭代顺序不稳定，仅用于限流）
        if let Some(oldest_key) = cache.keys().next().cloned() {
            cache.remove(&oldest_key);
        }
    }
    cache.insert(key, CachedTree { tree, captured_at });
}

/// 清除 root 的文件树缓存并递增其失效代际。任何文件系统写操作后必须调用，
/// 防止树过期；代际自增使"扫描中发生写操作"的并发窗口不会回填过期数据。
/// 附带删除 SQLite 落盘行（`remove_tree_cache_row`，best-effort，
/// 失败只记 `debug!`，永不让写操作失败）。
pub fn invalidate_tree_cache(root: &Path) {
    let key = normalize_cache_key(root);
    let mut cache = tree_cache().lock().unwrap_or_else(|e| e.into_inner());
    if cache.remove(&key).is_some() {
        debug!(root = %key, "workspace tree cache invalidated");
    }
    drop(cache);
    generation_bump(&key);
    remove_tree_cache_row(root);
}

/// `invalidate_tree_cache` 的 SQLite 部分拆出：best-effort，永不抛错。
fn remove_tree_cache_row(root: &Path) {
    let key = normalize_cache_key(root);
    let Some(dir) = tree_cache_dir() else { return };
    match TreeCacheStore::open(&dir) {
        Ok(store) => {
            if let Err(e) = store.remove(&key) {
                debug!(root = %key, error = %e, "tree cache row removal skipped");
            }
        },
        Err(e) => {
            debug!(root = %key, error = %e, "tree cache store open skipped");
        },
    }
}

/// L2 落盘目录显式注入（测试/开发逃生口，仿 `ADL_STORAGE_LOCATOR_PATH` 惯例）。
/// 仅绝对路径被采纳（防 CWD 漂移）；相对值视为未设置。
const TREE_CACHE_DIR_ENV: &str = "ADL_TREE_CACHE_DIR";

/// 已解析回退目录的过程级缓存：`argv`/定位器文件在进程启动后即固定，
/// 缓存避免每次失效/读取重扫 `argv` 与重读定位器文件；
/// 环境变量注入保持每次新鲜读取（单测隔离与运维覆盖用）。
static TREE_CACHE_FALLBACK_DIR: OnceLock<Option<PathBuf>> = OnceLock::new();

/// L2 SQLite 落盘目录解析（唯一收敛点）：
/// 1. `ADL_TREE_CACHE_DIR` 绝对路径（测试注入/运维覆盖，最高优先级，每次新鲜读取）；
/// 2. 本进程 `argv` 的 `--data-dir <dir>`（`adl-server` 启动契约：
///    壳层永远以解析后的存储根拉起它，见 `crates/server/src/bin/adl-server.rs`）；
/// 3. 存储定位器文件的 `TreeCache` 分类目录（覆盖无该 flag 的调用方，如壳层进程；
///    经 `adl-kernel::storage` canonical API 解析，per-category 覆盖自动生效）；
/// 4. 皆无 → `None`（调用方跳过 L2，行为等同现状）。
// 统一绝对路径过滤：argv `--data-dir` 与定位器解析的相对值一律视为 `None`
//（与 `ADL_TREE_CACHE_DIR` 口径一致，防 CWD 漂移建库）；调用方跳过 L2。
fn absolute_only(path: Option<PathBuf>) -> Option<PathBuf> {
    path.filter(|p| p.is_absolute())
}

/// `ADL_TREE_CACHE_DIR` 绝对覆盖（测试注入/运维，最高优先级）：设置页
/// stats/options/clear 经此与 L2 真实落点保持一致；相对值忽略（与 `tree_cache_dir` 同口径）。
pub fn tree_cache_dir_env_override() -> Option<PathBuf> {
    let dir = PathBuf::from(std::env::var_os(TREE_CACHE_DIR_ENV)?);
    dir.is_absolute().then_some(dir)
}

fn tree_cache_dir() -> Option<PathBuf> {
    // env 覆盖口径收敛一处（相对值忽略、防 CWD 漂移，见 `tree_cache_dir_env_override`）。
    if let Some(dir) = tree_cache_dir_env_override() {
        return Some(dir);
    }
    TREE_CACHE_FALLBACK_DIR
        .get_or_init(|| {
            absolute_only(data_dir_from_args(
                std::env::args_os().map(|arg| arg.to_string_lossy().into_owned()),
            ))
            .or_else(|| absolute_only(locator_tree_cache_dir()))
        })
        .clone()
}

/// 纯函数（单测友好）：从参数流（含 argv[0]，内部跳过）中提取 `--data-dir <dir>`（空格式，
/// 与 `crates/server/src/bin/adl-server.rs` 的解析一致；另容忍 `--data-dir=<dir>`）。
/// 首个 `--data-dir` 即返回；无值（末尾孤 flag）返回 `None`。
fn data_dir_from_args(args: impl IntoIterator<Item = String>) -> Option<PathBuf> {
    let mut args = args.into_iter();
    // 跳过 argv[0]（可执行文件名）。
    args.next()?;
    while let Some(arg) = args.next() {
        if arg == "--data-dir" {
            return args.next().map(PathBuf::from);
        }
        if let Some(value) = arg.strip_prefix("--data-dir=") {
            return Some(PathBuf::from(value));
        }
    }
    None
}

/// 存储定位器文件的 TreeCache 落盘目录（`None` = 无可信解析，调用方跳过 L2）。
/// 经 `StorageCategory::TreeCache` canonical 解析（`StoragePaths::resolve` 后取
/// `dir()` 的父目录），per-category 覆盖自动生效；损坏/缺失回 `None`（永不阻塞）。
fn locator_tree_cache_dir() -> Option<PathBuf> {
    let locator = adl_kernel::storage::load_locator();
    // 默认值仅在"统一根缺席且无 TreeCache 覆盖"时被消费——该情形已在纯函数内回
    // `None`，此处取值不影响结果（defaults 形态仿 `engine::storage_from_locator`）。
    let fallback_root = locator.selection.root.clone().unwrap_or_default();
    let defaults = adl_kernel::storage::StorageDefaults {
        root: fallback_root.clone(),
        credentials_dir: adl_kernel::storage::locator_dir().join("credentials"),
        downloads_dir: fallback_root,
    };
    tree_cache_dir_from_selection(&locator.selection, &defaults)
}

/// 纯函数（单测友好）：由 locator selection 解析 TreeCache 落盘目录——
/// `StoragePaths::resolve` 后取 `dir(TreeCache)` 的父目录（`store.open` 在其下
/// 拼接 `tree-cache.db`，见 `tree_cache_store.rs:DB_FILE_NAME`）。
/// 默认根在 workspace 侧未知：无显式统一根、又无 TreeCache 独立覆盖（且覆盖仅
/// per-category 模式有效，与 `resolve` 语义一致）时回 `None`。
fn tree_cache_dir_from_selection(
    selection: &adl_kernel::storage::StorageSelection,
    defaults: &adl_kernel::storage::StorageDefaults,
) -> Option<PathBuf> {
    use adl_kernel::storage::{StorageCategory, StorageMode};
    let per_category_override = selection.mode == StorageMode::PerCategory
        && selection.categories.contains_key(&StorageCategory::TreeCache);
    if selection.root.is_none() && !per_category_override {
        return None;
    }
    let paths = adl_kernel::storage::StoragePaths::resolve(selection, defaults);
    absolute_only(paths.dir(StorageCategory::TreeCache).parent().map(Path::to_path_buf))
}

/// L2 读：行存在且反序列化成功即返回（树，行捕获时间）；损坏行自愈删除后回退
/// `None`（调用方走 L3 全量扫）。打开/查询失败一律回退，不抛错。
fn read_disk_row(root: &Path) -> Option<(Vec<WorkspaceTreeNode>, i64)> {
    let dir = tree_cache_dir()?;
    let key = normalize_cache_key(root);
    let store = TreeCacheStore::open(&dir).ok()?;
    let row = store.get(&key).ok()??;
    match serde_json::from_str::<Vec<WorkspaceTreeNode>>(&row.tree_json) {
        Ok(nodes) => {
            debug!(root = %key, nodes = nodes.len(), "workspace tree disk cache hit");
            Some((nodes, row.captured_at))
        },
        Err(e) => {
            debug!(root = %key, error = %e, "workspace tree disk row corrupt, dropping");
            if let Err(e) = store.remove(&key) {
                debug!(root = %key, error = %e, "corrupt tree cache row removal skipped");
            }
            None
        },
    }
}

/// L2 写：best-effort；打开/put 任一步失败只记 `debug!`，永不影响调用方。
/// `captured_at` 由调用方传入（与返回给调用方的 miss 时间戳同一值，
/// 保证“本次扫描时间 == 落盘行时间”，单测可断言相等，无毫秒边界抖动）。
fn write_disk_row(root: &Path, tree: &[WorkspaceTreeNode], captured_at: i64) {
    let key = normalize_cache_key(root);
    let tree_json = match serde_json::to_string(tree) {
        Ok(json) => json,
        Err(e) => {
            debug!(root = %key, error = %e, "workspace tree disk write skipped: serialize failed");
            return;
        },
    };
    let Some(dir) = tree_cache_dir() else { return };
    match TreeCacheStore::open(&dir) {
        Ok(store) => {
            if let Err(e) = store.put(&key, &tree_json, captured_at) {
                debug!(root = %key, error = %e, "workspace tree disk write skipped");
            }
        },
        Err(e) => {
            debug!(root = %key, error = %e, "workspace tree disk store open skipped");
        },
    }
}

/// 缺省分支真重扫（永不读 L1/L2）：全量扫描 + 回写 L1/L2，返回本次扫描时间。
/// handler 缺省分支（`allow_stale:false` 非 force）用它并配 `from_cache:false`，
/// 时间戳即新鲜扫描时间（L2 仅 `allowStale` 路径可读；开关关闭照样吃 stale 的反例见 C1）。
pub fn list_tree_fresh(root: &Path) -> Result<(Vec<WorkspaceTreeNode>, i64), AppError> {
    let key = normalize_cache_key(root);
    let generation = generation_get(&key);
    let tree = list_tree(root)?;
    debug!(root = %key, nodes = tree.len(), "workspace tree scanned");
    // 单一扫描时间戳：L1/返回/落盘三者同一值。
    let scanned_at = now_ms();
    tree_cache_put(root, tree.clone(), generation, scanned_at);
    write_disk_row(root, &tree, scanned_at);
    Ok((tree, scanned_at))
}

/// `list_tree_cached` 的 stale-感知形态（供 `allow_stale` 首包与
/// `TreePayload.captured_at`）：
/// L1/L2 命中返 `(tree, true, captured_at)`（命中行的捕获时间），miss 经
/// `list_tree_fresh` 全量扫并回写后返 `(tree, false, scanned_at)`（本次扫描时间，
/// 即新鲜；调用方凭 `from_cache == false` 即知）。
pub fn list_tree_cached_stale_ok(
    root: &Path,
) -> Result<(Vec<WorkspaceTreeNode>, bool, i64), AppError> {
    if let Some((cached, captured_at)) = tree_cache_get(root) {
        debug!(
            root = %root.to_string_lossy(),
            nodes = cached.len(),
            "workspace tree cache hit"
        );
        return Ok((cached, true, captured_at));
    }
    if let Some((nodes, captured_at)) = read_disk_row(root) {
        // L2 命中回填 L1：带回行时间戳，使随后 L1 命中返同一 captured_at。
        let key = normalize_cache_key(root);
        let generation = generation_get(&key);
        tree_cache_put(root, nodes.clone(), generation, captured_at);
        return Ok((nodes, true, captured_at));
    }
    let (tree, scanned_at) = list_tree_fresh(root)?;
    Ok((tree, false, scanned_at))
}

/// 绕过缓存强制重新扫描（显式"刷新"用）。先失效旧条目再经 `list_tree_fresh`
/// 全量扫描并回写 L1 + L2（`invalidate` 已删 L2 旧行，此处写入新鲜行，
/// 避免刷新后 10s（L1 TTL）一过又回退到重扫）。返回扫描自带时间戳，
/// 调用方直接透传，不得二次 `now_ms()`（毫秒分裂见 H2）。
pub fn list_tree_force(root: &Path) -> Result<(Vec<WorkspaceTreeNode>, i64), AppError> {
    invalidate_tree_cache(root);
    list_tree_fresh(root)
}

/// 工作区内置（不受检索设置控制）的目录保护清单：仅 VCS 元数据与 Adl 自身写入的
/// 日志/缓存目录。文件树仍照常显示它们；检索与 watcher 用它避免扫描 git 对象库与
/// 自产日志（Q4）。其他目录（out / node_modules / target 等）由 `.gitignore` 开关与
/// 手动忽略名单决定，不再硬编码忽略（Q3）。
pub(crate) fn is_builtin_search_ignored_dir(name: &str) -> bool {
    matches!(name, ".git" | ".adl-logs" | ".adl-cache" | "logs" | "test-artifacts")
}

/// Adl 自产日志文件（根目录 / 任一层级）：检索侧内置跳过，与 watcher 忽略清单一致。
pub(crate) fn is_builtin_search_ignored_file(name: &str) -> bool {
    name.eq_ignore_ascii_case("debug-logs.txt")
        || name.eq_ignore_ascii_case("debug-logs-browser.txt")
}

/// 检索内置忽略路径判定（任意目录段命中内置目录，或末段为 Adl 日志文件）。
pub(crate) fn is_builtin_search_ignored_path(relative: &str) -> bool {
    let normalized = relative.replace('\\', "/");
    let mut last = "";
    for segment in normalized.split('/').filter(|part| !part.is_empty()) {
        if is_builtin_search_ignored_dir(segment) {
            return true;
        }
        last = segment;
    }
    is_builtin_search_ignored_file(last)
}

/// 旧的文件树/检索/监听共用忽略目录表，现仅供 retrieval snapshot 使用（文件树与
/// 检索已分离：文件树全展示，检索由 `.gitignore` + 手动名单 + 上面的内置保护控制）。
pub(crate) fn ignored_dirs() -> &'static HashSet<&'static str> {
    static IGNORED_DIRS: OnceLock<HashSet<&'static str>> = OnceLock::new();
    IGNORED_DIRS.get_or_init(|| {
        HashSet::from([
            ".git",
            "target",
            "node_modules",
            "dist",
            "build",
            ".next",
            ".cache",
            "__pycache__",
            ".venv",
            "vendor",
            ".idea",
            ".vscode",
            ".svelte-kit",
            ".turbo",
            "coverage",
            ".nyc_output",
            "out",
            ".tox",
        ])
    })
}

/// 兼容全量树接口：返回完整树，不按节点数截断。
/// 新的文件面板/监听/启动热路径请使用按目录懒加载的 [`list_tree_children`]。
pub fn list_tree(root: &Path) -> Result<Vec<WorkspaceTreeNode>, AppError> {
    list_tree_complete(root)
}

/// 一个目录条目的分类结果（全量树与按目录枚举共用，保证类型/链接规则同源）。
struct ClassifiedDirEntry {
    path: String,
    name: String,
    kind: &'static str,
    is_symlink: bool,
    child_canonical: Option<PathBuf>,
}

fn classify_dir_entry(
    root: &Path,
    entry: &fs::DirEntry,
    dir_canonical: &Path,
) -> Option<ClassifiedDirEntry> {
    let path = entry.path();
    let name = entry.file_name().to_string_lossy().into_owned();
    // 事项 1-A：普通目录/文件条目复用 readdir 自带的 file_type（d_type），免去逐条目 stat。
    // 符号链接/junction 需要跟随一次 metadata 判断目标是目录还是文件；pnpm 链接农场下
    // 仍有逐链接 metadata，但已跳过其展开。file_type 取不到时回退到 path 判定。
    let file_type = entry.file_type().ok();
    let file_type_unknown = file_type.is_none();
    let is_symlink = file_type.as_ref().is_some_and(|file_type| file_type.is_symlink());
    let followed_metadata = if is_symlink { fs::metadata(&path).ok() } else { None };
    let is_dir = match &file_type {
        Some(file_type) if file_type.is_symlink() => {
            followed_metadata.as_ref().is_some_and(std::fs::Metadata::is_dir)
        },
        Some(file_type) => file_type.is_dir(),
        None => path.is_dir(),
    };
    let is_file = match &file_type {
        Some(file_type) if file_type.is_symlink() => {
            followed_metadata.as_ref().is_some_and(std::fs::Metadata::is_file)
        },
        Some(file_type) => file_type.is_file(),
        None => path.is_file(),
    };
    if !is_dir && !is_file {
        return None;
    }
    let relative = relative_path(root, &path);
    if is_dir {
        // 普通目录的规范化路径可由父级拼接得到（免去每目录一次 canonicalize 系统调用，
        // 大工作区首屏扫描显著提速）；仅符号链接 / file_type 未知时才真实解析目标。
        let child_canonical = if is_symlink || file_type_unknown {
            fs::canonicalize(&path).unwrap_or_else(|_| dir_canonical.join(&name))
        } else {
            dir_canonical.join(&name)
        };
        Some(ClassifiedDirEntry {
            path: relative,
            name,
            kind: "directory",
            is_symlink,
            child_canonical: Some(child_canonical),
        })
    } else {
        Some(ClassifiedDirEntry {
            path: relative,
            name,
            kind: "file",
            is_symlink,
            child_canonical: None,
        })
    }
}

/// 按相对目录路径列出该目录的全部直接子项（无节点预算；惰性文件树主路径）。
///
/// 继承全量扫描的类型/链接规则：目录优先 + 名称码点序；符号链接/junction 按目标类型展示；
/// 祖先链循环与 `node_modules` 内链接目录返回空子项（节点本身保留在父目录结果中）。
/// 目标不存在/非目录/越界路径返回错误，由调用方呈现为可重试错误。
pub fn list_tree_children(
    root: &Path,
    relative_dir: &str,
) -> Result<Vec<WorkspaceTreeNode>, AppError> {
    let root_canonical = fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf());
    let mut ancestors = HashSet::new();
    ancestors.insert(root_canonical.clone());
    let mut current_dir = root.to_path_buf();
    let mut current_canonical = root_canonical;
    let mut current_relative = String::new();

    if !relative_dir.trim().is_empty() {
        let normalized = adl_fs_ops::normalize_relative_path(relative_dir)?;
        for component in normalized.components() {
            let std::path::Component::Normal(segment) = component else {
                continue;
            };
            let segment = segment.to_string_lossy().into_owned();
            let next_dir = current_dir.join(&segment);
            let metadata = fs::symlink_metadata(&next_dir).map_err(|err| {
                if err.kind() == std::io::ErrorKind::NotFound {
                    AppError::NotFound(format!("directory not found: {relative_dir}"))
                } else {
                    AppError::from(err)
                }
            })?;
            let is_symlink = metadata.file_type().is_symlink();
            if is_symlink {
                match fs::metadata(&next_dir) {
                    Ok(target) if target.is_dir() => {},
                    Ok(_) => {
                        return Err(AppError::InvalidInput(format!(
                            "not a directory: {relative_dir}"
                        )));
                    },
                    Err(err) => return Err(AppError::from(err)),
                }
            } else if !metadata.is_dir() {
                return Err(AppError::InvalidInput(format!("not a directory: {relative_dir}")));
            }
            current_relative = if current_relative.is_empty() {
                segment.clone()
            } else {
                format!("{current_relative}/{segment}")
            };
            if is_symlink && should_skip_symlink_expansion(&current_relative) {
                return Ok(vec![]);
            }
            let next_canonical = if is_symlink {
                fs::canonicalize(&next_dir).unwrap_or_else(|_| current_canonical.join(&segment))
            } else {
                current_canonical.join(&segment)
            };
            if ancestors.contains(&next_canonical) {
                debug!(
                    dir = %next_dir.to_string_lossy(),
                    "workspace tree symlink cycle stopped"
                );
                return Ok(vec![]);
            }
            ancestors.insert(next_canonical.clone());
            current_dir = next_dir;
            current_canonical = next_canonical;
        }
    }

    let entries = fs::read_dir(&current_dir).map_err(|err| {
        debug!(
            dir = %current_dir.to_string_lossy(),
            error = %err,
            "failed to read directory for workspace tree"
        );
        AppError::from(err)
    })?;
    let mut nodes = Vec::new();
    for entry in entries {
        let entry = match entry {
            Ok(value) => value,
            Err(err) => {
                debug!(
                    dir = %current_dir.to_string_lossy(),
                    error = %err,
                    "failed to read directory entry for workspace tree"
                );
                continue;
            },
        };
        let Some(item) = classify_dir_entry(root, &entry, &current_canonical) else {
            continue;
        };
        nodes.push(WorkspaceTreeNode {
            path: item.path,
            name: item.name,
            kind: item.kind.into(),
            children: vec![],
        });
    }
    nodes.sort_by(|a, b| a.kind.cmp(&b.kind).then_with(|| a.name.cmp(&b.name)));
    Ok(nodes)
}

/// 待展开目录任务（广度优先队列项）。
struct PendingTreeDir {
    dir: PathBuf,
    dir_canonical: PathBuf,
    depth: usize,
    parent: Option<usize>,
    ancestors: Rc<HashSet<PathBuf>>,
}

/// 扫描期间的临时节点：子节点用 arena 下标记录，结束后再转成嵌套 `WorkspaceTreeNode`。
struct TreeArenaNode {
    path: String,
    name: String,
    kind: &'static str,
    children: Vec<usize>,
}

/// 完整扫描整棵目录树（无节点预算）：广度优先逐层展开，返回全部真实条目。
fn list_tree_complete(root: &Path) -> Result<Vec<WorkspaceTreeNode>, AppError> {
    let root_canonical = fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf());
    let mut root_ancestors = HashSet::new();
    root_ancestors.insert(root_canonical.clone());
    let mut pending = VecDeque::new();
    pending.push_back(PendingTreeDir {
        dir: root.to_path_buf(),
        dir_canonical: root_canonical,
        depth: 0,
        parent: None,
        ancestors: Rc::new(root_ancestors),
    });
    let mut arena: Vec<Option<TreeArenaNode>> = Vec::new();
    let mut root_children: Vec<usize> = Vec::new();

    while let Some(task) = pending.pop_front() {
        let entries = match fs::read_dir(&task.dir) {
            Ok(value) => value,
            Err(err) => {
                debug!(
                    dir = %task.dir.to_string_lossy(),
                    error = %err,
                    "failed to read directory for workspace tree"
                );
                continue;
            },
        };
        for entry in entries {
            let entry = match entry {
                Ok(value) => value,
                Err(err) => {
                    debug!(
                        dir = %task.dir.to_string_lossy(),
                        error = %err,
                        "failed to read directory entry for workspace tree"
                    );
                    continue;
                },
            };
            let entry_path = entry.path();
            let Some(item) = classify_dir_entry(root, &entry, &task.dir_canonical) else {
                continue;
            };
            let ClassifiedDirEntry { path: relative, name, kind, is_symlink, child_canonical } =
                item;
            let node_index = arena.len();
            if kind == "directory" {
                arena.push(Some(TreeArenaNode {
                    path: relative.clone(),
                    name: name.clone(),
                    kind: "directory",
                    children: vec![],
                }));
                let child_depth = task.depth + 1;
                if child_depth <= MAX_TREE_DEPTH
                    && !(is_symlink && should_skip_symlink_expansion(&relative))
                {
                    let child_canonical =
                        child_canonical.expect("directory entry carries canonical path");
                    if task.ancestors.contains(&child_canonical) {
                        debug!(
                            dir = %entry_path.to_string_lossy(),
                            "workspace tree symlink cycle stopped"
                        );
                    } else {
                        let mut child_ancestors = (*task.ancestors).clone();
                        child_ancestors.insert(child_canonical.clone());
                        pending.push_back(PendingTreeDir {
                            dir: entry_path,
                            dir_canonical: child_canonical,
                            depth: child_depth,
                            parent: Some(node_index),
                            ancestors: Rc::new(child_ancestors),
                        });
                    }
                }
            } else {
                arena.push(Some(TreeArenaNode {
                    path: relative,
                    name,
                    kind: "file",
                    children: vec![],
                }));
            }
            match task.parent {
                Some(parent) => {
                    arena[parent]
                        .as_mut()
                        .expect("parent tree arena node present")
                        .children
                        .push(node_index);
                },
                None => root_children.push(node_index),
            }
        }
    }

    let mut nodes = root_children
        .into_iter()
        .map(|index| materialize_tree_node(index, &mut arena))
        .collect::<Vec<_>>();
    nodes.sort_by(|a, b| a.kind.cmp(&b.kind).then_with(|| a.name.cmp(&b.name)));
    Ok(nodes)
}

fn materialize_tree_node(index: usize, arena: &mut [Option<TreeArenaNode>]) -> WorkspaceTreeNode {
    let mut node = arena[index].take().expect("tree arena node present");
    let mut children = std::mem::take(&mut node.children);
    children.sort_by(|left, right| {
        let left_node = arena[*left].as_ref().expect("tree arena child present");
        let right_node = arena[*right].as_ref().expect("tree arena child present");
        left_node.kind.cmp(right_node.kind).then_with(|| left_node.name.cmp(&right_node.name))
    });
    let children = children.into_iter().map(|child| materialize_tree_node(child, arena)).collect();
    WorkspaceTreeNode { path: node.path, name: node.name, kind: node.kind.into(), children }
}

/// 符号链接目录在 `node_modules` 内不展开：pnpm 等包管理器会生成数千个指向 `.pnpm` 的
/// 目录链接，逐个展开会让树节点数膨胀到数十万并显著拖慢首屏扫描；节点本身仍展示为目录
/// （真实 `.pnpm` 目录照常展开），避免隐藏目录。其余符号链接目录按祖先循环防护展开。
fn should_skip_symlink_expansion(relative: &str) -> bool {
    relative.split('/').any(|segment| segment == "node_modules")
}

pub fn build_retrieval_snapshot(
    workspace_id: &str,
    root: &Path,
) -> Result<RetrievalSnapshot, AppError> {
    let started = now_ms();
    let (files, extensions, repo_map) =
        collect_retrieval_data(root, crate::DEFAULT_MAX_FILE_BYTES)?;
    let mut top_extensions: Vec<_> = extensions
        .into_iter()
        .map(|(extension, count)| RetrievalFileTypeCount { extension, count })
        .collect();
    top_extensions.sort_by_key(|entry| std::cmp::Reverse(entry.count));
    top_extensions.truncate(12);
    info!(
        workspace_id = workspace_id,
        scanned_files = files.len(),
        indexed_text_files = files.len(),
        repo_map_entries = repo_map.len(),
        elapsed_ms = now_ms().saturating_sub(started),
        top_extensions = ?top_extensions,
        "retrieval snapshot built"
    );
    debug!(
        workspace_id = workspace_id,
        repo_map_preview = ?repo_map
            .iter()
            .take(40)
            .map(|entry| format!("{} ({})", entry.path, entry.r#type))
            .collect::<Vec<_>>(),
        "repo-map preview (first 40 entries)"
    );
    Ok(RetrievalSnapshot {
        workspace_id: workspace_id.to_string(),
        root_path: root.to_string_lossy().into_owned(),
        status: RetrievalStatusV1::Completed,
        scanned_files: files.len(),
        indexed_text_files: files.len(),
        started_at: Some(started),
        updated_at: now_ms(),
        completed_at: Some(now_ms()),
        last_error: None,
        top_extensions,
        repo_map,
    })
}

#[allow(clippy::type_complexity)]
fn collect_retrieval_data(
    root: &Path,
    max_file_bytes: u64,
) -> Result<(Vec<PathBuf>, BTreeMap<String, i32>, Vec<RepoMapEntry>), AppError> {
    let mut files = Vec::new();
    let mut extensions: BTreeMap<String, i32> = BTreeMap::new();
    let mut repo_map = Vec::new();
    collect_retrieval_inner(
        root,
        root,
        max_file_bytes,
        &mut files,
        &mut extensions,
        &mut repo_map,
    )?;
    repo_map.truncate(200);
    Ok((files, extensions, repo_map))
}

/// Check if a file is likely a text file without reading its content.
/// Uses file size (via metadata) and extension-based filtering.
/// Binary extensions are excluded; unknown extensions are allowed if size is within limit.
///
/// This replaces `read_text_file(...).is_ok()` probes in tree walk, eliminating
/// full file content reads just to validate readability. Tradeoff: extension-based
/// filtering is less precise than `looks_binary` byte inspection, but avoids the
/// I/O cost of reading every file in large workspaces.
pub(crate) fn is_text_file(root: &Path, relative: &str, max_file_bytes: u64) -> bool {
    let full_path = root.join(relative);

    // Check file size via metadata (no content read)
    let metadata = match fs::metadata(&full_path) {
        Ok(m) => m,
        Err(_) => return false,
    };
    if !metadata.is_file() || metadata.len() > max_file_bytes {
        return false;
    }

    is_text_extension(relative)
}

/// 仅按扩展名做文本预过滤（不 stat）；遍历/显式路径检索复用它免得每文件 metadata。
pub(crate) fn is_text_extension(relative: &str) -> bool {
    // Exclude known binary extensions
    const BINARY_EXTENSIONS: &[&str] = &[
        "exe", "dll", "so", "dylib", "bin", "obj", "o", "a", "lib", "png", "jpg", "jpeg", "gif",
        "bmp", "ico", "tiff", "webp", "zip", "tar", "gz", "bz2", "7z", "rar", "xz", "mp3", "mp4",
        "avi", "mov", "wmv", "flv", "wav", "ogg", "pdf", "doc", "docx", "xls", "xlsx", "ppt",
        "pptx", "sqlite", "db", "mdb", "wasm", "class",
    ];
    let ext = Path::new(relative).extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
    !BINARY_EXTENSIONS.contains(&ext.as_str())
}

fn collect_retrieval_inner(
    root: &Path,
    dir: &Path,
    max_file_bytes: u64,
    files: &mut Vec<PathBuf>,
    extensions: &mut BTreeMap<String, i32>,
    repo_map: &mut Vec<RepoMapEntry>,
) -> Result<(), AppError> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        if should_ignore(&name) {
            continue;
        }
        let relative = relative_path(root, &path);
        if path.is_dir() {
            repo_map.push(RepoMapEntry { path: relative, r#type: "directory".to_string() });
            collect_retrieval_inner(root, &path, max_file_bytes, files, extensions, repo_map)?;
        } else if path.is_file() {
            if files.len() < MAX_COLLECTED_FILES && is_text_file(root, &relative, max_file_bytes) {
                let ext = path
                    .extension()
                    .and_then(|value| value.to_str())
                    .unwrap_or("[none]")
                    .to_string();
                *extensions.entry(ext).or_insert(0) += 1;
                files.push(path);
            }
            repo_map.push(RepoMapEntry { path: relative, r#type: "file".to_string() });
        }
    }
    Ok(())
}

pub async fn build_retrieval_snapshot_async(
    workspace_id: &str,
    root: &Path,
    mut cancellation: tokio::sync::broadcast::Receiver<()>,
) -> Result<RetrievalSnapshot, AppError> {
    let started = now_ms();
    let root_owned = root.to_path_buf();

    let (files, top_extensions, repo_map) = tokio::task::spawn_blocking({
        let r = root_owned.clone();
        move || {
            let (files, extensions, repo_map) =
                collect_retrieval_data(&r, crate::DEFAULT_MAX_FILE_BYTES)?;
            let mut top_extensions: Vec<_> = extensions
                .into_iter()
                .map(|(extension, count)| RetrievalFileTypeCount { extension, count })
                .collect();
            top_extensions.sort_by_key(|entry| std::cmp::Reverse(entry.count));
            top_extensions.truncate(12);
            Ok::<(Vec<PathBuf>, Vec<RetrievalFileTypeCount>, Vec<RepoMapEntry>), AppError>((
                files,
                top_extensions,
                repo_map,
            ))
        }
    })
    .await
    .map_err(|e| AppError::Workspace(format!("task join error: {e}")))??;

    if cancellation.try_recv().is_ok() {
        return Ok(RetrievalSnapshot {
            workspace_id: workspace_id.to_string(),
            root_path: root.to_string_lossy().into_owned(),
            status: RetrievalStatusV1::Cancelled,
            scanned_files: files.len(),
            indexed_text_files: files.len(),
            started_at: Some(started),
            updated_at: now_ms(),
            completed_at: Some(now_ms()),
            last_error: Some("cancelled".to_string()),
            top_extensions,
            repo_map: vec![],
        });
    }

    info!(
        workspace_id = workspace_id,
        scanned_files = files.len(),
        indexed_text_files = files.len(),
        repo_map_entries = repo_map.len(),
        top_extensions = ?top_extensions,
        "retrieval snapshot built (async)"
    );

    Ok(RetrievalSnapshot {
        workspace_id: workspace_id.to_string(),
        root_path: root.to_string_lossy().into_owned(),
        status: RetrievalStatusV1::Completed,
        scanned_files: files.len(),
        indexed_text_files: files.len(),
        started_at: Some(started),
        updated_at: now_ms(),
        completed_at: Some(now_ms()),
        last_error: None,
        top_extensions,
        repo_map,
    })
}

pub(crate) fn should_ignore(name: &str) -> bool {
    ignored_dirs().contains(name)
}

pub(crate) fn relative_path(root: &Path, path: &Path) -> String {
    path.strip_prefix(root).unwrap_or(path).to_string_lossy().replace('\\', "/")
}

#[cfg(test)]
mod is_text_file_tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static TF_SEQ: AtomicU64 = AtomicU64::new(0);

    fn unique_tmp_dir(prefix: &str) -> std::path::PathBuf {
        let id = TF_SEQ.fetch_add(1, Ordering::SeqCst);
        let path = std::env::temp_dir().join(format!("{prefix}-{id}"));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).expect("temp dir creation should succeed");
        path
    }

    fn cleanup(path: &std::path::Path) {
        let _ = std::fs::remove_dir_all(path);
    }

    #[test]
    fn is_text_file_returns_true_for_txt() {
        let tmp = unique_tmp_dir("tree-test-txt");
        std::fs::write(tmp.join("test.txt"), b"hello").unwrap();
        assert!(is_text_file(&tmp, "test.txt", 1024 * 1024));
        cleanup(&tmp);
    }

    #[test]
    fn is_text_file_returns_false_for_binary_extension() {
        let tmp = unique_tmp_dir("tree-test-bin");
        // .exe is in BINARY_EXTENSIONS — rejected without reading content
        std::fs::write(tmp.join("test.exe"), b"\x4d\x5a").unwrap();
        assert!(!is_text_file(&tmp, "test.exe", 1024 * 1024));
        cleanup(&tmp);
    }

    #[test]
    fn is_text_file_returns_false_for_oversized() {
        let tmp = unique_tmp_dir("tree-test-big");
        // Write a file over the 1-byte limit
        std::fs::write(tmp.join("big.txt"), b"hello world").unwrap();
        assert!(!is_text_file(&tmp, "big.txt", 1));
        cleanup(&tmp);
    }

    #[test]
    fn is_text_file_returns_false_for_missing_file() {
        let tmp = unique_tmp_dir("tree-test-missing");
        assert!(!is_text_file(&tmp, "nonexistent.txt", 1024 * 1024));
        cleanup(&tmp);
    }

    #[test]
    fn is_text_file_returns_true_for_unknown_extension() {
        let tmp = unique_tmp_dir("tree-test-unknown");
        std::fs::write(tmp.join("file.xyz"), b"some text content").unwrap();
        // Unknown extensions are allowed (tradeoff: may include some binary files)
        assert!(is_text_file(&tmp, "file.xyz", 1024 * 1024));
        cleanup(&tmp);
    }

    #[test]
    fn is_text_file_returns_true_for_no_extension() {
        let tmp = unique_tmp_dir("tree-test-noext");
        std::fs::write(tmp.join("README"), b"readme content").unwrap();
        assert!(is_text_file(&tmp, "README", 1024 * 1024));
        cleanup(&tmp);
    }

    #[test]
    fn is_text_extension_filters_binary_without_statting() {
        assert!(!is_text_extension("a.exe"));
        assert!(!is_text_extension("DIR/IMAGE.PNG"));
        assert!(is_text_extension("a.txt"));
        assert!(is_text_extension("README"));
        assert!(is_text_extension(".gitignore"));
    }
}

#[cfg(test)]
mod tree_cache_tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static CACHE_SEQ: AtomicU64 = AtomicU64::new(0);

    fn unique_tmp_dir(prefix: &str) -> std::path::PathBuf {
        let id = CACHE_SEQ.fetch_add(1, Ordering::SeqCst);
        let path = std::env::temp_dir().join(format!("{prefix}-{id}"));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).expect("temp dir creation should succeed");
        path
    }

    fn cleanup(path: &std::path::Path) {
        // 清理缓存条目，避免全局缓存污染后续测试
        invalidate_tree_cache(path);
        let _ = std::fs::remove_dir_all(path);
    }

    /// 缺省分支真重扫（B1）：`list_tree_fresh` 永不读 L2，每次全量扫描并回写，
    /// 返回本次扫描时间（调用方配 `from_cache:false`）。
    #[test]
    fn list_tree_fresh_rescans_with_scan_time() {
        let tmp = unique_tmp_dir("cache-fresh");
        std::fs::write(tmp.join("a.txt"), b"a").unwrap();
        std::fs::create_dir_all(tmp.join("sub")).unwrap();
        std::fs::write(tmp.join("sub/b.txt"), b"b").unwrap();

        let before = now_ms();
        let (first, first_at) = list_tree_fresh(&tmp).unwrap();
        let (second, second_at) = list_tree_fresh(&tmp).unwrap();

        assert_eq!(first.len(), second.len(), "fresh rescan must return same tree");
        assert!(first.iter().any(|n| n.path == "a.txt"));
        assert!(first.iter().any(|n| n.path == "sub"));
        assert!(first_at >= before && first_at <= now_ms());
        assert!(second_at >= first_at, "second scan time must not go backwards");
        cleanup(&tmp);
    }

    /// `list_tree_fresh` 无视已落盘的 stale 行：删源文件后重扫即消失（B1 反例锁定）。
    #[test]
    fn list_tree_fresh_ignores_stale_disk_row() {
        let _l2 = l2_isolated_env("fresh-stale");
        let tmp = unique_tmp_dir("fresh-ignores-stale");
        std::fs::write(tmp.join("a.txt"), b"a").unwrap();
        let _ = list_tree_fresh(&tmp).unwrap();
        assert!(!tree_cache_store_row_absent(&tmp), "disk row must exist after fresh scan");
        // 仅清 L1（模拟重启后 L1 丢失，不删盘），并删除源文件：
        // 若实现读 L2，a.txt 将复活；真重扫则消失。
        tree_cache().lock().unwrap_or_else(|e| e.into_inner()).remove(&normalize_cache_key(&tmp));
        std::fs::remove_file(tmp.join("a.txt")).unwrap();
        let (tree, _) = list_tree_fresh(&tmp).unwrap();
        assert!(
            !tree.iter().any(|n| n.path == "a.txt"),
            "fresh scan must not resurrect the stale disk row"
        );
        cleanup(&tmp);
    }

    /// 写操作（create_file）后缓存被失效，再次 fresh 反映新增文件。
    #[test]
    fn list_tree_fresh_reflects_file_creation() {
        let tmp = unique_tmp_dir("cache-fresh-invalidate");
        std::fs::write(tmp.join("a.txt"), b"a").unwrap();

        let (before, _) = list_tree_fresh(&tmp).unwrap();
        assert!(!before.iter().any(|n| n.path == "new.txt"));

        // 走 crate 的 create_file（内部会 invalidate_tree_cache）
        crate::fs::create_file(&tmp, "new.txt", "content").unwrap();

        let (after, _) = list_tree_fresh(&tmp).unwrap();
        assert!(after.iter().any(|n| n.path == "new.txt"), "tree must reflect newly created file");
        cleanup(&tmp);
    }

    /// 事项 1-A（性能重构特征测试）+ 文件树真实性：文件/目录分类契约。
    /// 本用例锁定去 stat 化重构后的分类结果：目录带 children、文件不带；
    /// 通用构建/项目目录（node_modules 等）不再被文件树隐藏。
    #[test]
    fn list_tree_classifies_entries_without_stat_fallback() {
        let tmp = unique_tmp_dir("classify");
        std::fs::create_dir_all(tmp.join("sub")).unwrap();
        std::fs::write(tmp.join("sub/b.txt"), b"b").unwrap();
        std::fs::write(tmp.join("top.txt"), b"t").unwrap();
        std::fs::create_dir_all(tmp.join("node_modules/dep")).unwrap();
        std::fs::write(tmp.join("node_modules/dep/x.js"), b"x").unwrap();

        let tree = list_tree(&tmp).unwrap();
        let sub = tree.iter().find(|n| n.path == "sub").expect("dir must be listed");
        assert!(!sub.children.is_empty(), "dir must carry children");
        assert!(tree.iter().any(|n| n.path == "top.txt"));
        let nm = tree
            .iter()
            .find(|n| n.path == "node_modules")
            .expect("node_modules must stay visible like Windows Explorer");
        assert!(!nm.children.is_empty(), "node_modules must carry children");
        cleanup(&tmp);
    }

    /// 兼容全量树接口返回多层级完整子树（真实 20 万+ 节点工作区的无截断实测由 P3 探针覆盖）。
    #[test]
    fn list_tree_returns_all_nested_entries_for_multilevel_fixture() {
        let tmp = unique_tmp_dir("complete-no-budget");
        for (dir, top_file, deep_dir) in [("a", "top.txt", "deep"), ("b", "child.txt", "deep2")] {
            std::fs::create_dir_all(tmp.join(dir).join(deep_dir)).unwrap();
            std::fs::write(tmp.join(dir).join(top_file), b"x").unwrap();
            for index in 0..10 {
                std::fs::write(tmp.join(dir).join(deep_dir).join(format!("{index}.txt")), b"x")
                    .unwrap();
            }
        }

        let tree = list_tree(&tmp).unwrap();
        let root_names: Vec<&str> = tree.iter().map(|node| node.name.as_str()).collect();
        assert_eq!(root_names, vec!["a", "b"]);
        for (dir, top_file, deep_dir) in [("a", "top.txt", "deep"), ("b", "child.txt", "deep2")] {
            let node = tree.iter().find(|node| node.name == dir).unwrap();
            let child_names: Vec<&str> =
                node.children.iter().map(|child| child.name.as_str()).collect();
            assert!(child_names.contains(&top_file), "{dir} children: {child_names:?}");
            let deep = node.children.iter().find(|child| child.name == deep_dir).unwrap();
            assert_eq!(deep.children.len(), 10, "{dir}/{deep_dir} must list every entry");
        }
        cleanup(&tmp);
    }

    #[test]
    fn list_tree_children_returns_complete_direct_entries() {
        let tmp = unique_tmp_dir("children-all");
        std::fs::create_dir_all(tmp.join("b")).unwrap();
        std::fs::create_dir_all(tmp.join("a")).unwrap();
        for index in 0..300 {
            std::fs::write(tmp.join(format!("f-{index:03}.txt")), b"x").unwrap();
        }
        let tree = list_tree_children(&tmp, "").unwrap();
        assert_eq!(tree.len(), 302, "300 files + 2 directories");
        assert_eq!(tree[0].name, "a");
        assert_eq!(tree[1].name, "b");
        assert_eq!(tree[2].name, "f-000.txt");
        assert!(tree.iter().all(|node| node.children.is_empty()));
        cleanup(&tmp);
    }

    #[test]
    fn list_tree_children_targets_nested_directory_and_rejects_invalid_paths() {
        let tmp = unique_tmp_dir("children-nested");
        std::fs::create_dir_all(tmp.join("nested/deep")).unwrap();
        std::fs::write(tmp.join("nested/deep/a.txt"), b"a").unwrap();
        std::fs::write(tmp.join("file.txt"), b"f").unwrap();

        let tree = list_tree_children(&tmp, "nested/deep").unwrap();
        assert_eq!(tree.len(), 1);
        assert_eq!(tree[0].path, "nested/deep/a.txt");
        assert_eq!(tree[0].name, "a.txt");
        assert_eq!(tree[0].kind, "file");

        let escape = list_tree_children(&tmp, "../outside").unwrap_err();
        assert!(matches!(escape, AppError::Security(_)), "escape error: {escape:?}");
        let missing = list_tree_children(&tmp, "nested/missing").unwrap_err();
        assert!(matches!(missing, AppError::NotFound(_)), "missing error: {missing:?}");
        let not_dir = list_tree_children(&tmp, "file.txt").unwrap_err();
        assert!(matches!(not_dir, AppError::InvalidInput(_)), "not-dir error: {not_dir:?}");
        cleanup(&tmp);
    }

    #[cfg(windows)]
    #[test]
    fn list_tree_children_preserves_junction_rules() {
        let tmp = unique_tmp_dir("children-junction");
        std::fs::create_dir_all(tmp.join("real")).unwrap();
        std::fs::write(tmp.join("real/a.txt"), b"a").unwrap();
        create_junction(&tmp.join("link"), &tmp.join("real"));
        create_junction(&tmp.join("loop"), &tmp);
        std::fs::create_dir_all(tmp.join("node_modules")).unwrap();
        create_junction(&tmp.join("node_modules").join("linked"), &tmp.join("real"));

        let link_children = list_tree_children(&tmp, "link").unwrap();
        assert!(link_children.iter().any(|node| node.name == "a.txt"));
        let loop_children = list_tree_children(&tmp, "loop").unwrap();
        assert!(loop_children.is_empty(), "ancestor loop must not expand, got {loop_children:?}");
        let node_modules = list_tree_children(&tmp, "node_modules").unwrap();
        assert!(node_modules.iter().any(|node| node.name == "linked"));
        let linked_children = list_tree_children(&tmp, "node_modules/linked").unwrap();
        assert!(
            linked_children.is_empty(),
            "node_modules junction must not duplicate target, got {linked_children:?}"
        );

        let _ = std::fs::remove_dir(tmp.join("link"));
        let _ = std::fs::remove_dir(tmp.join("loop"));
        let _ = std::fs::remove_dir(tmp.join("node_modules").join("linked"));
        cleanup(&tmp);
    }

    #[test]
    fn list_tree_shows_all_real_directories_and_files() {
        let tmp = unique_tmp_dir("show-all");
        for dir in ["out", "target", "dist", "build", ".next", ".git", "vendor"] {
            std::fs::create_dir_all(tmp.join(dir)).unwrap();
            std::fs::write(tmp.join(dir).join("child.txt"), b"x").unwrap();
        }
        std::fs::write(tmp.join("out.txt"), b"top").unwrap();

        let tree = list_tree(&tmp).unwrap();
        let names: Vec<&str> = tree.iter().map(|node| node.name.as_str()).collect();
        for dir in ["out", "target", "dist", "build", ".next", ".git", "vendor"] {
            let node = tree
                .iter()
                .find(|n| n.name == dir)
                .unwrap_or_else(|| panic!("{dir} missing from tree: {names:?}"));
            assert_eq!(node.kind, "directory");
            assert!(node.children.iter().any(|c| c.name == "child.txt"), "{dir} children missing");
        }
        assert!(names.contains(&"out.txt"));
        cleanup(&tmp);
    }

    /// 符号链接/junction 按目标类型展示；本用例覆盖指向祖先目录的链接不无限递归。
    #[cfg(unix)]
    #[test]
    fn list_tree_shows_symlinks_with_cycle_guard() {
        let tmp = unique_tmp_dir("symlink");
        std::fs::create_dir_all(tmp.join("real")).unwrap();
        std::fs::write(tmp.join("real/a.txt"), b"a").unwrap();
        std::os::unix::fs::symlink(tmp.join("real"), tmp.join("link")).unwrap();
        std::os::unix::fs::symlink(&tmp, tmp.join("loop")).unwrap();

        let tree = list_tree(&tmp).unwrap();
        let link = tree.iter().find(|n| n.path == "link").expect("symlink dir must be listed");
        assert_eq!(link.kind, "directory");
        assert!(
            link.children.iter().any(|n| n.name == "a.txt"),
            "symlinked dir must expose target children"
        );
        let loop_node =
            tree.iter().find(|n| n.path == "loop").expect("loop symlink must be listed");
        assert_eq!(loop_node.kind, "directory");
        assert!(
            loop_node.children.is_empty(),
            "ancestor loop must not recurse or duplicate subtree, got {:?}",
            loop_node.children
        );
        std::fs::create_dir_all(tmp.join("node_modules")).unwrap();
        std::os::unix::fs::symlink(tmp.join("real"), tmp.join("node_modules").join("linked"))
            .unwrap();
        let tree = list_tree(&tmp).unwrap();
        let nm = tree.iter().find(|n| n.path == "node_modules").unwrap();
        let linked =
            nm.children.iter().find(|n| n.path == "node_modules/linked").expect("link listed");
        assert_eq!(linked.kind, "directory");
        assert!(
            linked.children.is_empty(),
            "node_modules symlink farm must not duplicate target subtree"
        );
        cleanup(&tmp);
    }

    #[cfg(unix)]
    #[test]
    fn list_tree_children_preserves_symlink_rules() {
        let tmp = unique_tmp_dir("children-symlink");
        std::fs::create_dir_all(tmp.join("real")).unwrap();
        std::fs::write(tmp.join("real/a.txt"), b"a").unwrap();
        std::os::unix::fs::symlink(tmp.join("real"), tmp.join("link")).unwrap();
        std::os::unix::fs::symlink(&tmp, tmp.join("loop")).unwrap();
        std::fs::create_dir_all(tmp.join("node_modules")).unwrap();
        std::os::unix::fs::symlink(tmp.join("real"), tmp.join("node_modules").join("linked"))
            .unwrap();

        let link_children = list_tree_children(&tmp, "link").unwrap();
        assert!(link_children.iter().any(|node| node.name == "a.txt"));
        let loop_children = list_tree_children(&tmp, "loop").unwrap();
        assert!(loop_children.is_empty(), "ancestor loop must not expand, got {loop_children:?}");
        let node_modules = list_tree_children(&tmp, "node_modules").unwrap();
        assert!(node_modules.iter().any(|node| node.name == "linked"));
        let linked_children = list_tree_children(&tmp, "node_modules/linked").unwrap();
        assert!(
            linked_children.is_empty(),
            "node_modules symlink must not duplicate target, got {linked_children:?}"
        );
        let root_children = list_tree_children(&tmp, "").unwrap();
        assert!(root_children.iter().any(|node| node.path == "link" && node.kind == "directory"));
        cleanup(&tmp);
    }

    #[cfg(windows)]
    fn create_junction(link: &std::path::Path, target: &std::path::Path) {
        let script = format!(
            "New-Item -ItemType Junction -Path '{}' -Target '{}' | Out-Null",
            link.display(),
            target.display()
        );
        let status = std::process::Command::new("powershell")
            .args(["-NoProfile", "-Command", &script])
            .status()
            .expect("spawn powershell to create junction");
        assert!(
            status.success(),
            "create junction failed: {} -> {}",
            link.display(),
            target.display()
        );
    }

    /// Windows 主平台的 junction 展示、祖先循环防护与 node_modules 不展开回归保护。
    #[cfg(windows)]
    #[test]
    fn list_tree_shows_windows_junctions_with_cycle_guard() {
        let tmp = unique_tmp_dir("junction");
        std::fs::create_dir_all(tmp.join("real")).unwrap();
        std::fs::write(tmp.join("real/a.txt"), b"a").unwrap();
        create_junction(&tmp.join("link"), &tmp.join("real"));
        create_junction(&tmp.join("loop"), &tmp);
        std::fs::create_dir_all(tmp.join("node_modules")).unwrap();
        create_junction(&tmp.join("node_modules").join("linked"), &tmp.join("real"));

        let tree = list_tree(&tmp).unwrap();
        let link = tree.iter().find(|n| n.path == "link").expect("junction dir must be listed");
        assert_eq!(link.kind, "directory");
        assert!(
            link.children.iter().any(|n| n.name == "a.txt"),
            "junction dir must expose target children"
        );
        let loop_node =
            tree.iter().find(|n| n.path == "loop").expect("loop junction must be listed");
        assert_eq!(loop_node.kind, "directory");
        assert!(
            loop_node.children.is_empty(),
            "ancestor loop junction must not recurse or duplicate subtree, got {:?}",
            loop_node.children
        );
        let nm = tree.iter().find(|n| n.path == "node_modules").expect("node_modules listed");
        let linked =
            nm.children.iter().find(|n| n.path == "node_modules/linked").expect("link listed");
        assert_eq!(linked.kind, "directory");
        assert!(
            linked.children.is_empty(),
            "node_modules junction farm must not duplicate target subtree"
        );

        // 先移除 junction 自身，避免删除临时目录时沿 reparse point 展开。
        let _ = std::fs::remove_dir(tmp.join("link"));
        let _ = std::fs::remove_dir(tmp.join("loop"));
        let _ = std::fs::remove_dir(tmp.join("node_modules").join("linked"));
        cleanup(&tmp);
    }

    /// L2 单测隔离：串行化 `ADL_TREE_CACHE_DIR` 的读写（进程级环境变量，
    /// 仿 `adl-kernel::storage::locator` 测试的 `ENV_OVERRIDE_LOCK` 惯例），
    /// 并指向唯一临时目录（并行测试互不干扰：L2 键为工作区绝对路径，各不相同）。
    static L2_TEST_ENV_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

    /// 设置环境变量并在 Drop 时还原（含 panic 展开路径）。
    struct EnvVarGuard {
        key: &'static str,
        original: Option<std::ffi::OsString>,
    }

    impl EnvVarGuard {
        fn set(key: &'static str, value: &std::ffi::OsStr) -> Self {
            let original = std::env::var_os(key);
            // SAFETY: 调用方持有 `L2_TEST_ENV_LOCK`；本测试二进制内无其它线程读写该变量。
            unsafe { std::env::set_var(key, value) };
            Self { key, original }
        }

        fn remove(key: &'static str) -> Self {
            let original = std::env::var_os(key);
            // SAFETY: 同 `set`。
            unsafe { std::env::remove_var(key) };
            Self { key, original }
        }
    }

    impl Drop for EnvVarGuard {
        fn drop(&mut self) {
            match self.original.take() {
                // SAFETY: 同 `set`。
                Some(v) => unsafe { std::env::set_var(self.key, v) },
                // SAFETY: 同 `set`。
                None => unsafe { std::env::remove_var(self.key) },
            }
        }
    }

    /// 持有测试锁 + 环境变量还原；Drop 时清理 L2 临时目录。
    /// 声明顺序即释放顺序的逆序：先声明者最晚释放（锁最后释放）。
    struct L2EnvGuard {
        _lock: std::sync::MutexGuard<'static, ()>,
        _env: EnvVarGuard,
        dir: std::path::PathBuf,
    }

    impl Drop for L2EnvGuard {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.dir);
        }
    }

    fn l2_isolated_env(tag: &str) -> L2EnvGuard {
        let lock = L2_TEST_ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let id = CACHE_SEQ.fetch_add(1, Ordering::SeqCst);
        let dir = std::env::temp_dir().join(format!("adl-tree-l2-{tag}-{id}"));
        let _ = std::fs::remove_dir_all(&dir);
        let env = EnvVarGuard::set("ADL_TREE_CACHE_DIR", dir.as_os_str());
        L2EnvGuard { _lock: lock, _env: env, dir }
    }

    /// 测试内小 helper（与实现同文件）：直调
    /// `TreeCacheStore::open(&tree_cache_dir())` 判指定工作区的落盘行缺席。
    /// 目录不可解析时视为缺席（与生产跳过 L2 的语义一致）。
    fn tree_cache_store_row_absent(root: &std::path::Path) -> bool {
        let Some(dir) = tree_cache_dir() else { return true };
        match crate::tree_cache_store::TreeCacheStore::open(&dir) {
            Ok(store) => {
                store.get(&normalize_cache_key(root)).map(|row| row.is_none()).unwrap_or(true)
            },
            Err(_) => true,
        }
    }

    /// L2：跨“内存清空”后仍命中（模拟进程重启后 L1 丢失，L2 落盘存活）。
    /// miss 首包 `captured_at ≈ now`；L2 命中包原样携带落盘行的 `captured_at`
    /// （与首包相等即证明未重扫）。
    #[test]
    fn list_tree_cached_survives_memory_clear_via_disk_row() {
        let _l2 = l2_isolated_env("survive");
        let tmp = unique_tmp_dir("l2-survive");
        std::fs::write(tmp.join("a.txt"), b"a").unwrap();
        let before = now_ms();
        let (first, first_cached, first_at) = list_tree_cached_stale_ok(&tmp).unwrap();
        assert!(!first_cached, "first call must be a fresh scan");
        assert!(first_at >= before && first_at <= now_ms(), "miss captured_at must be ~now");
        assert!(first.iter().any(|n| n.path == "a.txt"));
        // 仅清 L1 内存条目（模拟进程重启后 L1 丢失，不删盘），并删除源文件：
        // 若实现回退到 L3 重扫，a.txt 将消失；唯有 L2 落盘行能返回它（不触发重扫）。
        tree_cache().lock().unwrap_or_else(|e| e.into_inner()).remove(&normalize_cache_key(&tmp));
        std::fs::remove_file(tmp.join("a.txt")).unwrap();
        let (second, second_cached, second_at) = list_tree_cached_stale_ok(&tmp).unwrap();
        assert!(second_cached, "second call must be served from cache");
        assert_eq!(first.len(), second.len());
        assert!(
            second.iter().any(|n| n.path == "a.txt"),
            "second call must come from the L2 disk row, not a rescan"
        );
        assert_eq!(
            second_at, first_at,
            "L2 hit must carry the stored row captured_at, not a fresh timestamp"
        );
        // 第三次调用命中回填后的 L1：同内容必须返同一 captured_at
        //（回填若用 fresh now_ms 盖时间戳，此处即暴露分裂）。
        let (third, third_cached, third_at) = list_tree_cached_stale_ok(&tmp).unwrap();
        assert!(third_cached, "third call must be served from the backfilled L1");
        assert_eq!(third.len(), first.len());
        assert_eq!(third_at, first_at, "L1 hit after L2 backfill must return the row captured_at");
        cleanup(&tmp);
    }

    /// 失效删行：invalidate 后 L2 无行，下次调用重扫（captured_at 更新）。
    #[test]
    fn invalidate_removes_disk_row() {
        let _l2 = l2_isolated_env("invalidate");
        let tmp = unique_tmp_dir("l2-invalidate");
        std::fs::write(tmp.join("a.txt"), b"a").unwrap();
        let _ = list_tree_fresh(&tmp).unwrap();
        invalidate_tree_cache(&tmp);
        assert!(tree_cache_store_row_absent(&tmp), "disk row must be gone");
        cleanup(&tmp);
    }

    /// `remove_tree_cache_row` 直调：返回 `()`（编译期锁定永不抛错签名），
    /// 删行后同键 `get` 为 `None`。先断言行存在，排除空删真绿。
    #[test]
    fn remove_tree_cache_row_deletes_disk_row_directly() {
        let _l2 = l2_isolated_env("remove-row");
        let tmp = unique_tmp_dir("l2-remove-row");
        std::fs::write(tmp.join("a.txt"), b"a").unwrap();
        let _ = list_tree_fresh(&tmp).unwrap();
        assert!(!tree_cache_store_row_absent(&tmp), "disk row must exist after scan");
        remove_tree_cache_row(&tmp);
        assert!(tree_cache_store_row_absent(&tmp), "disk row must be gone");
        cleanup(&tmp);
    }

    /// 工作区移除路径复用 `invalidate_tree_cache`：L1 内存与 L2 落盘行必须同删。
    /// 仅删盘（`remove_tree_cache_row`）会留下 L1，TTL 内同路径重建可经 allowStale
    /// 复活已删树——回归锁定移除路径的调用必须是 invalidate。
    #[test]
    fn workspace_removal_invalidate_clears_memory_and_disk() {
        let _l2 = l2_isolated_env("removal");
        let tmp = unique_tmp_dir("l2-removal");
        std::fs::write(tmp.join("a.txt"), b"a").unwrap();
        let _ = list_tree_fresh(&tmp).unwrap();
        let key = normalize_cache_key(&tmp);
        assert!(
            tree_cache().lock().unwrap_or_else(|e| e.into_inner()).contains_key(&key),
            "L1 must be primed"
        );
        assert!(!tree_cache_store_row_absent(&tmp), "disk row must exist after scan");
        // 与 `workspace_sidebar::remove_from_sidebar` 移除路径同调用。
        invalidate_tree_cache(&tmp);
        assert!(
            !tree_cache().lock().unwrap_or_else(|e| e.into_inner()).contains_key(&key),
            "L1 must be gone after removal"
        );
        assert!(tree_cache_store_row_absent(&tmp), "disk row must be gone after removal");
        cleanup(&tmp);
    }

    /// `--data-dir` 提取（`tree_cache_dir` 回退链用）：空格与等号两式，缺席为 None。
    #[test]
    fn data_dir_from_args_supports_space_and_equals_forms() {
        let args = ["adl-server", "--port", "0", "--data-dir", "D:/adl"]
            .into_iter()
            .map(String::from)
            .collect::<Vec<_>>();
        assert_eq!(data_dir_from_args(args), Some(std::path::PathBuf::from("D:/adl")));
        let args =
            ["adl-server", "--data-dir=D:/x"].into_iter().map(String::from).collect::<Vec<_>>();
        assert_eq!(data_dir_from_args(args), Some(std::path::PathBuf::from("D:/x")));
        let args = ["adl-server"].into_iter().map(String::from).collect::<Vec<_>>();
        assert_eq!(data_dir_from_args(args), None);
    }

    /// B8：argv/定位器的相对路径统一过滤为 `None`（与 env 口径一致，防 CWD 漂移）。
    #[test]
    fn absolute_only_rejects_relative_cache_dirs() {
        let abs = std::env::temp_dir().join("adl-abs-check");
        assert!(abs.is_absolute(), "temp dir must be absolute on this platform");
        assert_eq!(absolute_only(Some(abs.clone())), Some(abs));
        assert_eq!(absolute_only(Some(PathBuf::from("relative/dir"))), None);
        assert_eq!(absolute_only(None), None);
    }

    /// B8：定位器 per-category 相对覆盖视为不可解析（调用方跳过 L2）。
    #[test]
    fn tree_cache_dir_from_selection_rejects_relative_override() {
        use adl_kernel::storage::{
            StorageCategory, StorageDefaults, StorageMode, StorageSelection,
        };

        let mut sel = StorageSelection { mode: StorageMode::PerCategory, ..Default::default() };
        sel.categories.insert(StorageCategory::TreeCache, PathBuf::from("relative/tree"));
        let base = std::env::temp_dir();
        let defaults = StorageDefaults {
            root: base.join("adl-tc-rel-d"),
            credentials_dir: base.join("adl-tc-rel-creds"),
            downloads_dir: base.join("adl-tc-rel-dl"),
        };
        assert_eq!(tree_cache_dir_from_selection(&sel, &defaults), None);
    }

    /// B9：键规范化收敛尾斜杠（`C:/ws/` 与 `C:/ws` 同键，防僵尸行）。
    #[test]
    fn normalize_cache_key_trims_trailing_slash() {
        assert_eq!(
            normalize_cache_key(Path::new("C:/ws/")),
            normalize_cache_key(Path::new("C:/ws"))
        );
        assert_eq!(
            normalize_cache_key(Path::new("/tmp/ws//")),
            normalize_cache_key(Path::new("/tmp/ws"))
        );
    }

    /// B9：Windows 下同目录大小写变体收敛到同一键。
    #[test]
    fn normalize_cache_key_case_folds_on_windows_only() {
        let a = normalize_cache_key(Path::new("C:/Ws"));
        let b = normalize_cache_key(Path::new("c:/ws"));
        if cfg!(windows) {
            assert_eq!(a, b);
        } else {
            assert_ne!(a, b);
        }
    }

    /// Task 3 fix：定位器回退经 `StorageCategory::TreeCache` canonical 解析——
    /// per-category 覆盖直达覆盖目录（而非统一根），且与 `SiteMetaDb` 落点分类型。
    /// 注：覆盖路径须为本平台绝对路径（B8 `absolute_only` 过滤；`C:/…` on Windows）。
    #[test]
    fn tree_cache_dir_from_selection_honors_per_category_override() {
        use adl_kernel::storage::{
            StorageCategory, StorageDefaults, StorageMode, StoragePaths, StorageSelection,
        };

        fn abs(s: &str) -> PathBuf {
            let base = std::env::temp_dir();
            base.join(s)
        }
        let tree_dir = abs("adl-tc-xtree");
        let meta_dir_input = abs("adl-tc-xmeta");
        let root = abs("adl-tc-d");

        let mut sel = StorageSelection { mode: StorageMode::PerCategory, ..Default::default() };
        sel.categories.insert(StorageCategory::SiteMetaDb, meta_dir_input.clone());
        sel.categories.insert(StorageCategory::TreeCache, tree_dir.clone());
        let defaults = StorageDefaults {
            root: root.clone(),
            credentials_dir: abs("adl-tc-creds"),
            downloads_dir: abs("adl-tc-dl"),
        };
        // per-category 覆盖：TreeCache 落盘目录即覆盖目录，不再是统一根。
        assert_eq!(tree_cache_dir_from_selection(&sel, &defaults), Some(tree_dir.clone()));
        // 分类型：与 SiteMetaDb 落点不同。
        let meta_dir = StoragePaths::resolve(&sel, &defaults)
            .dir(StorageCategory::SiteMetaDb)
            .parent()
            .map(Path::to_path_buf);
        assert_ne!(tree_cache_dir_from_selection(&sel, &defaults), meta_dir);
        // 文件名段：canonical 文件路径以 tree-cache.db 结尾（与 store 的 DB_FILE_NAME 同名）。
        let file = StoragePaths::resolve(&sel, &defaults).dir(StorageCategory::TreeCache);
        assert_eq!(file.file_name().and_then(|n| n.to_str()), Some("tree-cache.db"));
    }

    /// `tree_cache_dir_env_override`：绝对覆盖采纳、相对值忽略（与 `tree_cache_dir` 同口径）。
    #[test]
    fn env_override_accepts_absolute_and_rejects_relative() {
        let _lock = L2_TEST_ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        // Windows 下 `/x` 无盘符不算绝对路径：用 temp_dir 构造本平台绝对路径。
        let abs = std::env::temp_dir().join("adl-tc-env-abs");
        {
            let _env = EnvVarGuard::set("ADL_TREE_CACHE_DIR", abs.as_os_str());
            assert_eq!(tree_cache_dir_env_override(), Some(abs.clone()));
        }
        {
            let _env =
                EnvVarGuard::set("ADL_TREE_CACHE_DIR", std::path::Path::new("rel/dir").as_os_str());
            assert_eq!(tree_cache_dir_env_override(), None);
        }
        {
            // 变量缺席 → None（调用方走下一优先级）；guard 保证 panic 时仍还原。
            let _env = EnvVarGuard::remove("ADL_TREE_CACHE_DIR");
            assert_eq!(tree_cache_dir_env_override(), None);
        }
    }

    /// 无显式统一根、又无 TreeCache 独立覆盖时回 `None`
    ///（默认根在 workspace 侧未知，调用方跳过 L2）。
    #[test]
    fn tree_cache_dir_from_selection_returns_none_without_explicit_root() {
        use adl_kernel::storage::{StorageDefaults, StorageSelection};

        let sel = StorageSelection::default();
        let defaults = StorageDefaults {
            root: PathBuf::from("/d"),
            credentials_dir: PathBuf::from("/c/creds"),
            downloads_dir: PathBuf::from("/dl"),
        };
        assert_eq!(tree_cache_dir_from_selection(&sel, &defaults), None);
    }
}
