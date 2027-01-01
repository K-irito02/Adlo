//! 插件面板资源的只读解析：把「插件 id + 相对路径」映射到宿主副本里的文件。
//!
//! 桌面端（`plugin://` 协议）与浏览器端（`/plugin-asset` 路由）共用这里的判定：
//! 只允许副本目录内的普通文件；越界路径、解析后落在目录外的链接与超大文件会被拒绝。

use std::fs;
use std::path::Path;

use crate::error::PluginError;

use crate::ids::{PluginId, SafeRelPath};

/// 单个资源的大小上限（8 MB）：面板 UI 是本地静态资源，超出即视为异常。
const MAX_ASSET_BYTES: u64 = 8 * 1024 * 1024;

/// 资源响应的 CSP：即使被直接打开也作为沙箱文档执行，且禁止任何网络访问。
pub const ASSET_CSP: &str = "sandbox allow-scripts; connect-src 'none'";

/// 资源响应的缓存策略：插件副本升级后必须立即生效。
pub const ASSET_CACHE_CONTROL: &str = "no-cache";

/// 禁止浏览器嗅探 Content-Type。
pub const ASSET_CONTENT_TYPE_OPTIONS: &str = "nosniff";

/// 解析结果：HTTP 层直接写进响应。
#[derive(Debug)]
pub struct ResolvedAsset {
    pub content_type: &'static str,
    pub bytes: Vec<u8>,
}

impl ResolvedAsset {
    /// 响应必须携带的 Content-Security-Policy。
    pub fn content_security_policy(&self) -> &'static str {
        ASSET_CSP
    }

    /// 响应必须携带的 Cache-Control。
    pub fn cache_control(&self) -> &'static str {
        ASSET_CACHE_CONTROL
    }

    /// 响应必须携带的 X-Content-Type-Options。
    pub fn content_type_options(&self) -> &'static str {
        ASSET_CONTENT_TYPE_OPTIONS
    }
}

/// 读取插件副本内的一份资源。
pub fn read_plugin_asset(
    plugins_dir: &Path,
    plugin_id: &str,
    relative: &str,
) -> Result<ResolvedAsset, PluginError> {
    let id = PluginId::parse(plugin_id)?;
    let relative = SafeRelPath::parse("asset", relative)?;
    let plugins_root = fs::canonicalize(plugins_dir)
        .map_err(|error| PluginError::NotFound(format!("插件根目录不可用：{error}")))?;
    let root = plugins_dir.join(id.as_str());
    let root = fs::canonicalize(&root)
        .map_err(|error| PluginError::NotFound(format!("插件 {id} 的副本目录不可用：{error}")))?;
    if root.parent() != Some(plugins_root.as_path()) {
        return Err(PluginError::Security(format!(
            "插件 {id} 的副本目录不在插件根目录下，已拒绝"
        )));
    }
    let candidate = root.join(relative.as_str());
    let resolved = fs::canonicalize(&candidate)
        .map_err(|error| PluginError::NotFound(format!("插件资源 {relative} 不存在：{error}")))?;
    if !resolved.starts_with(&root) {
        return Err(PluginError::Security(format!(
            "插件资源 {relative} 越出插件目录，已拒绝"
        )));
    }
    let metadata = fs::metadata(&resolved)
        .map_err(|error| PluginError::Io(format!("读取插件资源失败：{error}")))?;
    if !metadata.is_file() {
        return Err(PluginError::NotFound(format!(
            "插件资源 {relative} 不是文件"
        )));
    }
    if metadata.len() > MAX_ASSET_BYTES {
        return Err(PluginError::InvalidInput(format!(
            "插件资源 {relative} 超过 {} MB 上限",
            MAX_ASSET_BYTES / 1024 / 1024
        )));
    }
    let bytes = fs::read(&resolved)
        .map_err(|error| PluginError::Io(format!("读取插件资源失败：{error}")))?;
    Ok(ResolvedAsset {
        content_type: content_type_for(relative.as_str()),
        bytes,
    })
}

/// 按扩展名给出 Content-Type；未知类型按二进制处理，避免误当 HTML 执行。
pub(crate) fn content_type_for(path: &str) -> &'static str {
    let lower = path.to_ascii_lowercase();
    if lower.ends_with(".html") || lower.ends_with(".htm") {
        "text/html; charset=utf-8"
    } else if lower.ends_with(".js") || lower.ends_with(".mjs") {
        "text/javascript; charset=utf-8"
    } else if lower.ends_with(".css") {
        "text/css; charset=utf-8"
    } else if lower.ends_with(".json") || lower.ends_with(".map") {
        "application/json; charset=utf-8"
    } else if lower.ends_with(".svg") {
        "image/svg+xml"
    } else if lower.ends_with(".png") {
        "image/png"
    } else if lower.ends_with(".jpg") || lower.ends_with(".jpeg") {
        "image/jpeg"
    } else if lower.ends_with(".gif") {
        "image/gif"
    } else if lower.ends_with(".webp") {
        "image/webp"
    } else if lower.ends_with(".woff2") {
        "font/woff2"
    } else if lower.ends_with(".txt") || lower.ends_with(".md") {
        "text/plain; charset=utf-8"
    } else {
        "application/octet-stream"
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn fixture() -> tempfile::TempDir {
        let temp = tempfile::tempdir().unwrap();
        fs::create_dir_all(temp.path().join("dev.example.demo/panel")).unwrap();
        fs::write(
            temp.path().join("dev.example.demo/panel/index.html"),
            "<html>ok</html>",
        )
        .unwrap();
        fs::write(
            temp.path().join("dev.example.demo/panel/app.js"),
            "console.log(1)",
        )
        .unwrap();
        temp
    }

    #[test]
    fn serves_a_nested_asset_with_content_type() {
        let temp = fixture();

        let asset = read_plugin_asset(temp.path(), "dev.example.demo", "panel/app.js").unwrap();

        assert_eq!(asset.content_type, "text/javascript; charset=utf-8");
        assert_eq!(asset.bytes, b"console.log(1)");
    }

    #[test]
    fn rejects_parent_traversal() {
        let temp = fixture();

        let error = read_plugin_asset(temp.path(), "dev.example.demo", "../secret.html")
            .expect_err("越界路径必须被拒绝");

        assert!(format!("{error}").contains("不合法"), "{error}");
    }

    #[test]
    fn rejects_missing_asset() {
        let temp = fixture();

        let error = read_plugin_asset(temp.path(), "dev.example.demo", "panel/missing.html")
            .expect_err("缺失资源必须报错");

        assert!(matches!(error, PluginError::NotFound(_)), "{error}");
    }

    #[test]
    fn rejects_unknown_plugin_id() {
        let temp = fixture();

        let error = read_plugin_asset(temp.path(), "Bad/Id", "panel/index.html")
            .expect_err("非法标识必须被拒绝");

        assert!(matches!(error, PluginError::InvalidInput(_)), "{error}");
    }

    #[test]
    fn unknown_extension_is_octet_stream() {
        assert_eq!(content_type_for("data.bin"), "application/octet-stream");
        assert_eq!(content_type_for("INDEX.HTML"), "text/html; charset=utf-8");
    }

    #[test]
    fn resolved_asset_carries_csp_and_nosniff_metadata() {
        let temp = fixture();

        let asset = read_plugin_asset(temp.path(), "dev.example.demo", "panel/index.html").unwrap();

        assert_eq!(
            asset.content_security_policy(),
            "sandbox allow-scripts; connect-src 'none'"
        );
        assert_eq!(asset.cache_control(), "no-cache");
        assert_eq!(asset.content_type_options(), "nosniff");
    }
}
