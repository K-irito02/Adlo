//! 模型下载源配置：决定「去哪里取模型文件」。
//!
//! # 为什么需要这一层
//!
//! 模型文件本身不随安装包分发（49.5 MB/语言对，且只有用户真正要用某个语言对时才需要）。
//! 于是「从哪下载」成为一个独立的、可变的策略点：
//!
//! - **开发 / 试用期**：直接指向 Mozilla 的公开 CDN（上游 Firefox 的分发地址）。
//! - **正式发布**：必须指向我们自己的镜像。原因不是技术限制，而是上游明确说明那套
//!   CDN 是给 Firefox 用的流量、不构成对第三方下游的稳定契约（详见
//!   `crates/fxtranslate/VENDORED.md`）。把自己的产品挂在别人的分发上，等于把
//!   「翻译能不能用」交给一个随时可能变更的第三方地址。
//!
//! # 配置形态
//!
//! ```json
//! { "version": 1, "mirrorBase": "https://models.example.com/adlo", "allowCanonicalFallback": false }
//! ```
//!
//! - `mirrorBase`：镜像根地址。文件按清单里的 `path` 拼在它后面，例如
//!   `https://models.example.com/adlo/translations-models-v2/<hash>.zst`。
//! - `allowCanonicalFallback`：镜像不可用时是否退回清单里的 canonical URL。
//!   默认 `true`（当前阶段还没有自己的镜像）；**正式发布时应改为 `false`**，
//!   否则一次镜像故障会悄悄把用户流量送回第三方。
//!
//! # 校验仍是最终防线
//!
//! 换源只改「从哪拿」，不改「拿到的是什么」。每个文件下载后仍按清单里的
//! `sha256` 校验解压后的明文内容：镜像投毒与传输损坏都在落盘前被拒绝。

use std::path::{Path, PathBuf};

use adl_errors::AppError;
use serde::{Deserialize, Serialize};

/// 配置文件与缓存目录共用的名字。
const CONFIG_FILE_NAME: &str = "model-source.json";
const CONFIG_VERSION: u32 = 1;

/// 模型下载源配置。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ModelSourceConfig {
    pub version: u32,
    /// 镜像根地址；`None` 表示不配置镜像，直接用清单里的 canonical URL。
    pub mirror_base: Option<String>,
    /// 镜像失败时是否退回 canonical URL。
    ///
    /// 当前默认 `true`：我们还没有自己的镜像配置，此时 canonical 就是实际生效的
    /// 下载地址。正式发布前把清单 URL 换到自有镜像、并把这里改为 `false`。
    pub allow_canonical_fallback: bool,
}

impl Default for ModelSourceConfig {
    fn default() -> Self {
        Self { version: CONFIG_VERSION, mirror_base: None, allow_canonical_fallback: true }
    }
}

impl ModelSourceConfig {
    /// 规范化后的镜像基址（去掉尾部 `/`，非空、必须是 http(s)）。
    ///
    /// 非法值按「未配置镜像」处理并留痕：一个写错的配置不该让翻译整体不可用，
    /// 但也不该被静默当成可用——所以要 warn。
    pub fn normalized_mirror(&self) -> Option<String> {
        let raw = self.mirror_base.as_deref()?.trim();
        if raw.is_empty() {
            return None;
        }
        let trimmed = raw.trim_end_matches('/');
        if !(trimmed.starts_with("https://") || trimmed.starts_with("http://")) {
            tracing::warn!(value = raw, "模型镜像地址必须以 http(s):// 开头，已忽略该配置");
            return None;
        }
        Some(trimmed.to_string())
    }

    /// 把清单里某个文件的 `path` 解析成实际下载地址。
    ///
    /// 返回**候选列表**：镜像优先（若配置），canonical 按配置决定是否作为兜底。
    /// 返回空列表说明既没有可用镜像、也不允许兜底——调用方应给出可读错误，
    /// 而不是静默使用第三方地址。
    pub fn candidates(&self, canonical_url: &str, path: &str) -> Vec<Candidate> {
        let mirror = self.normalized_mirror();
        let mut out = Vec::new();
        if let Some(base) = mirror.as_deref() {
            out.push(Candidate { url: join_url(base, path), origin: Origin::Mirror });
        }
        // canonical 是否可用只看这个开关：
        // - 默认 true → 镜像失败/未配置时仍能下载（当前阶段还没有自己的镜像）；
        // - 正式发布设 false → 只认自有镜像，镜像故障就明确报错，
        //   而不是悄悄把用户流量送回第三方。
        // 注意不要写成「候选为空就补 canonical」——那样「仅镜像」配置不会生效。
        if self.allow_canonical_fallback {
            out.push(Candidate { url: canonical_url.to_string(), origin: Origin::Canonical });
        }
        out
    }
}

/// 一个可尝试的下载地址。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate {
    pub url: String,
    pub origin: Origin,
}

/// 地址来源，用于日志与错误文案。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    /// 自托管镜像。
    Mirror,
    /// 清单里的 canonical（当前为 Mozilla CDN）。
    Canonical,
}

impl Origin {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Mirror => "mirror",
            Self::Canonical => "canonical",
        }
    }
}

/// 拼接 `base` 与 `path`，容忍任一侧多/少斜杠。
fn join_url(base: &str, path: &str) -> String {
    let base = base.trim_end_matches('/');
    let path = path.trim_start_matches('/');
    format!("{base}/{path}")
}

/// 配置文件路径（`<data_dir>/model-source.json`）。
pub fn config_path(data_dir: &Path) -> PathBuf {
    data_dir.join(CONFIG_FILE_NAME)
}

/// 读取配置；文件不存在或内容损坏时回落到默认值（首次运行不是错误）。
pub fn load(data_dir: &Path) -> ModelSourceConfig {
    let path = config_path(data_dir);
    let Ok(content) = std::fs::read_to_string(&path) else {
        return ModelSourceConfig::default();
    };
    match serde_json::from_str::<ModelSourceConfig>(&content) {
        Ok(config) => config,
        Err(error) => {
            // 与 env / download-source 同一策略：坏文件降级为默认并留痕，
            // 不让一处配置损坏把翻译功能整体打死。
            tracing::warn!(
                path = %path.display(),
                error = %error,
                "模型下载源配置无法解析，回落到默认值"
            );
            ModelSourceConfig::default()
        },
    }
}

/// 写入配置（原子替换：先写临时文件再改名）。
pub fn save(data_dir: &Path, config: &ModelSourceConfig) -> Result<(), AppError> {
    let path = config_path(data_dir);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| AppError::Io(format!("无法创建配置目录：{e}")))?;
    }
    let content = serde_json::to_string_pretty(config)
        .map_err(|e| AppError::Internal(format!("序列化模型下载源配置失败：{e}")))?;
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or_default();
    let tmp = path.with_file_name(format!("{CONFIG_FILE_NAME}.{nonce}.tmp"));
    std::fs::write(&tmp, content).map_err(|e| AppError::Io(format!("写入临时配置失败：{e}")))?;
    std::fs::rename(&tmp, &path).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        AppError::Io(format!("替换配置文件失败：{e}"))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "adl-model-source-{name}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or_default()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    const CANONICAL: &str =
        "https://firefox-settings-attachments.cdn.mozilla.net/main-workspace/x.zst";
    const PATH: &str = "translations-models-v2/abc.zst";

    #[test]
    fn default_has_no_mirror_and_falls_back_to_canonical() {
        let config = ModelSourceConfig::default();
        assert_eq!(config.normalized_mirror(), None);
        let candidates = config.candidates(CANONICAL, PATH);
        assert_eq!(candidates.len(), 1);
        assert_eq!(candidates[0].url, CANONICAL);
        assert_eq!(candidates[0].origin, Origin::Canonical);
    }

    #[test]
    fn mirror_is_preferred_and_canonical_is_kept_as_fallback() {
        let config = ModelSourceConfig {
            mirror_base: Some("https://models.adlo.app/adlo".into()),
            allow_canonical_fallback: true,
            ..Default::default()
        };
        let candidates = config.candidates(CANONICAL, PATH);
        assert_eq!(candidates.len(), 2);
        assert_eq!(
            candidates[0].url,
            "https://models.adlo.app/adlo/translations-models-v2/abc.zst"
        );
        assert_eq!(candidates[0].origin, Origin::Mirror);
        assert_eq!(candidates[1].url, CANONICAL);
    }

    #[test]
    fn mirror_only_when_fallback_disabled() {
        let config = ModelSourceConfig {
            mirror_base: Some("https://models.adlo.app/adlo".into()),
            allow_canonical_fallback: false,
            ..Default::default()
        };
        let candidates = config.candidates(CANONICAL, PATH);
        assert_eq!(candidates.len(), 1);
        assert_eq!(candidates[0].origin, Origin::Mirror);
    }

    #[test]
    fn no_mirror_and_no_fallback_yields_no_candidates() {
        // 这是「配了只有镜像、但忘了配镜像地址」的错误组合：必须返回空列表，
        // 由调用方给出可读错误，而不是悄悄用第三方地址。
        let config = ModelSourceConfig {
            mirror_base: None,
            allow_canonical_fallback: false,
            ..Default::default()
        };
        assert!(config.candidates(CANONICAL, PATH).is_empty());
    }

    #[test]
    fn trailing_and_leading_slashes_are_normalized() {
        let config = ModelSourceConfig {
            mirror_base: Some("https://mirror.example.com/base///".into()),
            ..Default::default()
        };
        let candidates = config.candidates(CANONICAL, "/translations-models-v2/abc.zst");
        assert_eq!(
            candidates[0].url,
            "https://mirror.example.com/base/translations-models-v2/abc.zst"
        );
    }

    #[test]
    fn non_http_mirror_is_rejected() {
        for bad in ["ftp://x/y", "models.adlo.app", "javascript:alert(1)", "  "] {
            let config = ModelSourceConfig { mirror_base: Some(bad.into()), ..Default::default() };
            assert_eq!(config.normalized_mirror(), None, "{bad:?} 应被拒绝");
        }
    }

    #[test]
    fn load_missing_file_returns_defaults() {
        let dir = temp_dir("missing");
        let config = load(&dir);
        assert_eq!(config, ModelSourceConfig::default());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn save_then_load_round_trips() {
        let dir = temp_dir("roundtrip");
        let config = ModelSourceConfig {
            mirror_base: Some("https://models.adlo.app".into()),
            allow_canonical_fallback: false,
            ..Default::default()
        };
        save(&dir, &config).expect("保存应成功");
        assert_eq!(load(&dir), config);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn corrupt_config_falls_back_to_defaults_not_error() {
        let dir = temp_dir("corrupt");
        std::fs::write(config_path(&dir), "{ this is not json").unwrap();
        assert_eq!(load(&dir), ModelSourceConfig::default());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn camel_case_json_shape_is_stable() {
        // 配置是公开契约（运维要手写）：字段名必须与文档一致。
        let json = serde_json::to_string(&ModelSourceConfig {
            mirror_base: Some("https://m".into()),
            allow_canonical_fallback: false,
            ..Default::default()
        })
        .unwrap();
        assert!(json.contains("\"mirrorBase\""), "实际：{json}");
        assert!(json.contains("\"allowCanonicalFallback\""), "实际：{json}");
    }
}
