//! Hosted-install providers for environment dependencies.
//!
//! `node`/`git`/`bash` are hosted-install providers; `webview2`/`adlserver`
//! are detect-only (registry / bundled binary) and `netprobe` is a
//! registry-reachability probe.

pub mod adlserver;
pub mod bash;
/// CEF OSR browser engine hosted-install provider (`env-hosted/cef`).
pub mod cef;
pub mod git;
pub mod netprobe;
pub mod node;
pub mod webview2;

mod staging;

use std::future::Future;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::time::{Duration, Instant};

use adl_errors::AppError;
use adl_hosted::{ProgressPhase, ProgressTask};
use sha2::{Digest, Sha256};
use tokio::io::AsyncWriteExt;

use staging::{ArchiveKind, StagingSession};

/// Probe window for source ranking: 128 KiB distinguishes throttled hosts
/// (e.g. GitHub release assets at ~46 KiB/s) from responsive mirrors without
/// downloading the full archive twice.
const SOURCE_PROBE_BYTES: usize = 128 * 1024;
const SOURCE_PROBE_TIMEOUT: Duration = Duration::from_secs(4);
const DOWNLOAD_PROGRESS_INTERVAL: Duration = Duration::from_millis(150);

/// Shared candidate ordering for binary assets: mirror first when the user's
/// npm registry is npmmirror, then the configured/official URL, then both
/// fallbacks. Duplicates are removed. Install providers re-rank the result
/// by a short range probe before downloading.
pub(crate) fn candidate_urls(
    primary: String,
    mirror: String,
    official: String,
    prefer_mirror: bool,
) -> Vec<String> {
    let mut urls = Vec::new();
    let mut push = |url: String| {
        if !urls.contains(&url) {
            urls.push(url);
        }
    };
    if prefer_mirror {
        push(mirror.clone());
    }
    push(primary);
    push(mirror);
    push(official);
    urls
}

/// Pure ranking for probe results: responsive sources first (fastest first),
/// failed probes after them in original order. All failures preserve input order.
pub(crate) fn order_urls_by_probe(urls: &[String], probe_ms: &[Option<u128>]) -> Vec<String> {
    let mut indices: Vec<usize> = (0..urls.len()).collect();
    indices.sort_by_key(|&index| match probe_ms.get(index).copied().flatten() {
        Some(ms) => (0u8, ms, index),
        None => (1u8, u128::MAX, index),
    });
    indices.into_iter().map(|index| urls[index].clone()).collect()
}

/// Measure a small range response to detect slow/stalled hosts before a full
/// multi-minute binary download. Runs candidates concurrently; falls back to
/// original order when every probe fails.
pub(crate) async fn rank_download_urls(client: &reqwest::Client, urls: &[String]) -> Vec<String> {
    if urls.len() < 2 {
        return urls.to_vec();
    }
    let mut probes = tokio::task::JoinSet::new();
    for (index, url) in urls.iter().enumerate() {
        let client = client.clone();
        let url = url.clone();
        probes.spawn(async move { (index, probe_download_url(&client, &url).await) });
    }
    let mut results = vec![None; urls.len()];
    while let Some(joined) = probes.join_next().await {
        if let Ok((index, elapsed)) = joined {
            if let Some(slot) = results.get_mut(index) {
                *slot = elapsed;
            }
        }
    }
    let ordered = order_urls_by_probe(urls, &results);
    if ordered.as_slice() != urls {
        tracing::info!(
            selected = ordered.first().map(String::as_str).unwrap_or(""),
            "env: selected faster download source by probe"
        );
    }
    ordered
}

async fn probe_download_url(client: &reqwest::Client, url: &str) -> Option<u128> {
    let started = Instant::now();
    let probe = tokio::time::timeout(SOURCE_PROBE_TIMEOUT, async {
        let mut resp = client
            .get(url)
            .header(reqwest::header::RANGE, format!("bytes=0-{}", SOURCE_PROBE_BYTES - 1))
            .send()
            .await
            .ok()?;
        if !resp.status().is_success() {
            return None;
        }
        let mut read = 0usize;
        while read < SOURCE_PROBE_BYTES {
            match resp.chunk().await.ok()? {
                Some(chunk) if !chunk.is_empty() => read += chunk.len(),
                Some(_) => continue,
                None => break,
            }
        }
        (read > 0).then_some(())
    })
    .await;
    probe.ok().flatten()?;
    Some(started.elapsed().as_millis())
}

/// 流式下载回执：增量 SHA-256（小写 hex）与总字节数。
#[derive(Debug)]
struct DownloadReceipt {
    sha256: String,
    bytes: u64,
}

/// Stream a binary asset chunk-by-chunk into `sink` while hashing it and
/// reporting byte progress to the task poller. Memory stays bounded to one
/// response chunk. Maps download bytes to 1..=89%; unknown Content-Length
/// stays at 1% while `done` bytes keep advancing. The 90% Finalizing update
/// precedes checksum verification, extraction, and adoption; a successful
/// source advances to 95% in [`fetch_from_best_source`].
async fn download_to_sink<W: tokio::io::AsyncWrite + Unpin>(
    client: &reqwest::Client,
    url: &str,
    mut sink: W,
    reporter: &ProgressTask,
) -> Result<DownloadReceipt, AppError> {
    if reporter.is_cancelled() {
        return Err(AppError::Cancelled(format!("download {url} cancelled")));
    }
    let mut resp = client
        .get(url)
        .send()
        .await
        .map_err(|e| AppError::Network(format!("download {url}: {e}")))?;
    let meta = response_meta(&resp);
    if !resp.status().is_success() {
        return Err(AppError::Network(format!("download {url}: HTTP {} ({meta})", resp.status())));
    }
    let total = resp.content_length();
    let mut hasher = Sha256::new();
    let mut done: u64 = 0;
    let mut last_report = Instant::now();
    loop {
        if reporter.is_cancelled() {
            return Err(AppError::Cancelled(format!("download {url} cancelled")));
        }
        let chunk = resp
            .chunk()
            .await
            .map_err(|e| AppError::Network(format!("read {url} ({meta}): {e}")))?;
        let Some(chunk) = chunk else {
            break;
        };
        if chunk.is_empty() {
            continue;
        }
        sink.write_all(&chunk)
            .await
            .map_err(|e| AppError::Io(format!("write archive for {url}: {e}")))?;
        hasher.update(&chunk);
        done += chunk.len() as u64;
        let percent = Some(match total {
            Some(total) if total > 0 => 1 + (done.min(total).saturating_mul(88) / total) as u8,
            _ => 1,
        });
        if last_report.elapsed() >= DOWNLOAD_PROGRESS_INTERVAL || percent == Some(89) {
            reporter.update(ProgressPhase::Installing, percent, done, total.unwrap_or(0), false);
            last_report = Instant::now();
        }
    }
    sink.flush().await.map_err(|e| AppError::Io(format!("flush archive for {url}: {e}")))?;
    drop(sink);
    if reporter.is_cancelled() {
        return Err(AppError::Cancelled(format!("download {url} cancelled")));
    }
    let digest = hasher.finalize();
    let sha256: String = digest.iter().map(|byte| format!("{byte:02x}")).collect();
    reporter.update(ProgressPhase::Finalizing, Some(90), done, total.unwrap_or(done), false);
    Ok(DownloadReceipt { sha256, bytes: done })
}

/// Boxed coroutine used by [`fetch_from_best_source`] to download one source
/// without borrowing caller-local state across await points.
pub(crate) type SourceFetchFuture<T> = Pin<Box<dyn Future<Output = Result<T, AppError>> + Send>>;

/// Details from trying an installer's candidate download sources.
/// `cancelled` marks that the attempt was cancelled: either an early exit
/// before all candidates were tried, or cancellation observed while/after the
/// last candidate failed.
#[derive(Debug)]
pub(crate) struct SourceAttemptFailure {
    pub errors: Vec<String>,
    pub integrity_failed: bool,
    pub cancelled: bool,
}

/// Rank candidate sources by probe, try each through a reporter-aware fetch
/// closure, and advance progress to 95% once a source returns a staging dir.
pub(crate) async fn fetch_from_best_source<T, F>(
    client: &reqwest::Client,
    urls: &[String],
    reporter: &ProgressTask,
    mut fetch: F,
) -> Result<T, SourceAttemptFailure>
where
    F: FnMut(String, ProgressTask) -> SourceFetchFuture<T>,
{
    let ordered = rank_download_urls(client, urls).await;
    let mut errors = Vec::new();
    let mut integrity_failed = false;
    for url in &ordered {
        if reporter.is_cancelled() {
            return Err(SourceAttemptFailure { errors, integrity_failed, cancelled: true });
        }
        reporter.update(ProgressPhase::Installing, Some(0), 0, 0, false);
        match fetch(url.clone(), reporter.clone()).await {
            Ok(found) => {
                reporter.update(ProgressPhase::Finalizing, Some(95), 95, 100, false);
                return Ok(found);
            },
            Err(error) => {
                if matches!(error, AppError::Cancelled(_)) {
                    return Err(SourceAttemptFailure { errors, integrity_failed, cancelled: true });
                }
                let message = error.to_string();
                if message.contains("checksum mismatch") {
                    integrity_failed = true;
                }
                tracing::warn!(url = %url, error = %message, "env: download source failed; trying next");
                errors.push(format!("{url}: {message}"));
            },
        }
    }
    Err(SourceAttemptFailure { errors, integrity_failed, cancelled: reporter.is_cancelled() })
}

/// Whether `value` is a 64-character hex SHA-256 digest.
pub(crate) fn is_sha256_hex(value: &str) -> bool {
    value.len() == 64 && value.chars().all(|c| c.is_ascii_hexdigit())
}

/// Whether a `where`-resolved executable belongs to our **hosted** installs
/// (`<data>/env-hosted/...`).
///
/// The server prepends hosted dirs to its own PATH so spawned children use the
/// hosted copy. That also makes `where git` / `where node` resolve to the hosted
/// binary — which must never be reported as the user's *system* install. This is
/// observable when switching one dep to `system` while a **sibling** still takes
/// the hosted copy (bash keeps the hosted PortableGit `bin/`, which also ships
/// `git.exe`), so detection skips these candidates instead of mislabelling them.
pub(crate) fn is_hosted_install_path(path: &str) -> bool {
    path.replace('/', "\\").to_lowercase().contains("\\env-hosted\\")
}

/// First `where` result that is **not** one of our hosted installs.
///
/// Shared by `node` / `git` / `bash` system detection so the "skip hosted" rule
/// lives in one place (and stays in sync with [`is_hosted_install_path`]).
pub(crate) fn first_system_candidate(stdout: &str) -> Option<String> {
    stdout
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty() && !is_hosted_install_path(line))
        .map(str::to_string)
}

/// Lowercase hex SHA-256 of the downloaded bytes.
#[cfg(test)]
pub(crate) fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    digest.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// Parse a Node `SHASUMS256.txt` body (`<hex>  <filename>`) for `asset`.
pub(crate) fn parse_sha256_manifest(body: &str, asset: &str) -> Option<String> {
    for line in body.lines() {
        let mut parts = line.split_whitespace();
        let Some(hash) = parts.next() else {
            continue;
        };
        let Some(name) = parts.next() else {
            continue;
        };
        let name = name.trim_start_matches('*');
        if name == asset && hash.len() == 64 && hash.chars().all(|c| c.is_ascii_hexdigit()) {
            return Some(hash.to_ascii_lowercase());
        }
    }
    None
}

/// Fetch a checksum manifest and return the hash for `asset`.
pub(crate) async fn fetch_sha256_manifest(
    client: &reqwest::Client,
    url: &str,
    asset: &str,
) -> Result<String, AppError> {
    let resp =
        client.get(url).send().await.map_err(|e| AppError::Network(format!("fetch {url}: {e}")))?;
    if !resp.status().is_success() {
        return Err(AppError::Network(format!("fetch {url}: HTTP {}", resp.status())));
    }
    let body = resp.text().await.map_err(|e| AppError::Network(format!("read {url}: {e}")))?;
    parse_sha256_manifest(&body, asset)
        .ok_or_else(|| AppError::Network(format!("{asset} not found in {url}")))
}

fn verify_sha256_hex(url: &str, actual: &str, expected: &str) -> Result<(), AppError> {
    if actual.eq_ignore_ascii_case(expected) {
        return Ok(());
    }
    Err(AppError::InvalidInput(format!(
        "checksum mismatch for {url}: expected {expected}, got {actual}"
    )))
}

/// Download a zip from `url` with the caller-supplied registry/proxy-aware
/// client (built via `adl_download_source::build_http_client` — never build a
/// second client here), extract it into a fresh staging dir, unwrap a single
/// top-level folder when the marker is not at the root (node dist ships
/// `node-v<V>-win-x64/`; PortableGit ships files at the root — both converge to
/// `marker_rel` at the staging root), validate `marker_rel`, and return the
/// staging dir for the caller to [`adl_hosted::swap_into_place`].
///
/// Marker missing, bad zip, HTTP error, or a SHA-256 mismatch against
/// `expected_sha256` → staging is removed and `Err`. The digest is checked
/// before extraction, so no unverified bytes are ever unpacked. Git uses the
/// SFX path ([`fetch_and_stage_sfx`]) because PortableGit ships as a 7-Zip
/// self-extracting archive.
///
/// Zip extraction runs on `spawn_blocking` so a large archive never stalls the
/// async runtime (JoinError propagates as `AppError::Io`).
pub async fn fetch_and_stage(
    client: &reqwest::Client,
    url: &str,
    marker_rel: &str,
    expected_sha256: &str,
    reporter: &ProgressTask,
) -> Result<PathBuf, AppError> {
    let session = StagingSession::begin()?;
    stage_zip(client, url, session, marker_rel, expected_sha256, reporter).await
}

/// Zip staging orchestration: create session/archive → stream download + hash →
/// verify → extract from file in `spawn_blocking` → marker/cancel check → commit.
async fn stage_zip(
    client: &reqwest::Client,
    url: &str,
    mut session: StagingSession,
    marker_rel: &str,
    expected_sha256: &str,
    reporter: &ProgressTask,
) -> Result<PathBuf, AppError> {
    let (archive, file) = match session.create_archive(ArchiveKind::Zip).await {
        Ok(created) => created,
        Err(e) => return Err(session.discard(e).await),
    };
    let receipt = match download_to_sink(client, url, file, reporter).await {
        Ok(receipt) => receipt,
        Err(e) => return Err(session.discard(e).await),
    };
    tracing::debug!(url, bytes = receipt.bytes, "env: zip archive streamed to staging");
    if let Err(e) = verify_sha256_hex(url, &receipt.sha256, expected_sha256) {
        return Err(session.discard(e).await);
    }

    // zip 解压是阻塞 CPU+IO（几十 MB 归档可达数秒）：搬到 blocking 池，
    // 直接从文件读取（File: Read + Seek），不把整份归档读进内存。
    let staging = session.dir().to_path_buf();
    let marker_owned = marker_rel.to_string();
    let url_owned = url.to_string();
    let archive_for_zip = archive.clone();
    let extracted = tokio::task::spawn_blocking(move || -> Result<(), AppError> {
        let file = std::fs::File::open(&archive_for_zip)
            .map_err(|e| AppError::InvalidInput(format!("open zip from {url_owned}: {e}")))?;
        let mut zip = zip::ZipArchive::new(file)
            .map_err(|e| AppError::InvalidInput(format!("open zip from {url_owned}: {e}")))?;
        // `extract` rejects absolute / `..` entries via `enclosed_name` (zip 2.x).
        zip.extract(&staging)
            .map_err(|e| AppError::InvalidInput(format!("extract zip from {url_owned}: {e}")))?;
        unwrap_single_top_dir(&staging, &marker_owned);
        Ok(())
    })
    .await;
    match extracted {
        Ok(Ok(())) => {},
        Ok(Err(e)) => return Err(session.discard(e).await),
        Err(e) => {
            return Err(session
                .discard(AppError::Io(format!("zip extract task failed: {e}")))
                .await);
        },
    }

    session.remove_archive().await;
    if !session.dir().join(marker_rel).is_file() {
        return Err(session
            .discard(AppError::InvalidInput(format!(
                "marker {marker_rel} missing after extracting {url}"
            )))
            .await);
    }
    session.commit(reporter).await
}

/// Download a 7-Zip self-extracting archive (Git for Windows PortableGit
/// `PortableGit-*.7z.exe`), run its silent extract switches into a fresh
/// staging dir, validate `marker_rel`, and return the staging dir.
///
/// The archive is a PE executable: the caller must only pass a URL from the
/// official Git for Windows release or the configured npmmirror mirror (the
/// same asset path), and must pass the expected SHA-256 from the GitHub
/// release API (or the pinned baseline) so a mirror cannot swap the payload.
/// The extractor runs on `spawn_blocking` and is hidden on Windows.
pub async fn fetch_and_stage_sfx(
    client: &reqwest::Client,
    url: &str,
    marker_rel: &str,
    expected_sha256: &str,
    reporter: &ProgressTask,
) -> Result<PathBuf, AppError> {
    let session = StagingSession::begin()?;
    stage_sfx(client, url, session, marker_rel, expected_sha256, reporter).await
}

/// SFX staging orchestration: stream download + hash → verify → run the
/// verified archive from disk in `spawn_blocking` → remove archive / marker &
/// cancel check → commit (or discard on every error path).
async fn stage_sfx(
    client: &reqwest::Client,
    url: &str,
    mut session: StagingSession,
    marker_rel: &str,
    expected_sha256: &str,
    reporter: &ProgressTask,
) -> Result<PathBuf, AppError> {
    let (archive, file) = match session.create_archive(ArchiveKind::Sfx7zExe).await {
        Ok(created) => created,
        Err(e) => return Err(session.discard(e).await),
    };
    let receipt = match download_to_sink(client, url, file, reporter).await {
        Ok(receipt) => receipt,
        Err(e) => return Err(session.discard(e).await),
    };
    tracing::debug!(url, bytes = receipt.bytes, "env: sfx archive streamed to staging");
    if let Err(e) = verify_sha256_hex(url, &receipt.sha256, expected_sha256) {
        return Err(session.discard(e).await);
    }
    if reporter.is_cancelled() {
        return Err(session.discard(AppError::Cancelled("git install cancelled".into())).await);
    }

    let staging = session.dir().to_path_buf();
    let archive_for_run = archive.clone();
    let marker_owned = marker_rel.to_string();
    let url_owned = url.to_string();
    let extracted = tokio::task::spawn_blocking(move || -> Result<(), AppError> {
        let code = run_sfx(&archive_for_run, &staging)
            .map_err(|e| AppError::Io(format!("run 7z sfx from {url_owned}: {e}")))?;
        if code != 0 {
            return Err(AppError::InvalidInput(format!(
                "7z sfx from {url_owned} exited with code {code}"
            )));
        }
        unwrap_single_top_dir(&staging, &marker_owned);
        Ok(())
    })
    .await;
    session.remove_archive().await;
    match extracted {
        Ok(Ok(())) => {},
        Ok(Err(e)) => return Err(session.discard(e).await),
        Err(e) => {
            return Err(session
                .discard(AppError::Io(format!("7z sfx extract task failed: {e}")))
                .await);
        },
    }

    if !session.dir().join(marker_rel).is_file() {
        return Err(session
            .discard(AppError::InvalidInput(format!(
                "marker {marker_rel} missing after extracting {url}"
            )))
            .await);
    }
    session.commit(reporter).await
}

/// Silent 7-Zip SFX extraction arguments. Never add `-gm2`: the official
/// Git for Windows SFX ignores it and can exit 0 without extracting anything.
fn sfx_args(staging: &Path) -> Vec<String> {
    vec!["-y".to_string(), format!("-o{}", staging.display())]
}

/// Run the SFX with its GUI window hidden (`STARTF_USESHOWWINDOW` + `SW_HIDE`)
/// and return its exit code. `CREATE_NO_WINDOW` alone only hides consoles, not
/// the SFX's own progress dialog.
#[cfg(windows)]
fn run_sfx(archive: &Path, staging: &Path) -> Result<u32, AppError> {
    use std::os::windows::ffi::OsStrExt;

    use windows::Win32::Foundation::{CloseHandle, WAIT_OBJECT_0};
    use windows::Win32::System::Threading::{
        CREATE_NO_WINDOW, CreateProcessW, GetExitCodeProcess, INFINITE, PROCESS_INFORMATION,
        WaitForSingleObject,
    };
    use windows::core::{PCWSTR, PWSTR};

    let exe: Vec<u16> = archive.as_os_str().encode_wide().chain(Some(0)).collect();
    let mut command_line: Vec<u16> = format!(
        "{} {}",
        quote_windows_arg(&archive.to_string_lossy()),
        sfx_args(staging).iter().map(|arg| quote_windows_arg(arg)).collect::<Vec<_>>().join(" ")
    )
    .encode_utf16()
    .chain(Some(0))
    .collect();
    let startup = hidden_startup_info();
    let mut process = PROCESS_INFORMATION::default();
    unsafe {
        CreateProcessW(
            PCWSTR(exe.as_ptr()),
            Some(PWSTR(command_line.as_mut_ptr())),
            None,
            None,
            false,
            CREATE_NO_WINDOW,
            None,
            PCWSTR::null(),
            &startup,
            &mut process,
        )
        .map_err(|e| AppError::Io(format!("launch 7z sfx {}: {e}", archive.display())))?;
        let wait = WaitForSingleObject(process.hProcess, INFINITE);
        let mut code = 0u32;
        let _ = GetExitCodeProcess(process.hProcess, &mut code);
        let _ = CloseHandle(process.hProcess);
        let _ = CloseHandle(process.hThread);
        if wait != WAIT_OBJECT_0 {
            return Err(AppError::Io(format!(
                "wait for 7z sfx {} failed: {wait:?}",
                archive.display()
            )));
        }
        Ok(code)
    }
}

#[cfg(windows)]
fn hidden_startup_info() -> windows::Win32::System::Threading::STARTUPINFOW {
    use windows::Win32::System::Threading::{STARTF_USESHOWWINDOW, STARTUPINFOW};

    STARTUPINFOW {
        cb: std::mem::size_of::<STARTUPINFOW>() as u32,
        dwFlags: STARTF_USESHOWWINDOW,
        wShowWindow: 0, // SW_HIDE
        ..Default::default()
    }
}

/// Windows command-line quoting for `CreateProcessW` (spaces/quotes).
#[cfg(any(windows, test))]
fn quote_windows_arg(arg: &str) -> String {
    if !arg.chars().any(|c| c == ' ' || c == '\t' || c == '"') {
        return arg.to_string();
    }
    let mut out = String::with_capacity(arg.len() + 2);
    out.push('"');
    let mut backslashes = 0;
    for ch in arg.chars() {
        match ch {
            '\\' => {
                backslashes += 1;
                out.push('\\');
            },
            '"' => {
                out.push_str(&"\\".repeat(backslashes + 1));
                out.push('"');
                backslashes = 0;
            },
            _ => {
                backslashes = 0;
                out.push(ch);
            },
        }
    }
    out.push_str(&"\\".repeat(backslashes));
    out.push('"');
    out
}

#[cfg(not(windows))]
fn run_sfx(archive: &Path, staging: &Path) -> Result<u32, AppError> {
    let output = std::process::Command::new(archive)
        .args(sfx_args(staging))
        .output()
        .map_err(|e| AppError::Io(format!("run 7z sfx {}: {e}", archive.display())))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(AppError::InvalidInput(format!(
            "7z sfx {} exited with {}: {}",
            archive.display(),
            output.status,
            stderr.trim()
        )));
    }
    Ok(0)
}

/// If `marker_rel` is not at the `staging` root but lives one level down
/// under a single top-level directory (node portable-zip layout), hoist its
/// children to the root. Best-effort and infallible: the marker check after
/// extraction decides accept/reject.
fn unwrap_single_top_dir(staging: &Path, marker_rel: &str) {
    if staging.join(marker_rel).exists() {
        return;
    }
    let Ok(entries) = std::fs::read_dir(staging) else {
        return;
    };
    let tops: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
    if tops.len() != 1 || !tops[0].is_dir() || !tops[0].join(marker_rel).exists() {
        return;
    }
    let top = &tops[0];
    let Ok(children) = std::fs::read_dir(top) else {
        return;
    };
    let mut moved = true;
    for child in children.flatten() {
        if std::fs::rename(child.path(), staging.join(child.file_name())).is_err() {
            moved = false;
            break;
        }
    }
    if moved {
        let _ = std::fs::remove_dir(top);
    }
}

/// Response header summary for diagnostics (never the body).
fn response_meta(resp: &reqwest::Response) -> String {
    let header = |name: reqwest::header::HeaderName| {
        resp.headers().get(name).and_then(|value| value.to_str().ok()).unwrap_or("-")
    };
    format!(
        "content-encoding={}, content-length={}, content-type={}",
        header(reqwest::header::CONTENT_ENCODING),
        header(reqwest::header::CONTENT_LENGTH),
        header(reqwest::header::CONTENT_TYPE),
    )
}

/// 生成 staging/归档临时文件名用的 nonce（纳秒 + pid + 进程内自增序号）。
pub(crate) fn nonce() -> u128 {
    // Windows 的 SystemTime 粒度可能让同一刻的两次调用拿到相同纳秒；并行测试 /
    // 并发下载会因此共用同一个 staging 目录（实测 `os error 183`）。用
    // 纳秒 + 进程 id + 进程内自增序号，避免同刻重名。
    use std::sync::atomic::{AtomicU64, Ordering};

    static SEQ: AtomicU64 = AtomicU64::new(0);
    let seq = SEQ.fetch_add(1, Ordering::Relaxed);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or_default();
    (nanos << 32) | (u128::from(std::process::id()) << 16) | u128::from(seq & 0xffff)
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::pin::Pin;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Arc, Mutex};
    use std::task::{Context, Poll};
    use std::time::Duration;

    use tokio::io::AsyncWrite;

    use super::{
        git, nonce,
        staging::{ArchiveKind, StagingSession},
        webview2,
    };

    type SharedWriteSizes = Arc<Mutex<Vec<usize>>>;
    type SharedBytes = Arc<Mutex<Vec<u8>>>;

    struct RecordingSink {
        written: SharedWriteSizes,
        collected: SharedBytes,
        fail_after: Option<usize>,
    }

    impl RecordingSink {
        fn new(fail_after: Option<usize>) -> (Self, SharedWriteSizes, SharedBytes) {
            let written = Arc::new(Mutex::new(Vec::new()));
            let collected = Arc::new(Mutex::new(Vec::new()));
            (
                Self { written: written.clone(), collected: collected.clone(), fail_after },
                written,
                collected,
            )
        }
    }

    impl AsyncWrite for RecordingSink {
        fn poll_write(
            self: Pin<&mut Self>,
            _cx: &mut Context<'_>,
            buf: &[u8],
        ) -> Poll<std::io::Result<usize>> {
            let already: usize = self.written.lock().expect("written lock").iter().sum();
            if self.fail_after.is_some_and(|limit| already + buf.len() > limit) {
                return Poll::Ready(Err(std::io::Error::other("sink write failed")));
            }
            self.written.lock().expect("written lock").push(buf.len());
            self.collected.lock().expect("collected lock").extend_from_slice(buf);
            Poll::Ready(Ok(buf.len()))
        }

        fn poll_flush(self: Pin<&mut Self>, _cx: &mut Context<'_>) -> Poll<std::io::Result<()>> {
            Poll::Ready(Ok(()))
        }

        fn poll_shutdown(self: Pin<&mut Self>, _cx: &mut Context<'_>) -> Poll<std::io::Result<()>> {
            Poll::Ready(Ok(()))
        }
    }

    fn temp_root(tag: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("adl-env-{tag}-{}", nonce()));
        std::fs::create_dir_all(&dir).expect("create temp root");
        dir
    }

    fn dir_entries(dir: &Path) -> Vec<String> {
        std::fs::read_dir(dir)
            .expect("read dir")
            .flatten()
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .collect()
    }

    /// 回归：同刻两次取 nonce 必须不同（Windows 时钟粒度下曾撞同一 staging 目录）。
    #[test]
    fn nonce_is_unique_within_a_process() {
        let first = nonce();
        let second = nonce();
        assert_ne!(first, second);
    }

    #[test]
    fn parses_reg_query_pv_line() {
        let out = "    pv    REG_SZ    140.0.3485.94";
        assert_eq!(webview2::parse_pv(out), Some("140.0.3485.94".into()));
        assert_eq!(webview2::parse_pv(""), None);
    }

    #[test]
    fn picks_highest_of_hklm_hkcu() {
        assert_eq!(
            webview2::pick_highest(Some("139.0.0.0"), Some("140.0.0.0")),
            Some("140.0.0.0".into())
        );
    }

    #[test]
    fn webview2_queries_documented_clients_keys() {
        assert_eq!(
            webview2::hklm_machine_keys(),
            [
                r"HKLM\SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}",
                r"HKLM\SOFTWARE\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}",
            ]
        );
        assert_eq!(
            webview2::hkcu_key(),
            r"HKCU\SOFTWARE\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}"
        );
    }

    #[test]
    fn picks_highest_across_three_hives() {
        let machine_best = webview2::pick_highest(Some("139.0.0.0"), Some("155.0.4283.62"));
        assert_eq!(
            webview2::pick_highest(machine_best.as_deref(), Some("140.0.0.0")),
            Some("155.0.4283.62".into())
        );
    }

    #[test]
    fn git_portable_url_uses_verbatim_tag_and_asset() {
        assert_eq!(
            git::portable_git_url(
                git::OFFICIAL_GIT_BASE,
                "v2.56.0.windows.4",
                "PortableGit-2.56.0.4-64-bit.7z.exe"
            ),
            "https://github.com/git-for-windows/git/releases/download/v2.56.0.windows.4/PortableGit-2.56.0.4-64-bit.7z.exe"
        );
    }

    #[test]
    fn sfx_args_use_silent_output_and_never_gm2() {
        let args = super::sfx_args(std::path::Path::new("C:/tmp/stage"));
        assert_eq!(args, vec!["-y".to_string(), "-oC:/tmp/stage".to_string()]);
        assert!(!args.iter().any(|arg| arg.contains("-gm2")));
    }

    #[test]
    fn windows_arg_quoting_handles_spaces_and_quotes() {
        assert_eq!(super::quote_windows_arg("plain"), "plain");
        assert_eq!(super::quote_windows_arg(r"C:\Program Files\Git"), r#""C:\Program Files\Git""#);
        assert_eq!(super::quote_windows_arg(r#"a"b"#), r#""a\"b""#);
    }

    #[cfg(windows)]
    #[test]
    fn sfx_startup_info_hides_the_window() {
        use windows::Win32::System::Threading::STARTF_USESHOWWINDOW;

        let info = super::hidden_startup_info();
        assert_eq!(info.dwFlags, STARTF_USESHOWWINDOW);
        assert_eq!(info.wShowWindow, 0);
        assert_eq!(
            info.cb as usize,
            std::mem::size_of::<windows::Win32::System::Threading::STARTUPINFOW>()
        );
    }

    #[test]
    fn git_version_parses() {
        assert_eq!(git::parse_version("git version 2.47.1.windows.1"), Some("2.47.1".into()));
        assert_eq!(git::parse_version("not git"), None);
    }

    #[test]
    fn sha256_hex_matches_known_digest() {
        assert_eq!(
            super::sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn sha256_manifest_picks_the_matching_asset() {
        let body = "\
d2046d28c2c3dcd211ac5145c0bf30e2047ef9dfb306693c8c6e2eccd8b95fa5  node-v24.22.1-win-x64.zip
aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa  node-v24.22.1-win-x86.zip
";
        assert_eq!(
            super::parse_sha256_manifest(body, "node-v24.22.1-win-x64.zip").as_deref(),
            Some("d2046d28c2c3dcd211ac5145c0bf30e2047ef9dfb306693c8c6e2eccd8b95fa5")
        );
        assert!(super::parse_sha256_manifest(body, "missing.zip").is_none());
    }

    #[test]
    fn verify_sha256_rejects_a_mismatch() {
        let err = super::verify_sha256_hex(
            "https://example/asset.zip",
            "0000000000000000000000000000000000000000000000000000000000000000",
            "1111111111111111111111111111111111111111111111111111111111111111",
        )
        .expect_err("mismatch must fail");
        assert!(err.to_string().contains("checksum mismatch"), "{err}");
    }

    #[test]
    fn candidate_urls_are_unique_and_mirror_first_when_preferred() {
        let primary = "https://configured/asset";
        let mirror = "https://mirror/asset";
        let official = "https://official/asset";
        assert_eq!(
            super::candidate_urls(primary.into(), mirror.into(), official.into(), true),
            vec![mirror, primary, official]
        );
        assert_eq!(
            super::candidate_urls(primary.into(), mirror.into(), official.into(), false),
            vec![primary, mirror, official]
        );
    }

    #[test]
    fn hosted_install_paths_are_recognised() {
        assert!(super::is_hosted_install_path(
            r"C:\Users\x\AppData\Roaming\com.adlo.app.slot-1\env-hosted\git\installed\2.56.0\bin\git.exe"
        ));
        assert!(super::is_hosted_install_path("D:/d/env-hosted/node/installed/24.22.1/node.exe"));
        assert!(!super::is_hosted_install_path(r"C:\Program Files\Git\cmd\git.exe"));
    }

    #[test]
    fn first_system_candidate_skips_hosted_entries() {
        let out = "C:\\Users\\x\\AppData\\Roaming\\com.adlo.app\\env-hosted\\git\\installed\\2.56.0\\bin\\git.exe\r\nC:\\Program Files\\Git\\cmd\\git.exe\r\n";
        assert_eq!(
            super::first_system_candidate(out).as_deref(),
            Some(r"C:\Program Files\Git\cmd\git.exe")
        );
        assert_eq!(
            super::first_system_candidate("D:/d/env-hosted/node/installed/1/node.exe"),
            None
        );
        assert_eq!(super::first_system_candidate(""), None);
    }

    #[test]
    fn is_sha256_hex_requires_64_hex_chars() {
        assert!(super::is_sha256_hex(
            "d2046d28c2c3dcd211ac5145c0bf30e2047ef9dfb306693c8c6e2eccd8b95fa5"
        ));
        assert!(!super::is_sha256_hex(""));
        assert!(!super::is_sha256_hex("xyz"));
        assert!(!super::is_sha256_hex(
            "d2046d28c2c3dcd211ac5145c0bf30e2047ef9dfb306693c8c6e2eccd8b95fa"
        ));
    }

    fn sample_zip() -> Vec<u8> {
        use std::io::Write;
        let mut buffer = std::io::Cursor::new(Vec::new());
        {
            let mut writer = zip::ZipWriter::new(&mut buffer);
            writer
                .start_file("node.exe", zip::write::SimpleFileOptions::default())
                .expect("start zip entry");
            writer.write_all(b"fake node").expect("write zip entry");
            writer.finish().expect("finish zip");
        }
        buffer.into_inner()
    }

    async fn spawn_http_stub(body: Vec<u8>) -> String {
        spawn_chunked_http_stub(body, 1, Duration::ZERO).await
    }

    async fn spawn_chunked_http_stub(
        body: Vec<u8>,
        chunk_count: usize,
        chunk_delay: Duration,
    ) -> String {
        spawn_chunked_http_stub_with_length(body, chunk_count, chunk_delay, true).await
    }

    async fn spawn_chunked_http_stub_with_length(
        body: Vec<u8>,
        chunk_count: usize,
        chunk_delay: Duration,
        include_content_length: bool,
    ) -> String {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.expect("bind stub");
        let addr = listener.local_addr().expect("stub addr");
        tokio::spawn(async move {
            if let Ok((mut socket, _)) = listener.accept().await {
                let mut request = [0u8; 2048];
                let _ = socket.read(&mut request).await;
                let header = if include_content_length {
                    format!(
                        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                        body.len()
                    )
                } else {
                    "HTTP/1.1 200 OK\r\nConnection: close\r\n\r\n".to_string()
                };
                let _ = socket.write_all(header.as_bytes()).await;
                let chunk_size = (body.len() / chunk_count.max(1)).max(1);
                for chunk in body.chunks(chunk_size) {
                    if !chunk_delay.is_zero() {
                        tokio::time::sleep(chunk_delay).await;
                    }
                    if socket.write_all(chunk).await.is_err() {
                        break;
                    }
                    let _ = socket.flush().await;
                }
            }
        });
        format!("http://{addr}/artifact.bin")
    }

    #[test]
    fn order_urls_by_probe_puts_fast_successes_first_and_keeps_fallback_order() {
        let urls = vec!["slow".to_string(), "failed".to_string(), "fast".to_string()];
        let ranked = super::order_urls_by_probe(&urls, &[Some(900), None, Some(120)]);
        assert_eq!(ranked, vec!["fast".to_string(), "slow".to_string(), "failed".to_string()]);
        let all_failed = super::order_urls_by_probe(&urls, &[None, None, None]);
        assert_eq!(all_failed, urls);
    }

    #[tokio::test]
    async fn rank_download_urls_prefers_the_responsive_source() {
        let body = vec![b'x'; super::SOURCE_PROBE_BYTES];
        let slow = spawn_chunked_http_stub(body.clone(), 1, Duration::from_millis(300)).await;
        let fast = spawn_chunked_http_stub(body, 1, Duration::ZERO).await;
        let client = reqwest::Client::builder().no_proxy().build().expect("client");
        let ranked = super::rank_download_urls(&client, &[slow.clone(), fast.clone()]).await;
        assert_eq!(ranked[0], fast);
        assert_eq!(ranked[1], slow);
    }

    #[tokio::test]
    async fn download_to_sink_streams_chunks_and_reports_streaming_progress() {
        let body = vec![b'x'; 256 * 1024];
        let url = spawn_chunked_http_stub(body.clone(), 8, Duration::from_millis(60)).await;
        let client = reqwest::Client::builder().no_proxy().build().expect("client");
        let reporter = adl_hosted::ProgressTask::new();
        reporter.begin_with("env-git-install", "git test", false);
        let task_reporter = reporter.clone();
        let url_for_task = url.clone();
        let (sink, written, collected) = RecordingSink::new(None);
        let handle = tokio::spawn(async move {
            let receipt =
                super::download_to_sink(&client, &url_for_task, sink, &task_reporter).await;
            (receipt, written, collected)
        });
        let mut percents = Vec::new();
        loop {
            if let Some(snapshot) = reporter.snapshot() {
                if let Some(percent) = snapshot.percent {
                    if percents.last().copied() != Some(percent) {
                        percents.push(percent);
                    }
                }
            }
            if handle.is_finished() {
                break;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        let (receipt, written, collected) = handle.await.expect("join");
        let receipt = receipt.expect("stream download");
        let writes = written.lock().expect("written lock").clone();
        assert!(writes.len() > 1, "sink should receive multiple streamed writes: {writes:?}");
        let max_write = writes.iter().copied().max().unwrap_or(0);
        assert!(
            max_write < body.len(),
            "no single sink write may hold the whole archive: max={max_write}, total={}",
            body.len()
        );
        assert_eq!(*collected.lock().expect("collected lock"), body);
        assert_eq!(receipt.bytes, body.len() as u64);
        assert_eq!(receipt.sha256, super::sha256_hex(&body));
        let snapshot = reporter.snapshot().expect("final snapshot");
        assert_eq!(snapshot.phase, adl_hosted::ProgressPhase::Finalizing);
        assert_eq!(snapshot.percent, Some(90));
        assert!(
            percents.iter().any(|percent| *percent > 1 && *percent < 90),
            "expected intermediate streaming progress, got {percents:?}"
        );
    }

    #[tokio::test]
    async fn download_to_sink_keeps_installing_progress_without_content_length() {
        let body = vec![b'y'; 64 * 1024];
        let url =
            spawn_chunked_http_stub_with_length(body.clone(), 4, Duration::from_millis(60), false)
                .await;
        let client = reqwest::Client::builder().no_proxy().build().expect("client");
        let reporter = adl_hosted::ProgressTask::new();
        reporter.begin_with("env-git-install", "git test", false);
        let task_reporter = reporter.clone();
        let url_for_task = url.clone();
        let (sink, _written, collected) = RecordingSink::new(None);
        let handle = tokio::spawn(async move {
            let receipt =
                super::download_to_sink(&client, &url_for_task, sink, &task_reporter).await;
            (receipt, collected)
        });
        let mut saw_installing_fallback = false;
        loop {
            if let Some(snapshot) = reporter.snapshot() {
                if snapshot.phase == adl_hosted::ProgressPhase::Installing
                    && snapshot.percent == Some(1)
                    && snapshot.done > 0
                {
                    saw_installing_fallback = true;
                }
            }
            if handle.is_finished() {
                break;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        let (receipt, collected) = handle.await.expect("join");
        let receipt = receipt.expect("stream download");
        assert_eq!(*collected.lock().expect("collected lock"), body);
        assert_eq!(receipt.sha256, super::sha256_hex(&body));
        assert!(
            saw_installing_fallback,
            "unknown Content-Length must keep 1% Installing progress with advancing bytes"
        );
        let snapshot = reporter.snapshot().expect("final snapshot");
        assert_eq!(snapshot.phase, adl_hosted::ProgressPhase::Finalizing);
        assert_eq!(snapshot.percent, Some(90));
    }

    #[tokio::test]
    async fn download_to_sink_propagates_write_failure() {
        let body = vec![b'z'; 64 * 1024];
        let url = spawn_chunked_http_stub(body, 4, Duration::from_millis(20)).await;
        let client = reqwest::Client::builder().no_proxy().build().expect("client");
        let reporter = adl_hosted::ProgressTask::new();
        reporter.begin_with("env-git-install", "git test", false);
        let (sink, _written, _collected) = RecordingSink::new(Some(1024));
        let err = super::download_to_sink(&client, &url, sink, &reporter)
            .await
            .expect_err("sink failure must propagate");
        assert!(matches!(err, adl_errors::AppError::Io(_)), "unexpected error: {err}");
    }

    #[tokio::test]
    async fn download_to_sink_honours_cancellation() {
        let body = vec![b'c'; 64 * 1024];
        let url = spawn_chunked_http_stub(body, 4, Duration::from_millis(30)).await;
        let client = reqwest::Client::builder().no_proxy().build().expect("client");
        let reporter = adl_hosted::ProgressTask::new();
        reporter.begin_with("env-node-install", "node test", false);
        reporter.cancel();
        let (sink, written, _collected) = RecordingSink::new(None);
        let err = super::download_to_sink(&client, &url, sink, &reporter)
            .await
            .expect_err("cancelled download must fail");
        assert!(matches!(err, adl_errors::AppError::Cancelled(_)), "unexpected error: {err}");
        assert!(written.lock().expect("written lock").is_empty(), "cancelled before writing");
    }

    #[tokio::test]
    async fn staging_session_commit_refuses_cancelled_and_cleans_up() {
        let root = temp_root("staging-commit-cancel");
        let mut session = StagingSession::begin_in(&root).expect("session");
        let (archive, file) = session.create_archive(ArchiveKind::Zip).await.expect("archive");
        drop(file);
        std::fs::write(&archive, b"partial").expect("write archive");
        let reporter = adl_hosted::ProgressTask::new();
        reporter.begin_with("env-node-install", "node test", false);
        reporter.cancel();

        let err = session.commit(&reporter).await.expect_err("cancelled commit must fail");
        assert!(matches!(err, adl_errors::AppError::Cancelled(_)), "unexpected error: {err}");
        assert!(dir_entries(&root).is_empty(), "leftovers: {:?}", dir_entries(&root));
        let _ = std::fs::remove_dir_all(&root);
    }

    async fn await_cancel_after_first_bytes(reporter: &adl_hosted::ProgressTask) {
        let mut attempts = 0;
        while attempts < 400 {
            if let Some(snapshot) = reporter.snapshot() {
                if snapshot.done > 0 {
                    reporter.cancel();
                    return;
                }
            }
            attempts += 1;
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        panic!("download never reported progress before cancellation");
    }

    #[tokio::test]
    async fn stage_zip_cancels_mid_download_and_cleans_up() {
        let body = vec![b'z'; 256 * 1024];
        let url = spawn_chunked_http_stub(body, 8, Duration::from_millis(60)).await;
        let client = reqwest::Client::builder().no_proxy().build().expect("client");
        let reporter = adl_hosted::ProgressTask::new();
        reporter.begin_with("env-node-install", "node test", false);
        let root = temp_root("stage-zip-cancel");
        let session = StagingSession::begin_in(&root).expect("session");
        let task_reporter = reporter.clone();
        let handle = tokio::spawn(async move {
            super::stage_zip(
                &client,
                &url,
                session,
                "node.exe",
                "0000000000000000000000000000000000000000000000000000000000000000",
                &task_reporter,
            )
            .await
        });
        await_cancel_after_first_bytes(&reporter).await;
        let err = handle.await.expect("join").expect_err("cancelled download must fail");
        assert!(matches!(err, adl_errors::AppError::Cancelled(_)), "unexpected error: {err}");
        assert!(dir_entries(&root).is_empty(), "leftovers: {:?}", dir_entries(&root));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn stage_sfx_cancels_mid_download_and_cleans_up() {
        let body = vec![b's'; 256 * 1024];
        let url = spawn_chunked_http_stub(body, 8, Duration::from_millis(60)).await;
        let client = reqwest::Client::builder().no_proxy().build().expect("client");
        let reporter = adl_hosted::ProgressTask::new();
        reporter.begin_with("env-git-install", "git test", false);
        let root = temp_root("stage-sfx-cancel");
        let session = StagingSession::begin_in(&root).expect("session");
        let task_reporter = reporter.clone();
        let handle = tokio::spawn(async move {
            super::stage_sfx(
                &client,
                &url,
                session,
                "cmd/git.exe",
                "0000000000000000000000000000000000000000000000000000000000000000",
                &task_reporter,
            )
            .await
        });
        await_cancel_after_first_bytes(&reporter).await;
        let err = handle.await.expect("join").expect_err("cancelled download must fail");
        assert!(matches!(err, adl_errors::AppError::Cancelled(_)), "unexpected error: {err}");
        assert!(dir_entries(&root).is_empty(), "leftovers: {:?}", dir_entries(&root));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn stage_zip_commits_staging_and_removes_archive() {
        let zip = sample_zip();
        let expected = super::sha256_hex(&zip);
        let url = spawn_http_stub(zip).await;
        let client = reqwest::Client::builder().no_proxy().build().expect("client");
        let reporter = adl_hosted::ProgressTask::new();
        reporter.begin_with("env-node-install", "node test", false);
        let root = temp_root("stage-zip-ok");
        let session = StagingSession::begin_in(&root).expect("session");
        let staging = super::stage_zip(&client, &url, session, "node.exe", &expected, &reporter)
            .await
            .expect("staged zip");
        assert!(staging.join("node.exe").is_file());
        let entries = dir_entries(&root);
        assert_eq!(entries.len(), 1, "only staging dir remains: {entries:?}");
        assert_eq!(Path::new(&entries[0]), Path::new(staging.file_name().expect("staging name")));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn stage_zip_cleans_up_on_checksum_mismatch() {
        let url = spawn_http_stub(sample_zip()).await;
        let client = reqwest::Client::builder().no_proxy().build().expect("client");
        let reporter = adl_hosted::ProgressTask::new();
        reporter.begin_with("env-node-install", "node test", false);
        let root = temp_root("stage-zip-mismatch");
        let session = StagingSession::begin_in(&root).expect("session");
        let err = super::stage_zip(
            &client,
            &url,
            session,
            "node.exe",
            "0000000000000000000000000000000000000000000000000000000000000000",
            &reporter,
        )
        .await
        .expect_err("mismatch must fail");
        assert!(err.to_string().contains("checksum mismatch"), "{err}");
        assert!(dir_entries(&root).is_empty(), "leftovers: {:?}", dir_entries(&root));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn stage_sfx_cleans_up_on_checksum_mismatch_without_running() {
        let url = spawn_http_stub(b"not a real sfx".to_vec()).await;
        let client = reqwest::Client::builder().no_proxy().build().expect("client");
        let reporter = adl_hosted::ProgressTask::new();
        reporter.begin_with("env-git-install", "git test", false);
        let root = temp_root("stage-sfx-mismatch");
        let session = StagingSession::begin_in(&root).expect("session");
        let err = super::stage_sfx(
            &client,
            &url,
            session,
            "cmd/git.exe",
            "0000000000000000000000000000000000000000000000000000000000000000",
            &reporter,
        )
        .await
        .expect_err("mismatch must fail");
        assert!(err.to_string().contains("checksum mismatch"), "{err}");
        assert!(dir_entries(&root).is_empty(), "leftovers: {:?}", dir_entries(&root));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn stage_sfx_cleans_up_when_extractor_fails() {
        let payload = b"not a real sfx".to_vec();
        let expected = super::sha256_hex(&payload);
        let url = spawn_http_stub(payload).await;
        let client = reqwest::Client::builder().no_proxy().build().expect("client");
        let reporter = adl_hosted::ProgressTask::new();
        reporter.begin_with("env-git-install", "git test", false);
        let root = temp_root("stage-sfx-fail");
        let session = StagingSession::begin_in(&root).expect("session");
        let err = super::stage_sfx(&client, &url, session, "cmd/git.exe", &expected, &reporter)
            .await
            .expect_err("invalid sfx must fail");
        assert!(!err.to_string().is_empty());
        assert!(dir_entries(&root).is_empty(), "leftovers: {:?}", dir_entries(&root));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn fetch_from_best_source_stops_after_cancelled_fetch() {
        let client = reqwest::Client::builder().no_proxy().build().expect("client");
        let reporter = adl_hosted::ProgressTask::new();
        reporter.begin_with("env-git-install", "git test", false);
        let calls = Arc::new(AtomicUsize::new(0));
        let calls_for_fetch = calls.clone();
        let result = super::fetch_from_best_source(
            &client,
            &["http://127.0.0.1:1/a".to_string(), "http://127.0.0.1:1/b".to_string()],
            &reporter,
            move |_url, _report| {
                let calls = calls_for_fetch.clone();
                Box::pin(async move {
                    calls.fetch_add(1, Ordering::SeqCst);
                    Err::<String, adl_errors::AppError>(adl_errors::AppError::Cancelled(
                        "cancelled by test".into(),
                    ))
                })
            },
        )
        .await
        .expect_err("cancelled fetch must stop the source loop");
        assert!(result.cancelled, "failure must be flagged cancelled: {result:?}");
        assert_eq!(calls.load(Ordering::SeqCst), 1, "cancelled fetch must not try the next source");
    }

    #[tokio::test]
    async fn fetch_from_best_source_ranks_sources_and_advances_progress() {
        use std::sync::{
            Arc, Mutex,
            atomic::{AtomicBool, Ordering},
        };

        let body = vec![b'z'; super::SOURCE_PROBE_BYTES];
        let slow = spawn_chunked_http_stub(body.clone(), 1, Duration::from_millis(300)).await;
        let fast = spawn_chunked_http_stub(body, 1, Duration::ZERO).await;
        let client = reqwest::Client::builder().no_proxy().build().expect("client");
        let reporter = adl_hosted::ProgressTask::new();
        reporter.begin_with("env-git-install", "git test", false);
        let calls = Arc::new(Mutex::new(Vec::new()));
        let saw_task = Arc::new(AtomicBool::new(false));
        let calls_for_fetch = calls.clone();
        let saw_task_for_fetch = saw_task.clone();
        let fast_for_fetch = fast.clone();
        let result: Result<String, _> = super::fetch_from_best_source(
            &client,
            &[slow.clone(), fast.clone()],
            &reporter,
            move |url, report| {
                let calls = calls_for_fetch.clone();
                let saw_task = saw_task_for_fetch.clone();
                let fast_url = fast_for_fetch.clone();
                Box::pin(async move {
                    calls.lock().expect("calls lock").push(url.clone());
                    saw_task.store(report.snapshot().is_some(), Ordering::SeqCst);
                    if url == fast_url {
                        report.update(
                            adl_hosted::ProgressPhase::Installing,
                            Some(42),
                            42,
                            100,
                            false,
                        );
                        return Err(adl_errors::AppError::Network("fast source failed".into()));
                    }
                    Ok(url)
                })
            },
        )
        .await;

        assert_eq!(result.expect("fallback source succeeds"), slow);
        assert_eq!(*calls.lock().expect("calls lock"), vec![fast, slow]);
        assert!(saw_task.load(Ordering::SeqCst), "fetch must receive the task reporter");
        let snapshot = reporter.snapshot().expect("snapshot");
        assert_eq!(snapshot.phase, adl_hosted::ProgressPhase::Finalizing);
        assert_eq!(snapshot.percent, Some(95));
    }

    #[tokio::test]
    async fn fetch_and_stage_accepts_the_matching_checksum() {
        let zip = sample_zip();
        let expected = super::sha256_hex(&zip);
        let url = spawn_http_stub(zip).await;
        let client = reqwest::Client::builder().no_proxy().build().expect("client");
        let reporter = adl_hosted::ProgressTask::new();
        let staging = super::fetch_and_stage(&client, &url, "node.exe", &expected, &reporter)
            .await
            .expect("verified staging");
        assert!(staging.join("node.exe").is_file());
        let _ = std::fs::remove_dir_all(&staging);
    }

    #[tokio::test]
    async fn fetch_and_stage_rejects_a_checksum_mismatch() {
        let url = spawn_http_stub(sample_zip()).await;
        let client = reqwest::Client::builder().no_proxy().build().expect("client");
        let reporter = adl_hosted::ProgressTask::new();
        let err = super::fetch_and_stage(
            &client,
            &url,
            "node.exe",
            "0000000000000000000000000000000000000000000000000000000000000000",
            &reporter,
        )
        .await
        .expect_err("mismatch must fail");
        assert!(err.to_string().contains("checksum mismatch"), "{err}");
    }

    #[tokio::test]
    async fn fetch_and_stage_sfx_rejects_before_executing() {
        let url = spawn_http_stub(b"not a real sfx".to_vec()).await;
        let client = reqwest::Client::builder().no_proxy().build().expect("client");
        let reporter = adl_hosted::ProgressTask::new();
        let err = super::fetch_and_stage_sfx(
            &client,
            &url,
            "cmd/git.exe",
            "0000000000000000000000000000000000000000000000000000000000000000",
            &reporter,
        )
        .await
        .expect_err("mismatch must fail");
        assert!(err.to_string().contains("checksum mismatch"), "{err}");
    }
}
