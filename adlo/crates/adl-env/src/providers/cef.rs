//! `cef` provider: Adlo Browser Engine (CEF 158 OSR sidecar) hosted install.
//!
//! Detection checks the hosted install under `env-hosted/cef/<full-version>/`.
//! Installation reads an Adlo release index (`file:` for local/development
//! sources or an http(s) URL), verifies the archive size and SHA-256 against
//! the baseline/trust rule, unpacks it and atomically selects the version.

use std::path::{Path, PathBuf};
use std::time::Duration;

use adl_download_source::DownloadSourceConfig;
use adl_errors::AppError;
use adl_hosted::{ProgressPhase, ProgressTask, swap_into_place};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::UninstallOutcome;
use crate::baseline::CefBaseline;

/// `HostedVersions` name shared with `env-deps.json` (`hosted.name`).
pub const HOSTED_NAME: &str = "env-hosted/cef";
/// Marker inside each installed version dir (same as manifest `hosted.marker`).
pub const MARKER_REL: &str = "Adlo Browser Engine/adlo-browser-engine.exe";
const REQUIRED_REL_JSON: &str = include_str!("../../../../resources/cef-required-files.json");

/// Engine binary and runtime assets required for a usable hosted install.
fn required_rel() -> Vec<&'static str> {
    serde_json::from_str(REQUIRED_REL_JSON).expect("bundled cef-required-files.json parses")
}

/// Release index target key for the first supported platform.
const TARGET_WINDOWS_X64: &str = "windows-x64";

/// System-side detection outcome (same shape as `node`/`git`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Detection {
    pub available: bool,
    pub version: Option<String>,
    pub path: Option<String>,
}

impl Detection {
    fn unavailable() -> Self {
        Self { available: false, version: None, path: None }
    }
}

/// Hosted install outcome.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Installed {
    pub version: String,
    pub path: String,
}

/// Inputs for [`install`].
#[derive(Debug, Clone, Copy)]
pub struct InstallConfig<'a> {
    pub data_dir: &'a Path,
    pub baseline: &'a CefBaseline,
    pub download: &'a DownloadSourceConfig,
}

/// Engine version: CEF three-part version plus protocol revision (`158.0.7.77`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version {
    pub cef: [u32; 3],
    pub revision: u32,
}

impl Version {
    /// Parse a 4-part engine version (`158.0.7.77` or `158.0.7-77`).
    pub fn parse(s: &str) -> Option<Self> {
        let parts: Vec<&str> = s.trim().split(['.', '-']).collect();
        if parts.len() != 4 {
            return None;
        }
        let mut numbers = parts.iter().map(|p| p.parse::<u32>().ok());
        let cef = [numbers.next()??, numbers.next()??, numbers.next()??];
        let revision = numbers.next()??;
        Some(Self { cef, revision })
    }

    /// Parse the three-part CEF version (`158.0.7`) without engine revision.
    pub fn parse_cef(s: &str) -> Option<[u32; 3]> {
        let parts: Vec<&str> = s.trim().split('.').collect();
        if parts.len() != 3 {
            return None;
        }
        let mut numbers = parts.iter().map(|p| p.parse::<u32>().ok());
        Some([numbers.next()??, numbers.next()??, numbers.next()??])
    }
}

impl std::fmt::Display for Version {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}.{}.{}.{}", self.cef[0], self.cef[1], self.cef[2], self.revision)
    }
}

fn installed_dir(data_dir: &Path) -> PathBuf {
    data_dir.join(HOSTED_NAME).join("installed")
}

fn version_dir(data_dir: &Path, version: &str) -> PathBuf {
    installed_dir(data_dir).join(version)
}

fn selected_file(data_dir: &Path) -> PathBuf {
    data_dir.join(HOSTED_NAME).join("selected.txt")
}

fn read_selected(data_dir: &Path) -> Option<String> {
    let raw = std::fs::read_to_string(selected_file(data_dir)).ok()?;
    let version = raw.trim().to_string();
    // 4-part engine versions are not strict semver; reject path separators and
    // require the same 4-part shape + a complete install.
    let parsed = Version::parse(&version)?;
    (is_complete(&version_dir(data_dir, &parsed.to_string()))).then_some(parsed.to_string())
}

fn trust_marker(rule: &str, sha256: &str) -> String {
    format!("rule={} sha256={sha256}", rule.trim())
}

fn marker_accepts(marker: &str, baseline: &CefBaseline) -> bool {
    let marker = marker.trim();
    let Some(rule) = marker.strip_prefix("rule=").and_then(|rest| rest.split_whitespace().next())
    else {
        return false;
    };
    if rule != baseline.trust.trim() {
        return false;
    }
    let Some(sha) = marker.split_whitespace().find_map(|part| part.strip_prefix("sha256=")) else {
        return false;
    };
    if !super::is_sha256_hex(sha) {
        return false;
    }
    validate_trust(&baseline.trust, sha).is_ok()
        && baseline.sha256.as_deref().is_none_or(|pinned| pinned.eq_ignore_ascii_case(sha))
}

fn version_trusted(data_dir: &Path, version: &str, baseline: &CefBaseline) -> bool {
    let marker = version_dir(data_dir, version).join("trust");
    std::fs::read_to_string(marker).is_ok_and(|text| marker_accepts(&text, baseline))
}

fn write_selected(data_dir: &Path, version: &str) -> Result<(), AppError> {
    let path = selected_file(data_dir);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| AppError::Io(format!("create {}: {e}", parent.display())))?;
    }
    std::fs::write(&path, version)
        .map_err(|e| AppError::Io(format!("write {}: {e}", path.display())))
}

fn is_complete(version_dir: &Path) -> bool {
    required_rel().iter().all(|rel| version_dir.join(rel).is_file())
}

fn installed_versions(data_dir: &Path) -> Vec<Version> {
    let Ok(entries) = std::fs::read_dir(installed_dir(data_dir)) else {
        return Vec::new();
    };
    let mut versions: Vec<Version> = entries
        .flatten()
        .filter_map(|entry| Version::parse(&entry.file_name().to_string_lossy()))
        .filter(|v| is_complete(&version_dir(data_dir, &v.to_string())))
        .collect();
    versions.sort();
    versions
}

/// Absolute marker path for the hosted engine `version` (no existence check).
pub fn host_bin_path(data_dir: &Path, version: &str) -> PathBuf {
    version_dir(data_dir, version).join(MARKER_REL)
}

/// A complete selected hosted install; incomplete installs are unavailable.
#[cfg(test)]
pub fn detect(data_dir: &Path) -> Detection {
    let Some(selected) = read_selected(data_dir) else {
        return Detection::unavailable();
    };
    Detection {
        available: true,
        version: Some(selected.clone()),
        path: Some(host_bin_path(data_dir, &selected).to_string_lossy().into_owned()),
    }
}

/// Detection that also requires the install trust marker to match `baseline`.
pub fn detect_with_baseline(data_dir: &Path, baseline: &CefBaseline) -> Detection {
    let Some(selected) = read_selected(data_dir) else {
        return Detection::unavailable();
    };
    if !version_trusted(data_dir, &selected, baseline) {
        return Detection::unavailable();
    }
    Detection {
        available: true,
        version: Some(selected.clone()),
        path: Some(host_bin_path(data_dir, &selected).to_string_lossy().into_owned()),
    }
}

/// Whether an installed full version meets the baseline: same engine protocol
/// revision and CEF version at or above the pinned build.
pub fn meets_baseline(installed: Option<&str>, baseline: &CefBaseline) -> bool {
    let (Some(installed), Some(floor)) =
        (installed.and_then(Version::parse), Version::parse_cef(&baseline.version))
    else {
        return false;
    };
    installed.revision == baseline.engine_revision && installed.cef >= floor
}

fn bad(msg: impl Into<String>) -> AppError {
    AppError::InvalidInput(msg.into())
}

#[derive(Debug, Clone, Deserialize)]
struct CefIndex {
    version: String,
    targets: std::collections::BTreeMap<String, CefArtifact>,
}

#[derive(Debug, Clone, Deserialize)]
struct CefArtifact {
    url: String,
    size: u64,
    sha256: String,
}

fn file_url_to_path(url: &str) -> PathBuf {
    let stripped = url.strip_prefix("file://").unwrap_or(url);
    // `file:///C:/...` leaves `/C:/...`; strip the leading slash before a drive letter.
    let bytes = stripped.as_bytes();
    if bytes.len() >= 3 && bytes[0] == b'/' && bytes[2] == b':' {
        PathBuf::from(&stripped[1..])
    } else {
        PathBuf::from(stripped)
    }
}

fn is_local_url(url: &str) -> bool {
    url.starts_with("file://") || !url.contains("://")
}

async fn read_text(url: &str, download: &DownloadSourceConfig) -> Result<String, AppError> {
    if is_local_url(url) {
        let path = file_url_to_path(url);
        return std::fs::read_to_string(&path)
            .map_err(|e| AppError::Io(format!("read cef index {}: {e}", path.display())));
    }
    let client =
        adl_download_source::build_http_client_with_timeout(download, Duration::from_secs(15))
            .await?;
    let resp = client
        .get(url)
        .send()
        .await
        .map_err(|e| AppError::Network(format!("fetch cef index {url}: {e}")))?;
    if !resp.status().is_success() {
        return Err(AppError::Network(format!("fetch cef index {url}: HTTP {}", resp.status())));
    }
    resp.text().await.map_err(|e| AppError::Network(format!("read cef index {url}: {e}")))
}

fn resolve_artifact_url(index_url: &str, artifact_url: &str) -> String {
    if artifact_url.contains("://")
        || is_local_url(artifact_url) && Path::new(artifact_url).is_absolute()
    {
        return artifact_url.to_string();
    }
    if is_local_url(index_url) {
        let base = file_url_to_path(index_url);
        return base
            .parent()
            .unwrap_or_else(|| Path::new("."))
            .join(artifact_url)
            .to_string_lossy()
            .into_owned();
    }
    match index_url.rsplit_once('/') {
        Some((prefix, _)) => format!("{prefix}/{artifact_url}"),
        None => artifact_url.to_string(),
    }
}

fn validate_trust(trust: &str, expected_sha: &str) -> Result<(), AppError> {
    let trust = trust.trim();
    if trust.is_empty() {
        return Err(bad("cef trust rule is not configured"));
    }
    if trust == "local" || trust == "index" {
        return Ok(());
    }
    if let Some(pinned) = trust.strip_prefix("sha256:") {
        let pinned: Vec<&str> =
            pinned.split(',').map(str::trim).filter(|s| !s.is_empty()).collect();
        if pinned.iter().any(|hash| hash.eq_ignore_ascii_case(expected_sha)) {
            return Ok(());
        }
        return Err(bad("cef archive is not trusted by the sha256 rule"));
    }
    Err(bad(format!("cef trust rule is not supported: {trust}")))
}

async fn download_to_archive(
    url: &str,
    dest: &Path,
    expected_sha: &str,
    expected_size: u64,
    download: &DownloadSourceConfig,
    reporter: &ProgressTask,
) -> Result<(), AppError> {
    if is_local_url(url) {
        let src = file_url_to_path(url);
        let bytes = tokio::fs::read(&src)
            .await
            .map_err(|e| AppError::Io(format!("read cef archive {}: {e}", src.display())))?;
        if bytes.len() as u64 != expected_size {
            return Err(bad(format!(
                "cef archive size mismatch for {url}: expected {expected_size}, got {}",
                bytes.len()
            )));
        }
        reporter.update(
            ProgressPhase::Installing,
            Some(89),
            bytes.len() as u64,
            bytes.len() as u64,
            false,
        );
        tokio::fs::write(dest, &bytes)
            .await
            .map_err(|e| AppError::Io(format!("write cef archive {}: {e}", dest.display())))?;
        reporter.update(
            ProgressPhase::Finalizing,
            Some(90),
            bytes.len() as u64,
            bytes.len() as u64,
            false,
        );
        let digest = Sha256::digest(&bytes);
        let actual: String = digest.iter().map(|b| format!("{b:02x}")).collect();
        if !actual.eq_ignore_ascii_case(expected_sha) {
            return Err(bad(format!(
                "checksum mismatch for {url}: expected {expected_sha}, got {actual}"
            )));
        }
        return Ok(());
    }
    let client = adl_download_source::build_binary_http_client(download).await?;
    let file = tokio::fs::File::create(dest)
        .await
        .map_err(|e| AppError::Io(format!("create {}: {e}", dest.display())))?;
    let receipt = super::download_to_sink(&client, url, file, reporter).await?;
    if !receipt.sha256.eq_ignore_ascii_case(expected_sha) {
        return Err(bad(format!(
            "checksum mismatch for {url}: expected {expected_sha}, got {}",
            receipt.sha256
        )));
    }
    let actual_size = tokio::fs::metadata(dest)
        .await
        .map_err(|e| AppError::Io(format!("read cef archive metadata {}: {e}", dest.display())))?
        .len();
    if actual_size != expected_size {
        return Err(bad(format!(
            "cef archive size mismatch for {url}: expected {expected_size}, got {actual_size}"
        )));
    }
    Ok(())
}

fn extract_zip(archive: &Path, staging: &Path) -> Result<(), AppError> {
    let file = std::fs::File::open(archive).map_err(|e| {
        AppError::InvalidInput(format!("open cef archive {}: {e}", archive.display()))
    })?;
    let mut zip = zip::ZipArchive::new(file)
        .map_err(|e| AppError::InvalidInput(format!("open cef zip {}: {e}", archive.display())))?;
    for i in 0..zip.len() {
        let mut entry = zip
            .by_index(i)
            .map_err(|e| AppError::InvalidInput(format!("read cef zip entry: {e}")))?;
        let Some(rel) = entry.enclosed_name() else {
            return Err(bad("cef archive contains an unsafe path"));
        };
        let out = staging.join(rel);
        if entry.is_dir() {
            std::fs::create_dir_all(&out)
                .map_err(|e| AppError::Io(format!("create {}: {e}", out.display())))?;
            continue;
        }
        if let Some(parent) = out.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| AppError::Io(format!("create {}: {e}", parent.display())))?;
        }
        let mut sink = std::fs::File::create(&out)
            .map_err(|e| AppError::Io(format!("create {}: {e}", out.display())))?;
        std::io::copy(&mut entry, &mut sink)
            .map_err(|e| AppError::Io(format!("extract {}: {e}", out.display())))?;
    }
    // Archives may wrap the engine directory in a single top-level folder;
    // unwrap it when the marker is not at the staging root.
    if !staging.join(MARKER_REL).is_file() {
        let top_dirs: Vec<PathBuf> = std::fs::read_dir(staging)
            .map_err(|e| AppError::Io(format!("read {}: {e}", staging.display())))?
            .filter_map(|entry| entry.ok())
            .map(|entry| entry.path())
            .filter(|path| path.is_dir())
            .collect();
        if top_dirs.len() == 1 {
            let nested = top_dirs[0].clone();
            if nested.join(MARKER_REL).is_file() {
                for child in std::fs::read_dir(&nested)
                    .map_err(|e| AppError::Io(format!("read {}: {e}", nested.display())))?
                    .filter_map(|entry| entry.ok())
                {
                    let target = staging.join(child.file_name());
                    std::fs::rename(child.path(), target)
                        .map_err(|e| AppError::Io(format!("unwrap cef archive: {e}")))?;
                }
                let _ = std::fs::remove_dir(&nested);
            }
        }
    }
    if !is_complete(staging) {
        let missing: Vec<&str> =
            required_rel().into_iter().filter(|rel| !staging.join(rel).is_file()).collect();
        return Err(bad(format!(
            "cef archive lacks required engine files: {}",
            missing.join(", ")
        )));
    }
    Ok(())
}

/// Remove the hosted engine `version`; falls back to the highest remaining one.
pub fn uninstall(data_dir: &Path, version: &str) -> Result<UninstallOutcome, AppError> {
    let Some(parsed) = Version::parse(version) else {
        return Err(bad("invalid-version"));
    };
    let version = parsed.to_string();
    if !is_complete(&version_dir(data_dir, &version)) {
        return Err(bad("not-hosted"));
    }
    let was_selected = read_selected(data_dir).as_deref() == Some(version.as_str());
    let target = version_dir(data_dir, &version);
    std::fs::remove_dir_all(&target)
        .map_err(|e| AppError::Io(format!("remove {}: {e}", target.display())))?;
    let selected = if was_selected {
        let next = installed_versions(data_dir).into_iter().max().map(|v| v.to_string());
        match &next {
            Some(v) => write_selected(data_dir, v)?,
            None => match std::fs::remove_file(selected_file(data_dir)) {
                Ok(()) => {},
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {},
                Err(e) => {
                    return Err(AppError::Io(format!(
                        "remove {}: {e}",
                        selected_file(data_dir).display()
                    )));
                },
            },
        }
        next
    } else {
        read_selected(data_dir)
    };
    Ok(UninstallOutcome { removed: version.to_string(), selected })
}

/// Install the pinned engine version from the Adlo release index.
pub async fn install(
    cfg: &InstallConfig<'_>,
    reporter: &ProgressTask,
) -> Result<Installed, AppError> {
    let baseline = cfg.baseline;
    let full_version = baseline.full_version();
    reporter.begin_with("env-cef-install", &format!("cef {full_version}"), false);
    let result = install_inner(cfg, reporter, &full_version).await;
    if let Err(err) = &result {
        reporter.set_error(&err.to_string());
    }
    result
}

async fn install_inner(
    cfg: &InstallConfig<'_>,
    reporter: &ProgressTask,
    full_version: &str,
) -> Result<Installed, AppError> {
    let baseline = cfg.baseline;
    if baseline.source.trim().is_empty() {
        return Err(bad("cef release source is not configured"));
    }
    let index_text = read_text(baseline.source.trim(), cfg.download).await?;
    let index: CefIndex = serde_json::from_str(&index_text)
        .map_err(|e| AppError::InvalidInput(format!("parse cef release index: {e}")))?;
    let served = Version::parse(&index.version)
        .ok_or_else(|| bad(format!("bad cef index version {}", index.version)))?;
    let expected = Version::parse(full_version)
        .ok_or_else(|| bad(format!("bad cef baseline version {full_version}")))?;
    if served.revision != expected.revision || served.cef < expected.cef {
        return Err(bad(format!("cef release index serves {served}, expected {expected}")));
    }
    let target = if cfg!(all(windows, target_arch = "x86_64")) {
        TARGET_WINDOWS_X64
    } else {
        return Err(bad("cef engine is not published for this platform yet"));
    };
    let artifact = index
        .targets
        .get(target)
        .ok_or_else(|| bad(format!("cef release index has no {target} target")))?;
    if artifact.size == 0 || artifact.size > 512 * 1024 * 1024 {
        return Err(bad("cef archive size is out of range"));
    }
    if !super::is_sha256_hex(&artifact.sha256) {
        return Err(bad("cef archive sha256 is invalid"));
    }
    let expected_sha = baseline.sha256.as_deref().unwrap_or(&artifact.sha256);
    if !expected_sha.eq_ignore_ascii_case(&artifact.sha256) {
        return Err(bad("cef release index sha256 disagrees with the pinned baseline"));
    }
    validate_trust(&baseline.trust, expected_sha)?;

    let nonce = super::nonce();
    let tmp_root = std::env::temp_dir().join(format!("adl-cef-install-{nonce}"));
    std::fs::create_dir_all(&tmp_root)
        .map_err(|e| AppError::Io(format!("create {}: {e}", tmp_root.display())))?;
    let archive = tmp_root.join("cef-engine.zip");
    let staging = tmp_root.join("staging");
    std::fs::create_dir_all(&staging)
        .map_err(|e| AppError::Io(format!("create {}: {e}", staging.display())))?;
    let url = resolve_artifact_url(baseline.source.trim(), &artifact.url);
    let result = async {
        download_to_archive(&url, &archive, expected_sha, artifact.size, cfg.download, reporter)
            .await?;
        if reporter.is_cancelled() {
            return Err(AppError::Cancelled("cef install cancelled".into()));
        }
        let archive_owned = archive.clone();
        let staging_owned = staging.clone();
        tokio::task::spawn_blocking(move || extract_zip(&archive_owned, &staging_owned))
            .await
            .map_err(|e| AppError::Io(format!("cef extract task failed: {e}")))??;
        if reporter.is_cancelled() {
            return Err(AppError::Cancelled("cef install cancelled".into()));
        }
        let data_dir = cfg.data_dir.to_path_buf();
        let version_owned = full_version.to_string();
        let trust_marker = trust_marker(&baseline.trust, expected_sha);
        let staging_owned = staging.clone();
        let installed = tokio::task::spawn_blocking(move || -> Result<Installed, AppError> {
            let target = version_dir(&data_dir, &version_owned);
            swap_into_place(&staging_owned, &target)?;
            std::fs::write(target.join("trust"), trust_marker)
                .map_err(|e| AppError::Io(format!("write cef trust marker: {e}")))?;
            write_selected(&data_dir, &version_owned)?;
            Ok(Installed {
                version: version_owned.clone(),
                path: host_bin_path(&data_dir, &version_owned).to_string_lossy().into_owned(),
            })
        })
        .await
        .map_err(|e| AppError::Io(format!("cef adopt task failed: {e}")))??;
        Ok(installed)
    }
    .await;
    let _ = std::fs::remove_dir_all(&tmp_root);
    if result.is_ok() {
        reporter.finish();
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn nanos() -> u128 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or_default()
    }

    fn baseline_for(sha: &str, source: &str) -> CefBaseline {
        CefBaseline {
            version: "158.0.7".into(),
            engine_revision: 77,
            cef_build: "158.1.0".into(),
            source: source.into(),
            trust: "local".into(),
            sha256: Some(sha.into()),
        }
    }

    fn write_engine_zip(path: &Path) -> String {
        let file = std::fs::File::create(path).expect("create zip");
        let mut zip = zip::ZipWriter::new(file);
        let options = zip::write::SimpleFileOptions::default();
        for rel in required_rel() {
            zip.start_file(rel, options).expect("start file");
            zip.write_all(rel.as_bytes()).expect("write");
        }
        zip.finish().expect("finish zip");
        let bytes = std::fs::read(path).expect("read zip");
        let digest = Sha256::digest(&bytes);
        digest.iter().map(|b| format!("{b:02x}")).collect()
    }

    #[test]
    fn version_roundtrip_and_baseline() {
        let v = Version::parse("158.0.7.77").unwrap();
        assert_eq!(v.to_string(), "158.0.7.77");
        assert!(Version::parse("158.0.7").is_none());
        let base = CefBaseline {
            version: "158.0.7".into(),
            engine_revision: 77,
            cef_build: "158.1.0".into(),
            source: String::new(),
            trust: String::new(),
            sha256: None,
        };
        assert!(meets_baseline(Some("158.0.7.77"), &base));
        assert!(meets_baseline(Some("158.0.8.77"), &base));
        assert!(!meets_baseline(Some("158.0.7.76"), &base));
        assert!(!meets_baseline(Some("158.0.6.77"), &base));
        assert!(!meets_baseline(None, &base));
    }

    #[test]
    fn incomplete_engine_without_resource_pak_is_rejected() {
        let tmp = std::env::temp_dir().join(format!("adl_cef_incomplete_{}", nanos()));
        let dir = tmp.join("Adlo Browser Engine");
        std::fs::create_dir_all(&dir).unwrap();
        for rel in required_rel() {
            let path = tmp.join(rel);
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent).unwrap();
            }
            std::fs::write(&path, b"x").unwrap();
        }
        assert!(is_complete(&tmp));
        std::fs::remove_file(tmp.join("Adlo Browser Engine/resources.pak")).unwrap();
        assert!(!is_complete(&tmp));
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn extract_zip_reports_missing_required_files() {
        let tmp = std::env::temp_dir().join(format!("adl_cef_zip_missing_{}", nanos()));
        std::fs::create_dir_all(&tmp).unwrap();
        let archive = tmp.join("engine.zip");
        let file = std::fs::File::create(&archive).expect("create zip");
        let mut zip = zip::ZipWriter::new(file);
        let options = zip::write::SimpleFileOptions::default();
        for rel in required_rel() {
            if rel == "Adlo Browser Engine/resources.pak" {
                continue;
            }
            zip.start_file(rel, options).expect("start file");
            zip.write_all(rel.as_bytes()).expect("write");
        }
        zip.finish().expect("finish zip");
        let staging = tmp.join("staging");
        std::fs::create_dir_all(&staging).unwrap();
        let err = extract_zip(&archive, &staging).expect_err("incomplete archive must fail");
        assert!(err.to_string().contains("Adlo Browser Engine/resources.pak"), "{err}");
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn manifest_hosted_matches_provider_marker() {
        let descriptor = crate::deps::require("cef").expect("cef descriptor");
        assert_eq!(descriptor.hosted.as_ref().unwrap().name, HOSTED_NAME);
        assert_eq!(descriptor.hosted.as_ref().unwrap().marker, MARKER_REL);
        assert!(descriptor.installable);
        assert!(descriptor.supports_host());
        assert!(!descriptor.supports_custom_path());
        assert!(descriptor.recheckable);
    }

    #[test]
    fn detect_missing_is_unavailable() {
        let tmp = std::env::temp_dir().join(format!("adl_cef_missing_{}", nanos()));
        let det = detect(&tmp);
        assert!(!det.available);
        assert!(det.version.is_none());
    }

    #[tokio::test]
    async fn install_rejects_sha_mismatch_and_keeps_selected() {
        let tmp = std::env::temp_dir().join(format!("adl_cef_badsha_{}", nanos()));
        std::fs::create_dir_all(&tmp).unwrap();
        let archive = tmp.join("engine.zip");
        let _sha = write_engine_zip(&archive);
        let wrong = "0".repeat(64);
        let index = serde_json::json!({
            "version": "158.0.7-77",
            "targets": {
                "windows-x64": {
                    "url": "engine.zip",
                    "size": std::fs::metadata(&archive).unwrap().len(),
                    "sha256": wrong,
                }
            }
        });
        let index_path = tmp.join("index.json");
        std::fs::write(&index_path, index.to_string()).unwrap();
        let mut baseline = baseline_for(&wrong, &index_path.to_string_lossy());
        baseline.trust = "local".into();
        let data = tmp.join("data");
        let download = DownloadSourceConfig::default();
        let reporter = ProgressTask::new();
        let err = install(
            &InstallConfig { data_dir: &data, baseline: &baseline, download: &download },
            &reporter,
        )
        .await
        .expect_err("mismatched sha must fail");
        assert!(err.to_string().contains("checksum mismatch"), "{err}");
        let det = detect(&data);
        assert!(!det.available, "failed install must not leave a selected version");
        let _ = std::fs::remove_dir_all(&tmp);
        // Also verify the correct hash installs and detects.
        let tmp2 = std::env::temp_dir().join(format!("adl_cef_good_{}", nanos()));
        std::fs::create_dir_all(&tmp2).unwrap();
        let archive2 = tmp2.join("engine.zip");
        let sha2 = write_engine_zip(&archive2);
        let index2 = serde_json::json!({
            "version": "158.0.7-77",
            "targets": {
                "windows-x64": {
                    "url": "engine.zip",
                    "size": std::fs::metadata(&archive2).unwrap().len(),
                    "sha256": sha2,
                }
            }
        });
        let index_path2 = tmp2.join("index.json");
        std::fs::write(&index_path2, index2.to_string()).unwrap();
        let base2 = baseline_for(&sha2, &index_path2.to_string_lossy());
        let data2 = tmp2.join("data");
        let reporter2 = ProgressTask::new();
        let installed = install(
            &InstallConfig { data_dir: &data2, baseline: &base2, download: &download },
            &reporter2,
        )
        .await
        .expect("valid install");
        assert_eq!(installed.version, "158.0.7.77");
        let det = detect(&data2);
        assert!(det.available);
        assert_eq!(det.version.as_deref(), Some("158.0.7.77"));
        assert!(meets_baseline(det.version.as_deref(), &base2));
        assert!(detect_with_baseline(&data2, &base2).available);
        let mut wrong_trust = base2.clone();
        wrong_trust.trust = "index".into();
        assert!(!detect_with_baseline(&data2, &wrong_trust).available);
        let marker = std::fs::read_to_string(
            data2.join(HOSTED_NAME).join("installed").join("158.0.7.77").join("trust"),
        )
        .unwrap();
        assert!(marker.starts_with("rule=local sha256="));
        let _ = std::fs::remove_dir_all(&tmp2);
    }

    #[test]
    fn trust_rule_rejects_unknown_and_mismatch() {
        assert!(validate_trust("", "abc").is_err());
        assert!(validate_trust("publisher:Someone", "abc").is_err());
        assert!(validate_trust("sha256:abc", "def").is_err());
        assert!(validate_trust("sha256:abc", "abc").is_ok());
        assert!(validate_trust("local", "abc").is_ok());
    }
}
