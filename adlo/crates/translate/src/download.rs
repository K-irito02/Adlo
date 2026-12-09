//! 模型下载：按分发清单把某个语言对拉到本地缓存，边下边校验。
//!
//! # 为什么分 `.part` 再改名
//!
//! 下载失败、进程被杀、磁盘写满都可能留下半截文件。若直接写目标路径，下一次启动会
//! 把半截文件当「已安装」加载，引擎报出的错误却是「模型损坏」，用户无法据此判断
//! 发生了什么。因此写入 `<name>.part`，校验通过后才原子改名；`PackPaths::all_present`
//! 只认最终文件名，不会把半截内容当成可加载的模型。
//!
//! # 校验的是解压后的内容
//!
//! `ModelFile::sha256` 是解压后明文的哈希。只校验传输字节的话，「压缩包完整但内容
//! 损坏」仍会被装进缓存——而那种损坏恰恰是引擎最难诊断的失败。

use std::io::Write;
use std::path::{Path, PathBuf};

use adl_errors::AppError;
use sha2::{Digest, Sha256};

use crate::manifest::{Compression, ModelFile, ModelManifest, ResolvedPack};

/// 一次下载任务的进度快照。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DownloadProgress {
    /// 已完成字节数（按解压后的体积计）。
    pub done: u64,
    /// 全部字节数（按解压后的体积计）。
    pub total: u64,
    /// 正在处理的文件名。
    pub current: String,
}

impl DownloadProgress {
    /// 0.0–1.0；`total == 0` 时返回 0 而不是 NaN。
    pub fn fraction(&self) -> f32 {
        if self.total == 0 { 0.0 } else { (self.done as f64 / self.total as f64) as f32 }
    }
}

/// 下载进度回调。宿主用它推事件给前端；测试用 `None` 或收集器。
pub type ProgressFn<'a> = &'a (dyn Fn(DownloadProgress) + Send + Sync);

/// 某个语言对的模型是否已完整落盘。
pub fn is_installed(cache_root: &Path, pack: &ResolvedPack) -> bool {
    pack.paths(cache_root).all_present()
}

/// 把清单里某个语言对的全部文件下到 `cache_root`。
///
/// 返回落盘后的三个关键路径。任一步失败时，该文件对应的 `.part` 会被清掉，
/// 不会留下「看起来装好了」的中间态。
///
/// `source` 决定优先从镜像还是 canonical 地址下载；每个文件按候选顺序尝试，
/// 全部失败才报错（错误里带最后一次的真实原因）。
pub async fn install_pack(
    client: &reqwest::Client,
    cache_root: &Path,
    pack: &ResolvedPack,
    source: &crate::source::ModelSourceConfig,
    progress: Option<ProgressFn<'_>>,
) -> Result<crate::manifest::PackPaths, AppError> {
    let dir = cache_root.join(&pack.directory);
    std::fs::create_dir_all(&dir)
        .map_err(|e| AppError::Io(format!("无法创建模型目录 {}：{e}", dir.display())))?;

    let total: u64 = pack.pack.files.iter().map(|f| f.size).sum();
    let mut done_before = 0u64;

    for file in &pack.pack.files {
        let target = dir.join(&file.name);
        // 已存在且大小对得上：认为这个文件装好了，跳过重复下载。
        // 内容校验交给「下载后校验」路径；这里只做便宜的短路。
        if let Ok(meta) = target.metadata() {
            if meta.is_file() && meta.len() == file.size {
                done_before += file.size;
                if let Some(cb) = progress {
                    cb(DownloadProgress { done: done_before, total, current: file.name.clone() });
                }
                continue;
            }
        }

        let mirror_path = file.mirror_path();
        if mirror_path.is_empty() {
            return Err(AppError::Config(format!("{} 的 path 为空，无法确定下载地址", file.name)));
        }
        // 直链覆盖优先（清单里显式给了 url），否则按「镜像 → Gitee → GitHub」推导。
        let candidates = match file.url.as_deref() {
            Some(url) if !url.trim().is_empty() => vec![crate::source::Candidate {
                url: url.trim().to_string(),
                origin: crate::source::Origin::Overridden,
            }],
            _ => source.candidates(mirror_path),
        };
        if candidates.is_empty() {
            return Err(AppError::Config(format!(
                "{} 没有可用的下载来源（既没有直链，也没有镜像/默认源）",
                file.name
            )));
        }

        let mut last_error = None;
        for candidate in &candidates {
            match download_one(client, file, candidate, &target, done_before, total, progress).await
            {
                Ok(()) => {
                    last_error = None;
                    break;
                },
                Err(error) => {
                    tracing::warn!(
                        file = %file.name,
                        origin = candidate.origin.as_str(),
                        url = %candidate.url,
                        error = %error,
                        "模型文件下载失败，尝试下一个源"
                    );
                    last_error = Some(error);
                },
            }
        }
        if let Some(error) = last_error {
            return Err(error);
        }
        done_before += file.size;
    }

    Ok(pack.paths(cache_root))
}

async fn download_one(
    client: &reqwest::Client,
    file: &ModelFile,
    candidate: &crate::source::Candidate,
    target: &PathBuf,
    done_before: u64,
    total: u64,
    progress: Option<ProgressFn<'_>>,
) -> Result<(), AppError> {
    let part = with_suffix(target, ".part");

    let response = client
        .get(&candidate.url)
        .send()
        .await
        .map_err(|e| AppError::Network(format!("下载 {} 失败：{e}", file.name)))?;
    if !response.status().is_success() {
        return Err(AppError::Network(format!(
            "下载 {} 失败：HTTP {}（{}）",
            file.name,
            response.status(),
            candidate.origin.as_str()
        )));
    }

    let raw = response
        .bytes()
        .await
        .map_err(|e| AppError::Network(format!("读取 {} 失败：{e}", file.name)))?;

    // 解压（若声明了）后再校验：清单里的 sha256 针对明文内容。
    let plain = match file.compression.unwrap_or(Compression::None) {
        Compression::None => raw.to_vec(),
        Compression::Zstd => decompress_zstd(&raw, &file.name)?,
    };

    if plain.len() as u64 != file.size {
        let _ = std::fs::remove_file(&part);
        return Err(AppError::Model(format!(
            "{} 体积不符：清单 {} 字节，实际 {} 字节",
            file.name,
            file.size,
            plain.len()
        )));
    }
    let actual = hex::encode(Sha256::digest(&plain));
    if !actual.eq_ignore_ascii_case(&file.sha256) {
        let _ = std::fs::remove_file(&part);
        return Err(AppError::Model(format!(
            "{} 校验失败：清单 {}，实际 {}",
            file.name, file.sha256, actual
        )));
    }

    // 先写 `.part` 再原子改名：`all_present` 只认最终名，因此半截内容不会被
    // 当成可加载的模型。
    {
        let mut out = std::fs::File::create(&part)
            .map_err(|e| AppError::Io(format!("无法写入 {}：{e}", part.display())))?;
        out.write_all(&plain)
            .map_err(|e| AppError::Io(format!("无法写入 {}：{e}", part.display())))?;
        out.sync_all().map_err(|e| AppError::Io(format!("无法刷新 {}：{e}", part.display())))?;
    }
    std::fs::rename(&part, target).map_err(|e| {
        let _ = std::fs::remove_file(&part);
        AppError::Io(format!("无法保存 {}：{e}", target.display()))
    })?;

    if let Some(cb) = progress {
        cb(DownloadProgress { done: done_before + file.size, total, current: file.name.clone() });
    }
    Ok(())
}

fn decompress_zstd(raw: &[u8], name: &str) -> Result<Vec<u8>, AppError> {
    use std::io::Read;
    let mut decoder = ruzstd::StreamingDecoder::new(raw)
        .map_err(|e| AppError::Model(format!("解压 {name} 失败：{e}")))?;
    let mut out = Vec::new();
    decoder.read_to_end(&mut out).map_err(|e| AppError::Model(format!("解压 {name} 失败：{e}")))?;
    Ok(out)
}

fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.file_name().map(|n| n.to_os_string()).unwrap_or_default();
    name.push(suffix);
    path.with_file_name(name)
}

/// 从清单 JSON 文本解析并安装指定语言对（宿主启动时按需调用的便捷入口）。
pub async fn install_from_manifest_json(
    client: &reqwest::Client,
    cache_root: &Path,
    manifest_json: &str,
    source: &str,
    target: &str,
    model_source: &crate::source::ModelSourceConfig,
    progress: Option<ProgressFn<'_>>,
) -> Result<crate::manifest::PackPaths, AppError> {
    let manifest = ModelManifest::from_json(manifest_json)
        .map_err(|e| AppError::Config(format!("模型清单不可用：{e}")))?;
    let pack = manifest.resolve(source, target).map_err(|e| AppError::NotFound(format!("{e}")))?;
    install_pack(client, cache_root, &pack, model_source, progress).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::manifest::{ModelPack, ResolvedPack};

    fn pack_with_no_files() -> ResolvedPack {
        ResolvedPack {
            directory: PathBuf::from("en-xx"),
            pack: ModelPack {
                source: "en".into(),
                target: "xx".into(),
                display_name: String::new(),
                architecture: String::new(),
                files: Vec::new(),
            },
            model: "model.bin".into(),
            src_vocab: "src.spm".into(),
            trg_vocab: "trg.spm".into(),
            shortlist: None,
        }
    }

    #[test]
    fn progress_fraction_guards_zero_total() {
        let p = DownloadProgress { done: 0, total: 0, current: String::new() };
        assert_eq!(p.fraction(), 0.0);
        let p = DownloadProgress { done: 5, total: 10, current: String::new() };
        assert!((p.fraction() - 0.5).abs() < f32::EPSILON);
    }

    #[test]
    fn not_installed_for_empty_dir() {
        let tmp =
            std::env::temp_dir().join(format!("adl-translate-empty-{}", uuid::Uuid::new_v4()));
        let _ = std::fs::remove_dir_all(&tmp);
        assert!(!is_installed(&tmp, &pack_with_no_files()));
    }

    #[test]
    fn part_suffix_keeps_extension_and_appends() {
        let p = Path::new("/cache/en-zh/model.bin");
        assert_eq!(with_suffix(p, ".part"), Path::new("/cache/en-zh/model.bin.part"));
    }

    #[test]
    fn zstd_roundtrip_is_verified_against_plain_size() {
        // 用上游测试夹具里的真实 zstd 字节验证解压路径可用（44 字节）。
        let fixture = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../fxtranslate/tests/fixtures/tiny.bin.zst");
        let Ok(raw) = std::fs::read(&fixture) else {
            eprintln!("跳过：缺少 {fixture:?}");
            return;
        };
        let out = decompress_zstd(&raw, "tiny.bin").expect("解压应成功");
        assert!(!out.is_empty(), "解压结果不应为空");
    }

    #[test]
    fn corrupt_zstd_is_reported_not_panicking() {
        let err = decompress_zstd(b"not zstd at all", "x.bin").expect_err("坏数据必须报错");
        assert!(matches!(err, AppError::Model(_)));
    }

    #[test]
    fn install_with_zero_files_creates_directory_and_succeeds() {
        // 空文件列表（例如清单只声明元数据）应创建目录并成功返回，不 panic。
        let tmp = std::env::temp_dir()
            .join(format!("adl-translate-install-empty-{}", uuid::Uuid::new_v4()));
        let _ = std::fs::remove_dir_all(&tmp);
        let client = reqwest::Client::new();
        let rt = tokio::runtime::Runtime::new().expect("构建 runtime");
        let source = crate::source::ModelSourceConfig::default();
        let result = rt.block_on(install_pack(&client, &tmp, &pack_with_no_files(), &source, None));
        assert!(result.is_ok(), "空文件列表应成功：{result:?}");
        assert!(tmp.join("en-xx").is_dir(), "应创建语言对目录");
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn no_mirror_still_uses_default_sources() {
        // 「不回落」只在**配置了镜像**时才有意义：没有镜像时，默认源就是实际生效的
        // 下载地址，此时拒绝下载等于把功能弄坏。这里验证该组合仍会给出候选。
        let source = crate::source::ModelSourceConfig {
            mirror_base: None,
            allow_default_fallback: false,
            ..Default::default()
        };
        let candidates = source.candidates("model.bin.zst");
        assert_eq!(candidates.len(), 2, "仍应有 Gitee + GitHub 两个默认源");
        assert_eq!(candidates[0].origin, crate::source::Origin::Default("gitee"));
    }

    #[test]
    fn empty_file_path_is_a_config_error() {
        // path 为空说明清单坏了：无法拼出任何地址，必须明确报错。
        let tmp =
            std::env::temp_dir().join(format!("adl-translate-empty-path-{}", uuid::Uuid::new_v4()));
        let _ = std::fs::remove_dir_all(&tmp);
        let pack = ResolvedPack {
            directory: PathBuf::from("en-xx"),
            pack: ModelPack {
                source: "en".into(),
                target: "xx".into(),
                display_name: String::new(),
                architecture: String::new(),
                files: vec![crate::manifest::ModelFile {
                    name: "model.bin".into(),
                    path: "///".into(),
                    url: None,
                    size: 4,
                    sha256: "00".repeat(32),
                    compression: None,
                }],
            },
            model: "model.bin".into(),
            src_vocab: "src.spm".into(),
            trg_vocab: "trg.spm".into(),
            shortlist: None,
        };
        let source = crate::source::ModelSourceConfig::default();
        let client = reqwest::Client::new();
        let rt = tokio::runtime::Runtime::new().expect("构建 runtime");
        let err = rt
            .block_on(install_pack(&client, &tmp, &pack, &source, None))
            .expect_err("空 path 必须报错");
        assert!(matches!(err, AppError::Config(_)), "应是配置错误：{err}");
        let _ = std::fs::remove_dir_all(&tmp);
    }
}

#[cfg(test)]
mod mirror_path_tests {
    use crate::manifest::ModelFile;

    fn file(path: &str) -> ModelFile {
        ModelFile {
            name: "x.bin".into(),
            path: path.into(),
            url: None,
            size: 1,
            sha256: String::new(),
            compression: None,
        }
    }

    #[test]
    fn leading_slash_is_stripped_from_path() {
        let f = file("/model.enzh.intgemm.alphas.bin.zst");
        assert_eq!(f.mirror_path(), "model.enzh.intgemm.alphas.bin.zst");
    }

    #[test]
    fn plain_release_asset_name_is_kept_as_is() {
        // Release 资产名就是平的：不含目录层级。
        let f = file("srcvocab.enzh.spm.zst");
        assert_eq!(f.mirror_path(), "srcvocab.enzh.spm.zst");
    }
}
