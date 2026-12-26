//! 应用更新暂存包：下载校验后落盘、重启时按签名与摘要恢复，并清理过期包与旧版插件的临时目录。
//!
//! 暂存目录固定在应用数据根的 `updates/`；真正的安装包文件与元数据分文件原子替换。
//! 校验口径与 `tauri-plugin-updater` 一致：配置公钥是 minisign 公钥文本的 base64，
//! 清单签名是 minisign 签名文本的 base64；校验通过后才允许恢复或启动安装器。

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use adl_errors::AppError;
use adl_update::{is_newer, parse_version};
use base64::Engine as _;
use minisign_verify::{PublicKey, Signature};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

const UPDATES_DIR_NAME: &str = "updates";
const INSTALLER_FILE_NAME: &str = "installer.exe";
const META_FILE_NAME: &str = "meta.json";
const TEMP_SUFFIX: &str = ".tmp";

/// 暂存包的持久元数据（`meta.json`）。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub(crate) struct StagedUpdateMeta {
    pub(crate) version: String,
    pub(crate) source: String,
    /// 原始更新说明（未按语言裁剪）；恢复时按当前界面语言重新 summarize。
    pub(crate) notes: Option<String>,
    pub(crate) published_at: Option<String>,
    pub(crate) signature: String,
    pub(crate) size: u64,
    pub(crate) sha256: String,
    pub(crate) downloaded_at: u64,
}

/// 暂存更新：元数据 + 已校验的安装器路径。
#[derive(Debug, Clone)]
pub(crate) struct StagedUpdate {
    pub(crate) meta: StagedUpdateMeta,
    pub(crate) path: PathBuf,
}

/// 下载完成后交给暂存层的来源信息（避免暂存模块依赖 Tauri 更新插件类型）。
#[derive(Debug, Clone)]
pub(crate) struct StageUpdateInput {
    pub(crate) version: String,
    pub(crate) source: String,
    pub(crate) notes: Option<String>,
    pub(crate) published_at: Option<String>,
    pub(crate) signature: String,
}

/// 应用数据根下的更新暂存目录（`<root>/updates`）。
fn updates_dir(root: &Path) -> PathBuf {
    root.join(UPDATES_DIR_NAME)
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

fn decode_base64_text(label: &str, value: &str) -> Result<String, AppError> {
    let decoded = base64::engine::general_purpose::STANDARD
        .decode(value.trim())
        .map_err(|error| AppError::Security(format!("invalid {label}: {error}")))?;
    String::from_utf8(decoded)
        .map_err(|error| AppError::Security(format!("invalid {label} utf8: {error}")))
}

fn signed_version_matches(trusted_comment: &str, expected_version: &str) -> Result<(), AppError> {
    let Some(signed) = trusted_comment.split('\t').find_map(|field| field.strip_prefix("version:"))
    else {
        return Ok(());
    };
    let matches = match (parse_version(signed), parse_version(expected_version)) {
        (Some(left), Some(right)) => left == right,
        _ => signed == expected_version,
    };
    if matches {
        Ok(())
    } else {
        Err(AppError::Security(format!(
            "update signature version mismatch: signed {signed}, expected {expected_version}"
        )))
    }
}

/// 校验安装包字节的 minisign 签名与签名内版本号；通过返回 `Ok(())`。
fn verify_update_signature(
    data: &[u8],
    signature: &str,
    pubkey: &str,
    expected_version: &str,
) -> Result<(), AppError> {
    let pubkey_text = decode_base64_text("updater pubkey", pubkey)?;
    let public_key = PublicKey::decode(&pubkey_text)
        .map_err(|error| AppError::Security(format!("invalid updater pubkey: {error}")))?;
    let signature_text = decode_base64_text("update signature", signature)?;
    let parsed_signature = Signature::decode(&signature_text)
        .map_err(|error| AppError::Security(format!("invalid update signature: {error}")))?;
    public_key.verify(data, &parsed_signature, true).map_err(|error| {
        AppError::Security(format!("update signature verification failed: {error}"))
    })?;
    signed_version_matches(parsed_signature.trusted_comment(), expected_version)
}

fn write_json_file(path: &Path, meta: &StagedUpdateMeta) -> Result<(), AppError> {
    let bytes = serde_json::to_vec_pretty(meta)?;
    fs::write(path, bytes)?;
    Ok(())
}

fn cleanup_temp_files(dir: &Path) {
    for name in
        [format!("{INSTALLER_FILE_NAME}{TEMP_SUFFIX}"), format!("{META_FILE_NAME}{TEMP_SUFFIX}")]
    {
        let _ = fs::remove_file(dir.join(name));
    }
}

/// 清理暂存目录里的旧文件，只保留当前安装包与元数据。
fn prune_staging_dir(dir: &Path) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if name == INSTALLER_FILE_NAME || name == META_FILE_NAME {
            continue;
        }
        let path = entry.path();
        if path.is_dir() {
            let _ = fs::remove_dir_all(&path);
        } else {
            let _ = fs::remove_file(&path);
        }
    }
}

/// 删除暂存更新（元数据、安装器与临时文件）；目录为空时一并移除。
pub(crate) fn clear_staged_update(root: &Path) {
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

/// 校验签名后写入暂存包；两个文件先写齐临时文件，再依次替换，失败时清理临时文件。
/// 替换中途失败或崩溃时，`load_staged_update` 的大小/sha256/签名校验会拒绝并清理半成品。
pub(crate) fn stage_update(
    root: &Path,
    pubkey: &str,
    input: StageUpdateInput,
    bytes: &[u8],
) -> Result<StagedUpdate, AppError> {
    if input.version.trim().is_empty() {
        return Err(AppError::InvalidInput("empty update version".into()));
    }
    verify_update_signature(bytes, &input.signature, pubkey, &input.version)?;

    let dir = updates_dir(root);
    fs::create_dir_all(&dir)?;
    let installer_path = dir.join(INSTALLER_FILE_NAME);
    let meta_path = dir.join(META_FILE_NAME);
    let tmp_installer = dir.join(format!("{INSTALLER_FILE_NAME}{TEMP_SUFFIX}"));
    let tmp_meta = dir.join(format!("{META_FILE_NAME}{TEMP_SUFFIX}"));
    let meta = StagedUpdateMeta {
        version: input.version,
        source: input.source,
        notes: input.notes,
        published_at: input.published_at,
        signature: input.signature,
        size: bytes.len() as u64,
        sha256: sha256_hex(bytes),
        downloaded_at: now_ms(),
    };

    let write_result = (|| -> Result<(), AppError> {
        fs::write(&tmp_installer, bytes)?;
        write_json_file(&tmp_meta, &meta)?;
        Ok(())
    })();
    if let Err(error) = write_result {
        cleanup_temp_files(&dir);
        return Err(error);
    }
    if let Err(error) = fs::rename(&tmp_installer, &installer_path) {
        cleanup_temp_files(&dir);
        return Err(error.into());
    }
    if let Err(error) = fs::rename(&tmp_meta, &meta_path) {
        cleanup_temp_files(&dir);
        return Err(error.into());
    }
    prune_staging_dir(&dir);
    Ok(StagedUpdate { meta, path: installer_path })
}

/// 读取并校验暂存更新：文件存在、大小与 sha256 匹配且签名有效，并且版本比当前版本新。
/// 任一校验失败都清理暂存目录并返回 `Ok(None)`。
pub(crate) fn load_staged_update(
    root: &Path,
    pubkey: &str,
    current_version: &str,
) -> Result<Option<StagedUpdate>, AppError> {
    let dir = updates_dir(root);
    let meta_path = dir.join(META_FILE_NAME);
    let installer_path = dir.join(INSTALLER_FILE_NAME);
    let meta_bytes = match fs::read(&meta_path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            clear_staged_update(root);
            return Ok(None);
        },
        Err(error) => return Err(error.into()),
    };
    let meta: StagedUpdateMeta = match serde_json::from_slice(&meta_bytes) {
        Ok(meta) => meta,
        Err(error) => {
            tracing::warn!(%error, "[update] staged metadata invalid; clearing");
            clear_staged_update(root);
            return Ok(None);
        },
    };
    if !is_newer(&meta.version, current_version) {
        clear_staged_update(root);
        return Ok(None);
    }
    let data = match fs::read(&installer_path) {
        Ok(data) => data,
        Err(_) => {
            tracing::warn!("[update] staged installer missing; clearing");
            clear_staged_update(root);
            return Ok(None);
        },
    };
    if data.len() as u64 != meta.size || sha256_hex(&data) != meta.sha256 {
        tracing::warn!(version = %meta.version, "[update] staged installer checksum mismatch; clearing");
        clear_staged_update(root);
        return Ok(None);
    }
    if let Err(error) = verify_update_signature(&data, &meta.signature, pubkey, &meta.version) {
        tracing::warn!(version = %meta.version, %error, "[update] staged installer signature invalid; clearing");
        clear_staged_update(root);
        return Ok(None);
    }
    Ok(Some(StagedUpdate { meta, path: installer_path }))
}

/// 清理旧版更新插件遗留在临时目录的 `{app_name}-*-updater-*` 文件夹。
pub(crate) fn cleanup_legacy_temp_updaters(temp_dir: &Path, app_name: &str) {
    if app_name.is_empty() {
        return;
    }
    let prefix = format!("{app_name}-");
    let Ok(entries) = fs::read_dir(temp_dir) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if !name.starts_with(&prefix) || !name.contains("-updater-") {
            continue;
        }
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        if let Err(error) = fs::remove_dir_all(&path) {
            tracing::warn!(path = %path.display(), %error, "[update] failed to remove legacy updater temp dir");
        }
    }
}

/// 同 crate 测试共用的合法签名暂存夹具（固定 minisign 测试向量）。
#[cfg(test)]
pub(crate) mod test_support {
    use super::*;

    const PUBKEY_TEXT: &str = "untrusted comment: minisign public key\nRWQf6LRCGA9i53mlYecO4IzT51TGPpvWucNSCh1CBM0QTaLn73Y7GFO3";
    const SIGNATURE_TEXT: &str = "untrusted comment: signature from minisign secret key\nRUQf6LRCGA9i559r3g7V1qNyJDApGip8MfqcadIgT9CuhV3EMhHoN1mGTkUidF/z7SrlQgXdy8ofjb7bNJJylDOocrCo8KLzZwo=\ntrusted comment: timestamp:1633700835\tfile:test\tprehashed\nwLMDjy9FLAuxZ3q4NlEvkgtyhrr0gtTu6KC4KBJdITbbOeAi1zBIYo0v4iTgt8jJpIidRJnp94ABQkJAgAooBQ==";

    /// 与固定签名匹配的 base64 公钥，供暂存读写测试使用。
    pub(crate) fn pubkey_b64() -> String {
        base64::engine::general_purpose::STANDARD.encode(PUBKEY_TEXT)
    }

    /// 固定测试消息 `b"test"` 的 base64 minisign 签名。
    pub(crate) fn signature_b64() -> String {
        base64::engine::general_purpose::STANDARD.encode(SIGNATURE_TEXT)
    }

    /// 在 `root/updates` 写入一份签名有效的暂存包。
    pub(crate) fn stage_fixture(root: &Path, version: &str) -> StagedUpdate {
        stage_update(
            root,
            &pubkey_b64(),
            StageUpdateInput {
                version: version.to_string(),
                source: "https://example.test/latest.json".into(),
                notes: Some("notes".into()),
                published_at: None,
                signature: signature_b64(),
            },
            b"test",
        )
        .expect("stage fixture")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    // minisign-verify crate docs 自带的测试向量：消息为 b"test"（不含 version 字段的旧签名）。
    const FIXTURE_PUBKEY_TEXT: &str = "untrusted comment: minisign public key\nRWQf6LRCGA9i53mlYecO4IzT51TGPpvWucNSCh1CBM0QTaLn73Y7GFO3";
    const FIXTURE_SIGNATURE_TEXT: &str = "untrusted comment: signature from minisign secret key\nRUQf6LRCGA9i559r3g7V1qNyJDApGip8MfqcadIgT9CuhV3EMhHoN1mGTkUidF/z7SrlQgXdy8ofjb7bNJJylDOocrCo8KLzZwo=\ntrusted comment: timestamp:1633700835\tfile:test\tprehashed\nwLMDjy9FLAuxZ3q4NlEvkgtyhrr0gtTu6KC4KBJdITbbOeAi1zBIYo0v4iTgt8jJpIidRJnp94ABQkJAgAooBQ==";

    static NEXT_DIR: AtomicU64 = AtomicU64::new(0);

    struct TestDir(PathBuf);

    impl TestDir {
        fn new(label: &str) -> Self {
            let id = NEXT_DIR.fetch_add(1, Ordering::SeqCst);
            let path = std::env::temp_dir()
                .join(format!("adl-update-stage-test-{label}-{}-{id}", std::process::id()));
            let _ = fs::remove_dir_all(&path);
            fs::create_dir_all(&path).expect("create test dir");
            Self(path)
        }
    }

    impl Drop for TestDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn encoded_pubkey() -> String {
        base64::engine::general_purpose::STANDARD.encode(FIXTURE_PUBKEY_TEXT)
    }

    fn encoded_signature() -> String {
        base64::engine::general_purpose::STANDARD.encode(FIXTURE_SIGNATURE_TEXT)
    }

    fn input(version: &str) -> StageUpdateInput {
        StageUpdateInput {
            version: version.to_string(),
            source: "https://gitee.com/K_irito/Adlo/raw/main/release/latest.json".into(),
            notes: Some("notes".into()),
            published_at: Some("2026-11-18T00:00:00Z".into()),
            signature: encoded_signature(),
        }
    }

    #[test]
    fn verify_accepts_fixture_signature_and_rejects_tampering() {
        let pubkey = encoded_pubkey();
        let signature = encoded_signature();
        assert!(verify_update_signature(b"test", &signature, &pubkey, "1.0.0").is_ok());
        assert!(verify_update_signature(b"tampered", &signature, &pubkey, "1.0.0").is_err());
        assert!(verify_update_signature(b"test", "not-base64", &pubkey, "1.0.0").is_err());
    }

    #[test]
    fn signed_version_rejects_mismatched_semver_and_accepts_v_prefix() {
        assert!(signed_version_matches("timestamp:1\tfile:a\tversion:1.2.3", "v1.2.3").is_ok());
        assert!(signed_version_matches("timestamp:1\tfile:a\tversion:1.2.3", "1.2.4").is_err());
        assert!(signed_version_matches("timestamp:1\tfile:a", "1.2.4").is_ok());
    }

    #[test]
    fn stage_then_load_round_trips_and_cleans_old_files() {
        let temp = TestDir::new("roundtrip");
        let pubkey = encoded_pubkey();
        let staged = stage_update(&temp.0, &pubkey, input("1.0.0"), b"test").expect("stage");
        assert_eq!(staged.meta.version, "1.0.0");
        assert_eq!(staged.meta.size, 4);
        assert_eq!(staged.meta.sha256, sha256_hex(b"test"));
        assert_eq!(fs::read(&staged.path).expect("read staged"), b"test");

        // 无关旧文件/目录在成功暂存后清理。
        fs::write(updates_dir(&temp.0).join("old.tmp"), b"old").expect("old tmp");
        fs::create_dir_all(updates_dir(&temp.0).join("old-dir")).expect("old dir");
        let loaded =
            load_staged_update(&temp.0, &pubkey, "0.9.0").expect("load").expect("staged update");
        assert_eq!(loaded.meta.version, "1.0.0");
        assert_eq!(loaded.meta.notes.as_deref(), Some("notes"));
        assert_eq!(loaded.meta.source, input("1.0.0").source);
        assert_eq!(fs::read(&loaded.path).expect("read loaded"), b"test");

        let second = stage_update(&temp.0, &pubkey, input("1.0.0"), b"test").expect("restage");
        assert_eq!(fs::read(&second.path).expect("read restaged"), b"test");
        assert!(!updates_dir(&temp.0).join("old.tmp").exists());
        assert!(!updates_dir(&temp.0).join("old-dir").exists());
    }

    #[test]
    fn stage_rejects_bad_signature_before_touching_existing_package() {
        let temp = TestDir::new("bad-signature");
        let pubkey = encoded_pubkey();
        stage_update(&temp.0, &pubkey, input("1.0.0"), b"test").expect("stage");
        let mut bad = input("1.1.0");
        bad.signature = encoded_signature();
        assert!(stage_update(&temp.0, &pubkey, bad, b"tampered").is_err());
        let loaded = load_staged_update(&temp.0, &pubkey, "0.9.0")
            .expect("load")
            .expect("existing package remains");
        assert_eq!(loaded.meta.version, "1.0.0");
        assert_eq!(fs::read(loaded.path).expect("read existing"), b"test");
    }

    #[test]
    fn load_rejects_tampered_installer_and_clears_staging() {
        let temp = TestDir::new("tamper");
        let pubkey = encoded_pubkey();
        let staged = stage_update(&temp.0, &pubkey, input("1.0.0"), b"test").expect("stage");
        fs::write(&staged.path, b"tampered").expect("tamper");
        assert!(load_staged_update(&temp.0, &pubkey, "0.9.0").expect("load").is_none());
        assert!(!updates_dir(&temp.0).join(INSTALLER_FILE_NAME).exists());
        assert!(!updates_dir(&temp.0).join(META_FILE_NAME).exists());
    }

    #[test]
    fn load_treats_not_newer_version_as_stale_and_clears_staging() {
        let temp = TestDir::new("not-newer");
        let pubkey = encoded_pubkey();
        stage_update(&temp.0, &pubkey, input("1.0.0"), b"test").expect("stage");
        assert!(load_staged_update(&temp.0, &pubkey, "1.0.0").expect("load").is_none());
        assert!(!updates_dir(&temp.0).exists());
    }

    // 带 `version:1.2.3` trusted comment 的固定 minisign 向量（Ed25519 私钥生成的测试夹具）。
    const VERSIONED_PUBKEY_B64: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXkKUldRUklqTkVWV1ozaUppQlFXcitVOWpwODBFb1FDTkdLYlRDdWZsMDJ0S1hhc054MFdoMllUamk=";
    const VERSIONED_SIG_B64: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IHNpZ25hdHVyZSBmcm9tIG1pbmlzaWduIHNlY3JldCBrZXkKUldRUklqTkVWV1ozaU1HaVEva2VrRE51MG11SGVxUmdtZWxhUFFNV00rY2NWVE1ZY09MNyt1S0liRGpEVGFxQ2tvYzBUb1AyT3krM1pVckVyaWxtOUNmOE80QlZWM1BLN1FBPQp0cnVzdGVkIGNvbW1lbnQ6IHRpbWVzdGFtcDoxNzk4MjU2MTMyCWZpbGU6dmVyc2lvbmVkLWZpeHR1cmUJdmVyc2lvbjoxLjIuMwpHREdwVExxM08xWTVzdGt2WWtreXVaVUs0eVFMS08zSlJGRVFSUWNVcy9rU2FoSDZabXVQYW1rSnRja1p3U1hUMnphYXB1MEpCckRmcldzc1BDMllBZz09";

    #[test]
    fn verify_update_signature_rejects_version_mismatch_and_accepts_matching_version() {
        verify_update_signature(
            b"versioned-fixture",
            VERSIONED_SIG_B64,
            VERSIONED_PUBKEY_B64,
            "1.2.3",
        )
        .expect("matching version fixture must verify");
        let mismatch = verify_update_signature(
            b"versioned-fixture",
            VERSIONED_SIG_B64,
            VERSIONED_PUBKEY_B64,
            "1.2.4",
        )
        .expect_err("version mismatch must fail");
        assert!(
            matches!(mismatch, AppError::Security(ref message) if message.contains("version mismatch")),
            "unexpected error: {mismatch:?}"
        );
    }

    #[test]
    fn load_rejects_rewritten_installer_even_when_metadata_digest_matches() {
        let temp = TestDir::new("rewritten-to-same-digest");
        let pubkey = encoded_pubkey();
        let staged = stage_update(&temp.0, &pubkey, input("1.0.0"), b"test").expect("stage");
        fs::write(&staged.path, b"evil").expect("rewrite installer");
        let meta_path = updates_dir(&temp.0).join(META_FILE_NAME);
        let mut meta: StagedUpdateMeta =
            serde_json::from_slice(&fs::read(&meta_path).expect("read meta")).expect("parse meta");
        meta.size = 4;
        meta.sha256 = sha256_hex(b"evil");
        write_json_file(&meta_path, &meta).expect("rewrite meta");

        assert!(load_staged_update(&temp.0, &pubkey, "0.9.0").expect("load").is_none());
        assert!(!updates_dir(&temp.0).join(INSTALLER_FILE_NAME).exists());
        assert!(!meta_path.exists());
    }

    #[test]
    fn cleanup_legacy_temp_updaters_only_removes_own_updater_dirs() {
        let temp = TestDir::new("temp-cleanup");
        let keep_other_app = temp.0.join("Other-1.0-updater-abc");
        let keep_unrelated = temp.0.join("Adlo-unrelated");
        let remove_a = temp.0.join("Adlo-0.2.0-updater-AAA");
        let remove_b = temp.0.join("Adlo-0.3.0-updater-BBB");
        for dir in [&keep_other_app, &keep_unrelated, &remove_a, &remove_b] {
            fs::create_dir_all(dir).expect("mkdir");
            fs::write(dir.join("x"), b"x").expect("write");
        }
        cleanup_legacy_temp_updaters(&temp.0, "Adlo");
        assert!(keep_other_app.exists());
        assert!(keep_unrelated.exists());
        assert!(!remove_a.exists());
        assert!(!remove_b.exists());
    }
}
