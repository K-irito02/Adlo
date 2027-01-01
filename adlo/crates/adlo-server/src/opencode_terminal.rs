//! New-terminal environment for managed OpenCode (R6e Windows main path).
//!
//! When `opencodeIsolatedSessionDb` is enabled the child terminal receives
//! `OPENCODE_DB` pointing at the app-managed database (a user-provided
//! non-empty `OPENCODE_DB` inherited from the host environment wins). When the
//! OpenCode version source is Host-managed and a selected install exists, a
//! real shim directory is prepended to `PATH` so `opencode` resolves to that
//! install. Cross-platform variants (WSL script, Git Bash wrapper, full 2.x XDG
//! matrix) remain documented boundaries.

use std::fs;
use std::path::{Path, PathBuf};

use super::ServerState;

fn selected_major(root: &Path) -> Option<String> {
    let raw = fs::read_to_string(root.join("selected.txt")).ok()?;
    let version = raw.trim();
    if version.is_empty() {
        return None;
    }
    Some(version.split('.').next().unwrap_or("1").to_string())
}

fn managed_dir(data_dir: &Path, major: &str) -> PathBuf {
    let line = if major == "2" { "v2" } else { "v1" };
    data_dir
        .join("harnesses")
        .join("opencode")
        .join("managed")
        .join(line)
}

fn managed_binary(root: &Path, version: &str) -> PathBuf {
    let installed = root.join("installed").join(version);
    #[cfg(windows)]
    {
        installed.join("bin").join("opencode.exe")
    }
    #[cfg(not(windows))]
    {
        installed.join("bin").join("opencode")
    }
}

fn ensure_windows_shim(shim_dir: &Path, target: &Path) -> bool {
    if fs::create_dir_all(shim_dir).is_err() {
        return false;
    }
    let shim = shim_dir.join("opencode.cmd");
    let content = format!("@echo off\r\n\"{}\" %*\r\n", target.display());
    fs::write(&shim, content).is_ok()
}

#[cfg(not(windows))]
fn ensure_unix_shim(shim_dir: &Path, target: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    if fs::create_dir_all(shim_dir).is_err() {
        return false;
    }
    let shim = shim_dir.join("opencode");
    let content = format!("#!/bin/sh\nexec \"{}\" \"$@\"\n", target.display());
    if fs::write(&shim, content).is_err() {
        return false;
    }
    fs::set_permissions(&shim, fs::Permissions::from_mode(0o755)).is_ok()
}

/// Environment entries injected into newly created terminals.
pub(super) fn terminal_env(state: &ServerState) -> Vec<(String, String)> {
    terminal_env_for(
        &state.data_dir,
        std::env::var_os("OPENCODE_DB").filter(|value| !value.is_empty()),
        std::env::var("PATH").ok(),
    )
}

fn terminal_env_for(
    data_dir: &Path,
    inherited_db: Option<std::ffi::OsString>,
    inherited_path: Option<String>,
) -> Vec<(String, String)> {
    let mut env = Vec::new();
    let config = adlo_adapters::download_source::load(data_dir).ok();
    let Some(config) = config else {
        return env;
    };
    let root = data_dir.join("harnesses").join("opencode").join("versions");
    let selected = fs::read_to_string(root.join("selected.txt"))
        .ok()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty());
    let major = selected_major(&root).unwrap_or_else(|| "2".to_string());

    if config.opencode_isolated_session_db
        && inherited_db.is_none()
        && let managed = managed_dir(data_dir, &major)
        && fs::create_dir_all(&managed).is_ok()
    {
        let db = managed.join("opencode.db");
        env.push(("OPENCODE_DB".to_string(), db.to_string_lossy().into_owned()));
    }

    if config.opencode_version_source == adlo_adapters::download_source::VersionSourceMode::Host
        && let Some(version) = selected
    {
        let target = managed_binary(&root, &version);
        if target.is_file() {
            let shim_dir = data_dir
                .join("harnesses")
                .join("opencode")
                .join("managed")
                .join("shim");
            #[cfg(windows)]
            let written = ensure_windows_shim(&shim_dir, &target);
            #[cfg(not(windows))]
            let written = ensure_unix_shim(&shim_dir, &target);
            if written {
                let separator = if cfg!(windows) { ';' } else { ':' };
                let inherited = inherited_path.unwrap_or_default();
                let path = if inherited.is_empty() {
                    shim_dir.to_string_lossy().into_owned()
                } else {
                    format!("{}{separator}{inherited}", shim_dir.display())
                };
                env.push(("PATH".to_string(), path));
            }
        }
    }
    env
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_root(tag: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!(
            "adlo-opencode-env-{tag}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        root
    }

    #[test]
    fn isolated_db_injects_opencode_db_unless_user_value_exists() {
        let root = temp_root("db");
        fs::write(root.join("config").join("placeholder"), "").ok();
        let config = adlo_adapters::download_source::DownloadSourceConfig {
            opencode_isolated_session_db: true,
            ..Default::default()
        };
        adlo_adapters::download_source::save(&root, &config).unwrap();
        let env = terminal_env_for(&root, None, Some("C:/Windows".into()));
        let db = env
            .iter()
            .find(|(key, _)| key == "OPENCODE_DB")
            .map(|(_, value)| value.clone())
            .expect("OPENCODE_DB injected");
        assert!(db.ends_with("opencode.db"), "{db}");
        assert!(Path::new(&db).parent().unwrap().is_dir());

        let env = terminal_env_for(
            &root,
            Some(std::ffi::OsString::from("D:/user/opencode.db")),
            Some("C:/Windows".into()),
        );
        assert!(env.iter().all(|(key, _)| key != "OPENCODE_DB"));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn host_managed_opencode_creates_platform_shim_and_prepends_path() {
        let root = temp_root("shim");
        let config = adlo_adapters::download_source::DownloadSourceConfig {
            opencode_version_source: adlo_adapters::download_source::VersionSourceMode::Host,
            ..Default::default()
        };
        adlo_adapters::download_source::save(&root, &config).unwrap();
        let versions = root.join("harnesses").join("opencode").join("versions");
        fs::create_dir_all(versions.join("installed").join("2.2.5").join("bin")).unwrap();
        #[cfg(windows)]
        let target = versions
            .join("installed")
            .join("2.2.5")
            .join("bin")
            .join("opencode.exe");
        #[cfg(not(windows))]
        let target = versions
            .join("installed")
            .join("2.2.5")
            .join("bin")
            .join("opencode");
        fs::write(&target, "binary").unwrap();
        fs::write(versions.join("selected.txt"), "2.2.5\n").unwrap();
        let env = terminal_env_for(&root, None, Some("C:/Windows".into()));
        let path = env
            .iter()
            .find(|(key, _)| key == "PATH")
            .map(|(_, value)| value.clone())
            .expect("PATH injected");
        let shim_dir = root
            .join("harnesses")
            .join("opencode")
            .join("managed")
            .join("shim");
        assert!(
            path.starts_with(&shim_dir.to_string_lossy().to_string()),
            "{path}"
        );
        #[cfg(windows)]
        {
            let shim = fs::read_to_string(shim_dir.join("opencode.cmd")).unwrap();
            assert!(shim.contains("opencode.exe") && shim.contains("%*"));
        }
        #[cfg(not(windows))]
        {
            let shim = fs::read_to_string(shim_dir.join("opencode")).unwrap();
            assert!(shim.contains("exec"));
        }
        let _ = fs::remove_dir_all(&root);
    }
}
