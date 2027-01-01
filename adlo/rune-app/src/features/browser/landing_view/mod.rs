//! R5b browser new-tab landing view and modal overlays.
//!
//! Everything rendered here comes from server-backed browser landing settings
//! or real port-scan results. No sample shortcuts, ports or background images
//! are fabricated when persisted state is empty.

use adlo_protocol::{
    BrowserBackgroundFit, BrowserBackgroundMode, BrowserLocalPort, BrowserShortcut,
};
use rune::{
    El, FileDialogOptions, Icon, ScrollSpec, SurfaceFit, TextStyle, col, el, icon, row, text_input,
};

use crate::app::state::AppState;
use crate::app::update::{Action, dispatch};
use crate::design::theme::AdloTokens;
use crate::features::browser::landing::{
    OFFSET_STEP, SCALE_STEP, background_adjust, sorted_local_ports,
};
use crate::i18n::t;
use crate::icons;
use crate::kit::widgets::{button_sm, txt};

/// New-tab landing page rendered inside a panel or center browser host.
mod cards;
use cards::*;
mod port_details;
mod port_overlays;
use port_details::*;
use port_overlays::*;
mod background_overlay;
use background_overlay::*;

pub fn landing(
    state: &AppState,
    tokens: AdloTokens,
    prefix: &str,
    host: &str,
    tab_id: Option<String>,
) -> El {
    let language = state.language;
    let mut root = col()
        .key(format!("{prefix}-newtab"))
        .role("region")
        .label(t(language, "browser.newTab").to_string())
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(0.0)
        .fill(tokens.bg);
    if let Some(background) = background_layer(state, prefix, host) {
        root = root.child(background);
    }
    let can_create = state.base_url.is_some() && !state.browser.creating;
    let mut content = col()
        .key(format!("{prefix}-landing-content"))
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .padding(14.0)
        .gap(14.0)
        .child(shortcut_section(state, tokens, prefix, tab_id.clone()))
        .child(ports_section(state, tokens, prefix, tab_id));
    if state.browser.background_loading {
        content = content.child(
            txt(
                t(language, "browser.bgLoading"),
                tokens.text_secondary,
                11.0,
                400.0,
            )
            .key(format!("{prefix}-landing-bg-loading")),
        );
    }
    if let Some(error) = &state.browser.background_error {
        content = content.child(
            txt(error.clone(), tokens.danger, 11.0, 400.0)
                .key(format!("{prefix}-landing-bg-error"))
                .wrap(),
        );
    }
    if state.browser.landing.background.mode == BrowserBackgroundMode::Video {
        content = content.child(
            txt(
                t(language, "browser.bgVideoUnsupported"),
                tokens.warning,
                11.0,
                400.0,
            )
            .key(format!("{prefix}-landing-bg-video"))
            .wrap(),
        );
    }
    let mut footer = row()
        .key(format!("{prefix}-landing-footer"))
        .w_full()
        .gap(8.0)
        .items_center()
        .flex_wrap()
        .child(button_sm::<AppState>(
            tokens,
            &format!("{prefix}-new-tab-landing"),
            t(language, "browser.newTabAction"),
            false,
            can_create,
            |s: &mut AppState| dispatch(s, Action::BrowserNewTab),
        ))
        .child(button_sm::<AppState>(
            tokens,
            &format!("{prefix}-port-settings"),
            t(language, "browser.portSettings"),
            false,
            true,
            |s: &mut AppState| dispatch(s, Action::BrowserPortConfigOpen),
        ))
        .child(button_sm::<AppState>(
            tokens,
            &format!("{prefix}-bg-settings"),
            t(language, "browser.customBg"),
            false,
            true,
            |s: &mut AppState| dispatch(s, Action::BrowserBackgroundDialogOpen),
        ));
    if let Some(notice) = &state.browser.copy_notice {
        footer = footer.child(
            txt(notice.clone(), tokens.text_muted, 10.5, 400.0)
                .key(format!("{prefix}-copy-notice"))
                .truncate(),
        );
    }
    content = content.child(footer);
    root.child(content)
}

/// Window-level modal overlay for the active new-tab landing dialog.
pub fn overlay(state: &AppState, tokens: AdloTokens, width: f32, height: f32) -> Option<El> {
    if state.browser.shortcut_dialog.open {
        return Some(overlay_root(
            width,
            height,
            shortcut_overlay(state, tokens, width, height),
        ));
    }
    if state.browser.manual_port_dialog.open {
        return Some(overlay_root(
            width,
            height,
            manual_port_overlay(state, tokens, width, height),
        ));
    }
    if state.browser.port_config_dialog.open {
        return Some(overlay_root(
            width,
            height,
            port_config_overlay(state, tokens, width, height),
        ));
    }
    if let Some(overlay) = port_rename_overlay(state, tokens, width, height) {
        return Some(overlay_root(width, height, overlay));
    }
    if let Some(overlay) = port_details_overlay(state, tokens, width, height) {
        return Some(overlay_root(width, height, overlay));
    }
    if state.browser.background_dialog_open {
        return Some(overlay_root(
            width,
            height,
            background_overlay(state, tokens, width, height),
        ));
    }
    None
}

/// Whether the new-tab landing is currently visible in either browser host.
pub fn landing_visible(state: &AppState) -> bool {
    if state.browser.connected
        && state.shell.active_tool == crate::app::state::ToolId::Browser
        && state.browser.panel_tab_id().is_some()
    {
        return true;
    }
    state
        .shell
        .active_center_tab()
        .is_some_and(|tab| tab.kind == crate::app::state::CenterTabKind::Browser)
}
