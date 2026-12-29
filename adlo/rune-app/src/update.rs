#![cfg_attr(target_arch = "wasm32", allow(dead_code))]
//! App update check (Slice 7): fetch and parse `latest.json` manifests from the
//! configured update sources, compare semver against the running version.
//! Download/staging/signature verification belongs to the native update chain.

use serde_json::Value;

pub const UPDATE_SOURCES: [&str; 2] = [
    "https://gitee.com/K_irito/Adlo/raw/main/release/latest.json",
    "https://github.com/K-irito02/Adlo/releases/latest/download/latest.json",
];

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct UpdateCheckView {
    pub current_version: String,
    pub available: bool,
    pub version: Option<String>,
    pub notes: Option<String>,
    pub published_at: Option<String>,
    pub source: Option<String>,
    pub error: Option<String>,
    pub install_url: Option<String>,
}

impl UpdateCheckView {
    pub fn summary(&self) -> String {
        match (&self.version, self.available) {
            (Some(version), true) => {
                format!("发现新版本 {version}（当前 {}）", self.current_version)
            },
            _ if self.error.is_some() => {
                format!("更新检查失败：{}", self.error.clone().unwrap_or_default())
            },
            _ => format!("已是最新版本（{}）", self.current_version),
        }
    }
}

/// Parse `major.minor.patch` from versions like `v1.2.3` / `1.2.3-beta.1`.
pub fn parse_semver(version: &str) -> Option<(u64, u64, u64)> {
    let trimmed = version.trim().trim_start_matches('v');
    let core = trimmed.split(['-', '+']).next().unwrap_or(trimmed);
    let mut parts = core.split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next().unwrap_or("0").parse().ok()?;
    let patch = parts.next().unwrap_or("0").parse().ok()?;
    Some((major, minor, patch))
}

pub fn is_newer(candidate: &str, current: &str) -> bool {
    match (parse_semver(candidate), parse_semver(current)) {
        (Some(a), Some(b)) => a > b,
        _ => false,
    }
}

/// `(version, notes, pub_date, install_url)` parsed from `latest.json`.
pub type ManifestData = (String, Option<String>, Option<String>, Option<String>);

/// Parse the Windows updater manifest: `version`, `notes`, `pub_date`, and
/// `platforms.<target>.url`.
pub fn parse_latest_manifest(body: &str, target: &str) -> Result<ManifestData, String> {
    let value: Value =
        serde_json::from_str(body).map_err(|e| format!("解析 latest.json 失败：{e}"))?;
    let version = value
        .get("version")
        .and_then(|v| v.as_str())
        .filter(|v| !v.trim().is_empty())
        .ok_or_else(|| "latest.json 缺少 version".to_string())?
        .to_string();
    let notes = value
        .get("notes")
        .and_then(|v| v.as_str())
        .filter(|v| !v.trim().is_empty())
        .map(str::to_string);
    let published_at = value
        .get("pub_date")
        .or_else(|| value.get("publishedAt"))
        .and_then(|v| v.as_str())
        .map(str::to_string);
    let url = value
        .pointer(&format!("/platforms/{target}/url"))
        .and_then(|v| v.as_str())
        .map(str::to_string);
    Ok((version, notes, published_at, url))
}

pub fn target_key() -> &'static str {
    if cfg!(target_os = "windows") {
        "windows-x86_64"
    } else if cfg!(target_os = "macos") {
        "darwin-x86_64"
    } else {
        "linux-x86_64"
    }
}

#[cfg(not(target_arch = "wasm32"))]
mod native {
    use std::time::Duration;

    use super::*;

    fn fetch(client: &reqwest::blocking::Client, url: &str) -> Result<String, String> {
        let response = client
            .get(url)
            .header(reqwest::header::ACCEPT, "application/json")
            .send()
            .map_err(|e| format!("请求 {url}: {e}"))?;
        if !response.status().is_success() {
            return Err(format!("{url} -> HTTP {}", response.status().as_u16()));
        }
        response.text().map_err(|e| format!("读取 {url}: {e}"))
    }

    pub fn check(current_version: &str) -> UpdateCheckView {
        let mut view =
            UpdateCheckView { current_version: current_version.to_string(), ..Default::default() };
        let client =
            match reqwest::blocking::Client::builder().timeout(Duration::from_secs(10)).build() {
                Ok(client) => client,
                Err(error) => {
                    view.error = Some(format!("http client: {error}"));
                    return view;
                },
            };
        let target = target_key();
        let mut best: Option<(ManifestData, String)> = None;
        let mut errors = Vec::new();
        for source in UPDATE_SOURCES {
            match fetch(&client, source).and_then(|body| parse_latest_manifest(&body, target)) {
                Ok((version, notes, published_at, url)) => {
                    let better = best
                        .as_ref()
                        .map(|((current, ..), _)| is_newer(&version, current))
                        .unwrap_or(true);
                    if better {
                        best = Some(((version, notes, published_at, url), source.to_string()));
                    }
                },
                Err(error) => errors.push(error),
            }
        }
        match best {
            Some(((version, notes, published_at, url), source)) => {
                if is_newer(&version, current_version) {
                    view.available = true;
                    view.version = Some(version);
                    view.notes = notes;
                    view.published_at = published_at;
                    view.source = Some(source);
                    view.install_url = url;
                }
            },
            None => {
                view.error = Some(errors.join("；"));
            },
        }
        view
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub use native::check;

#[cfg(target_arch = "wasm32")]
pub fn check(current_version: &str) -> UpdateCheckView {
    UpdateCheckView {
        current_version: current_version.to_string(),
        error: Some("浏览器模式暂不支持更新检查，请在桌面端执行".to_string()),
        ..Default::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn semver_compares_versions_with_optional_v_prefix() {
        assert!(is_newer("0.2.0", "0.1.9"));
        assert!(is_newer("v1.0.0", "0.9.9"));
        assert!(!is_newer("1.0.0-beta.1", "1.0.0"));
        assert!(!is_newer("0.1.0", "0.1.0"));
        assert_eq!(parse_semver("v2.3.4-beta.1"), Some((2, 3, 4)));
        assert_eq!(parse_semver("bogus"), None);
    }

    #[test]
    fn manifest_parses_version_notes_and_platform_url() {
        let body = r###"{
            "version":"0.2.0",
            "notes":"## Changes\n- fix",
            "pub_date":"2026-12-30T00:00:00Z",
            "platforms":{"windows-x86_64":{"signature":"sig","url":"https://example.test/adlo.exe"}}
        }"###;
        let (version, notes, published, url) =
            parse_latest_manifest(body, "windows-x86_64").unwrap();
        assert_eq!(version, "0.2.0");
        assert_eq!(notes.as_deref(), Some("## Changes\n- fix"));
        assert_eq!(published.as_deref(), Some("2026-12-30T00:00:00Z"));
        assert_eq!(url.as_deref(), Some("https://example.test/adlo.exe"));
        assert!(parse_latest_manifest("{}", "windows-x86_64").is_err());
        assert!(parse_latest_manifest("not json", "windows-x86_64").is_err());
    }

    #[test]
    fn update_check_summary_reflects_state() {
        let available = UpdateCheckView {
            current_version: "0.1.0".into(),
            available: true,
            version: Some("0.2.0".into()),
            ..Default::default()
        };
        assert!(available.summary().contains("发现新版本 0.2.0"));
        let latest = UpdateCheckView { current_version: "0.2.0".into(), ..Default::default() };
        assert!(latest.summary().contains("已是最新版本"));
        let failed = UpdateCheckView {
            current_version: "0.2.0".into(),
            error: Some("timeout".into()),
            ..Default::default()
        };
        assert!(failed.summary().contains("更新检查失败"));
    }
}
