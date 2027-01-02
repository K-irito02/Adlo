//! External-open launch argument parsing for the Rune desktop app.
//!
//! Windows default-browser registration launches `adlo.exe --adlo-open <url>`
//! (see `adlo-adapters::default_browser`). Keep the same accepted target
//! shapes here while stripping the flag from Rune's own argument list.

use std::path::Path;

use url::Url;

const ADLO_OPEN_FLAG: &str = "--adlo-open";

fn is_html_path(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("html"))
}

#[cfg(not(target_arch = "wasm32"))]
fn file_path_to_url(path: &Path) -> Option<String> {
    Url::from_file_path(path).ok().map(|url| url.to_string())
}

#[cfg(target_arch = "wasm32")]
fn file_path_to_url(_path: &Path) -> Option<String> {
    None
}

#[cfg(not(target_arch = "wasm32"))]
fn url_to_file_path(url: &Url) -> Option<std::path::PathBuf> {
    url.to_file_path().ok()
}

#[cfg(target_arch = "wasm32")]
fn url_to_file_path(_url: &Url) -> Option<std::path::PathBuf> {
    None
}

/// Normalize an external-open target to an http/https URL or local `.html`
/// file URL. Mirrors the adapter helper without requiring a UI dependency on
/// the adapter crate.
pub fn normalize_open_target(raw: &str) -> Option<String> {
    let trimmed = raw.trim().trim_matches('"');
    if trimmed.is_empty()
        || trimmed.len() > 8192
        || trimmed
            .chars()
            .any(|value| matches!(value, '\0' | '\n' | '\r'))
    {
        return None;
    }
    let path = Path::new(trimmed);
    if path.is_absolute() {
        if !is_html_path(path) {
            return None;
        }
        return file_path_to_url(path);
    }
    let Ok(url) = Url::parse(trimmed) else {
        return None;
    };
    match url.scheme() {
        "http" | "https" => url.host_str().map(|_| url.to_string()),
        "file" => {
            let file_path = url_to_file_path(&url)?;
            is_html_path(&file_path).then(|| url.to_string())
        }
        _ => None,
    }
}

/// Extract `--adlo-open <url>` / `--adlo-open=<url>` from app arguments and
/// return the remaining arguments to forward to Rune.
pub fn parse_external_open_args(args: &[String]) -> (Option<String>, Vec<String>) {
    let mut target = None;
    let mut remaining = Vec::new();
    let mut index = 0;
    while index < args.len() {
        let arg = &args[index];
        if arg == ADLO_OPEN_FLAG {
            if let Some(raw) = args.get(index + 1)
                && let Some(url) = normalize_open_target(raw)
                && target.is_none()
            {
                target = Some(url);
            }
            index += 2;
            continue;
        }
        if let Some(raw) = arg.strip_prefix("--adlo-open=") {
            if let Some(url) = normalize_open_target(raw)
                && target.is_none()
            {
                target = Some(url);
            }
            index += 1;
            continue;
        }
        remaining.push(arg.clone());
        index += 1;
    }
    (target, remaining)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_flag_forms_and_preserves_other_args() {
        let args = vec![
            "--theme".to_string(),
            "dark".to_string(),
            "--adlo-open".to_string(),
            "https://example.com/page".to_string(),
            "--scene".to_string(),
            "shell".to_string(),
        ];
        let (target, remaining) = parse_external_open_args(&args);
        assert_eq!(target.as_deref(), Some("https://example.com/page"));
        assert_eq!(
            remaining,
            vec!["--theme", "dark", "--scene", "shell"]
                .into_iter()
                .map(str::to_string)
                .collect::<Vec<_>>()
        );

        let (target, remaining) =
            parse_external_open_args(&["--adlo-open=https://example.org/a?b=1".to_string()]);
        assert_eq!(target.as_deref(), Some("https://example.org/a?b=1"));
        assert!(remaining.is_empty());
    }

    #[test]
    fn rejects_unsupported_targets_and_non_html_files() {
        for bad in [
            "javascript:alert(1)",
            "ftp://example.com/file",
            "relative/path.html",
            "C:/temp/notes.txt",
            "",
        ] {
            let (target, remaining) =
                parse_external_open_args(&["--adlo-open".to_string(), bad.to_string()]);
            assert!(target.is_none(), "must reject {bad}");
            assert!(remaining.is_empty());
        }
        let temp = tempfile::tempdir().unwrap();
        let html = temp.path().join("page.html");
        std::fs::write(&html, "<h1>x</h1>").unwrap();
        let (target, _) = parse_external_open_args(&[
            "--adlo-open".to_string(),
            html.to_string_lossy().to_string(),
        ]);
        let url = target.expect("html file accepted");
        assert!(url.starts_with("file:///"));
    }
}
