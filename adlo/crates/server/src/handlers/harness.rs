//! 通用 harness 版本管理 HTTP handlers（OpenCode CLI；DSH 保留自身端点）。
//!
//! 版本内核在 `adl_harness_version`：本模块只负责把 `opencode` 描述符、版本目录、
//! 版本任务与来源偏好接到 HTTP 上。DSH 的运行态（端口/标签/auth）不在此处。

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use axum::extract::State;
use axum::response::IntoResponse;
use serde::Deserialize;

use crate::ServerState;
use crate::ipc;
use adl_download_source;
use adl_errors::AppError;
use adl_harness_version as hv;
use adl_harness_version::spec;

const HARNESS_KEY: &str = "opencode";

fn root(state: &ServerState) -> PathBuf {
    state.storage.paths().harness_versions_dir(HARNESS_KEY)
}

const OPENCODE_LINES: &[&spec::HarnessSpec] = &[&spec::OPENCODE, &spec::OPENCODE_V2];

/// 该描述符是否 2.x 包线（`@opencode/cli`）。
fn is_v2_line(spec: &spec::HarnessSpec) -> bool {
    spec.package == spec::OPENCODE_V2.package
}

/// 按版本号选择包线：优先读安装时写入的 `.adl-package` 标记。
///
/// 预发布版本无法按 major 反推：1.x 与 2.x 的 beta 都是 `0.0.0-beta-*`（major 0），
/// 只看 major 会把 2.x beta 路由到 1.x 包并报「未发布」。没有标记的旧安装回退到
/// major 规则（2.x 正式版 major >= 2，其余按 1.x），与历史行为一致。
fn spec_for_version(root: &Path, version: &str) -> &'static spec::HarnessSpec {
    if let Some(spec) =
        hv::read_line_for(root, version).filter(|spec| spec.id == spec::HarnessId::OpenCode)
    {
        return spec;
    }
    match semver::Version::parse(version) {
        Ok(v) if v.major >= 2 => &spec::OPENCODE_V2,
        Ok(v) if !v.pre.is_empty() => {
            // 所有预发布安装都会写 `.adl-package`；走到这里说明标记丢失/损坏。
            // 预发布无法从 major 区分包线，回退 1.x 是唯一安全默认，但必须留痕。
            tracing::warn!(%version, "opencode: missing package line marker for prerelease");
            &spec::OPENCODE
        },
        _ => &spec::OPENCODE,
    }
}

/// 安装**尚未落盘**的版本时确定包线：没有 `.adl-package` 标记，只能探测 registry。
///
/// 预发布（major 0）先查 `@opencode/cli`，命中走 2.x；明确 404 才回退 1.x。
/// 探测本身失败（超时/5xx/代理）必须上抛为网络错误，不能当成「2.x 没有此版本」，
/// 否则用户会看到误导性的「未发布」。
async fn spec_for_new_install(
    data_dir: &Path,
    root: &Path,
    version: &str,
) -> Result<&'static spec::HarnessSpec, AppError> {
    if let Some(spec) =
        hv::read_line_for(root, version).filter(|spec| spec.id == spec::HarnessId::OpenCode)
    {
        return Ok(spec);
    }
    match semver::Version::parse(version) {
        Ok(v) if v.major >= 2 => Ok(&spec::OPENCODE_V2),
        Ok(v) if v.major == 0 => {
            match hv::version_exists(&spec::OPENCODE_V2, data_dir, version).await {
                Ok(true) => Ok(&spec::OPENCODE_V2),
                Ok(false) => Ok(&spec::OPENCODE),
                Err(e) => {
                    tracing::warn!(
                        %version,
                        package = spec::OPENCODE_V2.package,
                        error = %e,
                        "opencode: package line probe failed"
                    );
                    Err(e)
                },
            }
        },
        _ => Ok(&spec::OPENCODE),
    }
}

fn managed_base(harness_root: &Path) -> PathBuf {
    harness_root.parent().unwrap_or(harness_root).join("managed")
}

/// 2.x `/update`（curl 安装法）使用的隔离 home：
/// `OPENCODE_TEST_HOME=<update-home>` 让 `Global.home` 落在这里，
/// 官方安装脚本写入 `$HOME/.opencode/bin/opencode.exe`，因此 live exe 与
/// curlBinary 指向同一路径，`/update` 能识别为 curl 安装。
fn update_home_dir(harness_root: &Path) -> PathBuf {
    managed_base(harness_root).join("update-home")
}

/// live exe 路径：`<update-home>/.opencode/bin/opencode[.exe]`。
/// 这是官方安装脚本的目标，也是 shim 实际执行的二进制。
fn live_exe_path(harness_root: &Path, marker_rel: &str) -> PathBuf {
    update_home_dir(harness_root)
        .join(".opencode")
        .join("bin")
        .join(Path::new(marker_rel).file_name().unwrap_or_default())
}

/// shim 到 live exe 的相对路径（shim 位于 `managed/shim/`）。
fn live_shim_target(harness_root: &Path, marker_rel: &str) -> String {
    let rel = live_exe_path(harness_root, marker_rel);
    let shim_dir = managed_base(harness_root).join("shim");
    pathdiff_like(&shim_dir, &rel)
}

/// 简单的相对路径拼接：从 `from_dir` 指向 `to`，不依赖 pathdiff crate。
/// 两者都在同一个 managed 根下，结构固定，所以直接用 `..` 回退。
fn pathdiff_like(from_dir: &Path, to: &Path) -> String {
    // 统一用正斜杠做中间表示，Windows cmd shim 再替换。
    let to_str = to.to_string_lossy().replace('\\', "/");
    let from_str = from_dir.to_string_lossy().replace('\\', "/");
    // 找公共前缀后回退；这里结构固定（managed/shim -> managed/update-home/.opencode/bin/...）
    // 直接计算更稳：从 from_dir 每一级加 ".."。
    let from_parts: Vec<&str> = from_str.split('/').filter(|p| !p.is_empty()).collect();
    let to_parts: Vec<&str> = to_str.split('/').filter(|p| !p.is_empty()).collect();
    let common = from_parts
        .iter()
        .zip(to_parts.iter())
        .take_while(|(a, b)| a.eq_ignore_ascii_case(b))
        .count();
    let mut rel: Vec<String> =
        std::iter::repeat_n("..".to_string(), from_parts.len() - common).collect();
    rel.extend(to_parts[common..].iter().map(|s| (*s).to_string()));
    rel.join("/")
}

/// Windows 的 `opencode.cmd`：强制 `--standalone`，目标是 live exe。
fn opencode_shim_cmd(harness_root: &Path, marker_rel: &str) -> String {
    let target = live_shim_target(harness_root, marker_rel).replace('/', "\\");
    format!("@echo off\r\n\"%~dp0{target}\" --standalone %*\r\n")
}

/// POSIX 的 `opencode`（unix 直接用；Windows 上供 Git Bash 命中，因为 bash 不解析 `.cmd`）。
fn opencode_shim_sh(harness_root: &Path, marker_rel: &str) -> String {
    format!(
        "#!/bin/sh\nexec \"$(dirname \"$0\")/{}\" --standalone \"$@\"\n",
        live_shim_target(harness_root, marker_rel)
    )
}

/// 写入 2.x 包装脚本（指向 live exe）。
///
/// Windows 同时写 `.cmd`（cmd/PowerShell 命中）与无扩展名 sh 脚本（Git Bash 不解析
/// `.cmd`，只写 `.cmd` 时 bash 会落到 bin 目录里的裸 exe，绕过 `--standalone`）。
fn write_shims(shim_dir: &Path, harness_root: &Path, marker_rel: &str) -> bool {
    let written = if cfg!(windows) {
        std::fs::write(shim_dir.join("opencode.cmd"), opencode_shim_cmd(harness_root, marker_rel))
            .is_ok()
            && std::fs::write(shim_dir.join("opencode"), opencode_shim_sh(harness_root, marker_rel))
                .is_ok()
    } else {
        std::fs::write(shim_dir.join("opencode"), opencode_shim_sh(harness_root, marker_rel))
            .is_ok()
    };
    #[cfg(unix)]
    let written = written && {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(shim_dir.join("opencode"), std::fs::Permissions::from_mode(0o755))
            .is_ok()
    };
    written
}

/// 解析可用于 `OPENCODE_GIT_BASH_PATH` 的真实 bash.exe。
/// 优先 env-hosted PortableGit，其次系统 Git Bash 常见位置，最后 PATH 上的 bash。
fn resolve_git_bash(data_dir: &Path) -> Option<PathBuf> {
    if let Some(version) = adl_env::providers::git::host_bash_version(data_dir) {
        let path = adl_env::providers::git::host_bash_path(data_dir, &version);
        if path.is_file() {
            return Some(path);
        }
    }
    // 系统候选：Git for Windows 常见安装路径
    for candidate in adl_env::providers::bash::detect() {
        let p = PathBuf::from(&candidate.path);
        if p.is_file() {
            return Some(p);
        }
    }
    None
}

/// 写入 Git Bash 包装器：设置 `HOME=<update-home>` 后委托给真实 bash.exe。
/// OpenCode updater 通过 `OPENCODE_GIT_BASH_PATH` 调用它，从而让官方安装脚本
/// 把 `$HOME/.opencode/bin/opencode.exe` 写到 Adlo 的 live 路径。
fn write_git_bash_wrapper(
    shim_dir: &Path,
    update_home: &Path,
    real_bash: &Path,
) -> Option<PathBuf> {
    let wrapper = if cfg!(windows) {
        shim_dir.join("opencode-git-bash.cmd")
    } else {
        shim_dir.join("opencode-git-bash")
    };
    let content = if cfg!(windows) {
        // HOME 用 Windows 路径即可，Git Bash/MSYS 会转换；保持 ASCII 安全。
        let home = update_home.to_string_lossy().replace('/', "\\");
        let bash = real_bash.to_string_lossy().replace('/', "\\");
        format!("@echo off\r\nset \"HOME={home}\"\r\n\"{bash}\" %*\r\nexit /b %errorlevel%\r\n")
    } else {
        let home = update_home.to_string_lossy();
        let bash = real_bash.to_string_lossy();
        format!("#!/bin/sh\nexport HOME=\"{home}\"\nexec \"{bash}\" \"$@\"\n")
    };
    std::fs::write(&wrapper, content).ok()?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&wrapper, std::fs::Permissions::from_mode(0o755)).ok()?;
    }
    Some(wrapper)
}

/// 确保 live exe 存在。若缺失则从当前已装版本创建（优先硬链接，同卷回退复制）。
/// 若已存在则不覆盖：`/update` 可能已写入新版本，由 reconcile 负责导入。
fn ensure_live_exe(harness_root: &Path, version_dir: &Path, marker_rel: &str) -> bool {
    let live = live_exe_path(harness_root, marker_rel);
    let target = version_dir.join(marker_rel);
    if !target.is_file() {
        return false;
    }
    if let Some(parent) = live.parent() {
        if std::fs::create_dir_all(parent).is_err() {
            return false;
        }
    }
    if live.is_file() {
        return true;
    }
    link_or_copy(&target, &live)
}

fn link_or_copy(src: &Path, dst: &Path) -> bool {
    if dst.exists() {
        let _ = std::fs::remove_file(dst);
    }
    if std::fs::hard_link(src, dst).is_ok() {
        return true;
    }
    std::fs::copy(src, dst).is_ok()
}

/// 托管 OpenCode 的环境注入：只在宿主托管 + 注入开启时生效。
///
/// - `OPENCODE_DB`：隔离会话数据库，避免与用户本机/桌面版 OpenCode 的 schema 冲突；
///   1.x/2.x 按**包线**分目录（预发布版本 major 恒为 0）。
/// - `OPENCODE_DISABLE_AUTOUPDATE`：禁用后台自动更新检查（手动 `/update` 仍可用）。
/// - v2 额外：XDG 隔离（避免接管桌面版 service）、`OPENCODE_TEST_HOME` 指向
///   update-home（让官方 `/update` curl 安装法识别为托管 live 路径）、
///   `OPENCODE_GIT_BASH_PATH` 指向设置 HOME 的 bash 包装器、`XDG_CACHE_HOME`
///   与 update-home 同卷以避免 RetainedImage 跨卷硬链接失败。
fn managed_terminal_env(
    harness_root: &Path,
    line: &spec::HarnessSpec,
    effective: hv::EffectiveSource,
    injection_enabled: bool,
    git_bash_wrapper: Option<&Path>,
) -> Vec<(OsString, OsString)> {
    if !injection_enabled || effective != hv::EffectiveSource::Host {
        return Vec::new();
    }
    let line_dir = if is_v2_line(line) { "v2" } else { "v1" };
    let base = managed_base(harness_root);
    let managed = base.join(line_dir);
    let db = managed.join("opencode.db");
    let mut env = vec![
        (OsString::from("OPENCODE_DB"), db.into_os_string()),
        // 禁用后台自动检查；手动 /update 仍由上游处理（方案 A：live home 使其生效）。
        (OsString::from("OPENCODE_DISABLE_AUTOUPDATE"), OsString::from("1")),
    ];
    if is_v2_line(line) {
        // 2.x 默认连接后台 service（桌面版也共用同一个 service.json 发现）。
        // 隔离 XDG state/data，确保托管 CLI 启动自己的 service，不接管桌面版服务。
        env.push((OsString::from("XDG_DATA_HOME"), managed.join("data").into_os_string()));
        env.push((OsString::from("XDG_STATE_HOME"), managed.join("state").into_os_string()));
        // /update curl 安装法：OPENCODE_TEST_HOME 让 Global.home 指向 update-home，
        // 安装脚本写入 $HOME/.opencode/bin/opencode.exe，即 live exe。
        // 但 OPENCODE_TEST_HOME 会改变 Global.home 的默认派生路径，因此必须显式
        // 固定 XDG_CONFIG_HOME 到真实配置目录，否则用户的 opencode 配置/认证会丢失。
        env.push((
            OsString::from("OPENCODE_TEST_HOME"),
            update_home_dir(harness_root).into_os_string(),
        ));
        let real_home = std::env::var_os("OPENCODE_ORIGINAL_HOME")
            .or_else(|| std::env::var_os("USERPROFILE"))
            .or_else(|| std::env::var_os("HOME"))
            .or_else(|| {
                let drive = std::env::var_os("HOMEDRIVE")?;
                let path = std::env::var_os("HOMEPATH")?;
                let mut s = drive;
                s.push(path);
                Some(s)
            });
        let config_home = std::env::var_os("XDG_CONFIG_HOME").unwrap_or_else(|| {
            if let Some(home) = real_home {
                PathBuf::from(home).join(".config").into_os_string()
            } else {
                tracing::warn!(
                    "opencode: cannot resolve real home; falling back to managed config dir"
                );
                managed.join("config").into_os_string()
            }
        });
        env.push((OsString::from("XDG_CONFIG_HOME"), config_home));
        // 同卷 cache：RetainedImage 在 global.cache 创建硬链接保留运行中 exe；
        // 跨卷硬链接失败（非致命但会告警）。放在 managed 下与 live exe 同卷。
        env.push((OsString::from("XDG_CACHE_HOME"), managed.join("cache").into_os_string()));
        if let Some(wrapper) = git_bash_wrapper {
            env.push((
                OsString::from("OPENCODE_GIT_BASH_PATH"),
                wrapper.as_os_str().to_os_string(),
            ));
        }
    }
    env
}

fn read_live_exe_version(live_exe: &Path) -> Option<String> {
    if !live_exe.is_file() {
        return None;
    }
    let output = std::process::Command::new(live_exe)
        .arg("--version")
        .env("OPENCODE_DISABLE_AUTOUPDATE", "1")
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&output.stdout);
    let text = if text.trim().is_empty() { String::from_utf8_lossy(&output.stderr) } else { text };
    parse_opencode_version_output(&text)
}

fn parse_opencode_version_output(text: &str) -> Option<String> {
    // "opencode v2.4.2" / "v2.4.2" / "2.4.2"
    for token in text.split_whitespace() {
        let t = token.trim().trim_start_matches('v').trim_start_matches('V');
        if semver::Version::parse(t).is_ok() {
            return Some(t.to_string());
        }
    }
    None
}

/// 检测 live exe 是否被官方 `/update` 覆盖：若版本与当前选中不同，则导入为
/// 托管已装版本、更新 selected、删除旧版本，并返回新版本号。
///
/// 只处理 v2（有 live home）；1.x 无 /update curl 路径。
fn reconcile_live_version(harness_root: &Path) -> Result<Option<String>, AppError> {
    let selected = match hv::read_selected_for(&spec::OPENCODE, harness_root)? {
        Some(v) => v,
        None => return Ok(None),
    };
    let line = spec_for_version(harness_root, &selected);
    if !is_v2_line(line) {
        return Ok(None);
    }
    let live = live_exe_path(harness_root, line.marker_rel);
    let Some(live_ver) = read_live_exe_version(&live) else {
        return Ok(None);
    };
    if live_ver == selected {
        return Ok(None);
    }
    // 仅接受可解析且属于同一 harness 包线的版本。
    let live_line = spec_for_version(harness_root, &live_ver);
    if !is_v2_line(live_line) {
        tracing::warn!(live_ver, selected, "opencode: live exe version is not a v2 line; ignoring");
        return Ok(None);
    }
    tracing::info!(from = %selected, to = %live_ver, "opencode: detected live /update; importing");

    let installed_dir = hv::installed_dir(harness_root).join(&live_ver);
    let marker_path = installed_dir.join(line.marker_rel);
    if let Some(parent) = marker_path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| AppError::Io(format!("create imported version dir: {e}")))?;
    }
    // 从 live exe 复制到版本目录（保留 live exe 本身；refresh 会把 live 重新链接到版本目录）。
    std::fs::copy(&live, &marker_path)
        .map_err(|e| AppError::Io(format!("copy live exe into installed: {e}")))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&marker_path, std::fs::Permissions::from_mode(0o755))
            .map_err(|e| AppError::Io(format!("chmod imported exe: {e}")))?;
    }
    std::fs::write(installed_dir.join(hv::LINE_MARKER), format!("{}\n", spec::OPENCODE_V2.package))
        .map_err(|e| AppError::Io(format!("write imported package marker: {e}")))?;

    std::fs::write(hv::selected_file(harness_root), format!("{live_ver}\n"))
        .map_err(|e| AppError::Io(format!("write selected: {e}")))?;

    // 用户确认：自动删除旧版本。
    if live_ver != selected {
        let old_dir = hv::installed_dir(harness_root).join(&selected);
        if old_dir.is_dir() {
            if let Err(e) = std::fs::remove_dir_all(&old_dir) {
                tracing::warn!(path = %old_dir.display(), error = %e, "opencode: failed to remove old version after /update import");
            }
        }
    }

    // 确保 live exe 与新已装版本硬链接对齐（live 目前是 updater 写入的独立文件）。
    relink_live_exe(harness_root, &installed_dir, line.marker_rel);

    Ok(Some(live_ver))
}

/// 把 live exe 重新链接到指定已装版本（remove + hardlink/copy）。
fn relink_live_exe(harness_root: &Path, version_dir: &Path, marker_rel: &str) {
    let live = live_exe_path(harness_root, marker_rel);
    let target = version_dir.join(marker_rel);
    if !target.is_file() {
        return;
    }
    if let Some(parent) = live.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    // 先删再链：避免 Windows 上覆盖已打开文件的问题；此时 updater 已完成。
    let _ = std::fs::remove_file(&live);
    if !link_or_copy(&target, &live) {
        tracing::warn!(live = %live.display(), target = %target.display(), "opencode: failed to relink live exe");
    }
}

/// 按当前「版本来源 + 已装版本」刷新终端 PATH 与数据隔离注入。
///
/// 只有解析为宿主托管且该版本完整安装时才注入；system / 未安装 → 清空。
/// 在启动与每次版本变更/来源切换后调用（新会话生效）。
pub fn refresh_managed_bins(state: &ServerState) {
    let harness_root = root(state);
    let data_dir = &state.storage.paths().root;
    let config = adl_download_source::load(data_dir);
    let injection_enabled = config.as_ref().map(|c| c.opencode_terminal_injection).unwrap_or(true);
    let mode = config
        .map(|c| c.opencode_version_source)
        .unwrap_or(adl_download_source::VersionSourceMode::Auto);
    let selected = hv::read_selected_for(&spec::OPENCODE, &harness_root).ok().flatten();
    let line = selected.as_deref().map(|version| spec_for_version(&harness_root, version));
    let installed = selected
        .as_deref()
        .is_some_and(|v| hv::is_version_installed_for(&spec::OPENCODE, &harness_root, v));
    let has_system = hv::detect_system_bin(&spec::OPENCODE).is_some();
    let effective = hv::resolve_effective_source(mode, false, installed, has_system);
    let active = match (&effective, selected.as_deref(), line) {
        (hv::EffectiveSource::Host, Some(version), Some(line)) if injection_enabled => {
            Some((version, line))
        },
        _ => None,
    };
    let mut dirs = Vec::new();
    let mut git_bash_wrapper: Option<PathBuf> = None;
    if let Some((version, line)) = active {
        dirs.push(adl_pty::managed_bins::bin_dir_for(
            &harness_root.join("installed").join(version),
            line.marker_rel,
        ));
        if is_v2_line(line) {
            let shim_dir = managed_base(&harness_root).join("shim");
            if std::fs::create_dir_all(&shim_dir).is_ok() {
                // 方案 A：live exe 位于 update-home/.opencode/bin，官方 /update 覆盖它。
                let version_dir = hv::installed_dir(&harness_root).join(version);
                let live_ok = ensure_live_exe(&harness_root, &version_dir, line.marker_rel);
                if !live_ok {
                    tracing::warn!(version, "opencode: live exe missing and could not be created");
                }
                // Git Bash 包装器：updater 通过 OPENCODE_GIT_BASH_PATH 调用它，
                // 包装器设置 HOME=update-home，使官方安装脚本写入 live 路径。
                if let Some(real_bash) = resolve_git_bash(data_dir) {
                    git_bash_wrapper = write_git_bash_wrapper(
                        &shim_dir,
                        &update_home_dir(&harness_root),
                        &real_bash,
                    );
                } else {
                    tracing::debug!(
                        "opencode: no git bash found; /update curl flow may be unavailable"
                    );
                }
                let written = write_shims(&shim_dir, &harness_root, line.marker_rel);
                if written {
                    dirs.insert(0, shim_dir);
                } else {
                    tracing::warn!(path = %shim_dir.display(), "opencode: failed to write 2.x shim");
                }
            } else {
                tracing::warn!(path = %shim_dir.display(), "opencode: failed to create shim dir");
            }
        }
    }
    let env = active
        .map(|(_, line)| {
            managed_terminal_env(
                &harness_root,
                line,
                effective,
                injection_enabled,
                git_bash_wrapper.as_deref(),
            )
        })
        .unwrap_or_default();
    // SQLite/XDG/cache/OPENCODE_TEST_HOME 不会自动创建目录；先建好托管数据目录。
    for (key, value) in &env {
        let key_str = key.to_string_lossy();
        let path = Path::new(value);
        let target = if key_str == "OPENCODE_DB" {
            path.parent()
        } else if key_str.starts_with("XDG_") || key_str == "OPENCODE_TEST_HOME" {
            Some(path)
        } else {
            continue;
        };
        let Some(target) = target else { continue };
        if let Err(e) = std::fs::create_dir_all(target) {
            tracing::warn!(
                %key_str,
                path = %target.display(),
                error = %e,
                "opencode: failed to create managed data dir"
            );
        }
    }
    adl_pty::managed_bins::set_managed_state(dirs, env);
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct VersionInput {
    version: String,
    #[serde(default)]
    select: Option<bool>,
}

fn try_begin(state: &ServerState, kind: &str, version: &str) -> Result<(), AppError> {
    if state.opencode_version_task.begin(kind, version) {
        Ok(())
    } else {
        Err(AppError::InvalidInput("another version task is running".into()))
    }
}

/// `POST /opencode/get-version-status`
pub async fn get_version_status(State(state): State<ServerState>) -> impl IntoResponse {
    // 方案 A：官方 /update 会覆盖 live exe。先对账，再返回状态。
    let harness_root = root(&state);
    let data_dir = state.storage.paths().root.clone();
    let reconcile_root = harness_root.clone();
    let changed = {
        let _guard = state.opencode_version_lock.lock().await;
        tokio::task::spawn_blocking(move || reconcile_live_version(&reconcile_root))
            .await
            .ok()
            .and_then(|r| r.ok())
            .flatten()
    };
    if changed.is_some() {
        refresh_managed_bins(&state);
    }
    let result = hv::get_version_status_for_lines(OPENCODE_LINES, &harness_root, &data_dir)
        .await
        .map(|v| serde_json::json!(v));
    ipc::to_response(result)
}

/// `POST /opencode/version-catalog`
pub async fn get_version_catalog(State(state): State<ServerState>) -> impl IntoResponse {
    let result = hv::fetch_catalog_for_lines(OPENCODE_LINES, &state.storage.paths().root)
        .await
        .map(|v| serde_json::json!(v));
    ipc::to_response(result)
}

/// `POST /opencode/install-version` body `{ version, select? }`
pub async fn install_version(
    State(state): State<ServerState>,
    body: axum::body::Bytes,
) -> impl IntoResponse {
    let input: VersionInput = match ipc::json_body(body).await {
        Ok(v) => v,
        Err((_, msg)) => return ipc::to_response(Err(AppError::InvalidInput(msg))),
    };
    let version = input.version.trim().to_string();
    let select = input.select.unwrap_or(true);
    let harness_root = root(&state);
    let install_spec =
        match spec_for_new_install(&state.storage.paths().root, &harness_root, &version).await {
            Ok(spec) => spec,
            Err(e) => return ipc::to_response(Err(e)),
        };
    let kind = if hv::is_version_installed_for(install_spec, &harness_root, &version) {
        "opencode-reinstall"
    } else {
        "opencode-install"
    };
    if let Err(e) = try_begin(&state, kind, &version) {
        return ipc::to_response(Err(e));
    }
    let _guard = state.opencode_version_lock.lock().await;
    let result = hv::install_version_with_task_for(
        install_spec,
        &harness_root,
        &state.storage.paths().root,
        &version,
        &state.opencode_version_task,
        select,
    )
    .await
    .map(|v| serde_json::json!(v));
    state.opencode_version_task.finish();
    refresh_managed_bins(&state);
    ipc::to_response(result)
}

/// `POST /opencode/update`
///
/// 目标版本取**合并包线**的最新正式版（与状态徽章同源）；再按目标版本所属包线
/// 安装，避免「已选 1.x 时更新只装 1.x、徽章却显示 2.x」的不一致。
pub async fn update(State(state): State<ServerState>) -> impl IntoResponse {
    let harness_root = root(&state);
    let data_dir = state.storage.paths().root.clone();
    let target =
        match hv::get_version_status_for_lines(OPENCODE_LINES, &harness_root, &data_dir).await {
            Ok(status) => status.latest_available,
            Err(e) => return ipc::to_response(Err(e)),
        };
    let Some(target) = target else {
        return ipc::to_response(Err(AppError::NotFound("no release published upstream".into())));
    };
    let update_spec = spec_for_version(&harness_root, &target);
    if let Err(e) = try_begin(&state, "opencode-update", &target) {
        return ipc::to_response(Err(e));
    }
    let _guard = state.opencode_version_lock.lock().await;
    let result = hv::install_version_with_task_for(
        update_spec,
        &harness_root,
        &data_dir,
        &target,
        &state.opencode_version_task,
        true,
    )
    .await
    .map(|v| serde_json::json!(v));
    state.opencode_version_task.finish();
    refresh_managed_bins(&state);
    ipc::to_response(result)
}

/// `POST /opencode/revert` body `{ version }`
pub async fn revert(
    State(state): State<ServerState>,
    body: axum::body::Bytes,
) -> impl IntoResponse {
    let input: VersionInput = match ipc::json_body(body).await {
        Ok(v) => v,
        Err((_, msg)) => return ipc::to_response(Err(AppError::InvalidInput(msg))),
    };
    let result = hv::revert_for(
        spec_for_version(&root(&state), &input.version),
        &root(&state),
        &input.version,
    )
    .await
    .map(|v| serde_json::json!(v));
    refresh_managed_bins(&state);
    ipc::to_response(result)
}

/// `POST /opencode/uninstall` body `{ version }`
pub async fn uninstall(
    State(state): State<ServerState>,
    body: axum::body::Bytes,
) -> impl IntoResponse {
    let input: VersionInput = match ipc::json_body(body).await {
        Ok(v) => v,
        Err((_, msg)) => return ipc::to_response(Err(AppError::InvalidInput(msg))),
    };
    if let Err(e) = try_begin(&state, "opencode-uninstall", &input.version) {
        return ipc::to_response(Err(e));
    }
    let _guard = state.opencode_version_lock.lock().await;
    let result = hv::uninstall_for(
        spec_for_version(&root(&state), &input.version),
        &root(&state),
        &input.version,
        &state.opencode_version_task,
    )
    .await
    .map(|()| serde_json::json!(true));
    state.opencode_version_task.finish();
    refresh_managed_bins(&state);
    ipc::to_response(result)
}

/// `POST /opencode/reinstall`
pub async fn reinstall(State(state): State<ServerState>) -> impl IntoResponse {
    let harness_root = root(&state);
    let selected = match hv::read_selected_for(&spec::OPENCODE, &harness_root) {
        Ok(Some(v)) => v,
        Ok(None) => {
            return ipc::to_response(Err(AppError::NotFound("no selected version".into())));
        },
        Err(e) => return ipc::to_response(Err(e)),
    };
    if let Err(e) = try_begin(&state, "opencode-reinstall", &selected) {
        return ipc::to_response(Err(e));
    }
    let _guard = state.opencode_version_lock.lock().await;
    let result = hv::reinstall_for(
        spec_for_version(&harness_root, &selected),
        &harness_root,
        &state.storage.paths().root,
        &state.opencode_version_task,
    )
    .await
    .map(|v| serde_json::json!(v));
    state.opencode_version_task.finish();
    refresh_managed_bins(&state);
    ipc::to_response(result)
}

/// `POST /opencode/version-task`
pub async fn get_version_task(State(state): State<ServerState>) -> impl IntoResponse {
    let task = state.opencode_version_task.snapshot();
    ipc::to_response(Ok(serde_json::json!({ "task": task })))
}

/// `POST /opencode/cancel-version-task`
pub async fn cancel_version_task(State(state): State<ServerState>) -> impl IntoResponse {
    state.opencode_version_task.cancel();
    ipc::to_response(Ok(serde_json::json!(true)))
}

/// `POST /opencode/source-status` — 系统安装 + 版本来源解析（无运行态）。
pub async fn get_source_status(State(state): State<ServerState>) -> impl IntoResponse {
    let result = source_status_inner(&state);
    ipc::to_response(result)
}

fn source_status_inner(state: &ServerState) -> Result<serde_json::Value, AppError> {
    let data_dir = state.storage.paths().root.clone();
    let harness_root = root(state);
    let config = adl_download_source::load(&data_dir)?;
    let system = hv::detect_system_bin(&spec::OPENCODE).map(|info| {
        serde_json::json!({
            "path": info.path,
            "version": info.version,
        })
    });
    let host_version = hv::read_selected_for(&spec::OPENCODE, &harness_root)?
        .filter(|v| hv::is_version_installed_for(&spec::OPENCODE, &harness_root, v));
    let mode = config.opencode_version_source;
    let has_system = system.is_some();
    let has_host = host_version.is_some();
    let resolve = |mode: adl_download_source::VersionSourceMode| {
        hv::resolve_effective_source(mode, false, has_host, has_system)
    };
    Ok(serde_json::json!({
        "system": system,
        "versionSource": {
            "mode": mode,
            "effective": resolve(mode),
            "resolvedByMode": {
                "auto": resolve(adl_download_source::VersionSourceMode::Auto),
                "system": resolve(adl_download_source::VersionSourceMode::System),
                "host": resolve(adl_download_source::VersionSourceMode::Host),
            },
            "hostVersion": host_version,
        },
        "config": {
            "version_source": mode,
            "source_mode": config.source_mode,
            "npm_registry": config.npm_registry,
        },
        "terminalInjection": config.opencode_terminal_injection,
    }))
}

/// `POST /opencode/version-source` body `{ mode }`
pub async fn save_version_source(
    State(state): State<ServerState>,
    body: axum::body::Bytes,
) -> impl IntoResponse {
    #[derive(Deserialize)]
    struct Input {
        mode: adl_download_source::VersionSourceMode,
    }
    let input: Input = match ipc::json_body(body).await {
        Ok(v) => v,
        Err((_, msg)) => return ipc::to_response(Err(AppError::InvalidInput(msg))),
    };
    let result = (|| {
        let data_dir = &state.storage.paths().root;
        let mut config = adl_download_source::load(data_dir)?;
        config.opencode_version_source = input.mode;
        adl_download_source::save(data_dir, &config)
    })();
    refresh_managed_bins(&state);
    ipc::to_response(result.map(|()| serde_json::json!(true)))
}

/// `POST /opencode/terminal-injection` body `{ enabled }`
pub async fn save_terminal_injection(
    State(state): State<ServerState>,
    body: axum::body::Bytes,
) -> impl IntoResponse {
    #[derive(Deserialize)]
    struct Input {
        enabled: bool,
    }
    let input: Input = match ipc::json_body(body).await {
        Ok(v) => v,
        Err((_, msg)) => return ipc::to_response(Err(AppError::InvalidInput(msg))),
    };
    let result = (|| {
        let data_dir = &state.storage.paths().root;
        let mut config = adl_download_source::load(data_dir)?;
        config.opencode_terminal_injection = input.enabled;
        adl_download_source::save(data_dir, &config)
    })();
    refresh_managed_bins(&state);
    ipc::to_response(result.map(|()| serde_json::json!(true)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use adl_harness_version::EffectiveSource;

    fn temp_root(tag: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("adl-harness-handler-{}-{tag}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("installed")).expect("create temp root");
        dir
    }

    fn write_line(root: &Path, version: &str, package: &str) {
        let dir = root.join("installed").join(version);
        std::fs::create_dir_all(&dir).expect("create version dir");
        std::fs::write(dir.join(".adl-package"), format!("{package}\n"))
            .expect("write line marker");
    }

    fn opencode_bin_marker() -> &'static str {
        if cfg!(windows) { "bin/opencode.exe" } else { "bin/opencode" }
    }

    #[test]
    fn opencode_shims_force_standalone_with_relative_targets() {
        let marker = opencode_bin_marker();
        let root = temp_root("shim-target");
        let harness_root = root.join("versions");
        std::fs::create_dir_all(&harness_root).expect("harness root");
        // shim 在 managed/shim，live exe 在 managed/update-home/.opencode/bin/。
        let target = live_shim_target(&harness_root, marker);
        assert_eq!(
            target,
            format!("../update-home/.opencode/bin/{}", marker.trim_start_matches("bin/"))
        );
        assert_eq!(
            opencode_shim_cmd(&harness_root, marker),
            format!("@echo off\r\n\"%~dp0{}\" --standalone %*\r\n", target.replace('/', "\\"))
        );
        assert_eq!(
            opencode_shim_sh(&harness_root, marker),
            format!("#!/bin/sh\nexec \"$(dirname \"$0\")/{target}\" --standalone \"$@\"\n")
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn write_shims_persists_both_entry_points_on_windows() {
        let root = temp_root("shims");
        let harness_root = root.join("versions");
        let shim_dir = root.join("managed").join("shim");
        std::fs::create_dir_all(&harness_root).expect("harness root");
        std::fs::create_dir_all(&shim_dir).expect("shim dir");
        let marker = opencode_bin_marker();
        assert!(write_shims(&shim_dir, &harness_root, marker));
        assert!(shim_dir.join("opencode").is_file());
        #[cfg(windows)]
        {
            assert!(shim_dir.join("opencode.cmd").is_file());
            assert_eq!(
                std::fs::read_to_string(shim_dir.join("opencode.cmd")).expect("cmd shim"),
                opencode_shim_cmd(&harness_root, marker)
            );
        }
        assert_eq!(
            std::fs::read_to_string(shim_dir.join("opencode")).expect("sh shim"),
            opencode_shim_sh(&harness_root, marker)
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    async fn probe_against(status: &'static str, body: &'static str) -> Result<String, String> {
        use std::sync::atomic::{AtomicUsize, Ordering};
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let tag = NEXT.fetch_add(1, Ordering::Relaxed);
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let port = listener.local_addr().expect("addr").port();
        let server = tokio::spawn(async move {
            if let Ok((mut socket, _)) = listener.accept().await {
                let mut buf = [0u8; 2048];
                let _ = socket.read(&mut buf).await;
                let resp = format!(
                    "HTTP/1.1 {status}\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = socket.write_all(resp.as_bytes()).await;
            }
        });
        let data = temp_root(&format!("probe-data-{tag}"));
        let root = temp_root(&format!("probe-root-{tag}"));
        std::fs::create_dir_all(data.join("config")).expect("config dir");
        std::fs::write(
            data.join("config").join("download-sources.json"),
            format!(
                "{{\"npm_registry\":\"http://127.0.0.1:{port}\",\"source_mode\":\"manual\",\"proxy\":{{\"mode\":\"none\"}}}}"
            ),
        )
        .expect("write config");
        let result = spec_for_new_install(&data, &root, "0.0.0-beta-19507")
            .await
            .map(|spec| spec.package.to_string())
            .map_err(|e| e.to_string());
        server.abort();
        let _ = std::fs::remove_dir_all(&data);
        let _ = std::fs::remove_dir_all(&root);
        result
    }

    #[tokio::test]
    async fn prerelease_probe_prefers_v2_when_published() {
        assert_eq!(probe_against("200 OK", "{}").await.expect("probe"), "@opencode/cli");
    }

    #[tokio::test]
    async fn prerelease_probe_falls_back_to_v1_on_404() {
        assert_eq!(probe_against("404 Not Found", "").await.expect("probe"), "opencode-ai");
    }

    #[tokio::test]
    async fn prerelease_probe_surfaces_network_errors() {
        let err = probe_against("500 Internal Server Error", "").await;
        assert!(err.is_err(), "probe should not swallow 5xx");
    }

    #[test]
    fn spec_for_version_prefers_the_installed_package_line() {
        let root = temp_root("spec-line");
        // 2.x 预发布（major 0）只能靠安装标记区分，不能按 major 猜成 1.x。
        write_line(&root, "0.0.0-beta-19507", "@opencode/cli");
        assert_eq!(spec_for_version(&root, "0.0.0-beta-19507").package, "@opencode/cli");
        // 1.x 预发布同样 major 0，标记为 opencode-ai 时仍走 1.x。
        write_line(&root, "0.0.0-beta-202608110357", "opencode-ai");
        assert_eq!(spec_for_version(&root, "0.0.0-beta-202608110357").package, "opencode-ai");
        // 没有标记的旧安装回退到 major 规则。
        assert_eq!(spec_for_version(&root, "1.19.5").package, "opencode-ai");
        assert_eq!(spec_for_version(&root, "2.0.0").package, "@opencode/cli");
        assert_eq!(spec_for_version(&root, "2.2.5").package, "@opencode/cli");
        assert_eq!(spec_for_version(&root, "not-a-version").package, "opencode-ai");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn managed_env_isolates_opencode_db_by_package_line() {
        let harness_root = Path::new("data/harnesses/opencode/versions");
        let expected = Path::new("data/harnesses/opencode/managed/v1").join("opencode.db");

        let env =
            managed_terminal_env(harness_root, &spec::OPENCODE, EffectiveSource::Host, true, None);
        assert_eq!(env.len(), 2);
        assert_eq!(env[0].0, OsString::from("OPENCODE_DB"));
        assert_eq!(Path::new(&env[0].1), expected);
        assert_eq!(env[1].0, OsString::from("OPENCODE_DISABLE_AUTOUPDATE"));
        assert_eq!(env[1].1, OsString::from("1"));

        // 2.x：隔离 XDG，并注入 live home / 同卷 cache / git bash wrapper（方案 A）。
        let wrapper = Path::new("data/harnesses/opencode/managed/shim/opencode-git-bash.cmd");
        let v2 = managed_terminal_env(
            harness_root,
            &spec::OPENCODE_V2,
            EffectiveSource::Host,
            true,
            Some(wrapper),
        );
        let keys: Vec<String> = v2.iter().map(|(k, _)| k.to_string_lossy().into_owned()).collect();
        assert!(keys.starts_with(&[
            "OPENCODE_DB".to_string(),
            "OPENCODE_DISABLE_AUTOUPDATE".to_string(),
            "XDG_DATA_HOME".to_string(),
            "XDG_STATE_HOME".to_string(),
            "OPENCODE_TEST_HOME".to_string(),
        ]));
        assert!(keys.contains(&"XDG_CONFIG_HOME".to_string()));
        assert!(keys.contains(&"XDG_CACHE_HOME".to_string()));
        assert!(keys.contains(&"OPENCODE_GIT_BASH_PATH".to_string()));
        assert_eq!(
            Path::new(&v2[0].1),
            Path::new("data/harnesses/opencode/managed/v2").join("opencode.db")
        );
        assert_eq!(
            Path::new(&v2[2].1),
            Path::new("data/harnesses/opencode/managed/v2").join("data")
        );
        assert_eq!(
            Path::new(&v2[3].1),
            Path::new("data/harnesses/opencode/managed/v2").join("state")
        );
        assert_eq!(Path::new(&v2[4].1), Path::new("data/harnesses/opencode/managed/update-home"));
        let cache = v2.iter().find(|(k, _)| k == "XDG_CACHE_HOME").expect("cache");
        assert_eq!(
            Path::new(&cache.1),
            Path::new("data/harnesses/opencode/managed/v2").join("cache")
        );
        let git_bash = v2.iter().find(|(k, _)| k == "OPENCODE_GIT_BASH_PATH").expect("git bash");
        assert_eq!(Path::new(&git_bash.1), wrapper);

        for (effective, enabled) in [
            (EffectiveSource::System, true),
            (EffectiveSource::None, true),
            (EffectiveSource::Host, false),
        ] {
            assert!(
                managed_terminal_env(harness_root, &spec::OPENCODE, effective, enabled, None)
                    .is_empty(),
                "unexpected env for {effective:?} enabled={enabled}"
            );
        }
    }
}
