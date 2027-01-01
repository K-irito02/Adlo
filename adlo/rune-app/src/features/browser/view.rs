//! R5a browser hosts for the right panel and the center area.
//!
//! The view only draws real runtime metadata/frames. Unavailable CEF, offline
//! transport and frame-wait states are shown explicitly instead of a fake page.

use rune::{El, Icon, TextStyle, col, el, icon, row, text_input};

use crate::app::state::{AppState, CenterTabKind};
use crate::app::update::{Action, dispatch};
use crate::design::theme::AdloTokens;
use crate::i18n::t;
use crate::icons;
use crate::kit::widgets::{button_sm, hint, txt};

use super::{BROWSER_HOST_CENTER, BROWSER_HOST_PANEL, is_new_tab_url};

/// Right-panel browser tool host.
pub fn panel(state: &AppState, tokens: AdloTokens, toolbar_collapsed: bool) -> El {
    host_view(state, tokens, BROWSER_HOST_PANEL, false, toolbar_collapsed)
}

/// Center `CenterTabKind::Browser` host.
pub fn center(state: &AppState, tokens: AdloTokens) -> El {
    host_view(state, tokens, BROWSER_HOST_CENTER, true, false)
}

fn track_layout(element: El, host: &str) -> El {
    let host = host.to_string();
    element.on_layout_tx(move |s: &mut AppState, rect, tx: &mut rune::Tx| {
        let scale = tx.scale();
        dispatch(
            s,
            Action::BrowserLayoutMeasured {
                host: host.clone(),
                rect,
                scale,
            },
        );
    })
}

fn nav_button(
    tokens: AdloTokens,
    key: &str,
    glyph: &'static Icon,
    label: &str,
    enabled: bool,
    size: f32,
    handler: impl Fn(&mut AppState) + 'static,
) -> El {
    let button = row()
        .key(key)
        .role("button")
        .label(label.to_string())
        .help(label.to_string())
        .focusable(enabled)
        .disabled(!enabled)
        .size(size, size)
        .items_center()
        .justify_center()
        .radius(3.0)
        .hover_fill(tokens.hover)
        .press_fill(tokens.pressed)
        .layer_opacity(if enabled { 1.0 } else { 0.45 })
        .child(icon(glyph, 14.0).color(if enabled {
            tokens.text_secondary
        } else {
            tokens.text_muted
        }));
    if enabled {
        button.on_press(handler)
    } else {
        button
    }
}

fn unavailable_view(state: &AppState, tokens: AdloTokens, prefix: &str, message: String) -> El {
    let language = state.language;
    let mut viewport = col()
        .key(format!("{prefix}-viewport"))
        .w_full()
        .grow(1.0)
        .min_w(0.0)
        .min_h(0.0)
        .fill(tokens.bg)
        .items_center()
        .justify_center()
        .padding(16.0);
    let mut card = col()
        .key(format!("{prefix}-unavailable"))
        .role("region")
        .label(t(language, "browser.unavailable").to_string())
        .max_w(420.0)
        .padding(16.0)
        .gap(8.0)
        .items_center()
        .radius(6.0)
        .fill(tokens.surface)
        .border(1.0, tokens.border)
        .child(txt(
            t(language, "browser.unavailable"),
            tokens.text,
            14.0,
            600.0,
        ))
        .child(
            txt(message, tokens.danger, 12.0, 400.0)
                .key(format!("{prefix}-error"))
                .wrap(),
        );
    if state.base_url.is_some() {
        card = card.child(button_sm::<AppState>(
            tokens,
            &format!("{prefix}-retry"),
            t(language, "browser.retry"),
            false,
            true,
            |s: &mut AppState| dispatch(s, Action::BrowserFetchState { silent: false }),
        ));
    }
    viewport = viewport.child(card);
    track_layout(viewport, prefix)
}

fn connecting_view(state: &AppState, tokens: AdloTokens, prefix: &str) -> El {
    let language = state.language;
    let mut viewport = col()
        .key(format!("{prefix}-viewport"))
        .w_full()
        .grow(1.0)
        .min_w(0.0)
        .min_h(0.0)
        .fill(tokens.bg)
        .items_center()
        .justify_center()
        .padding(16.0);
    let mut body = col()
        .key(format!("{prefix}-connecting"))
        .gap(6.0)
        .items_center()
        .child(txt(
            t(language, "browser.connecting"),
            tokens.text_secondary,
            12.0,
            400.0,
        ))
        .child(hint(tokens, t(language, "browser.newTabHint")));
    if state.base_url.is_some() && state.browser.error.is_some() {
        body = body.child(
            txt(
                state.browser.error.clone().unwrap_or_default(),
                tokens.danger,
                12.0,
                400.0,
            )
            .key(format!("{prefix}-error"))
            .wrap(),
        );
    }
    viewport = viewport.child(body);
    track_layout(viewport, prefix)
}

fn address_input(state: &AppState, tokens: AdloTokens, prefix: &str, tab_id: Option<String>) -> El {
    let language = state.language;
    let submit_tab = tab_id;
    text_input(&state.browser.address, TextStyle::new(12.0, 400.0))
        .key(format!("{prefix}-address"))
        .label(t(language, "browser.address").to_string())
        .w_full()
        .grow(1.0)
        .min_w(0.0)
        .h(26.0)
        .min_h(26.0)
        .padding(4.0)
        .radius(3.0)
        .fill(tokens.input_bg)
        .border(1.0, tokens.border)
        .color(tokens.text)
        .placeholder(t(language, "browser.address"), tokens.text_muted)
        .on_edit(|s: &mut AppState| &mut s.browser.address)
        .on_submit(move |s: &mut AppState, _tx: &mut rune::Tx| {
            let url = s.browser.address.text.trim().to_string();
            if url.is_empty() {
                return;
            }
            dispatch(
                s,
                Action::BrowserNavigate {
                    tab_id: submit_tab.clone(),
                    url,
                },
            );
        })
}

fn downloads_button(
    state: &AppState,
    tokens: AdloTokens,
    prefix: &str,
    center: bool,
    size: f32,
) -> El {
    let language = state.language;
    let label = t(language, "browser.downloadTitle").to_string();
    let active_count = state.browser.downloads.active_count();
    let key = if center {
        format!("{prefix}-downloads-button")
    } else {
        "browser-downloads-button".to_string()
    };
    let mut button = row()
        .key(key)
        .role("button")
        .label(label.clone())
        .help(label)
        .focusable(true)
        .size(size, size)
        .items_center()
        .justify_center()
        .radius(3.0)
        .fill(if state.browser.downloads.open {
            tokens.pressed
        } else {
            rune::Color::TRANSPARENT
        })
        .hover_fill(tokens.hover)
        .press_fill(tokens.pressed)
        .child(icon(&icons::DOWNLOAD, 14.0).color(tokens.text_secondary))
        .on_press(|s: &mut AppState| dispatch(s, Action::BrowserDownloadsToggle));
    if active_count > 0 {
        button = button.child(
            row()
                .key(if center {
                    format!("{prefix}-downloads-badge")
                } else {
                    "browser-downloads-badge".to_string()
                })
                .role("status")
                .label(active_count.to_string())
                .absolute(size - 8.0, 0.0)
                .min_w(14.0)
                .h(14.0)
                .padding(2.0)
                .items_center()
                .justify_center()
                .radius(7.0)
                .fill(tokens.accent)
                .child(txt(active_count.to_string(), tokens.on_accent, 9.0, 600.0)),
        );
    }
    button
}

fn browser_toolbar(
    state: &AppState,
    tokens: AdloTokens,
    prefix: &str,
    center: bool,
    tab_id: Option<String>,
    tab: Option<&adlo_protocol::BrowserTab>,
) -> El {
    let language = state.language;
    let has_tab = tab_id.is_some();
    let tab_loading = tab.is_some_and(|tab| tab.loading);
    let can_go_back = tab.is_some_and(|tab| tab.can_go_back);
    let can_go_forward = tab.is_some_and(|tab| tab.can_go_forward);
    let connected = state.browser.connected;
    let height = if center { 31.0 } else { 40.0 };
    let button_size = if center { 26.0 } else { 28.0 };
    let back_tab = tab_id.clone();
    let forward_tab = tab_id.clone();
    let reload_tab = tab_id.clone();
    let stop_tab = tab_id.clone();
    let mut toolbar = row()
        .key(format!("{prefix}-toolbar"))
        .role("toolbar")
        .label(t(language, "browser.title").to_string())
        .w_full()
        .h(height)
        .min_h(height)
        .px(8.0)
        .gap(4.0)
        .items_center()
        .fill(tokens.bg)
        .border_sides([0.0, 0.0, 1.0, 0.0], tokens.border_subtle)
        .child(nav_button(
            tokens,
            &format!("{prefix}-back"),
            &icons::ARROW_LEFT,
            t(language, "browser.back"),
            has_tab && connected && can_go_back,
            button_size,
            move |s: &mut AppState| {
                dispatch(
                    s,
                    Action::BrowserBack {
                        tab_id: back_tab.clone(),
                    },
                );
            },
        ))
        .child(nav_button(
            tokens,
            &format!("{prefix}-forward"),
            &icons::ARROW_RIGHT,
            t(language, "browser.forward"),
            has_tab && connected && can_go_forward,
            button_size,
            move |s: &mut AppState| {
                dispatch(
                    s,
                    Action::BrowserForward {
                        tab_id: forward_tab.clone(),
                    },
                );
            },
        ))
        .child(nav_button(
            tokens,
            &format!("{prefix}-reload"),
            &icons::REFRESH,
            t(language, "browser.reload"),
            has_tab && connected,
            button_size,
            move |s: &mut AppState| {
                dispatch(
                    s,
                    Action::BrowserReload {
                        tab_id: reload_tab.clone(),
                    },
                );
            },
        ))
        .child(nav_button(
            tokens,
            &format!("{prefix}-stop"),
            &icons::CLOSE,
            t(language, "browser.stop"),
            has_tab && connected && tab_loading,
            button_size,
            move |s: &mut AppState| {
                dispatch(
                    s,
                    Action::BrowserStop {
                        tab_id: stop_tab.clone(),
                    },
                );
            },
        ))
        .child(address_input(state, tokens, prefix, tab_id))
        .child(downloads_button(state, tokens, prefix, center, button_size));
    if !center {
        toolbar = toolbar.child(nav_button(
            tokens,
            &format!("{prefix}-new-tab"),
            &icons::PLUS,
            t(language, "browser.newTabAction"),
            connected && !state.browser.creating,
            button_size,
            |s: &mut AppState| dispatch(s, Action::BrowserNewTab),
        ));
    }
    toolbar
}

fn browser_tab_strip(state: &AppState, tokens: AdloTokens, prefix: &str) -> El {
    let language = state.language;
    let active = state.browser.active_tab_id.clone();
    let mut strip = row()
        .key(format!("{prefix}-tab-strip"))
        .role("tablist")
        .label(t(language, "browser.tabs").to_string())
        .w_full()
        .h(28.0)
        .min_h(28.0)
        .px(6.0)
        .gap(4.0)
        .items_center()
        .fill(tokens.bg)
        .border_sides([0.0, 0.0, 1.0, 0.0], tokens.border_subtle)
        .scroll_x();
    for (index, tab) in state.browser.tabs.iter().enumerate() {
        let selected = active.as_deref() == Some(tab.id.as_str());
        let title = if !tab.title.trim().is_empty() {
            tab.title.clone()
        } else if !is_new_tab_url(&tab.url) {
            tab.url.clone()
        } else {
            t(language, "browser.newTab").to_string()
        };
        let select_id = tab.id.clone();
        let close_id = tab.id.clone();
        strip = strip.child(
            row()
                .key(format!("{prefix}-tab-{index}"))
                .role("tab")
                .label(title.clone())
                .a11y_selected(selected)
                .focusable(true)
                .focus_group_item(true)
                .h(22.0)
                .max_w(160.0)
                .px(6.0)
                .gap(4.0)
                .items_center()
                .radius(4.0)
                .fill(if selected {
                    tokens.pressed
                } else {
                    rune::Color::TRANSPARENT
                })
                .hover_fill(if selected {
                    tokens.pressed
                } else {
                    tokens.hover
                })
                .child(
                    txt(
                        title,
                        if selected {
                            tokens.text
                        } else {
                            tokens.text_secondary
                        },
                        11.0,
                        400.0,
                    )
                    .grow(1.0)
                    .shrink()
                    .truncate(),
                )
                .child(
                    row()
                        .key(format!("{prefix}-tab-close-{index}"))
                        .role("button")
                        .label(t(language, "browser.closeTab").to_string())
                        .focusable(true)
                        .size(16.0, 16.0)
                        .items_center()
                        .justify_center()
                        .radius(2.0)
                        .hover_fill(tokens.hover)
                        .child(icon(&icons::CLOSE, 10.0).color(tokens.text_secondary))
                        .on_press(move |s: &mut AppState| {
                            dispatch(
                                s,
                                Action::BrowserClose {
                                    tab_id: close_id.clone(),
                                },
                            );
                        }),
                )
                .on_press(move |s: &mut AppState| {
                    dispatch(s, Action::BrowserSelectTab(select_id.clone()));
                }),
        );
    }
    strip
}

fn host_view(
    state: &AppState,
    tokens: AdloTokens,
    prefix: &str,
    center: bool,
    toolbar_collapsed: bool,
) -> El {
    let language = state.language;
    let root_key = format!("{prefix}-panel");
    let root = col()
        .key(root_key)
        .role("region")
        .label(t(language, "browser.title").to_string())
        .w_full()
        .h_full()
        .min_w(0.0)
        .min_h(0.0)
        .gap(0.0)
        .fill(tokens.bg);

    let offline = state.base_url.is_none() && !state.browser.loaded && !state.browser.connected;
    let unavailable_error: Option<String> = if offline {
        Some(t(language, "browser.offline").to_string())
    } else if state.browser.connected {
        None
    } else if let Some(error) = state.browser.error.clone() {
        Some(error)
    } else if state.browser.loaded {
        Some(t(language, "browser.unavailable").to_string())
    } else {
        None
    };
    if let Some(error) = unavailable_error {
        return root.child(unavailable_view(state, tokens, prefix, error));
    }
    if !state.browser.connected {
        return root.child(connecting_view(state, tokens, prefix));
    }

    let tab_id: Option<String> = if center {
        state
            .shell
            .active_center_tab()
            .filter(|tab| tab.kind == CenterTabKind::Browser)
            .and_then(|tab| tab.ref_id.clone())
            .filter(|id| state.browser.tab(id).is_some())
    } else {
        state.browser.panel_tab_id()
    };
    let tab = tab_id
        .as_deref()
        .and_then(|id| state.browser.tab(id))
        .cloned();
    let tab_loading = tab.as_ref().is_some_and(|tab| tab.loading);

    let mut root = root;
    if !toolbar_collapsed {
        root = root.child(browser_toolbar(
            state,
            tokens,
            prefix,
            center,
            tab_id.clone(),
            tab.as_ref(),
        ));
        if !center && !state.browser.tabs.is_empty() {
            root = root.child(browser_tab_strip(state, tokens, prefix));
        }
    }
    if let Some(error) = state.browser.error.clone()
        && state.browser.connected
    {
        root = root.child(
            row()
                .key(format!("{prefix}-error"))
                .w_full()
                .px(8.0)
                .py(6.0)
                .fill(tokens.danger_soft)
                .border_sides([0.0, 0.0, 1.0, 0.0], tokens.danger)
                .child(txt(error, tokens.danger, 12.0, 400.0).wrap()),
        );
    }

    let mut viewport = col()
        .key(format!("{prefix}-viewport"))
        .w_full()
        .grow(1.0)
        .min_w(0.0)
        .min_h(0.0)
        .gap(0.0)
        .fill(tokens.bg);

    let frame_pixels = tab_id.as_deref().and_then(|id| state.browser.frame_for(id));
    let new_tab = tab.as_ref().is_none_or(|tab| is_new_tab_url(&tab.url));
    let pending_for_tab = tab_id
        .as_deref()
        .is_some_and(|id| state.browser.frame_pending_for(id));
    let landing_host = if center {
        BROWSER_HOST_CENTER
    } else {
        BROWSER_HOST_PANEL
    };

    if let (Some(tab), Some(frame)) = (tab.as_ref(), frame_pixels)
        && !new_tab
    {
        viewport = viewport.child(
            el().key(format!("{prefix}-frame"))
                .w_full()
                .h_full()
                .pixels_fit(&frame.pixels, rune::SurfaceFit::Fill),
        );
        let stale_frame = !frame.url.is_empty() && frame.url != tab.url;
        if tab.loading || pending_for_tab || stale_frame {
            viewport = viewport.child(
                row()
                    .key(format!("{prefix}-loading"))
                    .absolute(8.0, 8.0)
                    .padding(6.0)
                    .radius(4.0)
                    .fill(tokens.surface)
                    .border(1.0, tokens.border)
                    .child(txt(
                        t(language, "browser.loading"),
                        tokens.text_secondary,
                        11.0,
                        400.0,
                    )),
            );
        }
    } else if tab.is_none() {
        if state.browser.creating {
            viewport = viewport.child(
                col()
                    .key(format!("{prefix}-loading"))
                    .w_full()
                    .grow(1.0)
                    .items_center()
                    .justify_center()
                    .child(hint(tokens, t(language, "browser.creating"))),
            );
        } else {
            viewport = viewport.child(super::landing_view::landing(
                state,
                tokens,
                prefix,
                landing_host,
                None,
            ));
        }
    } else if new_tab {
        viewport = viewport.child(super::landing_view::landing(
            state,
            tokens,
            prefix,
            landing_host,
            tab_id.clone(),
        ));
    } else if tab_loading || pending_for_tab {
        viewport = viewport.child(
            col()
                .key(format!("{prefix}-loading"))
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .items_center()
                .justify_center()
                .gap(6.0)
                .padding(16.0)
                .child(txt(
                    t(language, "browser.loading"),
                    tokens.text_secondary,
                    12.0,
                    400.0,
                )),
        );
    } else {
        viewport = viewport.child(
            col()
                .key(format!("{prefix}-waiting"))
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .items_center()
                .justify_center()
                .gap(6.0)
                .padding(16.0)
                .child(hint(tokens, t(language, "browser.waiting"))),
        );
    }
    if let Some(message) = state.browser.frame_error.clone() {
        viewport = viewport.child(
            row()
                .key(format!("{prefix}-frame-error"))
                .absolute(8.0, 36.0)
                .padding(6.0)
                .radius(4.0)
                .fill(tokens.danger_soft)
                .border(1.0, tokens.danger)
                .child(txt(message, tokens.danger, 11.0, 400.0)),
        );
    }
    root = root.child(track_layout(viewport, prefix));
    root
}
