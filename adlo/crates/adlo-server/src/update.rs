//! `POST /api/v1/update/check`: real multi-source update check (check-only).
//!
//! Network access happens in `adlo_adapters::update::check_for_update`; the
//! server only resolves defaults (version, platform key, language, sources)
//! and maps upstream failures to protocol errors. No download or installation
//! capability is exposed.

use adlo_adapters::download_source;
use adlo_adapters::update::{self as adapter_update, UPDATE_SOURCES};
use adlo_protocol::{APP_VERSION, ErrorCode, UpdateCheckRequest, UpdateCheckResult};

use super::{ServerError, ServerState};
use axum::Json;
use axum::extract::State;

/// Resolve update source URLs from `ADLO_UPDATE_SOURCES` (comma or semicolon
/// separated) or fall back to the built-in Gitee/GitHub order.
pub(super) fn sources_from_env() -> Vec<String> {
    let raw = std::env::var("ADLO_UPDATE_SOURCES").ok();
    sources_from_raw(raw.as_deref())
}

fn sources_from_raw(raw: Option<&str>) -> Vec<String> {
    let Some(raw) = raw else {
        return UPDATE_SOURCES
            .iter()
            .map(|source| (*source).to_string())
            .collect();
    };
    let sources: Vec<String> = raw
        .split([',', ';'])
        .map(str::trim)
        .filter(|source| !source.is_empty())
        .map(str::to_string)
        .collect();
    if sources.is_empty() {
        UPDATE_SOURCES
            .iter()
            .map(|source| (*source).to_string())
            .collect()
    } else {
        sources
    }
}

fn normalize_language(raw: Option<&str>) -> String {
    match raw.map(|value| value.trim().to_ascii_lowercase()) {
        Some(value) if value.starts_with("en") => "en".to_string(),
        _ => "zh".to_string(),
    }
}

pub(super) async fn check(
    State(state): State<ServerState>,
    body: Option<Json<UpdateCheckRequest>>,
) -> Result<Json<UpdateCheckResult>, ServerError> {
    let request = body.map(|Json(request)| request).unwrap_or_default();
    let current_version = request
        .current_version
        .as_deref()
        .map(str::trim)
        .filter(|version| !version.is_empty())
        .unwrap_or(APP_VERSION)
        .to_string();
    let language = normalize_language(request.language.as_deref());
    let target = match request
        .target
        .as_deref()
        .map(str::trim)
        .filter(|target| !target.is_empty())
    {
        Some(target) => {
            adapter_update::validate_target_key(target)
                .map_err(|message| ServerError::new(ErrorCode::InvalidRequest, message))?;
            target.to_string()
        }
        None => adapter_update::target_key(std::env::consts::OS, std::env::consts::ARCH)
            .map_err(|message| ServerError::new(ErrorCode::InvalidRequest, message))?,
    };
    let config = download_source::load(&state.data_dir).unwrap_or_default();
    let result = adapter_update::check_for_update(
        &current_version,
        &language,
        &target,
        &state.update_sources,
        &config,
    )
    .await
    .map_err(|message| ServerError::new(ErrorCode::Unavailable, message))?;
    Ok(Json(result))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sources_env_parses_lists_and_falls_back_to_builtin_order() {
        let builtin: Vec<String> = UPDATE_SOURCES
            .iter()
            .map(|source| (*source).to_string())
            .collect();
        assert_eq!(sources_from_raw(None), builtin);
        assert_eq!(sources_from_raw(Some("   ; ")), builtin);
        assert_eq!(
            sources_from_raw(Some("http://127.0.0.1:1/a , http://127.0.0.1:2/b;")),
            vec![
                "http://127.0.0.1:1/a".to_string(),
                "http://127.0.0.1:2/b".to_string()
            ]
        );
    }

    #[test]
    fn language_normalization_maps_english_locales() {
        assert_eq!(normalize_language(Some("en-US")), "en");
        assert_eq!(normalize_language(Some("EN")), "en");
        assert_eq!(normalize_language(Some("zh-CN")), "zh");
        assert_eq!(normalize_language(None), "zh");
    }
}
