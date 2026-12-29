#![cfg_attr(target_arch = "wasm32", allow(dead_code))]
//! App update check / download / staging / installer launch (Slice 7).
//!
//! Contract mirrors `src-tauri/src/update_stage.rs` + `commands/update.rs`:
//! `latest.json` is fetched from Gitee first and GitHub second; the Windows
//! installer is verified against the embedded minisign public key and staged
//! under `<data_root>/updates/{installer.exe,meta.json}` before launch.

use serde_json::Value;

pub const UPDATE_SOURCES: [&str; 2] = [
    "https://gitee.com/K_irito/Adlo/raw/main/release/latest.json",
    "https://github.com/K-irito02/Adlo/releases/latest/download/latest.json",
];

const UPDATES_DIR_NAME: &str = "updates";
const INSTALLER_FILE_NAME: &str = "installer.exe";
const META_FILE_NAME: &str = "meta.json";
const TEMP_SUFFIX: &str = ".tmp";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DownloadProgress {
    pub active: bool,
    pub downloaded: u64,
    pub total: Option<u64>,
    pub cancel_requested: bool,
    pub generation: u64,
}

impl DownloadProgress {
    pub fn percent(&self) -> Option<u32> {
        let total = self.total?;
        if total == 0 {
            return None;
        }
        Some(((self.downloaded.saturating_mul(100)) / total).min(100) as u32)
    }

    pub fn label(&self) -> String {
        match self.percent() {
            Some(percent) => format!(
                "正在下载更新包：{percent}%（{} / {} 字节）",
                self.downloaded,
                self.total.unwrap_or(0)
            ),
            None => format!("正在下载更新包：{} 字节", self.downloaded),
        }
    }
}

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
    pub downloaded: bool,
    pub install_ready: bool,
    pub action_note: Option<String>,
}

impl UpdateCheckView {
    pub fn summary(&self) -> String {
        match (&self.version, self.available) {
            (Some(version), true) if self.downloaded => {
                format!("新版本 {version} 已下载并校验（当前 {}）", self.current_version)
            },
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

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ManifestData {
    pub version: String,
    pub notes: Option<String>,
    pub published_at: Option<String>,
    pub url: Option<String>,
    pub signature: Option<String>,
}

/// Parse the updater manifest: `version`, `notes`, `pub_date`, and
/// `platforms.<target>.{url, signature}`.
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
    let platform = value.pointer(&format!("/platforms/{target}"));
    let url = platform.and_then(|p| p.get("url")).and_then(|v| v.as_str()).map(str::to_string);
    let signature =
        platform.and_then(|p| p.get("signature")).and_then(|v| v.as_str()).map(str::to_string);
    Ok(ManifestData { version, notes, published_at, url, signature })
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
    use std::fs;
    use std::io::Read;
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Mutex, OnceLock};
    use std::time::{Duration, SystemTime, UNIX_EPOCH};

    use base64::Engine as _;
    use minisign_verify::{PublicKey, Signature};
    use serde::{Deserialize, Serialize};
    use sha2::{Digest, Sha256};

    use super::*;

    const RUNE_CONF: &str = include_str!("../rune.conf.json");

    #[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
    #[serde(rename_all = "camelCase")]
    pub struct StagedUpdateMeta {
        version: String,
        source: String,
        notes: Option<String>,
        published_at: Option<String>,
        signature: String,
        size: u64,
        sha256: String,
        downloaded_at: u64,
    }

    fn now_ms() -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_millis().min(u128::from(u64::MAX)) as u64)
            .unwrap_or(0)
    }

    fn sha256_hex(bytes: &[u8]) -> String {
        let mut hasher = Sha256::new();
        hasher.update(bytes);
        format!("{:x}", hasher.finalize())
    }

    fn decode_base64_text(label: &str, value: &str) -> Result<String, String> {
        let decoded = base64::engine::general_purpose::STANDARD
            .decode(value.trim())
            .map_err(|error| format!("invalid {label}: {error}"))?;
        String::from_utf8(decoded).map_err(|error| format!("invalid {label} utf8: {error}"))
    }

    pub fn updater_pubkey() -> Result<String, String> {
        let config: Value =
            serde_json::from_str(RUNE_CONF).map_err(|e| format!("invalid rune.conf.json: {e}"))?;
        config
            .pointer("/updater/pubkey")
            .or_else(|| config.pointer("/plugins/updater/pubkey"))
            .and_then(|v| v.as_str())
            .map(str::to_owned)
            .ok_or_else(|| "updater.pubkey missing in rune.conf.json".to_string())
    }

    fn verify_update_signature(
        data: &[u8],
        signature: &str,
        pubkey: &str,
        expected_version: &str,
    ) -> Result<(), String> {
        let pubkey_text = decode_base64_text("updater pubkey", pubkey)?;
        let public_key = PublicKey::decode(&pubkey_text)
            .map_err(|error| format!("invalid updater pubkey: {error}"))?;
        let signature_text = decode_base64_text("update signature", signature)?;
        let parsed_signature = Signature::decode(&signature_text)
            .map_err(|error| format!("invalid update signature: {error}"))?;
        public_key
            .verify(data, &parsed_signature, true)
            .map_err(|error| format!("update signature verification failed: {error}"))?;
        if let Some(signed) = parsed_signature
            .trusted_comment()
            .split('\t')
            .find_map(|field| field.strip_prefix("version:"))
        {
            let matches = match (parse_semver(signed), parse_semver(expected_version)) {
                (Some(left), Some(right)) => left == right,
                _ => signed == expected_version,
            };
            if !matches {
                return Err(format!(
                    "update signature version mismatch: signed {signed}, expected {expected_version}"
                ));
            }
        }
        Ok(())
    }

    fn updates_dir(root: &Path) -> PathBuf {
        root.join(UPDATES_DIR_NAME)
    }

    pub fn clear_staged_update(root: &Path) {
        let dir = updates_dir(root);
        for name in [
            INSTALLER_FILE_NAME,
            META_FILE_NAME,
            &format!("{INSTALLER_FILE_NAME}{TEMP_SUFFIX}"),
            &format!("{META_FILE_NAME}{TEMP_SUFFIX}"),
        ] {
            let _ = fs::remove_file(dir.join(name));
        }
        let _ = fs::remove_dir(&dir);
    }

    pub fn stage_update(
        root: &Path,
        pubkey: &str,
        manifest: &ManifestData,
        source: &str,
        bytes: &[u8],
    ) -> Result<PathBuf, String> {
        if manifest.version.trim().is_empty() {
            return Err("empty update version".to_string());
        }
        let signature = manifest
            .signature
            .as_deref()
            .ok_or_else(|| "最新版本清单缺少 signature".to_string())?;
        verify_update_signature(bytes, signature, pubkey, &manifest.version)?;
        let dir = updates_dir(root);
        fs::create_dir_all(&dir).map_err(|e| format!("create updates dir: {e}"))?;
        let installer_path = dir.join(INSTALLER_FILE_NAME);
        let meta_path = dir.join(META_FILE_NAME);
        let tmp_installer = dir.join(format!("{INSTALLER_FILE_NAME}{TEMP_SUFFIX}"));
        let tmp_meta = dir.join(format!("{META_FILE_NAME}{TEMP_SUFFIX}"));
        let meta = StagedUpdateMeta {
            version: manifest.version.clone(),
            source: source.to_string(),
            notes: manifest.notes.clone(),
            published_at: manifest.published_at.clone(),
            signature: signature.to_string(),
            size: bytes.len() as u64,
            sha256: sha256_hex(bytes),
            downloaded_at: now_ms(),
        };
        fs::write(&tmp_installer, bytes).map_err(|e| format!("write installer: {e}"))?;
        let meta_json =
            serde_json::to_vec_pretty(&meta).map_err(|e| format!("serialize meta: {e}"))?;
        fs::write(&tmp_meta, meta_json).map_err(|e| format!("write meta: {e}"))?;
        fs::rename(&tmp_installer, &installer_path)
            .map_err(|e| format!("rename installer: {e}"))?;
        fs::rename(&tmp_meta, &meta_path).map_err(|e| format!("rename meta: {e}"))?;
        Ok(installer_path)
    }

    /// Validate a staged update; invalid/stale staging is cleared.
    pub fn load_staged_update(
        root: &Path,
        pubkey: &str,
        current_version: &str,
    ) -> Option<(StagedUpdateMeta, PathBuf)> {
        let dir = updates_dir(root);
        let meta_bytes = fs::read(dir.join(META_FILE_NAME)).ok()?;
        let meta: StagedUpdateMeta = match serde_json::from_slice(&meta_bytes) {
            Ok(meta) => meta,
            Err(_) => {
                clear_staged_update(root);
                return None;
            },
        };
        if !is_newer(&meta.version, current_version) {
            clear_staged_update(root);
            return None;
        }
        let installer_path = dir.join(INSTALLER_FILE_NAME);
        let Ok(data) = fs::read(&installer_path) else {
            clear_staged_update(root);
            return None;
        };
        if data.len() as u64 != meta.size || sha256_hex(&data) != meta.sha256 {
            clear_staged_update(root);
            return None;
        }
        if verify_update_signature(&data, &meta.signature, pubkey, &meta.version).is_err() {
            clear_staged_update(root);
            return None;
        }
        Some((meta, installer_path))
    }

    fn fetch_json(client: &reqwest::blocking::Client, url: &str) -> Result<String, String> {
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

    fn find_update(
        client: &reqwest::blocking::Client,
        current_version: &str,
    ) -> (Option<(ManifestData, String)>, Vec<String>) {
        let target = target_key();
        let mut best: Option<(ManifestData, String)> = None;
        let mut errors = Vec::new();
        for source in UPDATE_SOURCES {
            match fetch_json(client, source).and_then(|body| parse_latest_manifest(&body, target)) {
                Ok(manifest) => {
                    let better = best
                        .as_ref()
                        .map(|(current, _)| is_newer(&manifest.version, &current.version))
                        .unwrap_or(true);
                    if better {
                        best = Some((manifest, source.to_string()));
                    }
                },
                Err(error) => errors.push(error),
            }
        }
        let candidate = best.filter(|(manifest, _)| is_newer(&manifest.version, current_version));
        (candidate, errors)
    }

    fn check_client() -> Result<reqwest::blocking::Client, String> {
        reqwest::blocking::Client::builder()
            .timeout(Duration::from_secs(10))
            .build()
            .map_err(|error| format!("http client: {error}"))
    }

    pub fn check(current_version: &str) -> UpdateCheckView {
        let mut view =
            UpdateCheckView { current_version: current_version.to_string(), ..Default::default() };
        let client = match check_client() {
            Ok(client) => client,
            Err(error) => {
                view.error = Some(error);
                return view;
            },
        };
        let (candidate, errors) = find_update(&client, current_version);
        match candidate {
            Some((manifest, source)) => {
                view.available = true;
                view.version = Some(manifest.version);
                view.notes = manifest.notes;
                view.published_at = manifest.published_at;
                view.source = Some(source);
                view.install_url = manifest.url;
                view.downloaded = false;
            },
            None => {
                if !errors.is_empty() && errors.len() == UPDATE_SOURCES.len() {
                    view.error = Some(errors.join("；"));
                }
            },
        }
        view
    }

    /// Startup recovery: inspect the staged update without any network access.
    pub fn staged_check(data_root: &str, current_version: &str) -> UpdateCheckView {
        let mut view =
            UpdateCheckView { current_version: current_version.to_string(), ..Default::default() };
        let Ok(pubkey) = updater_pubkey() else {
            return view;
        };
        if let Some((meta, _)) = load_staged_update(Path::new(data_root), &pubkey, current_version)
        {
            view.available = true;
            view.version = Some(meta.version);
            view.notes = meta.notes;
            view.published_at = meta.published_at;
            view.source = Some(meta.source);
            view.downloaded = true;
            view.install_ready = true;
            view.action_note = Some("已从暂存恢复通过校验的更新包".to_string());
        }
        view
    }

    pub fn check_with_root(data_root: &str, current_version: &str) -> UpdateCheckView {
        let mut view = check(current_version);
        if let Ok(pubkey) = updater_pubkey()
            && let Some((meta, _)) =
                load_staged_update(Path::new(data_root), &pubkey, current_version)
            && view.version.as_deref() == Some(meta.version.as_str())
        {
            view.downloaded = true;
            view.install_ready = true;
        }
        view
    }

    static PROGRESS: OnceLock<Mutex<DownloadProgress>> = OnceLock::new();
    static CANCEL: AtomicBool = AtomicBool::new(false);

    fn progress_slot() -> &'static Mutex<DownloadProgress> {
        PROGRESS.get_or_init(|| Mutex::new(DownloadProgress::default()))
    }

    pub fn progress() -> DownloadProgress {
        progress_slot().lock().map(|guard| guard.clone()).unwrap_or_default()
    }

    fn update_progress(f: impl FnOnce(&mut DownloadProgress)) {
        if let Ok(mut guard) = progress_slot().lock() {
            guard.generation = guard.generation.saturating_add(1);
            f(&mut guard);
        }
    }

    pub fn cancel_download() {
        CANCEL.store(true, Ordering::SeqCst);
        update_progress(|p| p.cancel_requested = true);
    }

    pub fn download_update(
        data_root: &str,
        current_version: &str,
    ) -> Result<UpdateCheckView, String> {
        let root = Path::new(data_root);
        let client = check_client()?;
        let (candidate, errors) = find_update(&client, current_version);
        let Some((manifest, source)) = candidate else {
            let mut view = check(current_version);
            if errors.len() == UPDATE_SOURCES.len() {
                view.error = Some(errors.join("；"));
            }
            return Ok(view);
        };
        if manifest.url.is_none() || manifest.signature.is_none() {
            return Err("latest.json 缺少当前平台的 url 或 signature".to_string());
        }
        let pubkey = updater_pubkey()?;
        let download_client = reqwest::blocking::Client::builder()
            .timeout(Duration::from_secs(900))
            .build()
            .map_err(|e| format!("download client: {e}"))?;
        let mut response = download_client
            .get(manifest.url.as_deref().unwrap_or_default())
            .send()
            .map_err(|e| format!("下载更新包失败：{e}"))?;
        if !response.status().is_success() {
            return Err(format!("下载更新包 HTTP {}", response.status().as_u16()));
        }
        let total = response.content_length();
        CANCEL.store(false, Ordering::SeqCst);
        update_progress(|p| {
            p.active = true;
            p.downloaded = 0;
            p.total = total;
            p.cancel_requested = false;
        });
        let mut bytes = Vec::new();
        let mut buffer = [0u8; 64 * 1024];
        let download_result: Result<(), String> = loop {
            if CANCEL.load(Ordering::SeqCst) {
                break Err("更新下载已取消".to_string());
            }
            match response.read(&mut buffer) {
                Ok(0) => break Ok(()),
                Ok(read) => {
                    bytes.extend_from_slice(&buffer[..read]);
                    let downloaded = bytes.len() as u64;
                    update_progress(|p| p.downloaded = downloaded);
                },
                Err(error) => break Err(format!("读取更新包失败：{error}")),
            }
        };
        update_progress(|p| {
            p.active = false;
            p.cancel_requested = false;
        });
        if let Err(error) = download_result {
            if CANCEL.load(Ordering::SeqCst) {
                CANCEL.store(false, Ordering::SeqCst);
            }
            return Err(error);
        }
        let install_ready = stage_update(root, &pubkey, &manifest, &source, &bytes).is_ok();
        let mut view = UpdateCheckView {
            current_version: current_version.to_string(),
            available: true,
            version: Some(manifest.version),
            notes: manifest.notes,
            published_at: manifest.published_at,
            source: Some(source),
            install_url: manifest.url,
            downloaded: install_ready,
            install_ready,
            error: if install_ready {
                None
            } else {
                Some("更新包签名或暂存校验失败".to_string())
            },
            action_note: if install_ready {
                Some("更新包已下载并通过签名校验".to_string())
            } else {
                None
            },
        };
        if !install_ready {
            clear_staged_update(root);
            view.downloaded = false;
        }
        Ok(view)
    }

    pub fn append_install_failure_record(
        log_dir: &Path,
        fields: &[(&str, &str)],
    ) -> std::io::Result<()> {
        use std::io::Write;
        let path = log_dir.join("update-install-failure.log");
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let mut file = std::fs::OpenOptions::new().create(true).append(true).open(&path)?;
        writeln!(file, "[update-install-failure]")?;
        for (key, value) in fields {
            writeln!(file, "{key}={value}")?;
        }
        Ok(())
    }

    pub fn install_update(
        data_root: &str,
        current_version: &str,
        log_dir: &str,
    ) -> Result<UpdateCheckView, String> {
        match install_staged(data_root, current_version) {
            Ok(version) => Ok(UpdateCheckView {
                current_version: current_version.to_string(),
                available: true,
                version: Some(version.clone()),
                downloaded: true,
                install_ready: true,
                action_note: Some(format!("已启动安装器 {version}")),
                ..Default::default()
            }),
            Err(error) => {
                if !log_dir.trim().is_empty() {
                    let _ = append_install_failure_record(
                        Path::new(log_dir),
                        &[
                            ("stage", "launch"),
                            ("fromVersion", current_version),
                            ("error", error.as_str()),
                        ],
                    );
                }
                Err(error)
            },
        }
    }

    pub fn install_staged(data_root: &str, current_version: &str) -> Result<String, String> {
        let root = Path::new(data_root);
        let pubkey = updater_pubkey()?;
        let Some((meta, installer)) = load_staged_update(root, &pubkey, current_version) else {
            return Err("没有已校验的暂存更新包".to_string());
        };
        let mut command = std::process::Command::new(&installer);
        command.args(["/P", "/UPDATE", "/R", "/ARGS"]);
        command
            .env("ADL_UPDATE_FROM_VERSION", current_version)
            .env("ADL_UPDATE_TO_VERSION", &meta.version);
        command.spawn().map_err(|error| format!("启动安装器失败：{error}"))?;
        Ok(meta.version)
    }
}

#[cfg(test)]
pub use native::{
    append_install_failure_record, clear_staged_update, stage_update, updater_pubkey,
};
#[cfg(not(target_arch = "wasm32"))]
pub use native::{
    cancel_download, check_with_root, download_update, install_update, progress, staged_check,
};

#[cfg(target_arch = "wasm32")]
pub fn check(current_version: &str) -> UpdateCheckView {
    UpdateCheckView {
        current_version: current_version.to_string(),
        error: Some("浏览器模式暂不支持更新检查，请在桌面端执行".to_string()),
        ..Default::default()
    }
}

#[cfg(target_arch = "wasm32")]
pub fn check_with_root(_data_root: &str, current_version: &str) -> UpdateCheckView {
    check(current_version)
}

#[cfg(target_arch = "wasm32")]
pub fn staged_check(_data_root: &str, current_version: &str) -> UpdateCheckView {
    UpdateCheckView { current_version: current_version.to_string(), ..Default::default() }
}

#[cfg(target_arch = "wasm32")]
pub fn progress() -> DownloadProgress {
    DownloadProgress::default()
}

#[cfg(target_arch = "wasm32")]
pub fn cancel_download() {}

#[cfg(target_arch = "wasm32")]
pub fn download_update(_data_root: &str, current_version: &str) -> Result<UpdateCheckView, String> {
    Ok(check(current_version))
}

#[cfg(target_arch = "wasm32")]
pub fn install_update(
    _data_root: &str,
    current_version: &str,
    _log_dir: &str,
) -> Result<UpdateCheckView, String> {
    Ok(check(current_version))
}

#[cfg(target_arch = "wasm32")]
pub fn install_staged(_data_root: &str, _current_version: &str) -> Result<String, String> {
    Err("浏览器模式不支持安装更新，请在桌面端执行".to_string())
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
        let manifest = parse_latest_manifest(body, "windows-x86_64").unwrap();
        assert_eq!(manifest.version, "0.2.0");
        assert_eq!(manifest.notes.as_deref(), Some("## Changes\n- fix"));
        assert_eq!(manifest.published_at.as_deref(), Some("2026-12-30T00:00:00Z"));
        assert_eq!(manifest.url.as_deref(), Some("https://example.test/adlo.exe"));
        assert_eq!(manifest.signature.as_deref(), Some("sig"));
        assert!(parse_latest_manifest("{}", "windows-x86_64").is_err());
        assert!(parse_latest_manifest("not json", "windows-x86_64").is_err());
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn updater_pubkey_comes_from_rune_config() {
        let pubkey = updater_pubkey().expect("rune.conf.json pubkey");
        assert!(!pubkey.is_empty());
        let decoded =
            base64::Engine::decode(&base64::engine::general_purpose::STANDARD, pubkey.trim())
                .expect("pubkey base64");
        let text = String::from_utf8(decoded).expect("pubkey utf8");
        assert!(text.contains("minisign public key"), "{text}");
    }

    #[test]
    fn download_progress_label_and_percent() {
        let progress = DownloadProgress {
            active: true,
            downloaded: 512,
            total: Some(1024),
            cancel_requested: false,
            generation: 3,
        };
        assert_eq!(progress.percent(), Some(50));
        assert!(progress.label().contains("50%"));
        assert!(progress.label().contains("512 / 1024"));
        let unknown = DownloadProgress { downloaded: 256, active: true, ..Default::default() };
        assert_eq!(unknown.percent(), None);
        assert!(unknown.label().contains("256 字节"));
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

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn staged_check_without_staged_update_reports_current_version() {
        let dir = std::env::temp_dir().join(format!("adlo-rune-staged-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let view = staged_check(&dir.display().to_string(), "1.2.3");
        assert_eq!(view.current_version, "1.2.3");
        assert!(!view.available);
        assert!(!view.downloaded);
        assert!(view.error.is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn install_failure_record_appends_diagnostic_block() {
        let dir = std::env::temp_dir().join(format!("adlo-rune-updatelog-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        append_install_failure_record(
            &dir,
            &[("stage", "launch"), ("fromVersion", "1.0.0"), ("error", "spawn failed")],
        )
        .expect("write failure record");
        let content = std::fs::read_to_string(dir.join("update-install-failure.log")).unwrap();
        assert!(content.contains("[update-install-failure]"));
        assert!(content.contains("stage=launch"));
        assert!(content.contains("error=spawn failed"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn stage_update_rejects_invalid_signature_and_clears_staged() {
        let dir = std::env::temp_dir().join(format!("adlo-rune-update-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let manifest = ManifestData {
            version: "9.9.9".into(),
            notes: None,
            published_at: None,
            url: Some("https://example.test/a.exe".into()),
            signature: Some("bm90LWEtc2lnbmF0dXJl".into()),
        };
        let result = stage_update(&dir, "not-a-pubkey", &manifest, "gitee", b"installer-bytes");
        assert!(result.is_err());
        assert!(!dir.join("updates").join("installer.exe").exists());
        clear_staged_update(&dir);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
