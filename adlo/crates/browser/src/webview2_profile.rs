/// 浏览器 WebView 同步主题时使用的 WebView2 API 策略。
///
/// `CoreWebView2Profile.PreferredColorScheme` 在同一 UDF 会话内实际是**环境级**
/// 全局开关（上游 WebView2Feedback #4920，Edge 本体同样复现）：它会连同一 UDF
/// 下的主界面 WebView 一起改写，导致主界面的 `prefers-color-scheme` 被浏览器面板
/// 的主题覆盖，`跟随系统` 便解析成上一次显式选过的主题。因此：
/// - 与主界面共享默认 UDF 的 WebView → 走**每 WebView 的 CDP Emulation**；
/// - 独占独立 UDF 的 WebView → 可继续用原生同步 `PreferredColorScheme`（首帧正确）。
#[cfg(any(windows, test))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ColorSchemeStrategy {
    PerWebViewCdp,
    IsolatedProfile,
}

/// 按 WebView 是否与主界面共享默认 UDF 选择主题同步 API。
#[cfg(any(windows, test))]
pub(crate) fn color_scheme_strategy(shares_default_udf: bool) -> ColorSchemeStrategy {
    if shares_default_udf {
        ColorSchemeStrategy::PerWebViewCdp
    } else {
        ColorSchemeStrategy::IsolatedProfile
    }
}

/// CDP `Emulation.setEmulatedMedia` 的配色值；与 [`crate::normalize_color_scheme`]
/// 一致：仅 `"light"` 保留，其余归一为 `"dark"`。
#[cfg(any(windows, test))]
fn emulated_media_value(color_scheme: &str) -> &'static str {
    if color_scheme == "light" { "light" } else { "dark" }
}

/// 原生 `PreferredColorScheme` 枚举值（1=Light，2=Dark）；与
/// [`crate::normalize_color_scheme`] 同口径，未知值归一为 Dark。
#[cfg(any(windows, test))]
fn profile_color_scheme_value(color_scheme: &str) -> i32 {
    if color_scheme == "light" { 1 } else { 2 }
}

/// CDP `Emulation.setEmulatedMedia` 的参数 JSON：只切换 `prefers-color-scheme`。
#[cfg(any(windows, test))]
fn emulated_media_params(color_scheme: &str) -> String {
    let value = emulated_media_value(color_scheme);
    format!(r#"{{"features":[{{"name":"prefers-color-scheme","value":"{value}"}}]}}"#)
}

#[cfg(windows)]
mod imp {
    use super::{
        ColorSchemeStrategy, color_scheme_strategy, emulated_media_params, emulated_media_value,
        profile_color_scheme_value,
    };
    use webview2_com::CallDevToolsProtocolMethodCompletedHandler;
    use webview2_com::Microsoft::Web::WebView2::Win32::{
        COREWEBVIEW2_PREFERRED_COLOR_SCHEME, ICoreWebView2, ICoreWebView2_13,
    };
    use windows::core::{HSTRING, Interface};

    /// Set the WebView2 Profile's `PreferredColorScheme`.
    ///
    /// 仅允许用于独占独立 UDF 的 WebView：同一 UDF 内该接口是环境级全局的
    /// （#4920），共享默认 UDF 的场景改由 [`set_emulated_color_scheme`] 处理。
    ///
    /// 这是 **native** WebView2 API（introduced in 1.0.1518.0），与 CDP
    /// `Emulation.setEmulatedMedia` 不同，它**同步**生效，导航前即可保证首帧
    /// `prefers-color-scheme` 正确。
    ///
    /// Values: 1=Light, 2=Dark（输入沿用 `normalize_color_scheme` 的归一化口径）
    fn set_profile_color_scheme(core: &ICoreWebView2, color_scheme: &str) {
        let cs_val = profile_color_scheme_value(color_scheme);
        tracing::debug!(color_scheme = color_scheme, cs_val, "set_profile_color_scheme: ENTER");

        // Cast to ICoreWebView2_13 to access the Profile() method
        let core13: ICoreWebView2_13 = match core.cast() {
            Ok(c) => c,
            Err(e) => {
                tracing::warn!(error = %e, "set_profile_color_scheme: failed to cast to ICoreWebView2_13 (old WebView2 runtime?)");
                return;
            },
        };

        let profile = match unsafe { core13.Profile() } {
            Ok(p) => p,
            Err(e) => {
                tracing::warn!(error = %e, "set_profile_color_scheme: failed to get Profile");
                return;
            },
        };

        let scheme = COREWEBVIEW2_PREFERRED_COLOR_SCHEME(cs_val);
        match unsafe { profile.SetPreferredColorScheme(scheme) } {
            Ok(_) => tracing::debug!(
                color_scheme = color_scheme,
                cs_val,
                "set_profile_color_scheme: SetPreferredColorScheme succeeded"
            ),
            Err(e) => {
                tracing::warn!(error = %e, "set_profile_color_scheme: SetPreferredColorScheme failed")
            },
        }
    }

    /// 仅对目标 WebView 生效的配色方案（CDP `Emulation.setEmulatedMedia`）。
    ///
    /// 共享默认 UDF 时（主界面 + 面板/共享模式中心）由本接口处理：它不修改
    /// WebView2 环境级 `PreferredColorScheme`，避免污染主界面的
    /// `prefers-color-scheme`（否则会破坏 `跟随系统`）。值约定与
    /// [`crate::normalize_color_scheme`] 一致：`"light"` 保留，其余归一为 `"dark"`。
    fn set_emulated_color_scheme(core: &ICoreWebView2, color_scheme: &str) {
        let value = emulated_media_value(color_scheme);
        let params = emulated_media_params(color_scheme);
        tracing::debug!(color_scheme, value, "cdp: set emulated media to ENTER");
        // SAFETY: 只对当前 WebView 发起一次 CDP 命令；回调仅捕获静态 str 并记录结果。
        unsafe {
            let method = HSTRING::from("Emulation.setEmulatedMedia");
            let params = HSTRING::from(params);
            let handler = CallDevToolsProtocolMethodCompletedHandler::create(Box::new(
                move |error_code, result_json| {
                    match error_code {
                        Ok(()) => tracing::debug!(
                            color_scheme = value,
                            result = %result_json,
                            "cdp: Emulation.setEmulatedMedia completed"
                        ),
                        Err(e) => tracing::warn!(
                            color_scheme = value,
                            "cdp: Emulation.setEmulatedMedia failed: {e}"
                        ),
                    }
                    Ok(())
                },
            ));
            match core.CallDevToolsProtocolMethod(&method, &params, Some(&handler)) {
                Ok(_) => {
                    tracing::debug!(color_scheme, value, "cdp: Emulation.setEmulatedMedia called")
                },
                Err(e) => tracing::warn!(
                    color_scheme,
                    value,
                    "cdp: Emulation.setEmulatedMedia call failed: {e}"
                ),
            }
        }
    }

    /// 浏览器 WebView 主题同步入口：按 [`color_scheme_strategy`] 选择
    /// 每 WebView CDP Emulation 或（独占 UDF 的）原生 Profile 同步 API。
    pub fn apply_color_scheme(core: &ICoreWebView2, color_scheme: &str, shares_default_udf: bool) {
        match color_scheme_strategy(shares_default_udf) {
            ColorSchemeStrategy::PerWebViewCdp => set_emulated_color_scheme(core, color_scheme),
            ColorSchemeStrategy::IsolatedProfile => set_profile_color_scheme(core, color_scheme),
        }
    }
}

#[cfg(windows)]
pub use imp::apply_color_scheme;

#[cfg(test)]
mod tests {
    use super::{
        ColorSchemeStrategy, color_scheme_strategy, emulated_media_params, emulated_media_value,
        profile_color_scheme_value,
    };

    /// 策略单测：生产入口 `apply_color_scheme` 消费 `color_scheme_strategy`；
    /// 共享默认 UDF 应映射到 PerWebViewCdp（#4920 原因见枚举注释），独立 UDF
    /// 保留同步 Profile 路径。派生是否真的标记共享由 `browser_webview_setup.rs`
    /// 的 `resolve_webview_data_directory` 用例覆盖。
    #[test]
    fn shared_default_udf_selects_per_webview_cdp_emulation() {
        assert_eq!(color_scheme_strategy(true), ColorSchemeStrategy::PerWebViewCdp);
    }

    #[test]
    fn isolated_udf_selects_synchronous_profile_color_scheme() {
        assert_eq!(color_scheme_strategy(false), ColorSchemeStrategy::IsolatedProfile);
    }

    #[test]
    fn emulated_media_value_and_params_normalize_the_same_way() {
        assert_eq!(emulated_media_value("light"), "light");
        assert_eq!(
            emulated_media_params("light"),
            r#"{"features":[{"name":"prefers-color-scheme","value":"light"}]}"#
        );
        for input in ["dark", "auto", "LIGHT", ""] {
            assert_eq!(emulated_media_value(input), "dark");
            assert_eq!(
                emulated_media_params(input),
                r#"{"features":[{"name":"prefers-color-scheme","value":"dark"}]}"#
            );
        }
    }

    #[test]
    fn profile_color_scheme_value_normalizes_unknown_to_dark() {
        assert_eq!(profile_color_scheme_value("light"), 1);
        for input in ["dark", "auto", "LIGHT", ""] {
            assert_eq!(profile_color_scheme_value(input), 2);
        }
    }
}
