//! 模型分发清单：描述「某个语言对的模型包由哪些文件组成、从哪下、怎么校验」。
//!
//! 清单是**随应用发布的静态资源**（`models/manifest.json`），不是运行时从远端拉取的
//! 索引——远端索引会让「翻译不可用」这种故障无法本地诊断。清单里的 URL 可以指向任何
//! 我们控制的地址（对象存储 / CDN / 未来的镜像），与代码解耦。

use std::collections::BTreeMap;
use std::path::{Component, Path, PathBuf};

use serde::{Deserialize, Serialize};

/// 清单里单个文件的描述。
///
/// `sha256` 是**解压后**（若 `compression = "zstd"`）明文的哈希，用于校验最终落盘内容：
/// 只校验传输字节的话，压缩包被正确传输但内容损坏仍然会装进缓存。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelFile {
    /// 相对文件名；也是落盘时相对语言对目录的路径。
    pub name: String,
    /// 在 Release 资产 / 镜像里的相对路径（如 `model.enzh.intgemm.alphas.bin.zst`）。
    ///
    /// 默认源（Gitee / GitHub Release）与自建镜像都拼在各自的基址后面，
    /// 因此一个 `path` 同时服务所有来源。
    pub path: String,
    /// 可选的直链覆盖。
    ///
    /// 留空时由 [`ModelSourceConfig::candidates`](crate::ModelSourceConfig::candidates)
    /// 按「镜像 → Gitee → GitHub」推导。仅当某个文件确实不在 Release 里、
    /// 或需要指向特例地址时才填。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    /// 解压后的字节数；用于进度与完整性预检。
    pub size: u64,
    /// 解压后内容的 sha256（小写十六进制）。
    pub sha256: String,
    /// 传输编码；`None` 表示原样下载。
    #[serde(default)]
    pub compression: Option<Compression>,
}

impl ModelFile {
    /// 镜像 / Release 里用的相对路径。
    pub fn mirror_path(&self) -> &str {
        self.path.trim_start_matches('/')
    }
}

/// 下载内容的传输编码。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Compression {
    /// zstd 压缩（Firefox 模型的既有打包方式）。
    Zstd,
    /// 无压缩。
    None,
}

/// 一个语言对的完整模型包。
///
/// Firefox 的模型都是「X↔en」，每个方向单独一份；`source` / `target` 用 BCP-47
/// 风格的语言标记（实测可用值为 `en` / `zh-Hans` / `zh-Hant` / `ja` …），
/// **不是** 简写的 `zh`。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelPack {
    pub source: String,
    pub target: String,
    /// 人类可读名称，用于面板展示（如「英语 → 简体中文」）。
    #[serde(default)]
    pub display_name: String,
    /// 模型架构标识；目前只有 `base-memory`。留作将来区分不同体积的模型。
    #[serde(default)]
    pub architecture: String,
    pub files: Vec<ModelFile>,
}

impl ModelPack {
    /// 该包在缓存根下的目录名，形如 `en-zh-Hans`。
    pub fn directory_name(&self) -> String {
        format!("{}-{}", self.source, self.target)
    }

    /// 解压后总字节数。
    pub fn total_size(&self) -> u64 {
        self.files.iter().map(|f| f.size).sum()
    }

    /// 按文件名取出某个文件（模型 / 词表各有约定名字，见 [`ResolvedPack`]）。
    pub fn file(&self, name: &str) -> Option<&ModelFile> {
        self.files.iter().find(|f| f.name == name)
    }
}

/// 整份分发清单。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelManifest {
    /// 清单格式版本；将来改结构时用它做显式拒绝而不是猜。
    #[serde(default)]
    pub version: u32,
    pub packs: Vec<ModelPack>,
}

/// 清单自身的问题。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ManifestError {
    /// JSON 解析失败。
    Malformed(String),
    /// 没有这个语言对。
    PackNotFound { source: String, target: String },
    /// 找到了语言对，但缺关键文件（模型 / 词表）。
    IncompletePack { pack: String, missing: Vec<String> },
    /// 清单里的文件名试图逃出语言对目录（`../`、绝对路径等）。
    UnsafeFileName { pack: String, name: String },
}

impl std::fmt::Display for ManifestError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Malformed(e) => write!(f, "模型清单格式错误：{e}"),
            Self::PackNotFound { source, target } => {
                write!(f, "没有 {source} → {target} 的模型包")
            },
            Self::IncompletePack { pack, missing } => {
                write!(f, "模型包 {pack} 缺少文件：{}", missing.join(", "))
            },
            Self::UnsafeFileName { pack, name } => {
                write!(f, "模型包 {pack} 的文件名不安全：{name}")
            },
        }
    }
}

impl std::error::Error for ManifestError {}

impl ModelManifest {
    /// 从 JSON 解析。
    pub fn from_json(raw: &str) -> Result<Self, ManifestError> {
        serde_json::from_str(raw).map_err(|e| ManifestError::Malformed(e.to_string()))
    }

    /// 按语言对查包。
    pub fn pack(&self, source: &str, target: &str) -> Option<&ModelPack> {
        self.packs.iter().find(|p| p.source == source && p.target == target)
    }

    /// 查包并解析出实际要落盘的文件路径；任何不一致都在这里拒绝，而不是等到
    /// 下载完才发现装不上。
    pub fn resolve(&self, source: &str, target: &str) -> Result<ResolvedPack, ManifestError> {
        let pack = self.pack(source, target).ok_or_else(|| ManifestError::PackNotFound {
            source: source.to_string(),
            target: target.to_string(),
        })?;

        for file in &pack.files {
            if !is_safe_relative_name(&file.name) {
                return Err(ManifestError::UnsafeFileName {
                    pack: pack.directory_name(),
                    name: file.name.clone(),
                });
            }
        }

        // 三类关键文件：模型本体，以及源/目标词表。CJK 语言对的词表是两份不同文件，
        // 其余语言对共用一份（仍按两个字段声明，避免调用方分支）。
        let model = find_by_suffix(pack, "model");
        let src_vocab = find_by_suffix(pack, "srcvocab").or_else(|| find_by_suffix(pack, "vocab"));
        let trg_vocab = find_by_suffix(pack, "trgvocab").or_else(|| find_by_suffix(pack, "vocab"));

        let mut missing = Vec::new();
        if model.is_none() {
            missing.push("model".to_string());
        }
        if src_vocab.is_none() {
            missing.push("srcvocab".to_string());
        }
        if trg_vocab.is_none() {
            missing.push("trgvocab".to_string());
        }
        if !missing.is_empty() {
            return Err(ManifestError::IncompletePack { pack: pack.directory_name(), missing });
        }

        Ok(ResolvedPack {
            directory: PathBuf::from(pack.directory_name()),
            pack: pack.clone(),
            model: model.expect("已确认存在").name.clone(),
            src_vocab: src_vocab.expect("已确认存在").name.clone(),
            trg_vocab: trg_vocab.expect("已确认存在").name.clone(),
            shortlist: find_by_suffix(pack, "lex").map(|file| file.name.clone()),
        })
    }

    /// 全部语言对，按显示名排序（面板列表用）。
    pub fn sorted_packs(&self) -> Vec<&ModelPack> {
        let mut packs: Vec<&ModelPack> = self.packs.iter().collect();
        packs.sort_by(|a, b| a.display_name.cmp(&b.display_name));
        packs
    }
}

/// 解析后的语言对：相对路径已确定，可直接拼缓存根。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedPack {
    /// 相对缓存根的目录（`en-zh-Hans`）。
    pub directory: PathBuf,
    pub pack: ModelPack,
    /// 模型文件相对名。
    pub model: String,
    /// 源语言词表相对名。
    pub src_vocab: String,
    /// 目标语言词表相对名。
    pub trg_vocab: String,
    /// 词法短表相对名（`lex.*.s2t.bin`）。清单缺这一项时为 `None`：短表只影响
    /// 解码速度与参考实现对齐度，缺了仍可翻译。
    pub shortlist: Option<String>,
}

impl ResolvedPack {
    /// 在 `cache_root` 下落盘后的绝对路径组。
    pub fn paths(&self, cache_root: &Path) -> PackPaths {
        let dir = cache_root.join(&self.directory);
        PackPaths {
            model: dir.join(&self.model),
            src_vocab: dir.join(&self.src_vocab),
            trg_vocab: dir.join(&self.trg_vocab),
            shortlist: self.shortlist.as_ref().map(|name| dir.join(name)),
            directory: dir,
        }
    }

    /// 每个文件落盘的绝对路径（下载时用）。
    pub fn file_paths(&self, cache_root: &Path) -> BTreeMap<&str, PathBuf> {
        let dir = cache_root.join(&self.directory);
        self.pack.files.iter().map(|f| (f.name.as_str(), dir.join(&f.name))).collect()
    }
}

/// 一个语言对的三个关键文件路径（喂给 `fxtranslate::Engine`）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackPaths {
    pub directory: PathBuf,
    pub model: PathBuf,
    pub src_vocab: PathBuf,
    pub trg_vocab: PathBuf,
    /// 词法短表（可选）。缺失或加载失败时引擎退回全词表投影，功能不受影响。
    pub shortlist: Option<PathBuf>,
}

impl PackPaths {
    /// 三个文件是否都已存在且非空。仅做存在性判断：内容校验在下载阶段完成。
    pub fn all_present(&self) -> bool {
        [&self.model, &self.src_vocab, &self.trg_vocab]
            .iter()
            .all(|p| p.metadata().map(|m| m.is_file() && m.len() > 0).unwrap_or(false))
    }
}

fn find_by_suffix<'a>(pack: &'a ModelPack, suffix: &str) -> Option<&'a ModelFile> {
    pack.files.iter().find(|f| {
        // 文件名形如 `model.enzh.intgemm.alphas.bin` / `srcvocab.enzh.spm`；
        // 用「第一段点分前缀」精确匹配，避免 `trgvocab` 误命中 `srcvocab`。
        f.name.split('.').next().map(|head| head.eq_ignore_ascii_case(suffix)).unwrap_or(false)
    })
}

/// 文件名必须是单段、相对、无 `.`/`..` 跳跃。
fn is_safe_relative_name(name: &str) -> bool {
    if name.is_empty() || name.len() > 255 {
        return false;
    }
    let path = Path::new(name);
    let mut components = path.components();
    match (components.next(), components.next()) {
        (Some(Component::Normal(_)), None) => {
            // 额外拒绝 Windows 盘符/ADS 形态（`C:`、`name:stream`）。
            !name.contains(':') && !name.contains('\\')
        },
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"{
      "version": 1,
      "packs": [
        {
          "source": "en",
          "target": "zh-Hans",
          "display_name": "英语 → 简体中文",
          "architecture": "base-memory",
          "files": [
            { "name": "model.enzh.intgemm.alphas.bin", "path": "model.enzh.intgemm.alphas.bin.zst",
              "size": 43840000, "sha256": "aa", "compression": "zstd" },
            { "name": "srcvocab.enzh.spm", "path": "srcvocab.enzh.spm.zst",
              "size": 807000, "sha256": "bb", "compression": "zstd" },
            { "name": "trgvocab.enzh.spm", "path": "trgvocab.enzh.spm.zst",
              "size": 776000, "sha256": "cc", "compression": "zstd" },
            { "name": "lex.50.50.enzh.s2t.bin", "path": "lex.50.50.enzh.s2t.bin.zst",
              "size": 6500000, "sha256": "dd", "compression": "zstd" }
          ]
        }
      ]
    }"#;

    #[test]
    fn parses_manifest_and_finds_pack() {
        let m = ModelManifest::from_json(SAMPLE).expect("清单应能解析");
        assert_eq!(m.version, 1);
        let pack = m.pack("en", "zh-Hans").expect("应能找到 en→zh-Hans");
        assert_eq!(pack.directory_name(), "en-zh-Hans");
        assert_eq!(pack.total_size(), 43840000 + 807000 + 776000 + 6500000);
    }

    #[test]
    fn resolve_picks_the_three_critical_files() {
        let m = ModelManifest::from_json(SAMPLE).expect("清单应能解析");
        let r = m.resolve("en", "zh-Hans").expect("应能解析出三个关键文件");
        assert_eq!(r.model, "model.enzh.intgemm.alphas.bin");
        assert_eq!(r.src_vocab, "srcvocab.enzh.spm");
        assert_eq!(r.trg_vocab, "trgvocab.enzh.spm");
        assert_eq!(r.shortlist.as_deref(), Some("lex.50.50.enzh.s2t.bin"));
        assert_eq!(r.directory, PathBuf::from("en-zh-Hans"));
    }

    #[test]
    fn shortlist_is_optional() {
        // 清单不带 lex 文件时仍可解析：短表只影响解码速度与参考对齐度。
        let raw = r#"{"version":1,"packs":[{"source":"en","target":"ja","files":[
            {"name":"model.enja.intgemm.alphas.bin","path":"model.enja.bin.zst","size":1,"sha256":"a"},
            {"name":"srcvocab.enja.spm","path":"srcvocab.enja.spm.zst","size":1,"sha256":"b"},
            {"name":"trgvocab.enja.spm","path":"trgvocab.enja.spm.zst","size":1,"sha256":"c"}
        ]}]}"#;
        let m = ModelManifest::from_json(raw).expect("应能解析");
        let r = m.resolve("en", "ja").expect("缺短表不应阻断解析");
        assert_eq!(r.shortlist, None);
    }

    #[test]
    fn resolve_paths_join_under_cache_root() {
        let m = ModelManifest::from_json(SAMPLE).expect("清单应能解析");
        let r = m.resolve("en", "zh-Hans").expect("应能解析");
        let paths = r.paths(Path::new("/cache"));
        assert_eq!(paths.model, Path::new("/cache/en-zh-Hans/model.enzh.intgemm.alphas.bin"));
        assert_eq!(paths.src_vocab, Path::new("/cache/en-zh-Hans/srcvocab.enzh.spm"));
        assert_eq!(
            paths.shortlist.as_deref(),
            Some(Path::new("/cache/en-zh-Hans/lex.50.50.enzh.s2t.bin"))
        );
    }

    #[test]
    fn unknown_pack_is_reported_not_defaulted() {
        let m = ModelManifest::from_json(SAMPLE).expect("清单应能解析");
        let err = m.resolve("en", "zh").expect_err("`zh` 不是有效代码，必须报错");
        assert_eq!(err, ManifestError::PackNotFound { source: "en".into(), target: "zh".into() });
    }

    #[test]
    fn incomplete_pack_lists_missing_files() {
        let raw = r#"{"version":1,"packs":[{"source":"en","target":"ja","files":[
            {"name":"model.enja.intgemm.alphas.bin","path":"model.enja.bin.zst","size":1,"sha256":"a"}
        ]}]}"#;
        let m = ModelManifest::from_json(raw).expect("应能解析");
        let err = m.resolve("en", "ja").expect_err("缺词表必须报错");
        match err {
            ManifestError::IncompletePack { missing, .. } => {
                assert!(missing.contains(&"srcvocab".to_string()));
                assert!(missing.contains(&"trgvocab".to_string()));
            },
            other => panic!("期望 IncompletePack，得到 {other:?}"),
        }
    }

    #[test]
    fn rejects_path_traversal_in_file_names() {
        let raw = r#"{"version":1,"packs":[{"source":"en","target":"xx","files":[
            {"name":"../escape.bin","path":"../escape.bin.zst","size":1,"sha256":"a"}
        ]}]}"#;
        let m = ModelManifest::from_json(raw).expect("应能解析");
        let err = m.resolve("en", "xx").expect_err("路径跳跃必须被拒绝");
        assert!(matches!(err, ManifestError::UnsafeFileName { .. }));
    }

    #[test]
    fn rejects_absolute_and_windows_style_names() {
        for bad in ["C:/x.bin", "name:stream.bin", "dir/sub.bin", ""] {
            assert!(!is_safe_relative_name(bad), "{bad:?} 应被拒绝");
        }
        assert!(is_safe_relative_name("model.enja.bin"));
    }

    #[test]
    fn malformed_json_is_reported() {
        let err = ModelManifest::from_json("{not json}").expect_err("坏 JSON 必须报错");
        assert!(matches!(err, ManifestError::Malformed(_)));
    }

    #[test]
    fn default_manifest_is_empty_not_panicking() {
        let m = ModelManifest::default();
        assert!(m.packs.is_empty());
        assert!(m.pack("en", "zh-Hans").is_none());
    }
}
