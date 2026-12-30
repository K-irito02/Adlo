//! Pure data-root and log-directory resolution.

use std::path::{Path, PathBuf};

/// Resolve the Adlo data root.
///
/// An explicit non-empty override (`ADLO_DATA_DIR` / `--data-dir`) wins.
/// Otherwise the platform application-data directory gets a fresh `Adlo/`
/// child. The legacy application directory is never consulted.
pub fn resolve_data_dir(
    env_override: Option<&str>,
    platform_data_root: Option<&Path>,
) -> Option<PathBuf> {
    if let Some(value) = env_override
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        return Some(PathBuf::from(value));
    }
    platform_data_root.map(|root| root.join("Adlo"))
}

/// Resolve the log directory: explicit `--log-dir` / `ADLO_LOG_DIR` override,
/// otherwise `<data_dir>/logs`.
pub fn resolve_log_dir(data_dir: &Path, env_override: Option<&str>) -> PathBuf {
    match env_override
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        Some(value) => PathBuf::from(value),
        None => data_dir.join("logs"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn explicit_override_wins_and_trims() {
        let root = resolve_data_dir(
            Some("  D:/tmp/adlo-test  "),
            Some(Path::new("C:/Users/me/AppData/Roaming")),
        );
        assert_eq!(root, Some(PathBuf::from("D:/tmp/adlo-test")));
    }

    #[test]
    fn default_is_the_fresh_adlo_directory_under_platform_data() {
        let root = resolve_data_dir(None, Some(Path::new("C:/Users/me/AppData/Roaming")));
        assert_eq!(
            root,
            Some(PathBuf::from("C:/Users/me/AppData/Roaming/Adlo"))
        );
        let root = resolve_data_dir(Some("   "), Some(Path::new("/home/me/.local/share")));
        assert_eq!(root, Some(PathBuf::from("/home/me/.local/share/Adlo")));
        assert_eq!(
            root.unwrap().file_name().and_then(|n| n.to_str()),
            Some("Adlo")
        );
    }

    #[test]
    fn log_dir_defaults_under_the_data_root_or_uses_override() {
        let data = Path::new("D:/tmp/adlo-test");
        assert_eq!(resolve_log_dir(data, None), data.join("logs"));
        assert_eq!(resolve_log_dir(data, Some("")), data.join("logs"));
        assert_eq!(
            resolve_log_dir(data, Some("D:/logs")),
            PathBuf::from("D:/logs")
        );
    }
}
