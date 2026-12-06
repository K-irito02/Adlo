//! 模型下载源：决定「去哪里取模型文件」。
//!
//! # 为什么需要这一层
//!
//! 模型文件不随安装包分发（约 49.5 MB/语言对，只有真正用到某个语言对时才需要）。
//! 于是「从哪下载」成为一个独立的、可变的策略点。
//!
//! # 默认来源：Gitee → GitHub（与更新机制同一套思路）
//!
//! 和 `adl-update` 的 `UPDATE_SOURCES` 一致：Gitee 在前（中国大陆直连更稳），
//! GitHub 兜底（海外与镜像更快）。逐条尝试，第一个成功的即可用。
//!
//! 模型不再从 Mozilla 的 CDN 取：上游 `fxtranslate` README 明确说明那套托管是给
//! Firefox 供应模型的、不构成对第三方下游的稳定契约（详见
//! `crates/fxtranslate/VENDORED.md`）。改由本项目自己的 Release 资产分发。
//!
//! # 许可
//!
//! Mozilla 的 `mozilla/translations` README 原文：模型文件以 **MPL-2.0** 分发，
//! 因此可以再分发。再分发时必须保留许可声明——见 `crates/translate/models/NOTICE.md`。
//!
//! # 覆盖
//!
//! `mirrorBase` 可指向任意自建镜像；配置后只走它（配合 `allowDefaultSources` 决定
//! 是否仍回落到 Gitee/GitHub）。

use std::path::{Path, PathBuf};

use adl_errors::AppError;
use serde::{Deserialize, Serialize};

const CONFIG_FILE_NAME: &str = "model-source.json";
const CONFIG_VERSION: u32 = 1;

/// 一个默认来源：显示名 + `{base}` 地址。
///
/// `path` 会拼在 base 后面。两处 Release 用同一个资产名，因此清单里只需一个 `path`。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DefaultSource {
    /// 稳定标识，写进状态与日志（`gitee` / `github`）。
    pub name: &'static str,
    /// Release 资产根地址（不带尾部斜杠）。
    pub base: &'static str,
}

/// 默认来源顺序：Gitee 在前，GitHub 兜底。
///
/// 顺序是语义的一部分：先命中的来源胜出。与 `adl-update::UPDATE_SOURCES` 同一取舍——
/// 中国大陆直连 Gitee 更稳，海外直连 GitHub 更稳，各自先试离家近的那个。
///
/// # ⚠️ `models-v1` 是**不可变**的
///
/// 这两个地址指向已发布的 Release。已发布客户端里的这份常量就此固化，用户端不会
/// 自动更新，所以：
///
/// - **不要删除 `models-v1`**：删了这些用户点「下载模型」会全部失败。
/// - **不要往 `models-v1` 覆盖上传新文件**：旧客户端的清单记着旧 `sha256`，
///   文件被换掉后它们会下载成功但校验失败，表现为「模型损坏」且无法自愈。
///
/// 换模型时：建新 tag（`models-v2`……）、改这里的基址、同时保留旧 tag。
/// 详见 `crates/translate/models/NOTICE.md#分发位置`。
pub const DEFAULT_SOURCES: [DefaultSource; 2] = [
    DefaultSource {
        name: "gitee",
        base: "https://gitee.com/K_irito/Adlo/releases/download/models-v1",
    },
    DefaultSource {
        name: "github",
        base: "https://github.com/K-irito02/Adlo/releases/download/models-v1",
    },
];

/// 模型下载源配置。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ModelSourceConfig {
    pub version: u32,
    /// 自建镜像根地址；`Some` 时优先走它。
    pub mirror_base: Option<String>,
    /// 配置了镜像时，镜像失败后是否仍回落到默认源（Gitee / GitHub）。
    ///
    /// 默认 `true`：镜像偶发故障不该让翻译完全不可用。
    pub allow_default_fallback: bool,
}

impl Default for ModelSourceConfig {
    fn default() -> Self {
        Self { version: CONFIG_VERSION, mirror_base: None, allow_default_fallback: true }
    }
}

impl ModelSourceConfig {
    /// 规范化后的镜像基址（去尾部 `/`，必须 http(s)）。
    ///
    /// 非法值按「未配置镜像」处理并留痕：写错的配置不该让翻译整体不可用，
    /// 但也不该被静默当成可用。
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

    /// 把清单里某个文件的相对路径解析成按优先级排序的下载候选。
    ///
    /// 顺序：自建镜像（若配置）→ Gitee → GitHub。镜像被配置且
    /// `allow_default_fallback == false` 时只返回镜像。
    pub fn candidates(&self, path: &str) -> Vec<Candidate> {
        let path = path.trim_start_matches('/');
        let mut out = Vec::new();

        if let Some(base) = self.normalized_mirror() {
            out.push(Candidate { url: join_url(&base, path), origin: Origin::Mirror });
            if !self.allow_default_fallback {
                return out;
            }
        }

        for source in DEFAULT_SOURCES {
            out.push(Candidate {
                url: join_url(source.base, path),
                origin: Origin::Default(source.name),
            });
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

/// 地址来源，用于日志、错误文案与界面展示。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    /// 自建镜像。
    Mirror,
    /// 内置默认源（`gitee` / `github`）。
    Default(&'static str),
    /// 清单里写了直链，绕过了来源推导。
    Overridden,
}

impl Origin {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Mirror => "mirror",
            Self::Default(name) => name,
            Self::Overridden => "override",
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
        let dir =
            std::env::temp_dir().join(format!("adl-model-source-{name}-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    const PATH: &str = "model.enzh.intgemm.alphas.bin.zst";

    #[test]
    fn default_tries_gitee_before_github() {
        let config = ModelSourceConfig::default();
        let candidates = config.candidates(PATH);
        assert_eq!(candidates.len(), 2);
        assert_eq!(candidates[0].origin, Origin::Default("gitee"));
        assert_eq!(candidates[1].origin, Origin::Default("github"));
        // 顺序是语义的一部分：Gitee 必须在前。
        assert!(candidates[0].url.starts_with("https://gitee.com/"));
        assert!(candidates[1].url.starts_with("https://github.com/"));
        assert!(candidates[0].url.ends_with(PATH));
        assert!(candidates[1].url.ends_with(PATH));
    }

    #[test]
    fn no_mozilla_cdn_in_default_sources() {
        // 回归护栏：默认候选里不应再出现第三方 CDN。
        let config = ModelSourceConfig::default();
        for candidate in config.candidates(PATH) {
            assert!(
                !candidate.url.contains("mozilla.net"),
                "默认源不应指向 Mozilla CDN：{}",
                candidate.url
            );
        }
    }

    #[test]
    fn mirror_is_preferred_over_defaults() {
        let config = ModelSourceConfig {
            mirror_base: Some("https://models.adlo.app/adlo".into()),
            allow_default_fallback: true,
            ..Default::default()
        };
        let candidates = config.candidates(PATH);
        assert_eq!(candidates.len(), 3, "镜像 + 两个默认源");
        assert_eq!(candidates[0].origin, Origin::Mirror);
        assert_eq!(candidates[0].url, format!("https://models.adlo.app/adlo/{PATH}"));
        assert_eq!(candidates[1].origin, Origin::Default("gitee"));
    }

    #[test]
    fn mirror_only_when_fallback_disabled() {
        let config = ModelSourceConfig {
            mirror_base: Some("https://models.adlo.app/adlo".into()),
            allow_default_fallback: false,
            ..Default::default()
        };
        let candidates = config.candidates(PATH);
        assert_eq!(candidates.len(), 1);
        assert_eq!(candidates[0].origin, Origin::Mirror);
    }

    #[test]
    fn invalid_mirror_falls_back_to_defaults_without_panicking() {
        let config = ModelSourceConfig {
            mirror_base: Some("ftp://bad".into()),
            allow_default_fallback: true,
            ..Default::default()
        };
        let candidates = config.candidates(PATH);
        assert_eq!(candidates.len(), 2, "非法镜像被忽略后仍有两个默认源");
        assert_eq!(candidates[0].origin, Origin::Default("gitee"));
    }

    #[test]
    fn trailing_and_leading_slashes_are_normalized() {
        let config = ModelSourceConfig {
            mirror_base: Some("https://mirror.example.com/base///".into()),
            ..Default::default()
        };
        let candidates = config.candidates("/translations-models-v2/abc.zst");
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
        assert_eq!(load(&dir), ModelSourceConfig::default());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn save_then_load_round_trips() {
        let dir = temp_dir("roundtrip");
        let config = ModelSourceConfig {
            mirror_base: Some("https://models.adlo.app".into()),
            allow_default_fallback: false,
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
            allow_default_fallback: false,
            ..Default::default()
        })
        .unwrap();
        assert!(json.contains("\"mirrorBase\""), "实际：{json}");
        assert!(json.contains("\"allowDefaultFallback\""), "实际：{json}");
    }

    #[test]
    fn origin_labels_are_stable_for_ui() {
        assert_eq!(Origin::Mirror.as_str(), "mirror");
        assert_eq!(Origin::Default("gitee").as_str(), "gitee");
        assert_eq!(Origin::Default("github").as_str(), "github");
    }
}
