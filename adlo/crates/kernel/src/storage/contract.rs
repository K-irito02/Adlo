//! 存储设置 DTO 与纯策略共享模块（桌面壳 `commands/storage.rs` 与
//! `adl-server` `handlers/storage.rs` 双端共用）。
//!
//! DTO 字段名使用 camelCase，两侧序列化结果保持字节兼容；平台差异
//! （默认路径、磁盘可用空间探测）由适配层以参数注入 `StorageDefaults`
//! 与可选探测闭包，本模块不依赖任何平台实现或 `DownloadManager`。

use super::category::StorageCategory;
use super::locator::{MigrationReport, StorageMode, StorageSelection};
use super::migration::{
    ForeignScan, PreflightReport, Severity, category_usage, preflight, scan_foreign,
};
use super::paths::{StoragePaths, StorageService};
use adl_errors::AppError;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StorageCategoryStatus {
    pub key: String,
    pub path: String,
    pub movable: bool,
    pub exists: bool,
    pub bytes: u64,
    pub files: u64,
    pub foreign_files: Vec<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StorageReportDto {
    pub at: i64,
    pub ok: bool,
    /// true 时指针已切换持久化（即使 ok=false 也不重跑迁移）。
    pub switched: bool,
    pub moved_files: usize,
    pub moved_bytes: u64,
    pub removed_dirs: Vec<String>,
    pub kept_dirs: Vec<KeptDirDto>,
    pub retained: bool,
    pub error: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct KeptDirDto {
    pub path: String,
    pub foreign_files: Vec<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PendingDto {
    pub failed: bool,
    pub error: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StorageStatus {
    pub mode: String,
    pub root: String,
    pub default_root: String,
    pub categories: Vec<StorageCategoryStatus>,
    pub locator_path: String,
    pub pending: Option<PendingDto>,
    pub last_report: Option<StorageReportDto>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoragePathPatch {
    pub mode: String,
    #[serde(default)]
    pub root: Option<String>,
    #[serde(default)]
    pub categories: HashMap<String, String>,
    #[serde(default)]
    pub retain_source: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ForeignScanDto {
    pub category: String,
    pub root: String,
    pub foreign_files: Vec<String>,
}

/// 单条预检问题（结构化，事项 9：携带分类供前端本地化展示 + 去重）。
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PreflightIssueDto {
    /// 分类 key（与前端 `CATEGORY_COPY` 键一致）；`None` = 根级问题（如磁盘空间、root 检查）。
    pub category: Option<String>,
    pub message: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PreflightDto {
    pub ok: bool,
    pub errors: Vec<PreflightIssueDto>,
    pub warnings: Vec<PreflightIssueDto>,
    pub total_files: u64,
    pub total_bytes: u64,
    pub free_bytes: u64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StorageApplyResult {
    pub restart_required: bool,
    pub preflight: PreflightDto,
}

pub(crate) fn mode_to_str(mode: StorageMode) -> &'static str {
    match mode {
        StorageMode::Unified => "unified",
        StorageMode::PerCategory => "per_category",
    }
}

/// patch → StorageSelection。未知 mode 报错；未知分类键忽略（前向安全）。
pub fn patch_to_selection(patch: &StoragePathPatch) -> Result<StorageSelection, AppError> {
    let mode = match patch.mode.as_str() {
        "unified" => StorageMode::Unified,
        "per_category" => StorageMode::PerCategory,
        other => {
            return Err(AppError::InvalidInput(format!("unknown storage mode: {other}")));
        },
    };
    let mut categories = BTreeMap::new();
    for c in StorageCategory::ALL {
        if let Some(path) = patch.categories.get(c.key()) {
            if !path.trim().is_empty() {
                categories.insert(c, PathBuf::from(path));
            }
        }
    }
    Ok(StorageSelection {
        mode,
        root: patch.root.as_ref().filter(|r| !r.trim().is_empty()).map(PathBuf::from),
        categories,
    })
}

/// 状态快照的纯构造（重活：全分类目录遍历，调用方需在 blocking 线程执行）。
pub fn status_snapshot(svc: &StorageService) -> StorageStatus {
    let locator = super::load_locator();
    StorageStatus {
        mode: mode_to_str(locator.selection.mode).to_string(),
        root: svc.paths().root.to_string_lossy().to_string(),
        default_root: svc.default_root().to_string_lossy().to_string(),
        categories: category_statuses(svc),
        locator_path: super::locator_path().to_string_lossy().to_string(),
        pending: locator
            .pending_migration
            .as_ref()
            .map(|p| PendingDto { failed: p.failed, error: p.error.clone() }),
        last_report: locator.last_report.as_ref().map(report_dto),
    }
}

pub(crate) fn category_statuses(svc: &StorageService) -> Vec<StorageCategoryStatus> {
    let paths = svc.paths();
    let foreign = scan_foreign(paths);
    let foreign_for = |c: StorageCategory| -> Vec<String> {
        foreign
            .iter()
            .find(|f| f.category == c)
            .map(|f| f.foreign_files.clone())
            .unwrap_or_default()
    };
    StorageCategory::ALL
        .into_iter()
        .map(|c| {
            // path 报覆盖值语义（`override_dir`，round-trip 恒等，事项 9 根因修复）；
            // 占用统计与存在性用实际解析路径 `dir(c)`（DB 类是文件、harnesses 是子目录）。
            let actual = paths.dir(c);
            let (bytes, files) = category_usage(c, &actual);
            StorageCategoryStatus {
                key: c.key().to_string(),
                path: paths.override_dir(c).to_string_lossy().to_string(),
                movable: !matches!(c, StorageCategory::DownloadsDefault),
                exists: actual.exists(),
                bytes,
                files,
                foreign_files: foreign_for(c),
            }
        })
        .collect()
}

pub(crate) fn report_dto(r: &MigrationReport) -> StorageReportDto {
    StorageReportDto {
        at: r.at,
        ok: r.ok,
        switched: r.switched,
        moved_files: r.moved_files,
        moved_bytes: r.moved_bytes,
        removed_dirs: r.removed_dirs.iter().map(|d| d.to_string_lossy().to_string()).collect(),
        kept_dirs: r
            .kept_dirs
            .iter()
            .map(|k| KeptDirDto {
                path: k.path.to_string_lossy().to_string(),
                foreign_files: k.foreign_files.clone(),
            })
            .collect(),
        retained: r.retained,
        error: r.error.clone(),
    }
}

pub fn foreign_scan_dtos(paths: &StoragePaths) -> Vec<ForeignScanDto> {
    scan_foreign(paths).into_iter().map(ForeignScanDto::from).collect()
}

impl From<ForeignScan> for ForeignScanDto {
    fn from(f: ForeignScan) -> Self {
        ForeignScanDto {
            category: f.category.key().to_string(),
            root: f.root.to_string_lossy().to_string(),
            foreign_files: f.foreign_files,
        }
    }
}

/// 由内核预检报告组装 DTO。`free_bytes == 0` 表示适配层无磁盘探测（不合成空间错误）；
/// 正数则按 10% 余量阈值给出根级错误（分类键 `None`）。
pub(crate) fn preflight_dto_from_report(report: &PreflightReport, free_bytes: u64) -> PreflightDto {
    let mut errors = Vec::new();
    let mut warnings = Vec::new();
    for issue in &report.issues {
        let dto = PreflightIssueDto {
            category: issue.category.map(|c| c.key().to_string()),
            message: issue.message.clone(),
        };
        match issue.severity {
            Severity::Error => errors.push(dto),
            Severity::Warning => warnings.push(dto),
        }
    }
    if free_bytes > 0
        && report.total_bytes > 0
        && free_bytes < report.total_bytes + report.total_bytes / 10
    {
        errors.push(PreflightIssueDto {
            category: None,
            message: format!(
                "insufficient disk space on target: need ~{} bytes, free {} bytes",
                report.total_bytes + report.total_bytes / 10,
                free_bytes
            ),
        });
    }
    PreflightDto {
        ok: errors.is_empty(),
        errors,
        warnings,
        total_files: report.total_files as u64,
        total_bytes: report.total_bytes,
        free_bytes,
    }
}

/// 解析目标路径、执行内核预检并组装 DTO。
///
/// `probe_free_bytes` 由适配层注入：壳层传 `DownloadManager::available_space_bytes`
/// 的成功值；无探测能力的适配层返回 `None`（`free_bytes` 记 0 且不合成空间错误）。
pub fn preflight_dto(
    from: &StoragePaths,
    to: &StoragePaths,
    probe_free_bytes: impl FnOnce(&Path) -> Option<u64>,
) -> PreflightDto {
    let report = preflight(from, to);
    let free_bytes = probe_free_bytes(&to.root).unwrap_or(0);
    preflight_dto_from_report(&report, free_bytes)
}

#[cfg(test)]
mod tests {
    use super::super::locator::{KeptDir, StorageLocator};
    use super::super::migration::PreflightIssue;
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn mode_string_round_trips() {
        assert_eq!(mode_to_str(StorageMode::Unified), "unified");
        assert_eq!(mode_to_str(StorageMode::PerCategory), "per_category");
    }

    #[test]
    fn patch_to_selection_unified_keeps_only_root() {
        let patch = StoragePathPatch {
            mode: "unified".into(),
            root: Some("D:/adl".into()),
            categories: HashMap::new(),
            retain_source: false,
        };
        let sel = patch_to_selection(&patch).unwrap();
        assert_eq!(sel.mode, StorageMode::Unified);
        assert_eq!(sel.root.as_deref(), Some(Path::new("D:/adl")));
        assert!(sel.categories.is_empty());
    }

    #[test]
    fn patch_to_selection_per_category_maps_known_keys() {
        let mut categories = HashMap::new();
        categories.insert("clipboard".to_string(), "E:/clip".to_string());
        let patch = StoragePathPatch {
            mode: "per_category".into(),
            root: None,
            categories,
            retain_source: true,
        };
        let sel = patch_to_selection(&patch).unwrap();
        assert_eq!(sel.mode, StorageMode::PerCategory);
        assert_eq!(
            sel.categories.get(&StorageCategory::Clipboard),
            Some(&PathBuf::from("E:/clip"))
        );
    }

    #[test]
    fn patch_to_selection_rejects_unknown_mode() {
        let patch = StoragePathPatch {
            mode: "bogus".into(),
            root: None,
            categories: HashMap::new(),
            retain_source: false,
        };
        assert!(patch_to_selection(&patch).is_err());
    }

    #[test]
    fn patch_to_selection_ignores_unknown_category_keys_and_blank_paths() {
        let mut categories = HashMap::new();
        categories.insert("not_a_category".to_string(), "E:/x".to_string());
        categories.insert("clipboard".to_string(), "   ".to_string());
        let patch = StoragePathPatch {
            mode: "per_category".into(),
            root: Some("  ".into()),
            categories,
            retain_source: false,
        };
        let sel = patch_to_selection(&patch).unwrap();
        assert!(sel.root.is_none(), "blank root must be treated as unset");
        assert!(sel.categories.is_empty(), "unknown keys and blank paths are ignored");
    }

    fn temp_storage(tag: &str) -> (StorageService, PathBuf) {
        let dir =
            std::env::temp_dir().join(format!("adl-kernel-storage-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let defaults = super::super::StorageDefaults {
            root: dir.clone(),
            credentials_dir: dir.join("credentials"),
            downloads_dir: dir.clone(),
        };
        let svc = StorageService::from_locator(&StorageLocator::default(), &defaults);
        (svc, dir)
    }

    #[test]
    fn category_statuses_covers_all_eleven_categories_in_order() {
        let (svc, dir) = temp_storage("statuses");
        let statuses = category_statuses(&svc);
        let keys: Vec<&str> = statuses.iter().map(|s| s.key.as_str()).collect();
        assert_eq!(
            keys,
            vec![
                "database",
                "downloads_db",
                "site_meta_db",
                "tree_cache",
                "config",
                "clipboard",
                "snapshot",
                "harnesses",
                "logs",
                "credentials_fallback",
                "downloads_default",
            ]
        );
        assert!(!statuses.iter().find(|s| s.key == "downloads_default").unwrap().movable);
        assert!(statuses.iter().find(|s| s.key == "config").unwrap().movable);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn category_status_counts_db_companions() {
        let (svc, dir) = temp_storage("db-companions");
        let db = svc.paths().dir(StorageCategory::Database);
        std::fs::create_dir_all(db.parent().unwrap()).unwrap();
        std::fs::write(&db, [0u8; 7]).unwrap();
        let s = db.to_string_lossy().to_string();
        std::fs::write(format!("{s}-wal"), [0u8; 5]).unwrap();
        // 状态统计与复制口径一致：主库 + 既有 wal 均计入（事项 11c）。
        let statuses = category_statuses(&svc);
        let database = statuses.iter().find(|s| s.key == "database").unwrap();
        assert_eq!((database.bytes, database.files), (12, 2));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn downloads_default_reports_zero_usage_without_walking() {
        let dir = std::env::temp_dir()
            .join(format!("adl-kernel-storage-dl-usage-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("user-file.bin"), [0u8; 13]).unwrap();
        // 即使目录内有用户文件也不遍历：设置值路径返回 (0, 0)。
        assert_eq!(category_usage(StorageCategory::DownloadsDefault, &dir), (0, 0));
        // 其它分类仍正常统计，证明只是该分类被短路。
        assert_eq!(category_usage(StorageCategory::Config, &dir), (13, 1));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn status_snapshot_counts_harnesses_fixture() {
        // 事项 9 根因回归：快照构造是纯函数（blocking 线程执行），给定 fixture
        // 断言精确统计。harnesses 下 2 文件共 12 字节。
        let base =
            std::env::temp_dir().join(format!("adl-kernel-storage-snap-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let root = base.join("root");
        let harnesses = root.join("harnesses");
        std::fs::create_dir_all(harnesses.join("sub")).unwrap();
        std::fs::write(harnesses.join("a.bin"), [0u8; 5]).unwrap();
        std::fs::write(harnesses.join("sub").join("b.bin"), [0u8; 7]).unwrap();
        let defaults = super::super::StorageDefaults {
            root: root.clone(),
            credentials_dir: base.join("cred"),
            downloads_dir: base.join("dl"),
        };
        let mut loc = StorageLocator::default();
        loc.selection.root = Some(root);
        let svc = StorageService::from_locator(&loc, &defaults);
        let snap = status_snapshot(&svc);
        let harnesses_status =
            snap.categories.iter().find(|c| c.key == "harnesses").expect("harnesses status");
        assert_eq!((harnesses_status.bytes, harnesses_status.files), (12, 2));
        let mode = snap.mode;
        assert!(mode == "unified" || mode == "per_category");
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn report_dto_maps_paths_and_kept_dirs() {
        let report = MigrationReport {
            at: 42,
            ok: false,
            switched: true,
            moved_files: 3,
            moved_bytes: 99,
            removed_dirs: vec![PathBuf::from("C:/old")],
            kept_dirs: vec![KeptDir {
                path: PathBuf::from("C:/old/kept"),
                foreign_files: vec!["x.txt".into()],
            }],
            retained: true,
            error: Some("cleanup failed".into()),
        };
        let dto = report_dto(&report);
        assert_eq!(dto.at, 42);
        assert_eq!((dto.ok, dto.switched, dto.retained), (false, true, true));
        assert_eq!((dto.moved_files, dto.moved_bytes), (3, 99));
        assert_eq!(dto.removed_dirs, vec!["C:/old".to_string()]);
        assert_eq!(dto.kept_dirs.len(), 1);
        assert_eq!(dto.kept_dirs[0].path, "C:/old/kept");
        assert_eq!(dto.kept_dirs[0].foreign_files, vec!["x.txt".to_string()]);
        assert_eq!(dto.error.as_deref(), Some("cleanup failed"));
    }

    #[test]
    fn preflight_dto_categorizes_errors_and_warnings() {
        let report = PreflightReport {
            issues: vec![
                PreflightIssue {
                    severity: Severity::Error,
                    category: Some(StorageCategory::Config),
                    message: "bad target".into(),
                },
                PreflightIssue {
                    severity: Severity::Warning,
                    category: None,
                    message: "heads up".into(),
                },
            ],
            total_files: 4,
            total_bytes: 100,
        };
        let dto = preflight_dto_from_report(&report, 0);
        assert!(!dto.ok);
        assert_eq!(dto.errors.len(), 1);
        assert_eq!(dto.errors[0].category.as_deref(), Some("config"));
        assert_eq!(dto.errors[0].message, "bad target");
        assert_eq!(dto.warnings.len(), 1);
        assert_eq!(dto.warnings[0].category, None);
        assert_eq!((dto.total_files, dto.total_bytes, dto.free_bytes), (4, 100, 0));
    }

    #[test]
    fn preflight_dto_adds_disk_space_error_only_for_positive_short_free_bytes() {
        let report = PreflightReport { issues: vec![], total_files: 1, total_bytes: 100 };
        // 无探测（0）与足够空间（>= 110）均不合成错误。
        let dto = preflight_dto_from_report(&report, 0);
        assert!(dto.ok);
        assert!(dto.errors.is_empty());
        assert_eq!(dto.free_bytes, 0);
        assert!(preflight_dto_from_report(&report, 110).ok);
        // 不足（正数且 < total + total/10）→ 根级错误，分类为 None。
        let dto = preflight_dto_from_report(&report, 50);
        assert!(!dto.ok);
        assert_eq!(dto.errors.len(), 1);
        assert_eq!(dto.errors[0].category, None);
        assert_eq!(
            dto.errors[0].message,
            "insufficient disk space on target: need ~110 bytes, free 50 bytes"
        );
        assert_eq!(dto.free_bytes, 50);
    }

    #[test]
    fn preflight_dto_identical_paths_reports_error_and_skips_probe() {
        let dir = std::env::temp_dir()
            .join(format!("adl-kernel-storage-preflight-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let defaults = super::super::StorageDefaults {
            root: dir.clone(),
            credentials_dir: dir.join("credentials"),
            downloads_dir: dir.clone(),
        };
        let paths = StoragePaths::resolve(&StorageSelection::default(), &defaults);
        let probe_called = std::cell::Cell::new(false);
        let dto = preflight_dto(&paths, &paths, |_| {
            probe_called.set(true);
            None
        });
        assert!(!dto.ok);
        assert_eq!(dto.errors.len(), 1);
        assert_eq!(dto.errors[0].category, None);
        assert_eq!(dto.errors[0].message, "source and target are identical");
        assert!(probe_called.get());
        assert_eq!(dto.free_bytes, 0);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
