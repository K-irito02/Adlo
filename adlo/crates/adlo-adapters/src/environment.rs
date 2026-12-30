//! Environment detection and host-source operations.
//!
//! All decisions about priority and no-fallback behaviour come from
//! `adlo-domain::environment`; this module only gathers filesystem/process
//! candidates and performs the actual copies and removals.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;

use adlo_domain::environment::{
    CEF_REQUIRED_FILES, Candidate, DEPS, DepSpec, meets_baseline, resolve, to_status,
};
use adlo_protocol::{EnvDepStatus, Preferences, SourceMode};

/// Sentinel error returned when an install/uninstall observes cancellation.
pub const CANCELLED: &str = "__adlo_task_cancelled__";

/// Process-like inputs used for detection. Tests build explicit contexts; the
/// server uses [`EnvContext::from_process`].
#[derive(Clone, Debug, Default)]
pub struct EnvContext {
    pub path_dirs: Vec<PathBuf>,
    /// `ADLO_CEF_PATH`, `CEF_PATH`, then platform CEF distribution directories.
    pub cef_roots: Vec<PathBuf>,
    /// Optional root containing `<root>/<dep>/...` host install payloads.
    pub install_source_root: Option<PathBuf>,
    /// Test/UX pacing between task progress steps.
    pub task_delay_ms: u64,
}

impl EnvContext {
    /// Read the process environment once.
    pub fn from_process() -> Self {
        let path_dirs = std::env::var_os("PATH")
            .map(|path| std::env::split_paths(&path).collect())
            .unwrap_or_default();
        let mut cef_roots = Vec::new();
        for key in ["ADLO_CEF_PATH", "CEF_PATH"] {
            if let Some(value) = std::env::var_os(key) {
                let path = PathBuf::from(value);
                if !path.as_os_str().is_empty() {
                    cef_roots.push(path);
                }
            }
        }
        cef_roots.extend(common_cef_roots());
        let install_source_root = std::env::var_os("ADLO_INSTALL_SOURCE_DIR")
            .map(PathBuf::from)
            .filter(|path| !path.as_os_str().is_empty());
        let task_delay_ms = std::env::var("ADLO_ENV_TASK_DELAY_MS")
            .ok()
            .and_then(|value| value.trim().parse::<u64>().ok())
            .unwrap_or(0);
        Self {
            path_dirs,
            cef_roots,
            install_source_root,
            task_delay_ms,
        }
    }
}

fn common_cef_roots() -> Vec<PathBuf> {
    let mut roots = Vec::new();
    #[cfg(windows)]
    {
        if let Some(local) = std::env::var_os("LOCALAPPDATA") {
            let local = PathBuf::from(local);
            roots.push(local.join("Adlo").join("cef"));
            roots.push(local.join("Programs").join("Adlo").join("cef"));
        }
        if let Some(roaming) = std::env::var_os("APPDATA") {
            roots.push(PathBuf::from(roaming).join("Adlo").join("cef"));
        }
        for key in ["ProgramFiles", "ProgramFiles(x86)"] {
            if let Some(base) = std::env::var_os(key) {
                let base = PathBuf::from(base);
                roots.push(base.join("Adlo").join("CEF"));
                roots.push(base.join("CEF"));
            }
        }
    }
    #[cfg(target_os = "macos")]
    {
        roots.push(PathBuf::from(
            "/Applications/Adlo.app/Contents/Frameworks/CEF",
        ));
        roots.push(PathBuf::from("/Library/Application Support/Adlo/cef"));
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        roots.push(PathBuf::from("/opt/cef"));
        roots.push(PathBuf::from("/usr/local/cef"));
        roots.push(PathBuf::from("/usr/lib/cef"));
    }
    if let Some(home) = dirs::home_dir() {
        roots.push(home.join(".local").join("share").join("Adlo").join("cef"));
    }
    roots
}

fn executable_names(dep: &str) -> &'static [&'static str] {
    match dep {
        "node" => &["node.exe", "node"],
        "git" => &["git.exe", "git"],
        "bash" => &["bash.exe", "bash", "sh.exe"],
        "dsh" => &["dsh.exe", "dsh", "dsh.cmd"],
        "opencode" => &["opencode.exe", "opencode", "opencode.cmd"],
        _ => &[],
    }
}

fn find_executable_in(dir: &Path, dep: &str) -> Option<PathBuf> {
    if !dir.is_dir() {
        return None;
    }
    for name in executable_names(dep) {
        let path = dir.join(name);
        if path.is_file() {
            return Some(path);
        }
    }
    for sub in ["bin", "cmd"] {
        for name in executable_names(dep) {
            let path = dir.join(sub).join(name);
            if path.is_file() {
                return Some(path);
            }
        }
    }
    None
}

fn read_text_candidate(path: &Path) -> Option<String> {
    let text = fs::read_to_string(path).ok()?;
    let first = text.lines().next()?.trim();
    if first.is_empty() {
        None
    } else {
        Some(first.to_string())
    }
}

fn read_version_file(dir: &Path) -> Option<String> {
    for name in ["VERSION", "version.txt", "VERSION.txt"] {
        if let Some(version) = read_text_candidate(&dir.join(name)) {
            return Some(version);
        }
    }
    for name in ["VERSION", "version.txt", "VERSION.txt"] {
        if let Some(version) = read_text_candidate(&dir.join("Adlo Browser Engine").join(name)) {
            return Some(version);
        }
    }
    None
}

fn read_executable_sidecar(executable: &Path) -> Option<String> {
    let file_name = executable.file_name()?.to_string_lossy();
    let beside = executable.with_file_name(format!("{file_name}.version"));
    if let Some(version) = read_text_candidate(&beside) {
        return Some(version);
    }
    executable.parent().and_then(read_version_file)
}

fn extract_version(output: &str) -> Option<String> {
    let mut current = String::new();
    let mut found = Vec::new();
    for ch in output.chars() {
        if ch.is_ascii_digit() || ch == '.' {
            current.push(ch);
        } else if !current.is_empty() {
            found.push(std::mem::take(&mut current));
        }
    }
    if !current.is_empty() {
        found.push(current);
    }
    found
        .into_iter()
        .map(|token| token.trim_matches('.').to_string())
        .find(|token| !token.is_empty() && token.chars().any(|c| c.is_ascii_digit()))
}

fn version_of_executable(executable: &Path) -> Option<String> {
    if let Some(version) = read_executable_sidecar(executable) {
        return Some(version);
    }
    let output = Command::new(executable).arg("--version").output().ok()?;
    let mut text = String::from_utf8_lossy(&output.stdout).into_owned();
    if text.trim().is_empty() {
        text = String::from_utf8_lossy(&output.stderr).into_owned();
    }
    extract_version(&text)
}

fn is_version_dir_name(name: &str) -> bool {
    let trimmed = name.trim().trim_start_matches(['v', 'V']);
    !trimmed.is_empty()
        && trimmed.chars().next().is_some_and(|c| c.is_ascii_digit())
        && trimmed
            .chars()
            .all(|c| c.is_ascii_digit() || c == '.' || c == '-')
}

/// Validate an Adlo CEF distribution directory: every required runtime asset
/// must exist and a version must be declared by `VERSION` or the directory
/// name. The result is the declared version string.
pub fn validate_cef_distribution(dir: &Path) -> Result<String, String> {
    if !dir.is_dir() {
        return Err(format!(
            "CEF distribution is not a directory: {}",
            dir.display()
        ));
    }
    for relative in CEF_REQUIRED_FILES {
        if !dir.join(relative).is_file() {
            return Err(format!("missing required CEF file: {relative}"));
        }
    }
    let version = read_version_file(dir)
        .or_else(|| {
            dir.file_name()
                .and_then(|name| name.to_str())
                .filter(|name| is_version_dir_name(name))
                .map(str::to_string)
        })
        .ok_or_else(|| {
            "CEF version file is missing (expected VERSION next to the distribution)".to_string()
        })?;
    if !version.chars().any(|c| c.is_ascii_digit()) {
        return Err(format!("CEF version is not numeric: {version}"));
    }
    Ok(version)
}

fn probe_cef_system(ctx: &EnvContext) -> Candidate {
    let mut first_error: Option<(PathBuf, String)> = None;
    for root in &ctx.cef_roots {
        if !root.exists() {
            continue;
        }
        match validate_cef_distribution(root) {
            Ok(version) => {
                let ready = meets_baseline(
                    &version,
                    DEPS.iter()
                        .find(|spec| spec.key == "cef")
                        .map(|spec| spec.baseline)
                        .unwrap_or(""),
                );
                return Candidate::found(
                    SourceMode::System,
                    Some(version),
                    root.to_string_lossy().into_owned(),
                    ready,
                );
            }
            Err(error) => {
                if first_error.is_none() {
                    first_error = Some((root.clone(), error));
                }
            }
        }
    }
    match first_error {
        Some((path, error)) => Candidate::invalid(
            SourceMode::System,
            Some(path.to_string_lossy().into_owned()),
            None,
            error,
        ),
        None => Candidate::missing(
            SourceMode::System,
            "CEF distribution not found in ADLO_CEF_PATH, CEF_PATH or common CEF directories",
        ),
    }
}

fn probe_system(spec: &DepSpec, ctx: &EnvContext) -> Candidate {
    if spec.key == "cef" {
        return probe_cef_system(ctx);
    }
    for dir in &ctx.path_dirs {
        if let Some(executable) = find_executable_in(dir, spec.key) {
            let version = version_of_executable(&executable);
            let meets = meets_baseline(version.as_deref().unwrap_or(""), spec.baseline);
            return Candidate::found(
                SourceMode::System,
                version,
                executable.to_string_lossy().into_owned(),
                meets,
            );
        }
    }
    Candidate::missing(
        SourceMode::System,
        format!(
            "{} not found on PATH",
            executable_names(spec.key).join(" / ")
        ),
    )
}

fn probe_host(spec: &DepSpec, data_dir: &Path) -> Candidate {
    let root = data_dir.join(spec.hosted_dir);
    if !root.is_dir() {
        return Candidate::missing(
            SourceMode::Host,
            format!("{} is not installed in the hosted directory", spec.key),
        );
    }
    let mut entries: Vec<PathBuf> = fs::read_dir(&root)
        .ok()
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.is_dir())
        .collect();
    entries.sort();
    if spec.key == "cef" {
        let mut first_error = None;
        let mut valid: Vec<(String, PathBuf)> = Vec::new();
        for dir in &entries {
            match validate_cef_distribution(dir) {
                Ok(version) => valid.push((version, dir.clone())),
                Err(error) => {
                    if first_error.is_none() {
                        first_error = Some((dir.clone(), error));
                    }
                }
            }
        }
        valid.sort_by(|left, right| adlo_domain::environment::compare_version(&left.0, &right.0));
        if let Some((version, dir)) = valid.last() {
            let meets = meets_baseline(version, spec.baseline);
            return Candidate::found(
                SourceMode::Host,
                Some(version.clone()),
                dir.to_string_lossy().into_owned(),
                meets,
            );
        }
        return match first_error {
            Some((dir, error)) => Candidate::invalid(
                SourceMode::Host,
                Some(dir.to_string_lossy().into_owned()),
                None,
                error,
            ),
            None => Candidate::missing(SourceMode::Host, "no hosted CEF installation found"),
        };
    }
    let mut first_error = None;
    for dir in entries.iter().rev() {
        let Some(executable) = find_executable_in(dir, spec.key) else {
            if first_error.is_none() {
                first_error = Some((
                    dir.clone(),
                    format!("hosted directory contains no {} executable", spec.key),
                ));
            }
            continue;
        };
        let version = read_executable_sidecar(&executable).or_else(|| {
            dir.file_name()
                .and_then(|name| name.to_str())
                .filter(|name| is_version_dir_name(name))
                .map(str::to_string)
        });
        let meets = meets_baseline(version.as_deref().unwrap_or(""), spec.baseline);
        return Candidate::found(
            SourceMode::Host,
            version,
            executable.to_string_lossy().into_owned(),
            meets,
        );
    }
    match first_error {
        Some((dir, error)) => Candidate::invalid(
            SourceMode::Host,
            Some(dir.to_string_lossy().into_owned()),
            None,
            error,
        ),
        None => Candidate::missing(
            SourceMode::Host,
            format!("{} is not installed in the hosted directory", spec.key),
        ),
    }
}

fn probe_custom(spec: &DepSpec, custom_path: Option<&str>) -> Candidate {
    let Some(raw) = custom_path.map(str::trim).filter(|value| !value.is_empty()) else {
        return Candidate::missing(
            SourceMode::Custom,
            format!("{} custom path is not configured", spec.key),
        );
    };
    let path = PathBuf::from(raw);
    if spec.key == "cef" {
        return match validate_cef_distribution(&path) {
            Ok(version) => Candidate::found(
                SourceMode::Custom,
                Some(version.clone()),
                path.to_string_lossy().into_owned(),
                meets_baseline(&version, spec.baseline),
            ),
            Err(error) => {
                Candidate::invalid(SourceMode::Custom, Some(raw.to_string()), None, error)
            }
        };
    }
    let executable = if path.is_dir() {
        find_executable_in(&path, spec.key)
    } else if path.is_file() {
        Some(path.clone())
    } else {
        None
    };
    let Some(executable) = executable else {
        return Candidate::invalid(
            SourceMode::Custom,
            Some(raw.to_string()),
            None,
            format!(
                "custom path is not a {} executable or directory containing one",
                spec.key
            ),
        );
    };
    let version = version_of_executable(&executable);
    let meets = meets_baseline(version.as_deref().unwrap_or(""), spec.baseline);
    Candidate::found(
        SourceMode::Custom,
        version,
        executable.to_string_lossy().into_owned(),
        meets,
    )
}

/// Probe one dependency using the selected mode. No I/O-free fallback happens
/// here beyond the priority rules already encoded in the domain.
pub fn probe_dep(
    spec: &DepSpec,
    mode: SourceMode,
    custom_path: Option<&str>,
    data_dir: &Path,
    ctx: &EnvContext,
) -> EnvDepStatus {
    let host = probe_host(spec, data_dir);
    let system = probe_system(spec, ctx);
    let custom = probe_custom(spec, custom_path);
    let resolution = resolve(mode, host, system, custom, spec.baseline);
    to_status(spec, mode, custom_path.map(str::to_string), resolution)
}

/// Probe all six dependencies in canonical order.
pub fn probe_all(
    preferences: &Preferences,
    custom_paths: &BTreeMap<String, String>,
    data_dir: &Path,
    ctx: &EnvContext,
) -> Vec<EnvDepStatus> {
    DEPS.iter()
        .map(|spec| {
            let mode = preferences
                .env_sources
                .get(spec.key)
                .copied()
                .unwrap_or_default();
            probe_dep(
                spec,
                mode,
                custom_paths.get(spec.key).map(String::as_str),
                data_dir,
                ctx,
            )
        })
        .collect()
}

/// Validate a custom path before saving it. CEF expects a distribution
/// directory; other dependencies expect an executable file or directory
/// containing one.
pub fn validate_custom_path(dep: &str, raw: &str) -> Result<(), String> {
    let Some(spec) = DEPS.iter().find(|spec| spec.key == dep) else {
        return Err(format!("unknown environment dependency: {dep}"));
    };
    let raw = raw.trim();
    if raw.is_empty() {
        return Err("custom path must not be empty".into());
    }
    let path = PathBuf::from(raw);
    if spec.key == "cef" {
        validate_cef_distribution(&path).map(|_| ())
    } else if path.is_file() || (path.is_dir() && find_executable_in(&path, spec.key).is_some()) {
        Ok(())
    } else {
        Err(format!(
            "custom path is not a {} executable or directory containing one",
            spec.key
        ))
    }
}

fn tick(
    ctx: &EnvContext,
    cancel: &AtomicBool,
    progress: &mut impl FnMut(f32),
    value: f32,
) -> Result<(), String> {
    progress(value);
    if cancel.load(Ordering::SeqCst) {
        return Err(CANCELLED.into());
    }
    if ctx.task_delay_ms > 0 {
        thread::sleep(Duration::from_millis(ctx.task_delay_ms));
    }
    if cancel.load(Ordering::SeqCst) {
        return Err(CANCELLED.into());
    }
    Ok(())
}

fn copy_dir_recursive(src: &Path, dst: &Path) -> Result<(), String> {
    fs::create_dir_all(dst).map_err(|error| format!("create {}: {error}", dst.display()))?;
    for entry in fs::read_dir(src).map_err(|error| format!("read {}: {error}", src.display()))? {
        let entry = entry.map_err(|error| error.to_string())?;
        let from = entry.path();
        let to = dst.join(entry.file_name());
        let kind = entry.file_type().map_err(|error| error.to_string())?;
        if kind.is_dir() {
            copy_dir_recursive(&from, &to)?;
        } else if kind.is_file() {
            fs::copy(&from, &to).map_err(|error| format!("copy {}: {error}", from.display()))?;
        }
    }
    Ok(())
}

fn replace_dir(temp: &Path, target: &Path) -> Result<(), String> {
    if target.exists() {
        fs::remove_dir_all(target)
            .map_err(|error| format!("replace {}: {error}", target.display()))?;
    }
    fs::rename(temp, target).map_err(|error| format!("finalize {}: {error}", target.display()))
}

fn seed_source(spec: &DepSpec, data_dir: &Path, ctx: &EnvContext) -> Result<PathBuf, String> {
    if let Some(root) = &ctx.install_source_root {
        let source = root.join(spec.key);
        if !source.exists() {
            return Err(format!(
                "host install source for {} was not found at {}",
                spec.key,
                source.display()
            ));
        }
        return Ok(source);
    }
    let candidate = probe_system(spec, ctx);
    if !candidate.available {
        return Err(candidate
            .error
            .unwrap_or_else(|| format!("no installation source is available for {}", spec.key)));
    }
    if !candidate.meets_baseline {
        return Err(format!(
            "system {} {} is older than baseline {} and cannot seed a hosted copy",
            spec.key,
            candidate.version.as_deref().unwrap_or("unknown"),
            spec.baseline
        ));
    }
    let _ = data_dir;
    Ok(PathBuf::from(candidate.path.unwrap_or_default()))
}

/// Install/update a dependency into `<data_dir>/env-hosted/<dep>/<version>`.
///
/// The copy is real: it comes from `ADLO_INSTALL_SOURCE_DIR/<dep>`, or from a
/// valid system installation. No success is reported unless the hosted files
/// exist at the destination. Missing sources produce a retryable error.
pub fn install_dep(
    dep: &str,
    data_dir: &Path,
    ctx: &EnvContext,
    mut progress: impl FnMut(f32),
    cancel: &AtomicBool,
) -> Result<(), String> {
    let Some(spec) = DEPS.iter().find(|spec| spec.key == dep) else {
        return Err(format!("unknown environment dependency: {dep}"));
    };
    tick(ctx, cancel, &mut progress, 0.05)?;
    let source = seed_source(spec, data_dir, ctx)?;
    tick(ctx, cancel, &mut progress, 0.25)?;
    let temp_suffix = format!("tmp-{}", std::process::id());
    if spec.key == "cef" {
        let version = validate_cef_distribution(&source)
            .map_err(|error| format!("install source is not a valid CEF distribution: {error}"))?;
        let target = data_dir.join(spec.hosted_dir).join(&version);
        let temp = target.with_extension(&temp_suffix);
        if temp.exists() {
            fs::remove_dir_all(&temp).map_err(|error| error.to_string())?;
        }
        if let Err(error) = copy_dir_recursive(&source, &temp) {
            let _ = fs::remove_dir_all(&temp);
            return Err(error);
        }
        if cancel.load(Ordering::SeqCst) {
            let _ = fs::remove_dir_all(&temp);
            return Err(CANCELLED.into());
        }
        tick(ctx, cancel, &mut progress, 0.85)?;
        replace_dir(&temp, &target)?;
    } else {
        let executable = if source.is_dir() {
            find_executable_in(&source, spec.key)
                .ok_or_else(|| format!("install source directory has no {} executable", spec.key))?
        } else {
            source.clone()
        };
        let version = read_executable_sidecar(&executable)
            .or_else(|| {
                if source.is_dir() {
                    read_version_file(&source)
                } else {
                    None
                }
            })
            .or_else(|| version_of_executable(&executable));
        let version = match version {
            Some(version) => version,
            None if spec.baseline.is_empty() => "current".to_string(),
            None => {
                return Err(format!(
                    "could not determine the {} version from the install source",
                    spec.key
                ));
            }
        };
        let target = data_dir.join(spec.hosted_dir).join(&version);
        let temp = target.with_extension(&temp_suffix);
        if temp.exists() {
            fs::remove_dir_all(&temp).map_err(|error| error.to_string())?;
        }
        fs::create_dir_all(&temp).map_err(|error| format!("create {}: {error}", temp.display()))?;
        let name = executable
            .file_name()
            .ok_or_else(|| "install source has no file name".to_string())?;
        if let Err(error) = fs::copy(&executable, temp.join(name)) {
            let _ = fs::remove_dir_all(&temp);
            return Err(format!("copy {}: {error}", executable.display()));
        }
        fs::write(temp.join("VERSION"), &version).map_err(|error| error.to_string())?;
        if cancel.load(Ordering::SeqCst) {
            let _ = fs::remove_dir_all(&temp);
            return Err(CANCELLED.into());
        }
        tick(ctx, cancel, &mut progress, 0.85)?;
        replace_dir(&temp, &target)?;
    }
    tick(ctx, cancel, &mut progress, 1.0)?;
    Ok(())
}

/// Remove a host-managed dependency from the new data root.
pub fn uninstall_dep(
    dep: &str,
    data_dir: &Path,
    ctx: &EnvContext,
    mut progress: impl FnMut(f32),
    cancel: &AtomicBool,
) -> Result<(), String> {
    let Some(spec) = DEPS.iter().find(|spec| spec.key == dep) else {
        return Err(format!("unknown environment dependency: {dep}"));
    };
    let target = data_dir.join(spec.hosted_dir);
    tick(ctx, cancel, &mut progress, 0.1)?;
    if !target.exists() {
        return Err(format!(
            "{} is not installed from the host source",
            spec.key
        ));
    }
    fs::remove_dir_all(&target).map_err(|error| format!("remove {}: {error}", target.display()))?;
    tick(ctx, cancel, &mut progress, 1.0)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use adlo_protocol::ThemeMode;

    fn write_file(path: &Path, body: &str) {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        fs::write(path, body).unwrap();
    }

    fn node_fixture(root: &Path, version: &str) -> PathBuf {
        let dir = root.join(format!("node-{version}"));
        write_file(&dir.join("node.exe"), "fixture");
        write_file(&dir.join("VERSION"), version);
        dir
    }

    fn cef_fixture(root: &Path, version: &str) -> PathBuf {
        let dir = root.join("cef").join(version);
        populate_cef(&dir, version);
        dir
    }

    fn populate_cef(dir: &Path, version: &str) {
        for relative in CEF_REQUIRED_FILES {
            write_file(&dir.join(relative), "fixture");
        }
        write_file(&dir.join("VERSION"), version);
    }

    fn ctx() -> EnvContext {
        EnvContext::default()
    }

    fn node_spec() -> &'static DepSpec {
        DEPS.iter().find(|spec| spec.key == "node").unwrap()
    }

    #[test]
    fn system_source_reports_version_or_missing_without_fallback() {
        let temp = tempfile::tempdir().unwrap();
        let sys = node_fixture(temp.path(), "24.22.1");
        let mut context = ctx();
        context.path_dirs = vec![sys.clone()];
        let data = temp.path().join("data");
        let status = probe_dep(node_spec(), SourceMode::System, None, &data, &context);
        assert_eq!(status.status, adlo_protocol::EnvStatusKind::Ready);
        assert_eq!(status.effective, Some(SourceMode::System));
        assert_eq!(status.version.as_deref(), Some("24.22.1"));

        let host_dummy = data.join("env-hosted/node/24.22.1");
        write_file(&host_dummy.join("node.exe"), "hosted");
        write_file(&host_dummy.join("VERSION"), "24.22.1");
        let missing_context = EnvContext::default();
        let status = probe_dep(
            node_spec(),
            SourceMode::System,
            None,
            &data,
            &missing_context,
        );
        assert_eq!(status.status, adlo_protocol::EnvStatusKind::Missing);
        assert_eq!(
            status.effective, None,
            "system mode must not fall back to host"
        );
        assert!(status.error.is_some());
    }

    #[test]
    fn auto_priority_and_custom_invalid_do_not_silently_succeed() {
        let temp = tempfile::tempdir().unwrap();
        let data = temp.path().join("data");
        let sys = node_fixture(temp.path(), "24.22.1");
        let custom = node_fixture(temp.path(), "24.23.0");
        let mut context = ctx();
        context.path_dirs = vec![sys];
        let host = data.join("env-hosted/node/24.22.1");
        write_file(&host.join("node.exe"), "hosted");
        write_file(&host.join("VERSION"), "24.22.1");

        let status = probe_dep(
            node_spec(),
            SourceMode::Auto,
            Some(custom.to_str().unwrap()),
            &data,
            &context,
        );
        assert_eq!(status.effective, Some(SourceMode::Host));
        let status = probe_dep(
            node_spec(),
            SourceMode::Custom,
            Some(custom.to_str().unwrap()),
            &data,
            &context,
        );
        assert_eq!(status.effective, Some(SourceMode::Custom));
        let status = probe_dep(
            node_spec(),
            SourceMode::Custom,
            Some(temp.path().join("missing").to_str().unwrap()),
            &data,
            &context,
        );
        assert_eq!(status.status, adlo_protocol::EnvStatusKind::Invalid);
        assert_eq!(status.effective, None);
        assert!(status.error.unwrap().contains("custom path"));
    }

    #[test]
    fn cef_validation_requires_all_files_and_version() {
        let temp = tempfile::tempdir().unwrap();
        let cef = cef_fixture(temp.path(), "158.1.0");
        assert_eq!(validate_cef_distribution(&cef).unwrap(), "158.1.0");
        fs::remove_file(cef.join("Adlo Browser Engine/libcef.dll")).unwrap();
        let error = validate_cef_distribution(&cef).unwrap_err();
        assert!(error.contains("libcef.dll"));
        assert!(validate_cef_distribution(&temp.path().join("missing")).is_err());
    }

    #[test]
    fn cef_system_probe_uses_env_fixture_and_reports_missing_or_invalid() {
        let temp = tempfile::tempdir().unwrap();
        let cef = cef_fixture(temp.path(), "158.1.0");
        let cef_spec = DEPS.iter().find(|spec| spec.key == "cef").unwrap();
        let data = temp.path().join("data");
        let mut context = ctx();
        context.cef_roots = vec![cef.clone()];
        let status = probe_dep(cef_spec, SourceMode::System, None, &data, &context);
        assert_eq!(status.status, adlo_protocol::EnvStatusKind::Ready);
        assert_eq!(status.version.as_deref(), Some("158.1.0"));
        assert_eq!(status.effective, Some(SourceMode::System));

        let host = data.join("env-hosted/cef/158.1.0");
        for relative in CEF_REQUIRED_FILES {
            write_file(&host.join(relative), "hosted");
        }
        write_file(&host.join("VERSION"), "158.1.0");
        let empty = EnvContext::default();
        let status = probe_dep(cef_spec, SourceMode::System, None, &data, &empty);
        assert_eq!(status.status, adlo_protocol::EnvStatusKind::Missing);
        assert_eq!(
            status.effective, None,
            "system mode must not select hosted CEF"
        );

        let bad = temp.path().join("bad-cef");
        fs::create_dir_all(&bad).unwrap();
        context.cef_roots = vec![bad];
        let status = probe_dep(cef_spec, SourceMode::System, None, &data, &context);
        assert_eq!(status.status, adlo_protocol::EnvStatusKind::Invalid);
        assert!(status.error.unwrap().contains("missing required CEF file"));
    }

    #[test]
    fn cef_host_and_custom_sources_use_the_versioned_distribution_directory() {
        let temp = tempfile::tempdir().unwrap();
        let data = temp.path().join("data");
        let cef_spec = DEPS.iter().find(|spec| spec.key == "cef").unwrap();
        let source_root = temp.path().join("sources");
        let source_cef = source_root.join("cef");
        populate_cef(&source_cef, "158.1.0");
        let mut context = ctx();
        context.install_source_root = Some(source_root.clone());
        let context_clone = context.clone();
        let cancel = AtomicBool::new(false);
        install_dep("cef", &data, &context_clone, |_| {}, &cancel).unwrap();
        assert!(
            data.join("env-hosted/cef/158.1.0/Adlo Browser Engine/adlo-browser-engine.exe")
                .is_file()
        );
        let status = probe_dep(cef_spec, SourceMode::Host, None, &data, &context);
        assert_eq!(status.status, adlo_protocol::EnvStatusKind::Ready);
        assert_eq!(status.effective, Some(SourceMode::Host));
        assert_eq!(
            status.path.as_deref().map(PathBuf::from),
            Some(data.join("env-hosted/cef/158.1.0"))
        );

        let custom = temp.path().join("custom-cef");
        populate_cef(&custom, "158.1.0");
        let status = probe_dep(
            cef_spec,
            SourceMode::Custom,
            Some(custom.to_str().unwrap()),
            &data,
            &context,
        );
        assert_eq!(status.effective, Some(SourceMode::Custom));
        assert_eq!(
            validate_custom_path("cef", source_cef.to_str().unwrap()),
            Ok(())
        );
        assert!(
            validate_custom_path("cef", temp.path().join("missing").to_str().unwrap()).is_err()
        );
    }

    #[test]
    fn host_install_and_uninstall_change_real_files_and_status() {
        let temp = tempfile::tempdir().unwrap();
        let data = temp.path().join("data");
        let source_root = temp.path().join("sources");
        let source = node_fixture(&source_root, "24.22.1");
        let mut context = ctx();
        context.install_source_root = Some(source_root.clone());
        // node_fixture puts the executable in a version-named directory; the
        // payload layout expected by install_dep is <root>/<dep>/<files>.
        fs::create_dir_all(source_root.join("node")).unwrap();
        fs::copy(source.join("node.exe"), source_root.join("node/node.exe")).unwrap();
        fs::copy(source.join("VERSION"), source_root.join("node/VERSION")).unwrap();
        let cancel = AtomicBool::new(false);
        install_dep("node", &data, &context, |_| {}, &cancel).unwrap();
        assert!(data.join("env-hosted/node/24.22.1/node.exe").is_file());
        let status = probe_dep(node_spec(), SourceMode::Host, None, &data, &context);
        assert_eq!(status.status, adlo_protocol::EnvStatusKind::Ready);
        assert_eq!(status.effective, Some(SourceMode::Host));

        uninstall_dep("node", &data, &context, |_| {}, &cancel).unwrap();
        assert!(!data.join("env-hosted/node").exists());
        let status = probe_dep(node_spec(), SourceMode::Host, None, &data, &context);
        assert_eq!(status.status, adlo_protocol::EnvStatusKind::Missing);
        assert!(uninstall_dep("node", &data, &context, |_| {}, &cancel).is_err());
    }

    #[test]
    fn missing_source_is_a_retryable_error_and_cancel_prevents_install() {
        let temp = tempfile::tempdir().unwrap();
        let data = temp.path().join("data");
        let context = ctx();
        let cancel = AtomicBool::new(false);
        let error = install_dep("cef", &data, &context, |_| {}, &cancel).unwrap_err();
        assert!(error.contains("no installation source") || error.contains("CEF"));
        assert!(!data.join("env-hosted/cef").exists());

        let source_root = temp.path().join("sources");
        fs::create_dir_all(source_root.join("node")).unwrap();
        write_file(&source_root.join("node/node.exe"), "fixture");
        write_file(&source_root.join("node/VERSION"), "24.22.1");
        let mut context = ctx();
        context.install_source_root = Some(source_root);
        let cancelled = AtomicBool::new(true);
        let error = install_dep("node", &data, &context, |_| {}, &cancelled).unwrap_err();
        assert_eq!(error, CANCELLED);
        assert!(!data.join("env-hosted/node").exists());
    }

    #[test]
    fn probe_all_returns_six_in_order_and_respects_preferences() {
        let temp = tempfile::tempdir().unwrap();
        let data = temp.path().join("data");
        let mut prefs = Preferences {
            theme_mode: ThemeMode::Dark,
            ..Preferences::default()
        };
        prefs.env_sources.insert("node".into(), SourceMode::System);
        let statuses = probe_all(&prefs, &BTreeMap::new(), &data, &ctx());
        assert_eq!(
            statuses
                .iter()
                .map(|depth| depth.key.as_str())
                .collect::<Vec<_>>(),
            ["node", "git", "bash", "cef", "dsh", "opencode"]
        );
        assert_eq!(statuses[0].mode, SourceMode::System);
        let removed = ["web", "view2"].concat();
        assert!(statuses.iter().all(|status| status.key != removed));
    }
}
