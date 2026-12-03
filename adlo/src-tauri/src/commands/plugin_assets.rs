//! `plugin://` 自定义协议：把插件面板的静态资源交给 WebView。
//!
//! Windows 上 Tauri 把该 scheme 映射为 `http://plugin.localhost/<id>/<相对路径>`，
//! 与前端 CSP 的 `frame-src http:` 兼容，因此无需改 `tauri.conf.json` 的 CSP。
//! 路径安全判定统一在内核 `read_plugin_asset`。

use std::borrow::Cow;

use adl_plugin::read_plugin_asset;
use percent_encoding::percent_decode_str;
use tauri::Manager;
use tauri::http::{Response, StatusCode, header};

use crate::state::AppState;

type Body = Cow<'static, [u8]>;

/// 处理一次 `plugin://` 请求。
pub fn serve(app: &tauri::AppHandle, request: tauri::http::Request<Vec<u8>>) -> Response<Body> {
    let state = app.state::<AppState>();
    let plugins_dir = state.storage.paths().root.join("plugins");
    let raw_path = request.uri().path().trim_start_matches('/');
    let decoded = percent_decode_str(raw_path).decode_utf8_lossy().into_owned();

    let (plugin_id, relative) = match decoded.split_once('/') {
        Some((id, rest)) if !rest.is_empty() => (id, rest),
        Some((id, _)) => (id, "index.html"),
        None => (decoded.as_str(), "index.html"),
    };

    match read_plugin_asset(&plugins_dir, plugin_id, relative) {
        Ok(asset) => Response::builder()
            .status(StatusCode::OK)
            .header(header::CONTENT_TYPE, asset.content_type)
            .header(header::CACHE_CONTROL, "no-cache")
            .header("x-content-type-options", "nosniff")
            .header("content-security-policy", "sandbox allow-scripts; connect-src 'none'")
            .body(Body::Owned(asset.bytes))
            .unwrap_or_else(|_| error_response(StatusCode::INTERNAL_SERVER_ERROR)),
        Err(error) => {
            let status = match &error {
                adl_errors::AppError::NotFound(_) => StatusCode::NOT_FOUND,
                adl_errors::AppError::Security(_) => StatusCode::FORBIDDEN,
                _ => StatusCode::BAD_REQUEST,
            };
            tracing::warn!(error = %error, "插件资源请求失败");
            error_response(status)
        },
    }
}

fn error_response(status: StatusCode) -> Response<Body> {
    let body = Body::Owned(status.as_str().as_bytes().to_vec());
    Response::builder()
        .status(status)
        .header(header::CONTENT_TYPE, "text/plain; charset=utf-8")
        .body(body)
        .unwrap_or_else(|_| {
            let mut fallback = Response::new(Body::Owned(Vec::new()));
            *fallback.status_mut() = status;
            fallback
        })
}
