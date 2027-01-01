//! OpenCode 平台包安装：直接下载 npm 平台包 tarball，解出单个自包含可执行文件。
//!
//! 与 DSH 的 npm 安装不同，OpenCode 的产物就是平台包里一个 exe（Windows）/
//! 可执行文件，不需要 node 运行时。上游 `opencode-ai/postinstall.mjs` 做的三件事
//! 在这里等价实现：按 AVX2 选普通/`-baseline` 包、取 `package/bin/opencode*`、
//! 跑一次 `--version` 校验。

use std::path::Path;

use super::HarnessError;
use super::hosted::{ProgressPhase, ProgressTask};

use crate::harness_version::spec;

/// 一次平台包安装的输入。
pub struct PlatformInstallInput<'a> {
    /// 版本描述符（1.x `OPENCODE` / 2.x `OPENCODE_V2`），决定平台包前缀与 marker。
    pub spec: &'a spec::HarnessSpec,
    /// harness 版本目录（`installed/` 与 `selected.txt` 的父目录）。
    pub root: &'a Path,
    /// 数据根（读下载源/代理配置）。
    pub data_dir: &'a Path,
    pub version: &'a str,
    /// 安装完成后是否写 `selected.txt`。
    pub select: bool,
    /// `std::env::consts::OS` 口径（`windows`/`linux`/`macos`）。
    pub platform: &'a str,
    /// `std::env::consts::ARCH` 口径（`x86_64` 由调用方归一为 `x64`）。
    pub arch: &'a str,
    pub avx2: bool,
    /// 是否执行一次 `--version` 校验（生产为 true；离线单测可置 false）。
    pub verify: bool,
}

fn nonce() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or_default()
}

/// npm 平台包 tarball 地址。
///
/// scoped 包的 tarball 文件名不带 scope：`@opencode/cli-windows-x64` →
/// `.../@opencode/cli-windows-x64/-/cli-windows-x64-<version>.tgz`。
pub fn platform_tarball_url(registry: &str, package: &str, version: &str) -> String {
    let filename = package.rsplit('/').next().unwrap_or(package);
    format!(
        "{}/{package}/-/{filename}-{version}.tgz",
        registry.trim_end_matches('/')
    )
}

fn percent(done: u64, total: u64) -> Option<u8> {
    done.checked_mul(100)?
        .checked_div(total)
        .map(|p| p.min(99) as u8)
}

fn cancelled() -> HarnessError {
    HarnessError::Cancelled("opencode install cancelled".to_string())
}

async fn download_to_file(
    client: &reqwest::Client,
    url: &str,
    dest: &Path,
    task: &ProgressTask,
) -> Result<u64, HarnessError> {
    let mut resp = client
        .get(url)
        .timeout(std::time::Duration::from_secs(30))
        .send()
        .await
        .map_err(|e| HarnessError::Network(format!("download opencode package failed: {e}")))?;
    let status = resp.status();
    if !status.is_success() {
        return Err(HarnessError::Network(format!(
            "download opencode package failed: HTTP {status}"
        )));
    }
    let total = resp.content_length().unwrap_or(0);
    let mut file = tokio::fs::File::create(dest)
        .await
        .map_err(|e| HarnessError::Io(format!("create {}: {e}", dest.display())))?;
    let mut done = 0u64;
    while let Some(chunk) = resp
        .chunk()
        .await
        .map_err(|e| HarnessError::Network(format!("read opencode package failed: {e}")))?
    {
        if task.is_cancelled() {
            return Err(cancelled());
        }
        tokio::io::AsyncWriteExt::write_all(&mut file, &chunk)
            .await
            .map_err(|e| HarnessError::Io(format!("write {}: {e}", dest.display())))?;
        done += chunk.len() as u64;
        task.update(
            ProgressPhase::Installing,
            percent(done, total),
            done,
            total,
            true,
        );
    }
    tokio::io::AsyncWriteExt::flush(&mut file)
        .await
        .map_err(|e| HarnessError::Io(format!("flush {}: {e}", dest.display())))?;
    Ok(done)
}

/// 从 `.tgz` 中解出 `package/<bin_rel>` 到 `dest`，返回写入字节数。
///
/// 只写目标条目：tar 里的其它路径（含绝对路径/`..`）一律不落地，天然规避
/// tar-slip；路径比较按 `/` 归一，兼容 Windows。
pub fn extract_binary_from_tgz(
    tgz: &Path,
    bin_rel: &str,
    dest: &Path,
) -> Result<u64, HarnessError> {
    let wanted = format!("package/{}", bin_rel.replace('\\', "/"));
    let file = std::fs::File::open(tgz)
        .map_err(|e| HarnessError::Io(format!("open {}: {e}", tgz.display())))?;
    let mut archive = tar::Archive::new(flate2::read::GzDecoder::new(file));
    let entries = archive
        .entries()
        .map_err(|e| HarnessError::Io(format!("read tar {}: {e}", tgz.display())))?;
    for entry in entries {
        let mut entry = entry
            .map_err(|e| HarnessError::Io(format!("read tar entry in {}: {e}", tgz.display())))?;
        let path = entry
            .path()
            .map_err(|e| HarnessError::Io(format!("read tar path in {}: {e}", tgz.display())))?;
        if path.to_string_lossy().replace('\\', "/") != wanted {
            continue;
        }
        if let Some(parent) = dest.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| HarnessError::Io(format!("create {}: {e}", parent.display())))?;
        }
        let mut out = std::fs::File::create(dest)
            .map_err(|e| HarnessError::Io(format!("create {}: {e}", dest.display())))?;
        let written = std::io::copy(&mut entry, &mut out)
            .map_err(|e| HarnessError::Io(format!("extract {}: {e}", dest.display())))?;
        // tar entry 的 mode 不随 `io::copy` 落盘：macOS/Linux 上解出的二进制会是
        // 0644，随后 `verify_binary` 执行即 EACCES。显式补上可执行位。
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(dest, std::fs::Permissions::from_mode(0o755))
                .map_err(|e| HarnessError::Io(format!("chmod {}: {e}", dest.display())))?;
        }
        return Ok(written);
    }
    Err(HarnessError::NotFound(format!(
        "{} not found in {}",
        wanted,
        tgz.display()
    )))
}

async fn verify_binary(path: &Path) -> Result<(), HarnessError> {
    let output = tokio::process::Command::new(path)
        .arg("--version")
        .output()
        .await
        .map_err(|e| HarnessError::Io(format!("run {} --version: {e}", path.display())))?;
    if !output.status.success() {
        return Err(HarnessError::Io(format!(
            "{} --version exited with {}",
            path.display(),
            output.status
        )));
    }
    Ok(())
}

async fn try_candidate(
    input: &PlatformInstallInput<'_>,
    package: &str,
    client: &reqwest::Client,
    registry: &str,
    tgz: &Path,
    task: &ProgressTask,
) -> Result<(), HarnessError> {
    let url = platform_tarball_url(registry, package, input.version);
    tracing::info!(%url, "opencode install: downloading platform package");
    download_to_file(client, &url, tgz, task).await?;
    let staging = crate::harness_version::installed_dir(input.root).join(format!(
        ".tmp-{}-{}",
        input.version,
        nonce()
    ));
    if staging.exists() {
        let _ = tokio::fs::remove_dir_all(&staging).await;
    }
    tokio::fs::create_dir_all(&staging)
        .await
        .map_err(|e| HarnessError::Io(format!("create {}: {e}", staging.display())))?;
    let dest = staging.join(input.spec.marker_rel);
    let extract_tgz = tgz.to_path_buf();
    let extract_dest = dest.clone();
    let bin_rel = input.spec.marker_rel.to_string();
    let written = match tokio::task::spawn_blocking(move || {
        extract_binary_from_tgz(&extract_tgz, &bin_rel, &extract_dest)
    })
    .await
    {
        Ok(Ok(written)) => written,
        Ok(Err(e)) => {
            let _ = tokio::fs::remove_dir_all(&staging).await;
            return Err(e);
        }
        Err(e) => {
            let _ = tokio::fs::remove_dir_all(&staging).await;
            return Err(HarnessError::Io(format!("extract task failed: {e}")));
        }
    };
    if written == 0 {
        let _ = tokio::fs::remove_dir_all(&staging).await;
        return Err(HarnessError::Io(format!(
            "extracted {} is empty",
            dest.display()
        )));
    }
    if input.verify {
        if let Err(e) = verify_binary(&dest).await {
            let _ = tokio::fs::remove_dir_all(&staging).await;
            return Err(e);
        }
    }
    // 包线标记写进 staging：随版本目录一起原子换位（见 install.rs 同处注释）。
    if let Err(e) = tokio::fs::write(
        staging.join(crate::harness_version::LINE_MARKER),
        format!("{}\n", input.spec.package),
    )
    .await
    {
        let _ = tokio::fs::remove_dir_all(&staging).await;
        return Err(HarnessError::Io(format!("write package line: {e}")));
    }
    let final_dir = crate::harness_version::installed_dir(input.root).join(input.version);
    let swap_staging = staging.clone();
    let swap_target = final_dir.clone();
    let swapped = tokio::task::spawn_blocking(move || {
        crate::harness_version::hosted::swap_into_place(&swap_staging, &swap_target)
    })
    .await
    .unwrap_or_else(|e| Err(HarnessError::Io(format!("swap task failed: {e}"))));
    if let Err(e) = swapped {
        let _ = tokio::fs::remove_dir_all(&staging).await;
        return Err(e);
    }
    Ok(())
}

async fn install_inner(
    input: &PlatformInstallInput<'_>,
    task: &ProgressTask,
    client: &reqwest::Client,
    registry: &str,
) -> Result<String, HarnessError> {
    let version = input.version.trim();
    semver::Version::parse(version)
        .map_err(|_| HarnessError::InvalidInput(format!("invalid version {version}")))?;
    let installed = crate::harness_version::installed_dir(input.root);
    tokio::fs::create_dir_all(&installed)
        .await
        .map_err(|e| HarnessError::Io(format!("create {}: {e}", installed.display())))?;
    let tgz = installed.join(format!(".tmp-{version}-{}.tgz", nonce()));
    let candidates = spec::opencode_platform_packages_with_prefix(
        input.spec.platform_prefix,
        input.platform,
        input.arch,
        input.avx2,
    );
    let mut last_error: Option<HarnessError> = None;
    for package in candidates {
        if task.is_cancelled() {
            let _ = tokio::fs::remove_file(&tgz).await;
            return Err(cancelled());
        }
        task.update(ProgressPhase::Preparing, None, 0, 0, true);
        match try_candidate(input, &package, client, registry, &tgz, task).await {
            Ok(()) => {
                let _ = tokio::fs::remove_file(&tgz).await;
                if !crate::harness_version::is_version_installed_for(
                    input.spec, input.root, version,
                ) {
                    return Err(HarnessError::Io(format!(
                        "installed {version} is incomplete"
                    )));
                }
                if input.select {
                    tokio::fs::write(
                        crate::harness_version::selected_file(input.root),
                        format!("{version}\n"),
                    )
                    .await
                    .map_err(|e| HarnessError::Io(format!("write selected: {e}")))?;
                }
                task.update(ProgressPhase::Finalizing, Some(100), 1, 1, false);
                tracing::info!(%version, package = %package, "opencode install: completed");
                return Ok(version.to_string());
            }
            Err(e @ HarnessError::Cancelled(_)) => {
                let _ = tokio::fs::remove_file(&tgz).await;
                return Err(e);
            }
            Err(e) => {
                tracing::warn!(package = %package, error = %e, "opencode install: candidate failed");
                let _ = tokio::fs::remove_file(&tgz).await;
                last_error = Some(e);
            }
        }
    }
    Err(last_error.unwrap_or_else(|| {
        HarnessError::NotFound(format!("no opencode platform package for {version}"))
    }))
}

/// 安装 OpenCode 指定版本：按平台包候选依次尝试，首个成功即落盘。
///
/// 任务生命周期归调用方（服务端 begin/finish）；本函数只推进进度并在失败时记录错误。
pub async fn install(
    input: PlatformInstallInput<'_>,
    task: &ProgressTask,
) -> Result<String, HarnessError> {
    let config = crate::download_source::load(input.data_dir)?;
    let registry = crate::download_source::resolve_registry(&config).to_string();
    let client = crate::download_source::build_http_client(&config).await?;
    install_with_client(input, task, &client, &registry).await
}

/// 同 [`install`]，但使用调用方提供的 HTTP 客户端与 registry 基址
/// （便于测试注入本地 stub 与复用连接池）。
pub async fn install_with_client(
    input: PlatformInstallInput<'_>,
    task: &ProgressTask,
    client: &reqwest::Client,
    registry: &str,
) -> Result<String, HarnessError> {
    match install_inner(&input, task, client, registry).await {
        Ok(version) => Ok(version),
        Err(e) => {
            task.set_error(&e.to_string());
            Err(e)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    #[test]
    fn scoped_tarball_url_drops_scope_from_filename() {
        assert_eq!(
            platform_tarball_url(
                "https://registry.npmjs.org",
                "@opencode/cli-windows-x64",
                "2.2.5"
            ),
            "https://registry.npmjs.org/@opencode/cli-windows-x64/-/cli-windows-x64-2.2.5.tgz"
        );
        assert_eq!(
            platform_tarball_url(
                "https://registry.npmjs.org",
                "opencode-windows-x64",
                "1.19.5"
            ),
            "https://registry.npmjs.org/opencode-windows-x64/-/opencode-windows-x64-1.19.5.tgz"
        );
    }

    fn nanos() -> u128 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or_default()
    }

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("adlo_oc_{tag}_{}", nanos()));
        std::fs::create_dir_all(&dir).expect("temp dir");
        dir
    }

    fn write_tgz(path: &Path, entries: &[(&str, &[u8])]) {
        let bytes = tgz_bytes(entries);
        std::fs::write(path, bytes).expect("write tgz");
    }

    fn tgz_bytes(entries: &[(&str, &[u8])]) -> Vec<u8> {
        let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
        {
            let mut builder = tar::Builder::new(&mut gz);
            for (name, data) in entries {
                let mut header = tar::Header::new_gnu();
                header.set_size(data.len() as u64);
                header.set_mode(0o755);
                header.set_mtime(0);
                header.set_cksum();
                builder
                    .append_data(&mut header, name, *data)
                    .expect("append tar entry");
            }
            builder.finish().expect("finish tar");
        }
        gz.finish().expect("finish gzip")
    }

    #[tokio::test]
    async fn installs_scoped_opencode_v2_package_from_a_local_registry() {
        let dir = temp_dir("e2e-install-v2");
        let data = dir.join("data");
        let root = dir.join("versions");
        std::fs::create_dir_all(data.join("config")).expect("config dir");
        let body = tgz_bytes(&[("package/bin/opencode.exe", b"fake-opencode-v2")]);

        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let addr = listener.local_addr().expect("addr");
        let served = body.clone();
        let (tx, rx) = tokio::sync::oneshot::channel::<String>();
        tokio::spawn(async move {
            if let Ok((mut sock, _)) = listener.accept().await {
                let mut buf = [0u8; 2048];
                let n = sock.read(&mut buf).await.unwrap_or(0);
                let _ = tx.send(String::from_utf8_lossy(&buf[..n]).to_string());
                let header = format!(
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nContent-Type: application/octet-stream\r\nConnection: close\r\n\r\n",
                    served.len()
                );
                let _ = sock.write_all(header.as_bytes()).await;
                let _ = sock.write_all(&served).await;
                let _ = sock.shutdown().await;
            }
        });
        std::fs::write(
            data.join("config").join("download-sources.json"),
            format!(
                "{{\"npm_registry\":\"http://{addr}\",\"source_mode\":\"manual\",\"proxy\":{{\"mode\":\"none\"}}}}"
            ),
        )
        .expect("write config");

        let task = ProgressTask::new();
        task.begin("opencode-install", "2.0.0");
        let input = PlatformInstallInput {
            spec: &spec::OPENCODE_V2,
            root: &root,
            data_dir: &data,
            version: "2.0.0",
            select: true,
            platform: "windows",
            arch: "x64",
            avx2: true,
            verify: false,
        };
        install(input, &task).await.expect("install");
        assert!(crate::harness_version::is_version_installed_for(
            &spec::OPENCODE_V2,
            &root,
            "2.0.0"
        ));
        assert_eq!(
            std::fs::read_to_string(crate::harness_version::line_marker_path(&root, "2.0.0"))
                .expect("package line marker")
                .trim(),
            "@opencode/cli"
        );
        let request = rx.await.expect("request line");
        assert!(
            request.contains("/@opencode/cli-windows-x64/-/cli-windows-x64-2.0.0.tgz"),
            "unexpected scoped tarball request: {request}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn installs_from_a_local_registry_and_selects_the_version() {
        let dir = temp_dir("e2e-install");
        let data = dir.join("data");
        let root = dir.join("versions");
        std::fs::create_dir_all(data.join("config")).expect("config dir");
        let body = tgz_bytes(&[("package/bin/opencode.exe", b"fake-opencode")]);

        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let addr = listener.local_addr().expect("addr");
        let served = body.clone();
        tokio::spawn(async move {
            if let Ok((mut sock, _)) = listener.accept().await {
                let mut buf = [0u8; 2048];
                let _ = sock.read(&mut buf).await;
                let header = format!(
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nContent-Type: application/octet-stream\r\nConnection: close\r\n\r\n",
                    served.len()
                );
                let _ = sock.write_all(header.as_bytes()).await;
                let _ = sock.write_all(&served).await;
                let _ = sock.shutdown().await;
            }
        });
        std::fs::write(
            data.join("config").join("download-sources.json"),
            format!(
                "{{\"npm_registry\":\"http://{addr}\",\"source_mode\":\"manual\",\"proxy\":{{\"mode\":\"none\"}}}}"
            ),
        )
        .expect("write config");

        let task = ProgressTask::new();
        task.begin("opencode-install", "1.0.0");
        let input = PlatformInstallInput {
            spec: &spec::OPENCODE,
            root: &root,
            data_dir: &data,
            version: "1.0.0",
            select: true,
            platform: "windows",
            arch: "x64",
            avx2: true,
            verify: false,
        };
        install(input, &task).await.expect("install");
        assert!(crate::harness_version::is_version_installed_for(
            &spec::OPENCODE,
            &root,
            "1.0.0"
        ));
        assert_eq!(
            std::fs::read_to_string(root.join("selected.txt"))
                .expect("selected")
                .trim(),
            "1.0.0"
        );
        assert_eq!(
            std::fs::read(root.join("installed/1.0.0/bin/opencode.exe")).expect("marker"),
            b"fake-opencode"
        );
        assert_eq!(
            std::fs::read_to_string(crate::harness_version::line_marker_path(&root, "1.0.0"))
                .expect("package line marker")
                .trim(),
            "opencode-ai"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn tarball_url_is_registry_relative() {
        assert_eq!(
            platform_tarball_url(
                "https://registry.npmjs.org/",
                "opencode-windows-x64",
                "1.19.5"
            ),
            "https://registry.npmjs.org/opencode-windows-x64/-/opencode-windows-x64-1.19.5.tgz"
        );
        assert_eq!(
            platform_tarball_url("https://registry.npmmirror.com", "opencode-ai", "1.0.0"),
            "https://registry.npmmirror.com/opencode-ai/-/opencode-ai-1.0.0.tgz"
        );
    }

    /// 取消已经生效的任务：不发起任何网络请求、不落盘，返回 Cancelled。
    #[tokio::test]
    async fn cancelled_opencode_install_returns_cancelled_without_network() {
        let dir = temp_dir("cancel");
        let root = dir.join("versions");
        let client = reqwest::Client::builder()
            .no_proxy()
            .build()
            .expect("client");
        let task = ProgressTask::new();
        task.begin("opencode-install", "1.0.0");
        task.cancel();
        let input = PlatformInstallInput {
            spec: &spec::OPENCODE,
            root: &root,
            data_dir: &dir,
            version: "1.0.0",
            select: true,
            platform: "windows",
            arch: "x64",
            avx2: true,
            verify: false,
        };
        let err = install_with_client(input, &task, &client, "http://127.0.0.1:1")
            .await
            .expect_err("cancelled install must fail");
        assert!(
            matches!(err, HarnessError::Cancelled(_)),
            "unexpected: {err:?}"
        );
        assert!(!root.join("installed").join("1.0.0").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn extracts_only_the_platform_binary() {
        let dir = temp_dir("extract");
        let tgz = dir.join("pkg.tgz");
        write_tgz(
            &tgz,
            &[
                ("package/package.json", b"{}"),
                ("package/bin/opencode.exe", b"fake-binary"),
                ("package/unrelated.txt", b"noise"),
            ],
        );
        let dest = dir.join("out").join("bin").join("opencode.exe");
        let written = extract_binary_from_tgz(&tgz, "bin/opencode.exe", &dest).expect("extract");
        assert_eq!(written, b"fake-binary".len() as u64);
        assert_eq!(std::fs::read(&dest).expect("read"), b"fake-binary");
        assert!(!dir.join("out").join("unrelated.txt").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn missing_binary_is_not_found() {
        let dir = temp_dir("missing");
        let tgz = dir.join("pkg.tgz");
        write_tgz(&tgz, &[("package/readme.txt", b"nothing here")]);
        let dest = dir.join("out").join("opencode.exe");
        let err = extract_binary_from_tgz(&tgz, "bin/opencode.exe", &dest).unwrap_err();
        assert!(
            matches!(err, HarnessError::NotFound(_)),
            "unexpected error: {err:?}"
        );
        assert!(!dest.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn entries_outside_the_package_dir_are_ignored() {
        let dir = temp_dir("slip");
        let tgz = dir.join("pkg.tgz");
        write_tgz(
            &tgz,
            &[
                ("other/bin/opencode.exe", b"evil"),
                ("package/bin/opencode.exe", b"good"),
            ],
        );
        let dest = dir.join("out").join("opencode.exe");
        let written = extract_binary_from_tgz(&tgz, "bin/opencode.exe", &dest).expect("extract");
        assert_eq!(written, b"good".len() as u64);
        assert_eq!(std::fs::read(&dest).expect("read"), b"good");
        assert!(!dir.join("out").join("other").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
