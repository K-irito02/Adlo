//! 通用 harness 版本管理 HTTP handlers（OpenCode CLI；DSH 保留自身端点）。
//!
//! 版本内核在 `adl_harness_version`：本模块只负责把 `opencode` 描述符、版本目录、
//! 版本任务与来源偏好接到 HTTP 上。DSH 的运行态（端口/标签/auth）不在此处。

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use axum::extract::State;
use axum::response::IntoResponse;
use serde::Deserialize;

use super::run_blocking;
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

/// live exe 相关路径：由存储路径解析提供，服务端内部各调用点共用同一布局
/// （Rune 壳层经 harness HTTP 端点消费）。
struct LivePaths {
    live: PathBuf,
    record: PathBuf,
    pending_remove: PathBuf,
}

fn live_paths(state: &ServerState) -> LivePaths {
    let paths = state.storage.paths();
    LivePaths {
        live: paths.harness_live_exe(HARNESS_KEY),
        record: paths.harness_live_record(HARNESS_KEY),
        pending_remove: paths.harness_pending_remove(HARNESS_KEY),
    }
}

/// 2.x `/update`（curl 安装法）使用的隔离 home：
/// `OPENCODE_TEST_HOME=<update-home>` 让 `Global.home` 落在这里，
/// 官方安装脚本写入 `$HOME/.opencode/bin/opencode.exe`，因此 live exe 与
/// curlBinary 指向同一路径，`/update` 能识别为 curl 安装。
fn update_home_dir(managed_dir: &Path) -> PathBuf {
    managed_dir.join("update-home")
}

/// live exe 的链接记录（版本 + 文件指纹）。
///
/// 用途：区分「live 是应用链接的那份」与「上游 `/update` 改写的那份」，从而
/// 1) 对账不会把用户在设置里切换的版本改回去；2) 状态查询无需每次启动 exe 取版本。
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, PartialEq, Eq)]
struct LiveLinkRecord {
    version: String,
    len: u64,
    mtime_ms: u64,
}

fn file_mtime_ms(path: &Path) -> Option<u64> {
    let modified = std::fs::metadata(path).ok()?.modified().ok()?;
    u64::try_from(modified.duration_since(std::time::UNIX_EPOCH).ok()?.as_millis()).ok()
}

fn live_fingerprint(path: &Path) -> Option<(u64, u64)> {
    let metadata = std::fs::metadata(path).ok()?;
    if !metadata.is_file() {
        return None;
    }
    Some((metadata.len(), file_mtime_ms(path)?))
}

fn read_live_record(path: &Path) -> Option<LiveLinkRecord> {
    serde_json::from_str(&std::fs::read_to_string(path).ok()?).ok()
}

fn write_live_record(path: &Path, version: &str, live: &Path) -> bool {
    let Some((len, mtime_ms)) = live_fingerprint(live) else {
        return false;
    };
    let record = LiveLinkRecord { version: version.to_string(), len, mtime_ms };
    let Ok(raw) = serde_json::to_string(&record) else {
        return false;
    };
    std::fs::write(path, raw).is_ok()
}

/// shim 到 live exe 的相对路径（shim 位于 `managed/shim/`）。
fn live_shim_target(shim_dir: &Path, live: &Path) -> String {
    pathdiff_like(shim_dir, live)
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
fn opencode_shim_cmd(shim_dir: &Path, live: &Path) -> String {
    let target = live_shim_target(shim_dir, live).replace('/', "\\");
    format!("@echo off\r\n\"%~dp0{target}\" --standalone %*\r\n")
}

/// POSIX 的 `opencode`（unix 直接用；Windows 上供 Git Bash 命中，因为 bash 不解析 `.cmd`）。
fn opencode_shim_sh(shim_dir: &Path, live: &Path) -> String {
    format!(
        "#!/bin/sh\nexec \"$(dirname \"$0\")/{}\" --standalone \"$@\"\n",
        live_shim_target(shim_dir, live)
    )
}

/// 写入 2.x 包装脚本（指向 live exe）。
///
/// Windows 同时写 `.cmd`（cmd/PowerShell 命中）与无扩展名 sh 脚本（Git Bash 不解析
/// `.cmd`，只写 `.cmd` 时 bash 会落到 bin 目录里的裸 exe，绕过 `--standalone`）。
fn write_shims(shim_dir: &Path, live: &Path) -> bool {
    let written = if cfg!(windows) {
        std::fs::write(shim_dir.join("opencode.cmd"), opencode_shim_cmd(shim_dir, live)).is_ok()
            && std::fs::write(shim_dir.join("opencode"), opencode_shim_sh(shim_dir, live)).is_ok()
    } else {
        std::fs::write(shim_dir.join("opencode"), opencode_shim_sh(shim_dir, live)).is_ok()
    };
    #[cfg(unix)]
    let written = written && {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(shim_dir.join("opencode"), std::fs::Permissions::from_mode(0o755))
            .is_ok()
    };
    written
}

fn is_shell_env_key(key: &str) -> bool {
    let mut chars = key.chars();
    matches!(chars.next(), Some(c) if c.is_ascii_alphabetic() || c == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// 写 WSL 侧 `opencode` 包装脚本：优先执行发行版内原生 Linux `opencode`（若存在）；
/// 否则经 Windows 互操作执行托管 exe，并把托管环境变量通过 WSLENV 透传给 Windows 进程
/// （WSL 默认不向 Windows exe 透传 Linux 环境变量）。
///
/// 优先原生 Linux 可执行文件的原因：WSL 互操作把 Windows 控制台程序接到隐藏的旧
/// conhost 上，终端能力查询由该 conhost 应答（如不支持 grapheme clustering mode 2027），
/// 且输出经它重渲染，导致全屏 TUI 宽度/emoji 错位与残影。
///
/// 非强制键在用户已设置非空值时保留用户值，仅强制隔离键（XDG_DATA_HOME/XDG_STATE_HOME）
/// 无条件覆盖，与 Windows 终端 `terminal_env` 的规则一致。
fn write_wsl_opencode_script(
    shim_dir: &Path,
    target_exe: &Path,
    env: &[(OsString, OsString)],
    standalone: bool,
) -> bool {
    let target = pathdiff_like(shim_dir, target_exe);
    let mut script = String::from("#!/bin/sh\n");
    script.push_str(
        r#"# Prefer a distribution-native Linux opencode when one is installed.
_adl_shim_dir="$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)"
_adl_old_ifs=$IFS
IFS=:
for _adl_dir in ${PATH:-} ${HOME:+$HOME/.opencode/bin}; do
  IFS=$_adl_old_ifs
  [ -n "$_adl_dir" ] || continue
  _adl_candidate="$_adl_dir/opencode"
  [ -f "$_adl_candidate" ] && [ -x "$_adl_candidate" ] || continue
  _adl_cand_dir="$(CDPATH= cd -- "$_adl_dir" 2>/dev/null && pwd)" || continue
  [ "$_adl_cand_dir" = "$_adl_shim_dir" ] && continue
  [ "$(head -c 4 "$_adl_candidate" 2>/dev/null)" = "$(printf '\177ELF')" ] || continue
  IFS=$_adl_old_ifs
  exec "$_adl_candidate" "$@"
done
IFS=$_adl_old_ifs
unset _adl_shim_dir _adl_old_ifs _adl_dir _adl_candidate _adl_cand_dir
"#,
    );
    let mut env_keys = Vec::new();
    for (key, value) in env {
        let key = key.to_string_lossy();
        let value = value.to_string_lossy();
        if !is_shell_env_key(&key) {
            continue;
        }
        let quoted = shell_quote(&value);
        if adl_pty::managed_bins::is_forced_managed_key(std::ffi::OsStr::new(key.as_ref())) {
            script.push_str(&format!("export {key}={quoted}\n"));
        } else {
            script
                .push_str(&format!("if [ -z \"${{{key}:-}}\" ]; then export {key}={quoted}; fi\n"));
        }
        env_keys.push(key.into_owned());
    }
    if !env_keys.is_empty() {
        script.push_str(&format!("_adl_wsl_env={}\n", shell_quote(&env_keys.join(":"))));
        script.push_str(
            "if [ -n \"${WSLENV:-}\" ]; then _adl_wsl_env=\"$WSLENV:$_adl_wsl_env\"; fi\n",
        );
        script.push_str("export WSLENV=\"$_adl_wsl_env\"\n");
    }
    let standalone_flag = if standalone { " --standalone" } else { "" };
    script.push_str(&format!("exec \"$(dirname \"$0\")/{target}\"{standalone_flag} \"$@\"\n"));
    std::fs::write(shim_dir.join("opencode"), script).is_ok()
}

/// 写 WSL bash 初始化 rc：先读取系统 profile 与用户 profile（其内部按惯例 source `~/.bashrc`），
/// 再把托管包装目录前置到 PATH（本实现于用户 profile 之后执行，因此覆盖其中的 PATH 追加）。
fn write_wsl_bash_rc(shim_dir: &Path) -> std::io::Result<PathBuf> {
    let rc = shim_dir.join("adlo-bash.rc");
    let content = "# Adlo managed WSL bash init\n\
if [ -r /etc/profile ]; then . /etc/profile; fi\n\
if [ -f \"$HOME/.bash_profile\" ]; then . \"$HOME/.bash_profile\"; \
elif [ -f \"$HOME/.bash_login\" ]; then . \"$HOME/.bash_login\"; \
elif [ -f \"$HOME/.profile\" ]; then . \"$HOME/.profile\"; \
elif [ -f \"$HOME/.bashrc\" ]; then . \"$HOME/.bashrc\"; fi\n\
_adl_wsl_shim=\"$(CDPATH= cd -- \"$(dirname -- \"${BASH_SOURCE[0]}\")\" && pwd)\"\n\
case \":${PATH}:\" in *\":${_adl_wsl_shim}:\"*) ;; *) PATH=\"${_adl_wsl_shim}:${PATH}\" ;; esac\n\
export PATH\n\
unset _adl_wsl_shim\n";
    std::fs::write(&rc, content)?;
    Ok(rc)
}

/// 写 WSL 启动脚本：根据 WSL 用户默认 shell 选择启动方式；bash 时加载生成的
/// `adlo-bash.rc`（在用户 profile 之后前置托管 shim），其他 shell 回退 `$shell -l`。
fn write_wsl_launcher(shim_dir: &Path) -> std::io::Result<PathBuf> {
    let launcher = shim_dir.join("adlo-wsl-launch.sh");
    let content = "#!/bin/sh\n\
shell=$(getent passwd \"$(id -un)\" 2>/dev/null | cut -d: -f7)\n\
[ -n \"$shell\" ] || shell=${SHELL:-/bin/bash}\n\
case \"$shell\" in\n\
  bash|*/bash)\n\
    rc=\"$(CDPATH= cd -- \"$(dirname -- \"$0\")\" && pwd)/adlo-bash.rc\"\n\
    if [ -f \"$rc\" ]; then exec \"$shell\" --init-file \"$rc\" -i; fi\n\
    ;;\n\
esac\n\
exec \"$shell\" -l\n";
    std::fs::write(&launcher, content)?;
    Ok(launcher)
}

/// 生成 WSL 托管启动文件；返回需交给 `ShellResolver` 的启动脚本路径。
fn write_wsl_shell_init(
    managed_dir: &Path,
    target_exe: &Path,
    env: &[(OsString, OsString)],
    standalone: bool,
) -> Option<PathBuf> {
    let shim_dir = managed_dir.join("wsl-shim");
    std::fs::create_dir_all(&shim_dir).ok()?;
    if !write_wsl_opencode_script(&shim_dir, target_exe, env, standalone) {
        return None;
    }
    write_wsl_bash_rc(&shim_dir).ok()?;
    write_wsl_launcher(&shim_dir).ok()
}

/// cmd 包装器里的值转义：`%` 会被 cmd 当变量展开，必须写成 `%%`；引号会破坏 `set "K=V"`。
fn batch_value(value: &str) -> String {
    value.replace('%', "%%").replace('"', "")
}

/// POSIX 单引号包裹：值内的 `'` 用 `'\''` 断开再拼接。
fn shell_quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', "'\\''"))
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

/// 写入 Git Bash 包装器：设置 `HOME=<update-home>` 与代理环境后委托给真实 bash.exe。
///
/// OpenCode updater 通过 `OPENCODE_GIT_BASH_PATH` 调用它，从而让官方安装脚本
/// 把 `$HOME/.opencode/bin/opencode.exe` 写到 Adlo 的 live 路径。
/// `proxy_env` 只写入这个包装器（作用域限定在 `/update` 脚本），不污染终端全局环境；
/// 上游安装脚本直接 curl `registry.npmjs.org`，不走应用镜像，代理是当前实现中可用的加速手段。
fn write_git_bash_wrapper(
    shim_dir: &Path,
    update_home: &Path,
    real_bash: &Path,
    proxy_env: &[(String, String)],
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
        let mut lines = format!("@echo off\r\nset \"HOME={}\"\r\n", batch_value(&home));
        for (key, value) in proxy_env {
            lines.push_str(&format!("set \"{key}={}\"\r\n", batch_value(value)));
            let lower = key.to_ascii_lowercase();
            if lower != *key {
                lines.push_str(&format!("set \"{lower}={}\"\r\n", batch_value(value)));
            }
        }
        lines.push_str(&format!("\"{}\" %*\r\nexit /b %errorlevel%\r\n", batch_value(&bash)));
        lines
    } else {
        let home = update_home.to_string_lossy();
        let bash = real_bash.to_string_lossy();
        let mut lines = format!("#!/bin/sh\nexport HOME={}\n", shell_quote(&home));
        for (key, value) in proxy_env {
            lines.push_str(&format!("export {key}={}\n", shell_quote(value)));
            let lower = key.to_ascii_lowercase();
            if lower != *key {
                lines.push_str(&format!("export {lower}={}\n", shell_quote(value)));
            }
        }
        lines.push_str(&format!("exec \"{}\" \"$@\"\n", bash.replace('"', "")));
        lines
    };
    std::fs::write(&wrapper, content).ok()?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&wrapper, std::fs::Permissions::from_mode(0o755)).ok()?;
    }
    Some(wrapper)
}

/// 把 live exe 指向指定已装版本（优先硬链接，同卷回退复制），成功后更新链接记录。
///
/// Windows 上 live 正在运行时无法删除/替换：返回 false，调用方保留旧 live 并在后续
/// 刷新/状态查询中重试（见 [`sync_live_exe`]）。
fn link_live_to(
    live: &Path,
    record_path: &Path,
    version_dir: &Path,
    marker_rel: &str,
    version: &str,
) -> bool {
    let target = version_dir.join(marker_rel);
    if !target.is_file() {
        return false;
    }
    if let Some(parent) = live.parent() {
        if std::fs::create_dir_all(parent).is_err() {
            return false;
        }
    }
    if std::fs::remove_file(live).is_err() && live.exists() {
        tracing::debug!(
            live = %live.display(),
            "opencode: live exe is in use; version switch will be retried"
        );
        return false;
    }
    if !link_or_copy(&target, live) {
        return false;
    }
    write_live_record(record_path, version, live)
}

/// live exe 与 selected 的对齐结果。
///
/// 调用方据此决定是否刷新托管 bins：只有真正重新链接（`Linked`）才需要重写
/// shim / wrapper；`Deferred` 表示运行中的 live 无法替换，等后续重试。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LiveSyncOutcome {
    /// live 已与 selected 一致，无需动作。
    Unchanged,
    /// 本次重新链接成功。
    Linked,
    /// 需要切换但 live 被占用或链接失败，等待重试。
    Deferred,
}

/// 让 live exe 与 selected 版本对齐，同时保护「上游 `/update` 刚写入的 live」。
///
/// - live 缺失 → 链接 selected；
/// - 记录指纹与 live 一致但版本与 selected 不同 → 用户切换了版本，尝试重新链接
///   （运行中的 live 无法替换时返回 `Deferred`，后续重试）；
/// - 记录指纹与 live 不一致 → 上游 `/update` 改写过 live，保留交给对账导入。
fn sync_live_exe(
    live: &Path,
    record_path: &Path,
    version_dir: &Path,
    marker_rel: &str,
    version: &str,
) -> LiveSyncOutcome {
    if !live.is_file() {
        return if link_live_to(live, record_path, version_dir, marker_rel, version) {
            LiveSyncOutcome::Linked
        } else {
            LiveSyncOutcome::Deferred
        };
    }
    let Some(record) = read_live_record(record_path) else {
        // 旧安装/首次升级：先读 live 版本。与 selected 不同时可能是上游 /update
        // 在应用关闭期间写入的新版本——保留给对账导入，不能在这里写记录把它吞掉。
        let Some(live_version) = read_live_exe_version(live) else {
            return LiveSyncOutcome::Deferred;
        };
        if live_version != version {
            return LiveSyncOutcome::Unchanged;
        }
        return if write_live_record(record_path, &live_version, live) {
            LiveSyncOutcome::Unchanged
        } else {
            LiveSyncOutcome::Deferred
        };
    };
    if live_fingerprint(live) != Some((record.len, record.mtime_ms)) {
        return LiveSyncOutcome::Unchanged;
    }
    if record.version == version {
        return LiveSyncOutcome::Unchanged;
    }
    if link_live_to(live, record_path, version_dir, marker_rel, version) {
        LiveSyncOutcome::Linked
    } else {
        LiveSyncOutcome::Deferred
    }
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

/// 托管 OpenCode 的环境注入：只在宿主托管版本生效时调用。
///
/// 两件事必须分开：
/// - **使用托管版本**由来源解析决定（调用方只在 `EffectiveSource::Host` 时进入本函数）；
/// - **会话数据库隔离**只由 `isolated_session_db` 决定。
///
/// - `OPENCODE_DB`：仅在开启独立会话库时注入，隔离会话数据库；
///   关闭时沿用用户电脑上 OpenCode（命令行 / 官方桌面版）的会话库，实现会话同步。
///   注：`OPENCODE_DB` 属「可被用户值覆盖」的变量（见 `managed_bins::user_value_blocks_injection`），
///   用户已在环境里显式设置时以用户值为准——此时即使本开关开启也不是本应用的库。
///   1.x/2.x 按**包线**分目录（预发布版本 major 恒为 0）。
/// - `OPENCODE_DISABLE_AUTOUPDATE`：不注入，保留上游后台更新检查/通知；
///   2.x 手动 `/update` 经 live exe + 对账导入处理。
/// - v2 额外且**恒注入**（与数据隔离无关）：`OPENCODE_TEST_HOME` 指向 update-home，
///   让官方 `/update` curl 安装法识别为托管 live 路径；`XDG_CONFIG_HOME` 显式固定到
///   真实用户配置目录，保证配置与认证不随 home 重定向漂移；`XDG_CACHE_HOME`
///   与 update-home 同卷以避免 RetainedImage 跨卷硬链接失败。
///   另外，找到 Git Bash 时还会注入 `OPENCODE_GIT_BASH_PATH`（缺失则不注入）。
///   开启独立会话库时**额外**隔离 `XDG_DATA_HOME` / `XDG_STATE_HOME`
///   （会话数据与 service 发现），关闭时沿用用户值。
fn managed_terminal_env(
    managed_dir: &Path,
    line: &spec::HarnessSpec,
    isolated_session_db: bool,
    git_bash_wrapper: Option<&Path>,
) -> Vec<(OsString, OsString)> {
    let line_dir = if is_v2_line(line) { "v2" } else { "v1" };
    let managed = managed_dir.join(line_dir);
    // 不注入 OPENCODE_DISABLE_AUTOUPDATE：保留上游后台更新检查/通知；
    // 2.x 的 /update 经 live exe + 对账导入处理。
    let mut env = Vec::new();
    if isolated_session_db {
        let db = managed.join("opencode.db");
        env.push((OsString::from("OPENCODE_DB"), db.into_os_string()));
    }
    if is_v2_line(line) {
        if isolated_session_db {
            // 2.x 默认连接后台 service（桌面版也共用同一个 service.json 发现）。
            // 隔离 XDG state/data，确保托管 CLI 启动自己的 service，不接管桌面版服务。
            env.push((OsString::from("XDG_DATA_HOME"), managed.join("data").into_os_string()));
            env.push((OsString::from("XDG_STATE_HOME"), managed.join("state").into_os_string()));
        }
        // /update curl 安装法：OPENCODE_TEST_HOME 让 Global.home 指向 update-home，
        // 安装脚本写入 $HOME/.opencode/bin/opencode.exe，即 live exe。
        // home 被重定向后不能再依赖默认配置目录：显式把 XDG_CONFIG_HOME 固定到真实
        // 用户配置目录，保证用户的 opencode 配置/认证仍然可用。
        env.push((
            OsString::from("OPENCODE_TEST_HOME"),
            update_home_dir(managed_dir).into_os_string(),
        ));
        let real_home =
            std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")).or_else(|| {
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

/// 读取待删清单（换行分隔）。
fn read_pending_remove(path: &Path) -> Vec<String> {
    std::fs::read_to_string(path)
        .map(|raw| {
            raw.lines().map(str::trim).filter(|line| !line.is_empty()).map(str::to_string).collect()
        })
        .unwrap_or_default()
}

/// 把「被 /update 替换的旧版本」记入待删清单（幂等）。
fn schedule_remove_version(pending_remove: &Path, version: &str) {
    let mut versions = read_pending_remove(pending_remove);
    if versions.iter().any(|line| line == version) {
        return;
    }
    versions.push(version.to_string());
    if let Some(parent) = pending_remove.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Err(e) = std::fs::write(pending_remove, versions.join("\n") + "\n") {
        tracing::warn!(error = %e, "opencode: failed to persist pending version removal");
    }
}

/// 重试删除待删清单里的旧版本；`keep_version` / 当前 selected 不会被本函数删除。
///
/// 删除失败（旧 exe 仍被运行中的 TUI 占用）时保留条目，下次状态查询再试——
/// Windows 上运行中的 exe 无法删除，一次失败后不能就此永久残留版本目录。
fn retry_pending_removals(harness_root: &Path, pending_remove: &Path, keep_version: &str) {
    retry_pending_removals_with(harness_root, pending_remove, keep_version, |path| {
        std::fs::remove_dir_all(path)
    });
}

/// 同 [`retry_pending_removals`]，删除动作可注入（单测无需真实文件占用）。
fn retry_pending_removals_with(
    harness_root: &Path,
    pending_remove: &Path,
    keep_version: &str,
    remove: impl Fn(&Path) -> std::io::Result<()>,
) {
    let pending = read_pending_remove(pending_remove);
    if pending.is_empty() {
        return;
    }
    let selected = hv::read_selected_for(&spec::OPENCODE, harness_root).ok().flatten();
    let mut remaining = Vec::new();
    for version in pending {
        if version == keep_version || selected.as_deref() == Some(version.as_str()) {
            continue;
        }
        let dir = hv::installed_dir(harness_root).join(&version);
        if !dir.is_dir() {
            continue;
        }
        match remove(&dir) {
            Ok(()) => {
                tracing::info!(version, "opencode: removed replaced version after /update");
            },
            Err(e) => {
                tracing::info!(
                    version,
                    error = %e,
                    "opencode: replaced version is still in use; will retry"
                );
                remaining.push(version);
            },
        }
    }
    if remaining.is_empty() {
        let _ = std::fs::remove_file(pending_remove);
        return;
    }
    if let Err(e) = std::fs::write(pending_remove, remaining.join("\n") + "\n") {
        tracing::warn!(error = %e, "opencode: failed to update pending version removal list");
    }
}

/// 检测 live exe 是否被官方 `/update` 覆盖：live 指纹与链接记录不一致时导入为
/// 托管已装版本、更新 selected、登记删除旧版本，并返回新版本号。
///
/// 指纹与记录一致时直接返回 None：既避免每次状态查询都启动 exe 取版本，也保证
/// 用户在设置里切换版本后不会被对账逻辑反转（切换动作由 `refresh_managed_bins`
/// / `align_live_to_selected` 负责把 live 重新对齐到 selected）。
/// 只处理 v2（有 live home）；1.x 无 /update curl 路径。
fn reconcile_live_version(
    harness_root: &Path,
    live: &Path,
    record_path: &Path,
    pending_remove: &Path,
) -> Result<Option<String>, AppError> {
    reconcile_live_version_with(
        harness_root,
        live,
        record_path,
        pending_remove,
        read_live_exe_version,
    )
}

/// 同 [`reconcile_live_version`]，版本读取可注入（单测无需真实可执行文件）。
fn reconcile_live_version_with(
    harness_root: &Path,
    live: &Path,
    record_path: &Path,
    pending_remove: &Path,
    read_version: impl Fn(&Path) -> Option<String>,
) -> Result<Option<String>, AppError> {
    let selected = match hv::read_selected_for(&spec::OPENCODE, harness_root)? {
        Some(v) => v,
        None => return Ok(None),
    };
    let line = spec_for_version(harness_root, &selected);
    if !is_v2_line(line) || !live.is_file() {
        return Ok(None);
    }
    let record = read_live_record(record_path);
    if let (Some(record), Some(fingerprint)) = (record.as_ref(), live_fingerprint(live)) {
        if (record.len, record.mtime_ms) == fingerprint {
            return Ok(None);
        }
    }
    let Some(live_ver) = read_version(live) else {
        return Ok(None);
    };
    if record.as_ref().is_some_and(|r| r.version == live_ver) {
        // 内容变了但版本没变（如上游原地重装）：只刷新指纹。
        write_live_record(record_path, &live_ver, live);
        return Ok(None);
    }
    // 同一 v2 live 路径上的预发布（major 0）无法按版本号反推包线，按 v2 处理。
    let live_line = if live_ver.starts_with("0.0.0-") {
        &spec::OPENCODE_V2
    } else {
        spec_for_version(harness_root, &live_ver)
    };
    if !is_v2_line(live_line) {
        tracing::warn!(
            %live_ver,
            %selected,
            "opencode: live exe version is not a v2 line; ignoring"
        );
        return Ok(None);
    }
    tracing::info!(from = %selected, to = %live_ver, "opencode: detected live /update; importing");

    let installed_dir = hv::installed_dir(harness_root).join(&live_ver);
    let marker_path = installed_dir.join(line.marker_rel);
    if let Some(parent) = marker_path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| AppError::Io(format!("create imported version dir: {e}")))?;
    }
    // 同卷硬链接：避免复制 ~279MB；跨卷时 link_or_copy 自动回退复制。
    if !link_or_copy(live, &marker_path) {
        return Err(AppError::Io(format!(
            "import live exe into installed failed: {}",
            marker_path.display()
        )));
    }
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
    // live 现在与 installed 同 inode；记录指纹即可，无需再删/链 live。
    write_live_record(record_path, &live_ver, live);
    // 用户确认：自动删除旧版本；失败（旧 exe 仍被占用）时留给后续重试。
    schedule_remove_version(pending_remove, &selected);
    retry_pending_removals(harness_root, pending_remove, &live_ver);

    Ok(Some(live_ver))
}

/// 把 live exe 对齐到 selected（用户切换版本后立即尝试；运行中占用时等下次重试）。
fn align_live_to_selected(harness_root: &Path, live: &Path, record_path: &Path) -> LiveSyncOutcome {
    let Some(selected) = hv::read_selected_for(&spec::OPENCODE, harness_root).ok().flatten() else {
        return LiveSyncOutcome::Unchanged;
    };
    let line = spec_for_version(harness_root, &selected);
    if !is_v2_line(line) || !hv::is_version_installed_for(&spec::OPENCODE, harness_root, &selected)
    {
        return LiveSyncOutcome::Unchanged;
    }
    let version_dir = hv::installed_dir(harness_root).join(&selected);
    sync_live_exe(live, record_path, &version_dir, line.marker_rel, &selected)
}

/// 按当前「版本来源 + 已装版本」刷新终端 PATH 与数据隔离注入。
///
/// 两条语义独立：
/// - **使用哪个版本**：解析为宿主托管且该版本完整安装 → 注入 bin 目录；
///   宿主托管但没有可用版本 / 解析为系统安装 → 不注入，终端回落到系统环境。
/// - **会话数据库**：只由 `opencode_isolated_session_db` 决定默认用哪一份库
///   （开=本应用独立库；用户已在环境里显式设置 `OPENCODE_DB` 时仍以用户值为准）。
///
/// 在启动与每次版本变更/来源切换后调用（新会话生效）。
pub fn refresh_managed_bins(state: &ServerState) {
    refresh_managed_bins_for_paths(state.storage.paths());
}

/// Async-handler entry point: moves config IO, shim writes and the system
/// probe onto a blocking thread. Startup keeps the synchronous entry point.
async fn refresh_managed_bins_async(state: &ServerState) {
    let paths = state.storage.paths().clone();
    if let Err(err) = run_blocking(move || -> Result<(), AppError> {
        refresh_managed_bins_for_paths(&paths);
        Ok(())
    })
    .await
    {
        tracing::warn!(error = %err, "opencode: refresh_managed_bins join failed");
    }
}

fn refresh_managed_bins_for_paths(paths: &adl_kernel::storage::StoragePaths) {
    let harness_root = paths.harness_versions_dir(HARNESS_KEY);
    let managed_dir = paths.harness_managed_dir(HARNESS_KEY);
    let live = paths.harness_live_exe(HARNESS_KEY);
    let live_record = paths.harness_live_record(HARNESS_KEY);
    let data_dir = &paths.root;
    let config = adl_download_source::load(data_dir);
    let isolated_session_db =
        config.as_ref().map(|c| c.opencode_isolated_session_db).unwrap_or(false);
    let mode = config
        .as_ref()
        .map(|c| c.opencode_version_source)
        .unwrap_or(adl_download_source::VersionSourceMode::Auto);
    let proxy_env = config.as_ref().map(adl_download_source::child_proxy_env).unwrap_or_default();
    let selected = hv::read_selected_for(&spec::OPENCODE, &harness_root).ok().flatten();
    let line = selected.as_deref().map(|version| spec_for_version(&harness_root, version));
    let installed = selected
        .as_deref()
        .is_some_and(|v| hv::is_version_installed_for(&spec::OPENCODE, &harness_root, v));
    let has_system = hv::detect_system_bin(&spec::OPENCODE).is_some();
    let effective = hv::resolve_effective_source(mode, false, installed, has_system);
    let active = match (&effective, selected.as_deref(), line) {
        (hv::EffectiveSource::Host, Some(version), Some(line)) => Some((version, line)),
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
            let shim_dir = managed_dir.join("shim");
            if std::fs::create_dir_all(&shim_dir).is_ok() {
                // 方案 A：live exe 位于 update-home/.opencode/bin，官方 /update 覆盖它。
                // 切换版本时把 live 重新指到 selected；运行中的 live 占用会失败并等重试。
                let version_dir = hv::installed_dir(&harness_root).join(version);
                let outcome =
                    sync_live_exe(&live, &live_record, &version_dir, line.marker_rel, version);
                if outcome == LiveSyncOutcome::Deferred {
                    tracing::warn!(
                        version,
                        "opencode: live exe sync deferred (missing, unreadable or not replaceable); will be retried"
                    );
                }
                // Git Bash 包装器：updater 通过 OPENCODE_GIT_BASH_PATH 调用它，
                // 包装器设置 HOME=update-home 与代理，使官方安装脚本写入 live 路径。
                if let Some(real_bash) = resolve_git_bash(data_dir) {
                    git_bash_wrapper = write_git_bash_wrapper(
                        &shim_dir,
                        &update_home_dir(&managed_dir),
                        &real_bash,
                        &proxy_env,
                    );
                } else {
                    tracing::debug!(
                        "opencode: no git bash found; /update curl flow may be unavailable"
                    );
                }
                let written = write_shims(&shim_dir, &live);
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
                &managed_dir,
                line,
                isolated_session_db,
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
    // WSL 终端：仅当宿主托管实际生效时登记启动脚本覆盖 PATH；未生效清空，保持 WSL 自有解析。
    let wsl_launch_script = active.and_then(|(version, line)| {
        let target_exe = if is_v2_line(line) {
            live.clone()
        } else {
            harness_root.join("installed").join(version).join(line.marker_rel)
        };
        write_wsl_shell_init(&managed_dir, &target_exe, &env, is_v2_line(line))
    });
    adl_pty::managed_bins::set_wsl_launch_script(wsl_launch_script);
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

/// `POST /opencode/get-version-status` body `{ localOnly? }`
///
/// `localOnly=true` 只返回本地「当前选中 + 已安装」（不查 registry），供设置卡
/// 首帧快速刷新；随后前端仍会发一次完整请求补齐远端通道读数。
pub async fn get_version_status(
    State(state): State<ServerState>,
    body: axum::body::Bytes,
) -> impl IntoResponse {
    #[derive(Deserialize, Default)]
    #[serde(rename_all = "camelCase")]
    struct Input {
        #[serde(default)]
        local_only: bool,
    }
    let input: Input = ipc::json_body(body).await.unwrap_or_default();
    // 方案 A：官方 /update 会覆盖 live exe。先对账（含旧版本删除重试），
    // 再把 live 对齐到 selected（切换版本时 live 可能被运行中的 TUI 占用，失败留待重试）。
    let harness_root = root(&state);
    let live = live_paths(&state);
    let data_dir = state.storage.paths().root.clone();
    let reconcile_root = harness_root.clone();
    let changed = {
        let _guard = state.opencode_version_lock.lock().await;
        tokio::task::spawn_blocking(move || {
            let changed = reconcile_live_version(
                &reconcile_root,
                &live.live,
                &live.record,
                &live.pending_remove,
            )?;
            if let Some(selected) =
                hv::read_selected_for(&spec::OPENCODE, &reconcile_root).ok().flatten()
            {
                retry_pending_removals(&reconcile_root, &live.pending_remove, &selected);
            }
            let aligned = align_live_to_selected(&reconcile_root, &live.live, &live.record);
            Ok::<_, AppError>((changed, aligned))
        })
        .await
        .ok()
        .and_then(|r| r.ok())
    };
    // 只有真正导入新版本或重新链接 live 才刷新托管 bins；稳态查询（Unchanged）
    // 不再重复 spawn `where`/`--version` 并重写 shim。
    if changed
        .is_some_and(|(imported, aligned)| imported.is_some() || aligned == LiveSyncOutcome::Linked)
    {
        refresh_managed_bins_async(&state).await;
    }
    if input.local_only {
        let result = hv::local_version_status_for(&spec::OPENCODE, &harness_root)
            .map(|v| serde_json::json!(v));
        return ipc::to_response(result);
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
    refresh_managed_bins_async(&state).await;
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
    refresh_managed_bins_async(&state).await;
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
    let _guard = state.opencode_version_lock.lock().await;
    let result = hv::revert_for(
        spec_for_version(&root(&state), &input.version),
        &root(&state),
        &input.version,
    )
    .await
    .map(|v| serde_json::json!(v));
    drop(_guard);
    refresh_managed_bins_async(&state).await;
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
    refresh_managed_bins_async(&state).await;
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
    refresh_managed_bins_async(&state).await;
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
    let result = source_status_inner(&state).await;
    ipc::to_response(result)
}

async fn source_status_inner(state: &ServerState) -> Result<serde_json::Value, AppError> {
    let data_dir = state.storage.paths().root.clone();
    let harness_root = root(state);
    run_blocking(move || -> Result<serde_json::Value, AppError> {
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
            "isolatedSessionDb": config.opencode_isolated_session_db,
        }))
    })
    .await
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
    let data_dir = state.storage.paths().root.clone();
    let mode = input.mode;
    let result = run_blocking(move || -> Result<(), AppError> {
        let mut config = adl_download_source::load(&data_dir)?;
        config.opencode_version_source = mode;
        adl_download_source::save(&data_dir, &config)
    })
    .await;
    refresh_managed_bins_async(&state).await;
    ipc::to_response(result.map(|()| serde_json::json!(true)))
}

/// `POST /opencode/isolated-session-db` body `{ enabled }`
pub async fn save_isolated_session_db(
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
    let data_dir = state.storage.paths().root.clone();
    let enabled = input.enabled;
    let result = run_blocking(move || -> Result<(), AppError> {
        let mut config = adl_download_source::load(&data_dir)?;
        config.opencode_isolated_session_db = enabled;
        adl_download_source::save(&data_dir, &config)
    })
    .await;
    refresh_managed_bins_async(&state).await;
    ipc::to_response(result.map(|()| serde_json::json!(true)))
}

#[cfg(test)]
mod tests {
    use super::*;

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

    fn installed_marker(root: &Path, version: &str) -> PathBuf {
        root.join("installed").join(version).join(opencode_bin_marker())
    }

    /// 写入一个「已完整安装」的 v2 版本，并把 selected 指到它。
    fn write_installed(root: &Path, version: &str, content: &str) {
        let marker = installed_marker(root, version);
        std::fs::create_dir_all(marker.parent().expect("marker parent")).expect("version dir");
        std::fs::write(&marker, content).expect("write marker");
        std::fs::write(
            root.join("installed").join(version).join(".adl-package"),
            "@opencode/cli\n",
        )
        .expect("write package line");
        std::fs::write(root.join("selected.txt"), format!("{version}\n")).expect("write selected");
    }

    /// `(live exe, 链接记录, 待删清单)`：与 kernel 存储路径布局一致。
    fn managed_paths(root: &Path) -> (PathBuf, PathBuf, PathBuf) {
        let managed = root.join("managed");
        let live = managed
            .join("update-home")
            .join(".opencode")
            .join("bin")
            .join(opencode_bin_marker().trim_start_matches("bin/"));
        (live, managed.join("live-link.json"), managed.join("pending-remove.txt"))
    }

    #[test]
    fn opencode_shims_force_standalone_with_relative_targets() {
        let marker = opencode_bin_marker();
        let root = temp_root("shim-target");
        let shim_dir = root.join("managed").join("shim");
        let live = root
            .join("managed")
            .join("update-home")
            .join(".opencode")
            .join("bin")
            .join(marker.trim_start_matches("bin/"));
        // shim 在 managed/shim，live exe 在 managed/update-home/.opencode/bin/。
        let target = live_shim_target(&shim_dir, &live);
        assert_eq!(
            target,
            format!("../update-home/.opencode/bin/{}", marker.trim_start_matches("bin/"))
        );
        assert_eq!(
            opencode_shim_cmd(&shim_dir, &live),
            format!("@echo off\r\n\"%~dp0{}\" --standalone %*\r\n", target.replace('/', "\\"))
        );
        assert_eq!(
            opencode_shim_sh(&shim_dir, &live),
            format!("#!/bin/sh\nexec \"$(dirname \"$0\")/{target}\" --standalone \"$@\"\n")
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn write_shims_persists_both_entry_points_on_windows() {
        let root = temp_root("shims");
        let shim_dir = root.join("managed").join("shim");
        let live = root
            .join("managed")
            .join("update-home")
            .join(".opencode")
            .join("bin")
            .join(opencode_bin_marker().trim_start_matches("bin/"));
        std::fs::create_dir_all(&shim_dir).expect("shim dir");
        assert!(write_shims(&shim_dir, &live));
        assert!(shim_dir.join("opencode").is_file());
        #[cfg(windows)]
        {
            assert!(shim_dir.join("opencode.cmd").is_file());
            assert_eq!(
                std::fs::read_to_string(shim_dir.join("opencode.cmd")).expect("cmd shim"),
                opencode_shim_cmd(&shim_dir, &live)
            );
        }
        assert_eq!(
            std::fs::read_to_string(shim_dir.join("opencode")).expect("sh shim"),
            opencode_shim_sh(&shim_dir, &live)
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn wsl_shell_init_writes_hosted_wrapper_env_and_bash_rc() {
        let root = temp_root("wsl-shim");
        let managed = root.join("managed");
        let target = managed
            .join("update-home")
            .join(".opencode")
            .join("bin")
            .join(opencode_bin_marker().trim_start_matches("bin/"));
        let env = vec![
            (OsString::from("OPENCODE_DB"), OsString::from(r"D:\data\v2\opencode.db")),
            (OsString::from("XDG_DATA_HOME"), OsString::from(r"D:\data\v2\data")),
        ];
        let launcher = write_wsl_shell_init(&managed, &target, &env, true).expect("wsl init");
        assert_eq!(launcher, managed.join("wsl-shim").join("adlo-wsl-launch.sh"));
        let launcher_text = std::fs::read_to_string(&launcher).expect("wsl launcher");
        assert!(launcher_text.contains("--init-file \"$rc\" -i"));
        assert!(launcher_text.contains("exec \"$shell\" -l"));
        assert!(launcher_text.contains("adlo-bash.rc"));
        let script = std::fs::read_to_string(managed.join("wsl-shim").join("opencode"))
            .expect("wsl wrapper script");
        assert!(script.contains("#!/bin/sh\n"));
        assert!(script.contains(
            "if [ -z \"${OPENCODE_DB:-}\" ]; then export OPENCODE_DB='D:\\data\\v2\\opencode.db'; fi\n"
        ));
        assert!(script.contains("export XDG_DATA_HOME='D:\\data\\v2\\data'\n"));
        assert!(script.contains("export WSLENV=\"$_adl_wsl_env\"\n"));
        assert!(script.contains("_adl_wsl_env='OPENCODE_DB:XDG_DATA_HOME'"));
        assert!(script.contains(" --standalone \"$@\""));
        assert!(script.contains("update-home/.opencode/bin/"));
        assert!(!script.contains("\nexport OPENCODE_DB="));
        assert!(script.contains("exec \"$_adl_candidate\" \"$@\""));
        assert!(script.contains("printf '\\177ELF'"));
        assert!(
            script.find("_adl_shim_dir=").expect("native probe")
                < script.find("if [ -z \"${OPENCODE_DB:-}\" ]").expect("env export"),
            "native Linux opencode probe must run before managed Windows env exports"
        );
        let rc = managed.join("wsl-shim").join("adlo-bash.rc");
        let rc_text = std::fs::read_to_string(&rc).expect("rc");
        assert!(rc_text.contains(". /etc/profile"));
        assert!(rc_text.contains(". \"$HOME/.profile\""));
        assert!(rc_text.contains("PATH=\"${_adl_wsl_shim}:${PATH}\""));
        assert!(rc_text.contains("export PATH"));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn git_bash_wrapper_embeds_proxy_env_in_both_cases() {
        let root = temp_root("wrapper-proxy");
        let shim_dir = root.join("managed").join("shim");
        std::fs::create_dir_all(&shim_dir).expect("shim dir");
        let update_home = root.join("managed").join("update-home");
        let bash = root.join("bash.exe");
        std::fs::write(&bash, b"fake").expect("fake bash");
        let proxy = vec![
            ("HTTPS_PROXY".to_string(), "http://127.0.0.1:7890".to_string()),
            ("NO_PROXY".to_string(), String::new()),
        ];
        let wrapper = write_git_bash_wrapper(&shim_dir, &update_home, &bash, &proxy)
            .expect("wrapper written");
        let content = std::fs::read_to_string(&wrapper).expect("wrapper");
        assert!(content.contains("HOME="));
        assert!(content.contains("HTTPS_PROXY=http://127.0.0.1:7890"));
        assert!(content.contains("https_proxy=http://127.0.0.1:7890"));
        assert!(content.contains("NO_PROXY="));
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
    fn refresh_managed_bins_injects_version_without_isolating_session_db() {
        let state = crate::test_util::test_server_state();
        let paths = state.storage.paths();
        let harness_root = paths.harness_versions_dir(HARNESS_KEY);
        // 造一个 v1 包线的「完整安装 + 已选中」托管版本。
        let version_dir = harness_root.join("installed").join("1.0.0");
        let marker = version_dir.join(opencode_bin_marker());
        std::fs::create_dir_all(marker.parent().expect("marker parent")).expect("version dir");
        std::fs::write(&marker, b"stub").expect("write bin marker");
        std::fs::write(version_dir.join(".adl-package"), "opencode-ai\n").expect("write package");
        std::fs::write(harness_root.join("selected.txt"), "1.0.0\n").expect("write selected");
        // 来源钉死宿主托管；会话库隔离保持默认（关）。
        let mut config = adl_download_source::load(&paths.root).unwrap_or_default();
        config.opencode_version_source = adl_download_source::VersionSourceMode::Host;
        assert!(!config.opencode_isolated_session_db, "默认应为不隔离会话库");
        adl_download_source::save(&paths.root, &config).expect("save config");

        refresh_managed_bins(&state);
        let managed = adl_pty::managed_bins::managed_state();
        assert!(!managed.dirs.is_empty(), "宿主托管版本生效时必须注入 bin 目录");
        assert!(
            adl_pty::managed_bins::wsl_launch_script().is_some(),
            "宿主托管版本生效时必须登记 WSL 启动脚本"
        );
        assert!(
            !managed.env.iter().any(|(k, _)| k.to_string_lossy() == "OPENCODE_DB"),
            "共用会话库时不得注入 OPENCODE_DB"
        );

        // 打开独立会话库：同一来源/版本下必须改为注入 OPENCODE_DB。
        config.opencode_isolated_session_db = true;
        adl_download_source::save(&paths.root, &config).expect("save config");
        refresh_managed_bins(&state);
        let managed = adl_pty::managed_bins::managed_state();
        assert!(
            managed.env.iter().any(|(k, _)| k.to_string_lossy() == "OPENCODE_DB"),
            "独立会话库必须注入 OPENCODE_DB"
        );
        assert!(
            !managed.env.iter().any(|(k, _)| k.to_string_lossy() == "OPENCODE_DISABLE_AUTOUPDATE"),
            "宿主托管环境不得注入 OPENCODE_DISABLE_AUTOUPDATE"
        );

        // 切到 v2 包线：仍不注入 OPENCODE_DISABLE_AUTOUPDATE，保留 live-home env。
        let v2_dir = harness_root.join("installed").join("2.0.0");
        let v2_marker = v2_dir.join(opencode_bin_marker());
        std::fs::create_dir_all(v2_marker.parent().expect("v2 marker parent")).expect("v2 dir");
        std::fs::write(&v2_marker, b"stub-v2").expect("write v2 bin marker");
        std::fs::write(v2_dir.join(".adl-package"), "@opencode/cli\n").expect("write v2 package");
        std::fs::write(harness_root.join("selected.txt"), "2.0.0\n").expect("write v2 selected");
        refresh_managed_bins(&state);
        let managed = adl_pty::managed_bins::managed_state();
        assert!(
            !managed.env.iter().any(|(k, _)| k.to_string_lossy() == "OPENCODE_DISABLE_AUTOUPDATE"),
            "v2 must allow upstream update checks"
        );
        assert!(
            managed.env.iter().any(|(k, _)| k.to_string_lossy() == "OPENCODE_TEST_HOME"),
            "v2 must keep live-home env for /update reconciliation"
        );
        assert!(adl_pty::managed_bins::wsl_launch_script().is_some());
        // 托管不可用（选中版本未安装）时清空 WSL 启动脚本登记，保持 WSL 自有 PATH 解析。
        std::fs::write(harness_root.join("selected.txt"), "9.9.9\n")
            .expect("write missing selected");
        refresh_managed_bins(&state);
        assert!(
            adl_pty::managed_bins::wsl_launch_script().is_none(),
            "托管版本不可用时不得覆盖 WSL PATH"
        );
        adl_pty::managed_bins::set_wsl_launch_script(None);
        adl_pty::managed_bins::set_managed_state(Vec::new(), Vec::new());
    }

    #[tokio::test]
    async fn source_status_exposes_isolated_session_db() {
        let state = crate::test_util::test_server_state();
        let response = get_source_status(axum::extract::State(state.clone())).await.into_response();
        let bytes = axum::body::to_bytes(response.into_body(), 1 << 20).await.expect("body");
        let value: serde_json::Value = serde_json::from_slice(&bytes).expect("json");
        assert_eq!(value["data"]["isolatedSessionDb"], serde_json::json!(false));

        let root = state.storage.paths().root.clone();
        let mut config = adl_download_source::load(&root).unwrap_or_default();
        config.opencode_isolated_session_db = true;
        adl_download_source::save(&root, &config).expect("save config");
        let response = get_source_status(axum::extract::State(state)).await.into_response();
        let bytes = axum::body::to_bytes(response.into_body(), 1 << 20).await.expect("body");
        let value: serde_json::Value = serde_json::from_slice(&bytes).expect("json");
        assert_eq!(value["data"]["isolatedSessionDb"], serde_json::json!(true));
    }

    #[test]
    fn managed_env_switches_session_db_isolation_by_flag() {
        let managed_dir = Path::new("data/harnesses/opencode/managed");
        let v1_db = managed_dir.join("v1").join("opencode.db");

        // 1.x + 独立会话库：只注入 OPENCODE_DB，不再注入 OPENCODE_DISABLE_AUTOUPDATE。
        let env = managed_terminal_env(managed_dir, &spec::OPENCODE, true, None);
        assert_eq!(env.len(), 1);
        let db = env.iter().find(|(k, _)| k == "OPENCODE_DB").expect("OPENCODE_DB");
        assert_eq!(Path::new(&db.1), v1_db);
        assert!(!env.iter().any(|(k, _)| k == "OPENCODE_DISABLE_AUTOUPDATE"));

        // 1.x + 共用系统会话库：不再注入 OPENCODE_DB，也不注入自动更新开关。
        let shared = managed_terminal_env(managed_dir, &spec::OPENCODE, false, None);
        assert!(shared.is_empty());

        // 2.x + 独立会话库：XDG 数据/状态同隔离，并注入 live home / 同卷 cache / git bash；
        // 不注入 OPENCODE_DISABLE_AUTOUPDATE，让上游后台检查能通知更新。
        let wrapper = Path::new("data/harnesses/opencode/managed/shim/opencode-git-bash.cmd");
        let v2 = managed_terminal_env(managed_dir, &spec::OPENCODE_V2, true, Some(wrapper));
        let keys: Vec<String> = v2.iter().map(|(k, _)| k.to_string_lossy().into_owned()).collect();
        for key in [
            "OPENCODE_DB",
            "XDG_DATA_HOME",
            "XDG_STATE_HOME",
            "OPENCODE_TEST_HOME",
            "XDG_CONFIG_HOME",
            "XDG_CACHE_HOME",
            "OPENCODE_GIT_BASH_PATH",
        ] {
            assert!(keys.iter().any(|k| k == key), "missing {key}: {keys:?}");
        }
        assert!(
            !keys.iter().any(|k| k == "OPENCODE_DISABLE_AUTOUPDATE"),
            "v2 must keep background update checks enabled: {keys:?}"
        );
        let lookup =
            |k: &str| v2.iter().find(|(key, _)| key == k).map(|(_, v)| Path::new(v).to_path_buf());
        assert_eq!(lookup("OPENCODE_DB"), Some(managed_dir.join("v2").join("opencode.db")));
        assert_eq!(lookup("XDG_DATA_HOME"), Some(managed_dir.join("v2").join("data")));
        assert_eq!(lookup("XDG_STATE_HOME"), Some(managed_dir.join("v2").join("state")));
        assert_eq!(lookup("OPENCODE_TEST_HOME"), Some(managed_dir.join("update-home")));
        assert_eq!(lookup("XDG_CACHE_HOME"), Some(managed_dir.join("v2").join("cache")));
        assert_eq!(lookup("OPENCODE_GIT_BASH_PATH"), Some(wrapper.to_path_buf()));

        // 2.x + 共用系统会话库：只放弃会话数据/service 隔离（DB 与 XDG data/state），
        // /update 与缓存/配置相关变量仍保留，否则托管版本无法维护自身安装。
        let v2_shared = managed_terminal_env(managed_dir, &spec::OPENCODE_V2, false, Some(wrapper));
        let shared_keys: Vec<String> =
            v2_shared.iter().map(|(k, _)| k.to_string_lossy().into_owned()).collect();
        for key in ["OPENCODE_DB", "XDG_DATA_HOME", "XDG_STATE_HOME", "OPENCODE_DISABLE_AUTOUPDATE"]
        {
            assert!(!shared_keys.iter().any(|k| k == key), "unexpected {key}: {shared_keys:?}");
        }
        for key in
            ["OPENCODE_TEST_HOME", "XDG_CONFIG_HOME", "XDG_CACHE_HOME", "OPENCODE_GIT_BASH_PATH"]
        {
            assert!(shared_keys.iter().any(|k| k == key), "missing {key}: {shared_keys:?}");
        }
    }

    #[test]
    fn link_live_to_switches_target_and_updates_record() {
        let root = temp_root("link-live");
        write_installed(&root, "1.0.0", "v1");
        write_installed(&root, "2.0.0", "v2");
        let (live, record, _) = managed_paths(&root);
        let marker = opencode_bin_marker();
        assert!(link_live_to(
            &live,
            &record,
            &root.join("installed").join("1.0.0"),
            marker,
            "1.0.0"
        ));
        assert_eq!(std::fs::read(&live).expect("live"), b"v1");
        assert_eq!(read_live_record(&record).expect("record").version, "1.0.0");

        // 用户切换版本：记录指纹与 live 一致 → 允许重新指向 2.0.0。
        assert_eq!(
            sync_live_exe(&live, &record, &root.join("installed").join("2.0.0"), marker, "2.0.0"),
            LiveSyncOutcome::Linked
        );
        assert_eq!(std::fs::read(&live).expect("live"), b"v2");
        assert_eq!(read_live_record(&record).expect("record").version, "2.0.0");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn sync_live_exe_preserves_an_upstream_replacement() {
        let root = temp_root("sync-upstream");
        write_installed(&root, "1.0.0", "v1");
        write_installed(&root, "2.0.0", "v2");
        let (live, record, _) = managed_paths(&root);
        let marker = opencode_bin_marker();
        assert!(link_live_to(
            &live,
            &record,
            &root.join("installed").join("1.0.0"),
            marker,
            "1.0.0"
        ));
        // 上游 /update 用新文件替换 live（长度不同 → 指纹变化）。
        std::fs::remove_file(&live).expect("remove live");
        std::fs::write(&live, "upstream-new-version").expect("write live");
        // selected 仍是 2.0.0：同步必须保留上游写入的文件，交给对账导入。
        assert_eq!(
            sync_live_exe(&live, &record, &root.join("installed").join("2.0.0"), marker, "2.0.0"),
            LiveSyncOutcome::Unchanged
        );
        assert_eq!(std::fs::read(&live).expect("live"), b"upstream-new-version");
        assert_eq!(read_live_record(&record).expect("record").version, "1.0.0");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn reconcile_imports_upstream_update_and_removes_replaced_version() {
        let root = temp_root("reconcile-import");
        write_installed(&root, "2.4.2", "old");
        let (live, record, pending) = managed_paths(&root);
        let marker = opencode_bin_marker();
        assert!(link_live_to(
            &live,
            &record,
            &root.join("installed").join("2.4.2"),
            marker,
            "2.4.2"
        ));
        // 上游把 live 替换为 2.4.3。
        std::fs::remove_file(&live).expect("remove live");
        std::fs::write(&live, "new-exe-content").expect("write live");

        let changed = reconcile_live_version_with(&root, &live, &record, &pending, |_| {
            Some("2.4.3".to_string())
        })
        .expect("reconcile");
        assert_eq!(changed.as_deref(), Some("2.4.3"));
        assert_eq!(
            hv::read_selected_for(&spec::OPENCODE, &root).expect("selected").as_deref(),
            Some("2.4.3")
        );
        assert_eq!(
            std::fs::read(installed_marker(&root, "2.4.3")).expect("imported"),
            b"new-exe-content"
        );
        assert_eq!(read_live_record(&record).expect("record").version, "2.4.3");
        assert!(!root.join("installed").join("2.4.2").exists(), "old version should be removed");
        assert!(!pending.exists(), "pending list should be cleared");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn reconcile_does_not_revert_a_user_version_switch() {
        let root = temp_root("reconcile-no-revert");
        write_installed(&root, "2.4.2", "old");
        write_installed(&root, "2.4.3", "new");
        let (live, record, pending) = managed_paths(&root);
        let marker = opencode_bin_marker();
        assert!(link_live_to(
            &live,
            &record,
            &root.join("installed").join("2.4.3"),
            marker,
            "2.4.3"
        ));
        // 用户切到 2.4.2（selected 写入），此时 live 仍是 2.4.3。
        std::fs::write(root.join("selected.txt"), "2.4.2\n").expect("selected");

        let changed = reconcile_live_version_with(&root, &live, &record, &pending, |_| {
            Some("2.4.3".to_string())
        })
        .expect("reconcile");
        assert_eq!(changed, None);
        assert_eq!(
            hv::read_selected_for(&spec::OPENCODE, &root).expect("selected").as_deref(),
            Some("2.4.2")
        );
        assert!(root.join("installed").join("2.4.2").is_dir());

        // 对齐动作才把 live 切到用户选择（写 record 后对账不再反转）。
        assert_eq!(align_live_to_selected(&root, &live, &record), LiveSyncOutcome::Linked);
        assert_eq!(std::fs::read(&live).expect("live"), b"old");
        assert_eq!(read_live_record(&record).expect("record").version, "2.4.2");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn reconcile_accepts_v2_prerelease_live_version() {
        let root = temp_root("reconcile-prerelease");
        write_installed(&root, "2.4.3", "stable");
        let (live, record, pending) = managed_paths(&root);
        let marker = opencode_bin_marker();
        assert!(link_live_to(
            &live,
            &record,
            &root.join("installed").join("2.4.3"),
            marker,
            "2.4.3"
        ));
        std::fs::remove_file(&live).expect("remove live");
        std::fs::write(&live, "beta-exe").expect("write live");

        let changed = reconcile_live_version_with(&root, &live, &record, &pending, |_| {
            Some("0.0.0-beta-19507".to_string())
        })
        .expect("reconcile");
        assert_eq!(changed.as_deref(), Some("0.0.0-beta-19507"));
        assert_eq!(
            std::fs::read_to_string(
                root.join("installed").join("0.0.0-beta-19507").join(".adl-package")
            )
            .expect("package line")
            .trim(),
            "@opencode/cli"
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn pending_removal_is_retried_after_the_lock_is_released() {
        let root = temp_root("pending-remove");
        write_installed(&root, "2.4.2", "old");
        std::fs::write(root.join("selected.txt"), "2.4.3\n").expect("selected");
        let (_, _, pending) = managed_paths(&root);
        schedule_remove_version(&pending, "2.4.2");
        assert!(pending.is_file());

        let locked = std::cell::Cell::new(true);
        retry_pending_removals_with(&root, &pending, "2.4.3", |path| {
            if locked.get() {
                Err(std::io::Error::new(std::io::ErrorKind::PermissionDenied, "in use"))
            } else {
                std::fs::remove_dir_all(path)
            }
        });
        assert!(root.join("installed").join("2.4.2").is_dir(), "locked version must stay");
        assert!(pending.is_file(), "pending entry must remain for retry");

        locked.set(false);
        retry_pending_removals(&root, &pending, "2.4.3");
        assert!(!root.join("installed").join("2.4.2").exists());
        assert!(!pending.exists());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn pending_removal_keeps_the_selected_version() {
        let root = temp_root("pending-keep-selected");
        write_installed(&root, "2.4.2", "exe");
        std::fs::write(root.join("selected.txt"), "2.4.2\n").expect("selected");
        let (_, _, pending) = managed_paths(&root);
        schedule_remove_version(&pending, "2.4.2");

        retry_pending_removals_with(&root, &pending, "2.4.3", |path| std::fs::remove_dir_all(path));

        // selected 指向该版本时必须保留（用户刚选的版本不能被对账删掉），条目同时清掉。
        assert!(root.join("installed").join("2.4.2").is_dir());
        assert!(!pending.exists());
        let _ = std::fs::remove_dir_all(&root);
    }
}
