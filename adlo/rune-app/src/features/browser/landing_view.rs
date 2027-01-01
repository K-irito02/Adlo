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

fn mini_icon_button(
    tokens: AdloTokens,
    key: String,
    glyph: &'static Icon,
    label: String,
    enabled: bool,
    action: Action,
) -> El {
    let mut button = row()
        .key(key)
        .role("button")
        .label(label.clone())
        .help(label)
        .focusable(enabled)
        .disabled(!enabled)
        .size(20.0, 20.0)
        .items_center()
        .justify_center()
        .radius(3.0)
        .hover_fill(tokens.hover)
        .press_fill(tokens.pressed)
        .layer_opacity(if enabled { 1.0 } else { 0.35 })
        .child(icon(glyph, 11.0).color(tokens.text_secondary));
    if enabled {
        button = button.on_press(move |s: &mut AppState| dispatch(s, action.clone()));
    }
    button
}

fn background_layer(state: &AppState, prefix: &str, host: &str) -> Option<El> {
    let config = &state.browser.landing.background;
    if config.mode != BrowserBackgroundMode::Image {
        return None;
    }
    let path = config.asset_path.as_deref()?;
    if state.browser.background_loaded_path.as_deref() != Some(path) {
        return None;
    }
    let pixels = state.browser.background_pixels.as_ref()?;
    let adjust = background_adjust(config);
    let layout = state.browser.layout(host).map(|layout| layout.rect);
    let width = layout.map(|rect| rect[2]).unwrap_or(380.0).max(1.0);
    let height = layout.map(|rect| rect[3]).unwrap_or(480.0).max(1.0);
    let image = if config.fit == BrowserBackgroundFit::Repeat {
        let (pixel_w, pixel_h) = pixels.size();
        let tile_w = (width * 0.33 * adjust.scale).max(16.0);
        let ratio = if pixel_w == 0 {
            1.0
        } else {
            pixel_h as f32 / pixel_w as f32
        };
        let tile_h = (tile_w * ratio).max(16.0);
        let offset_x = adjust.offset_x / 100.0 * width;
        let offset_y = adjust.offset_y / 100.0 * height;
        el().key(format!("{prefix}-bg-image"))
            .w_full()
            .h_full()
            .pixels_wrap(
                pixels,
                [offset_x, offset_y, tile_w, tile_h],
                rune::PixelsWrap::Repeat,
            )
    } else {
        let fit = if config.fit == BrowserBackgroundFit::Contain {
            SurfaceFit::Fit
        } else {
            SurfaceFit::Fill
        };
        el().key(format!("{prefix}-bg-image"))
            .absolute_frac(adjust.offset_x / 100.0, adjust.offset_y / 100.0)
            .w_full()
            .h_full()
            .scale(adjust.scale)
            .pixels_fit(pixels, fit)
    };
    Some(
        el().key(format!("{prefix}-bg"))
            .absolute(0.0, 0.0)
            .w_full()
            .h_full()
            .clip_rounded(0.0)
            .layer_opacity(0.72)
            .child(image),
    )
}

fn shortcut_card(
    state: &AppState,
    tokens: AdloTokens,
    prefix: &str,
    tab_id: Option<String>,
    index: usize,
    count: usize,
    shortcut: &BrowserShortcut,
) -> El {
    let language = state.language;
    let open_id = shortcut.id.clone();
    let open_tab = tab_id;
    let letter = shortcut
        .name
        .trim()
        .chars()
        .next()
        .map(|ch| ch.to_uppercase().to_string())
        .unwrap_or_else(|| "?".to_string());
    let main = row()
        .key(format!("{prefix}-shortcut-{index}"))
        .role("button")
        .label(shortcut.name.clone())
        .help(shortcut.url.clone())
        .focusable(true)
        .w_full()
        .gap(6.0)
        .items_center()
        .padding(4.0)
        .radius(6.0)
        .hover_fill(tokens.hover)
        .press_fill(tokens.pressed)
        .child(
            row()
                .size(34.0, 34.0)
                .items_center()
                .justify_center()
                .radius(8.0)
                .fill(tokens.surface_raised)
                .border(1.0, tokens.border)
                .child(txt(letter, tokens.text, 15.0, 600.0)),
        )
        .child(
            txt(shortcut.name.clone(), tokens.text, 11.0, 500.0)
                .grow(1.0)
                .min_w(0.0)
                .truncate(),
        )
        .on_press(move |s: &mut AppState| {
            dispatch(
                s,
                Action::BrowserOpenShortcut {
                    id: open_id.clone(),
                    center: false,
                    tab_id: open_tab.clone(),
                },
            );
        });
    let actions = row()
        .gap(2.0)
        .items_center()
        .justify_center()
        .child(mini_icon_button(
            tokens,
            format!("{prefix}-shortcut-open-center-{index}"),
            &icons::ARROW_UP_LEFT,
            t(language, "browser.shortcutOpenCenter").to_string(),
            true,
            Action::BrowserOpenShortcut {
                id: shortcut.id.clone(),
                center: true,
                tab_id: None,
            },
        ))
        .child(mini_icon_button(
            tokens,
            format!("{prefix}-shortcut-edit-{index}"),
            &icons::EDIT,
            t(language, "browser.shortcutEdit").to_string(),
            true,
            Action::BrowserShortcutDialogOpenEdit(shortcut.id.clone()),
        ))
        .child(mini_icon_button(
            tokens,
            format!("{prefix}-shortcut-up-{index}"),
            &icons::CHEVRON_UP,
            t(language, "browser.shortcutMoveUp").to_string(),
            index > 0,
            Action::BrowserShortcutMove {
                id: shortcut.id.clone(),
                offset: -1,
            },
        ))
        .child(mini_icon_button(
            tokens,
            format!("{prefix}-shortcut-down-{index}"),
            &icons::CHEVRON_DOWN,
            t(language, "browser.shortcutMoveDown").to_string(),
            index + 1 < count,
            Action::BrowserShortcutMove {
                id: shortcut.id.clone(),
                offset: 1,
            },
        ))
        .child(mini_icon_button(
            tokens,
            format!("{prefix}-shortcut-delete-{index}"),
            &icons::CLOSE,
            t(language, "browser.shortcutDelete").to_string(),
            true,
            Action::BrowserShortcutDelete(shortcut.id.clone()),
        ));
    col()
        .key(format!("{prefix}-shortcut-card-{index}"))
        .w(150.0)
        .gap(2.0)
        .items_center()
        .child(main)
        .child(actions)
}

fn shortcut_section(
    state: &AppState,
    tokens: AdloTokens,
    prefix: &str,
    tab_id: Option<String>,
) -> El {
    let language = state.language;
    let shortcuts = state.browser.sorted_shortcuts();
    let mut section = col()
        .key(format!("{prefix}-shortcuts"))
        .w_full()
        .gap(8.0)
        .child(row().w_full().items_center().child(txt(
            t(language, "browser.shortcuts"),
            tokens.text_secondary,
            12.0,
            600.0,
        )));
    if shortcuts.is_empty() {
        section = section.child(
            txt(
                t(language, "browser.shortcutsEmpty"),
                tokens.text_muted,
                11.0,
                400.0,
            )
            .key(format!("{prefix}-shortcuts-empty"))
            .wrap(),
        );
    }
    let mut grid = row()
        .key(format!("{prefix}-shortcut-grid"))
        .w_full()
        .gap(8.0)
        .flex_wrap()
        .items_start();
    for (index, shortcut) in shortcuts.iter().enumerate() {
        grid = grid.child(shortcut_card(
            state,
            tokens,
            prefix,
            tab_id.clone(),
            index,
            shortcuts.len(),
            shortcut,
        ));
    }
    let add = col()
        .key(format!("{prefix}-shortcut-add"))
        .role("button")
        .label(t(language, "browser.addShortcut").to_string())
        .help(t(language, "browser.addShortcut").to_string())
        .focusable(true)
        .w(84.0)
        .h(78.0)
        .items_center()
        .justify_center()
        .gap(4.0)
        .radius(6.0)
        .border(1.0, tokens.border)
        .hover_fill(tokens.hover)
        .press_fill(tokens.pressed)
        .child(icon(&icons::PLUS, 16.0).color(tokens.text_secondary))
        .child(txt(
            t(language, "browser.addShortcut"),
            tokens.text_secondary,
            11.0,
            400.0,
        ))
        .on_press(|s: &mut AppState| dispatch(s, Action::BrowserShortcutDialogOpenAdd));
    grid = grid.child(add);
    section.child(grid)
}

fn port_card(
    state: &AppState,
    tokens: AdloTokens,
    prefix: &str,
    tab_id: Option<String>,
    port: &BrowserLocalPort,
) -> El {
    let language = state.language;
    let port_number = port.port;
    let address = format!("{}:{}", port.host, port.port);
    let open_tab = tab_id.clone();
    let mut main = row()
        .key(format!("{prefix}-port-{port_number}"))
        .role("button")
        .label(address.clone())
        .help(address.clone())
        .focusable(true)
        .w_full()
        .gap(8.0)
        .items_center()
        .padding(6.0)
        .radius(6.0)
        .fill(tokens.surface_raised)
        .border(1.0, tokens.border_subtle)
        .hover_fill(tokens.hover)
        .press_fill(tokens.pressed)
        .on_press(move |s: &mut AppState| {
            dispatch(
                s,
                Action::BrowserOpenLocalPort {
                    port: port_number,
                    center: false,
                    tab_id: open_tab.clone(),
                },
            );
        })
        .child(el().size(8.0, 8.0).radius(4.0).fill(if port.healthy {
            tokens.success
        } else {
            tokens.danger
        }))
        .child(
            txt(address.clone(), tokens.text, 12.0, 600.0)
                .min_w(80.0)
                .truncate(),
        );
    if let Some(label) = port.label.clone() {
        main = main.child(
            txt(label, tokens.text_secondary, 11.0, 400.0)
                .grow(1.0)
                .min_w(0.0)
                .truncate(),
        );
    } else {
        main = main.child(el().grow(1.0));
    }
    main = main.child(
        txt(
            t(
                language,
                if port.healthy {
                    "browser.portHealthy"
                } else {
                    "browser.portClosed"
                },
            ),
            if port.healthy {
                tokens.success
            } else {
                tokens.danger
            },
            10.5,
            500.0,
        )
        .key(format!("{prefix}-port-status-{port_number}")),
    );

    let mut body = col()
        .key(format!("{prefix}-port-card-{port_number}"))
        .w_full()
        .gap(4.0)
        .child(main);
    if let Some(details) = state.browser.port_details.get(&port_number) {
        body = body.child(
            txt(
                format!("{} · {}", details.protocol, details.local_address),
                tokens.text_muted,
                10.5,
                400.0,
            )
            .key(format!("{prefix}-port-endpoint-{port_number}"))
            .px(8.0)
            .truncate(),
        );
        if !details.processes.is_empty() {
            let processes = details
                .processes
                .iter()
                .map(|process| format!("{} (PID {})", process.name, process.pid))
                .collect::<Vec<_>>()
                .join(", ");
            body = body.child(
                txt(
                    format!("{}: {}", t(language, "browser.portProcess"), processes),
                    tokens.text_secondary,
                    10.5,
                    400.0,
                )
                .key(format!("{prefix}-port-process-{port_number}"))
                .px(8.0)
                .truncate(),
            );
        }
    }
    body = body.child(
        row()
            .w_full()
            .px(8.0)
            .pb(4.0)
            .gap(4.0)
            .items_center()
            .flex_wrap()
            .child(mini_icon_button(
                tokens,
                format!("{prefix}-port-open-{port_number}"),
                &icons::GLOBE,
                t(language, "browser.portOpenPreview").to_string(),
                true,
                Action::BrowserOpenLocalPort {
                    port: port_number,
                    center: false,
                    tab_id: tab_id.clone(),
                },
            ))
            .child(mini_icon_button(
                tokens,
                format!("{prefix}-port-open-center-{port_number}"),
                &icons::ARROW_UP_LEFT,
                t(language, "browser.portOpenCenter").to_string(),
                true,
                Action::BrowserOpenLocalPort {
                    port: port_number,
                    center: true,
                    tab_id: None,
                },
            ))
            .child(mini_icon_button(
                tokens,
                format!("{prefix}-port-copy-pid-{port_number}"),
                &icons::CLIPBOARD,
                t(language, "browser.portCopyPid").to_string(),
                true,
                Action::BrowserCopyPortPid(port_number),
            ))
            .child(mini_icon_button(
                tokens,
                format!("{prefix}-port-details-{port_number}"),
                &icons::EYE,
                t(language, "browser.portDetails").to_string(),
                true,
                Action::BrowserPortDetailsOpen(port_number),
            ))
            .child(mini_icon_button(
                tokens,
                format!("{prefix}-port-edit-{port_number}"),
                &icons::EDIT,
                t(language, "browser.portLabelAction").to_string(),
                true,
                Action::BrowserPortRenameOpen(port.id.clone()),
            ))
            .child(mini_icon_button(
                tokens,
                format!("{prefix}-port-remove-{port_number}"),
                &icons::TRASH,
                t(language, "browser.portDelete").to_string(),
                true,
                Action::BrowserPortRemove(port.id.clone()),
            )),
    );
    body
}

fn ports_section(state: &AppState, tokens: AdloTokens, prefix: &str, tab_id: Option<String>) -> El {
    let language = state.language;
    let ports = sorted_local_ports(&state.browser.landing);
    let mut section = col()
        .key(format!("{prefix}-ports"))
        .w_full()
        .gap(8.0)
        .child(
            row()
                .w_full()
                .gap(6.0)
                .items_center()
                .child(
                    txt(
                        t(language, "browser.localPorts"),
                        tokens.text_secondary,
                        12.0,
                        600.0,
                    )
                    .grow(1.0),
                )
                .child(mini_icon_button(
                    tokens,
                    format!("{prefix}-port-refresh"),
                    &icons::REFRESH,
                    t(language, "browser.refreshPorts").to_string(),
                    !state.browser.port_scanning,
                    Action::BrowserPortScan,
                )),
        );
    if state.browser.port_scanning {
        section = section.child(
            txt(
                t(language, "browser.portScanning"),
                tokens.text_secondary,
                11.0,
                400.0,
            )
            .key(format!("{prefix}-port-scanning")),
        );
    }
    if let Some(error) = &state.browser.port_scan_error {
        section = section.child(
            txt(error.clone(), tokens.danger, 11.0, 400.0)
                .key(format!("{prefix}-port-error"))
                .wrap(),
        );
    }
    let mut list = col().key(format!("{prefix}-port-list")).w_full().gap(6.0);
    if ports.is_empty() && !state.browser.port_scanning {
        list = list.child(
            txt(
                t(language, "browser.portEmpty"),
                tokens.text_muted,
                11.0,
                400.0,
            )
            .key(format!("{prefix}-ports-empty"))
            .wrap(),
        );
    }
    for port in &ports {
        list = list.child(port_card(state, tokens, prefix, tab_id.clone(), port));
    }
    let add = row()
        .key(format!("{prefix}-port-add"))
        .role("button")
        .label(t(language, "browser.addManualPort").to_string())
        .help(t(language, "browser.addManualPort").to_string())
        .focusable(true)
        .w_full()
        .h(28.0)
        .gap(6.0)
        .items_center()
        .justify_center()
        .radius(6.0)
        .border(1.0, tokens.border)
        .hover_fill(tokens.hover)
        .press_fill(tokens.pressed)
        .child(icon(&icons::PLUS, 12.0).color(tokens.text_secondary))
        .child(txt(
            t(language, "browser.addManualPort"),
            tokens.text_secondary,
            11.0,
            400.0,
        ))
        .on_press(|s: &mut AppState| dispatch(s, Action::BrowserManualPortDialogOpen));
    list = list.child(add);
    section.child(list)
}

/// New-tab landing page rendered inside a panel or center browser host.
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

fn modal_scrim(tokens: AdloTokens, width: f32, height: f32, key: &str, action: Action) -> El {
    el().key(key)
        .absolute(0.0, 0.0)
        .w(width)
        .h(height)
        .fill(tokens.text.alpha(0.22))
        .on_press(move |s: &mut AppState| dispatch(s, action.clone()))
}

fn modal_layer(width: f32, height: f32, key: &str, scrim: El, panel: El, panel_width: f32) -> El {
    let left = ((width - panel_width) / 2.0).max(8.0);
    let top = ((height - 360.0) / 2.0).max(24.0);
    el().key(key)
        .absolute(0.0, 0.0)
        .w(width)
        .h(height)
        .child(scrim)
        .child(panel.absolute(left, top).w(panel_width))
}

fn modal_header(title: String, tokens: AdloTokens, close_key: &str, close_action: Action) -> El {
    row()
        .w_full()
        .items_center()
        .gap(8.0)
        .child(txt(title, tokens.text, 13.0, 600.0).grow(1.0))
        .child(mini_icon_button(
            tokens,
            close_key.to_string(),
            &icons::CLOSE,
            "Close".to_string(),
            true,
            close_action,
        ))
}

fn dialog_input(
    value: &rune::TextEdit,
    key: &str,
    label: &str,
    placeholder: &str,
    tokens: AdloTokens,
) -> El {
    text_input(value, TextStyle::new(12.0, 400.0))
        .key(key)
        .label(label.to_string())
        .w_full()
        .h(28.0)
        .min_h(28.0)
        .padding(6.0)
        .radius(4.0)
        .fill(tokens.input_bg)
        .border(1.0, tokens.border)
        .color(tokens.text)
        .placeholder(placeholder.to_string(), tokens.text_muted)
}

fn overlay_root(width: f32, height: f32, children: El) -> El {
    el().key("browser-landing-overlay")
        .absolute(0.0, 0.0)
        .w(width)
        .h(height)
        .child(children)
}

fn shortcut_overlay(state: &AppState, tokens: AdloTokens, width: f32, height: f32) -> El {
    let language = state.language;
    let dialog = &state.browser.shortcut_dialog;
    let editing = dialog.is_editing();
    let title = t(
        language,
        if editing {
            "browser.editShortcutTitle"
        } else {
            "browser.addShortcutTitle"
        },
    )
    .to_string();
    let mut panel = col()
        .key("browser-shortcut-dialog")
        .role("dialog")
        .label(title.clone())
        .padding(16.0)
        .gap(10.0)
        .radius(8.0)
        .fill(tokens.surface)
        .border(1.0, tokens.border)
        .shadow(10.0, 24.0, rune::Color::BLACK.alpha(0.35))
        .on_mount(|_s: &mut AppState, tx: &mut rune::Tx| {
            tx.focus("browser-shortcut-name", true);
        })
        .child(modal_header(
            title,
            tokens,
            "browser-shortcut-dialog-close",
            Action::BrowserShortcutDialogClose,
        ))
        .child(txt(
            t(language, "browser.shortcutName"),
            tokens.text_secondary,
            11.0,
            500.0,
        ))
        .child(
            dialog_input(
                &dialog.name,
                "browser-shortcut-name",
                t(language, "browser.shortcutName"),
                t(language, "browser.shortcutName"),
                tokens,
            )
            .on_edit(|s: &mut AppState| &mut s.browser.shortcut_dialog.name),
        )
        .child(txt(
            t(language, "browser.shortcutUrl"),
            tokens.text_secondary,
            11.0,
            500.0,
        ))
        .child(
            dialog_input(
                &dialog.url,
                "browser-shortcut-url",
                t(language, "browser.shortcutUrl"),
                "https://example.com",
                tokens,
            )
            .on_edit(|s: &mut AppState| &mut s.browser.shortcut_dialog.url)
            .on_submit(|s: &mut AppState, _tx: &mut rune::Tx| {
                dispatch(s, Action::BrowserShortcutDialogSubmit);
            }),
        );
    if let Some(error) = &dialog.error {
        panel = panel.child(
            txt(error.clone(), tokens.danger, 11.0, 400.0)
                .key("browser-shortcut-dialog-error")
                .wrap(),
        );
    }
    panel = panel.child(
        row()
            .w_full()
            .gap(8.0)
            .justify_end()
            .child(button_sm::<AppState>(
                tokens,
                "browser-shortcut-dialog-cancel",
                t(language, "browser.cancel"),
                false,
                true,
                |s: &mut AppState| dispatch(s, Action::BrowserShortcutDialogClose),
            ))
            .child(button_sm::<AppState>(
                tokens,
                "browser-shortcut-dialog-submit",
                t(
                    language,
                    if editing {
                        "browser.save"
                    } else {
                        "browser.addShortcut"
                    },
                ),
                true,
                true,
                |s: &mut AppState| dispatch(s, Action::BrowserShortcutDialogSubmit),
            )),
    );
    modal_layer(
        width,
        height,
        "browser-shortcut-overlay",
        modal_scrim(
            tokens,
            width,
            height,
            "browser-shortcut-scrim",
            Action::BrowserShortcutDialogClose,
        ),
        panel,
        400.0,
    )
}

fn manual_port_overlay(state: &AppState, tokens: AdloTokens, width: f32, height: f32) -> El {
    let language = state.language;
    let dialog = &state.browser.manual_port_dialog;
    let mut panel = col()
        .key("browser-port-add-dialog")
        .role("dialog")
        .label(t(language, "browser.addPortTitle").to_string())
        .padding(16.0)
        .gap(10.0)
        .radius(8.0)
        .fill(tokens.surface)
        .border(1.0, tokens.border)
        .shadow(10.0, 24.0, rune::Color::BLACK.alpha(0.35))
        .on_mount(|_s: &mut AppState, tx: &mut rune::Tx| {
            tx.focus("browser-port-input", true);
        })
        .child(modal_header(
            t(language, "browser.addPortTitle").to_string(),
            tokens,
            "browser-port-add-dialog-close",
            Action::BrowserManualPortDialogClose,
        ))
        .child(txt(
            t(language, "browser.addPortName"),
            tokens.text_secondary,
            11.0,
            500.0,
        ))
        .child(
            dialog_input(
                &dialog.label,
                "browser-port-label",
                t(language, "browser.addPortName"),
                t(language, "browser.addPortName"),
                tokens,
            )
            .on_edit(|s: &mut AppState| &mut s.browser.manual_port_dialog.label),
        )
        .child(txt(
            t(language, "browser.addPortLabel"),
            tokens.text_secondary,
            11.0,
            500.0,
        ))
        .child(
            dialog_input(
                &dialog.port,
                "browser-port-input",
                t(language, "browser.addPortLabel"),
                "3000",
                tokens,
            )
            .on_edit(|s: &mut AppState| &mut s.browser.manual_port_dialog.port)
            .on_submit(|s: &mut AppState, _tx: &mut rune::Tx| {
                dispatch(s, Action::BrowserManualPortDialogSubmit);
            }),
        );
    if let Some(error) = &dialog.error {
        panel = panel.child(
            txt(error.clone(), tokens.danger, 11.0, 400.0)
                .key("browser-port-add-error")
                .wrap(),
        );
    }
    panel = panel.child(
        row()
            .w_full()
            .gap(8.0)
            .justify_end()
            .child(button_sm::<AppState>(
                tokens,
                "browser-port-add-cancel",
                t(language, "browser.cancel"),
                false,
                true,
                |s: &mut AppState| dispatch(s, Action::BrowserManualPortDialogClose),
            ))
            .child(button_sm::<AppState>(
                tokens,
                "browser-port-add-submit",
                t(language, "browser.addShortcut"),
                true,
                true,
                |s: &mut AppState| dispatch(s, Action::BrowserManualPortDialogSubmit),
            )),
    );
    modal_layer(
        width,
        height,
        "browser-port-add-overlay",
        modal_scrim(
            tokens,
            width,
            height,
            "browser-port-add-scrim",
            Action::BrowserManualPortDialogClose,
        ),
        panel,
        380.0,
    )
}

fn port_rename_overlay(
    state: &AppState,
    tokens: AdloTokens,
    width: f32,
    height: f32,
) -> Option<El> {
    let rename = state.browser.port_rename.as_ref()?;
    let language = state.language;
    let title = format!(
        "{} · {}",
        t(language, "browser.portRenameTitle"),
        rename.port
    );
    let panel = col()
        .key("browser-port-rename-dialog")
        .role("dialog")
        .label(title.clone())
        .padding(16.0)
        .gap(10.0)
        .radius(8.0)
        .fill(tokens.surface)
        .border(1.0, tokens.border)
        .shadow(10.0, 24.0, rune::Color::BLACK.alpha(0.35))
        .on_mount(|_s: &mut AppState, tx: &mut rune::Tx| {
            tx.focus("browser-port-rename-input", true);
        })
        .child(modal_header(
            title,
            tokens,
            "browser-port-rename-close",
            Action::BrowserPortRenameClose,
        ))
        .child(
            dialog_input(
                &rename.label,
                "browser-port-rename-input",
                t(language, "browser.portRenameInput"),
                t(language, "browser.portRenameInput"),
                tokens,
            )
            .on_edit(|s: &mut AppState| {
                &mut s
                    .browser
                    .port_rename
                    .as_mut()
                    .expect("port rename dialog open")
                    .label
            })
            .on_submit(|s: &mut AppState, _tx: &mut rune::Tx| {
                dispatch(s, Action::BrowserPortRenameSubmit);
            }),
        )
        .child(
            row()
                .w_full()
                .gap(8.0)
                .justify_end()
                .child(button_sm::<AppState>(
                    tokens,
                    "browser-port-rename-cancel",
                    t(language, "browser.cancel"),
                    false,
                    true,
                    |s: &mut AppState| dispatch(s, Action::BrowserPortRenameClose),
                ))
                .child(button_sm::<AppState>(
                    tokens,
                    "browser-port-rename-submit",
                    t(language, "browser.save"),
                    true,
                    true,
                    |s: &mut AppState| dispatch(s, Action::BrowserPortRenameSubmit),
                )),
        );
    Some(modal_layer(
        width,
        height,
        "browser-port-rename-overlay",
        modal_scrim(
            tokens,
            width,
            height,
            "browser-port-rename-scrim",
            Action::BrowserPortRenameClose,
        ),
        panel,
        360.0,
    ))
}

fn port_config_overlay(state: &AppState, tokens: AdloTokens, width: f32, height: f32) -> El {
    let language = state.language;
    let dialog = &state.browser.port_config_dialog;
    let mut list = col()
        .key("browser-port-config-list")
        .w_full()
        .gap(4.0)
        .max_h(220.0)
        .scroll(ScrollSpec {
            stick_bottom: false,
        });
    for port in &dialog.draft {
        list = list.child(
            row()
                .key(format!("browser-port-config-item-{port}"))
                .w_full()
                .gap(6.0)
                .items_center()
                .padding(4.0)
                .radius(4.0)
                .fill(tokens.surface_raised)
                .child(txt(port.to_string(), tokens.text, 12.0, 500.0).grow(1.0))
                .child(mini_icon_button(
                    tokens,
                    format!("browser-port-config-remove-{port}"),
                    &icons::CLOSE,
                    t(language, "browser.portSettingsRemove").to_string(),
                    true,
                    Action::BrowserPortConfigRemove(*port),
                )),
        );
    }
    let mut panel = col()
        .key("browser-port-config-dialog")
        .role("dialog")
        .label(t(language, "browser.portSettings").to_string())
        .padding(16.0)
        .gap(10.0)
        .radius(8.0)
        .fill(tokens.surface)
        .border(1.0, tokens.border)
        .shadow(10.0, 24.0, rune::Color::BLACK.alpha(0.35))
        .child(modal_header(
            t(language, "browser.portSettings").to_string(),
            tokens,
            "browser-port-config-close",
            Action::BrowserPortConfigClose,
        ))
        .child(
            txt(
                t(language, "browser.portSettingsDesc"),
                tokens.text_secondary,
                11.0,
                400.0,
            )
            .wrap(),
        )
        .child(
            row()
                .w_full()
                .gap(6.0)
                .items_center()
                .child(
                    dialog_input(
                        &dialog.input,
                        "browser-port-config-input",
                        t(language, "browser.portSettingsPlaceholder"),
                        t(language, "browser.portSettingsPlaceholder"),
                        tokens,
                    )
                    .grow(1.0)
                    .on_edit(|s: &mut AppState| &mut s.browser.port_config_dialog.input)
                    .on_submit(|s: &mut AppState, _tx: &mut rune::Tx| {
                        dispatch(s, Action::BrowserPortConfigAdd);
                    }),
                )
                .child(button_sm::<AppState>(
                    tokens,
                    "browser-port-config-add",
                    t(language, "browser.portSettingsAdd"),
                    true,
                    true,
                    |s: &mut AppState| dispatch(s, Action::BrowserPortConfigAdd),
                )),
        );
    if let Some(error) = &dialog.error {
        panel = panel.child(
            txt(error.clone(), tokens.danger, 11.0, 400.0)
                .key("browser-port-config-error")
                .wrap(),
        );
    }
    panel = panel.child(list).child(
        row()
            .w_full()
            .gap(8.0)
            .justify_end()
            .child(button_sm::<AppState>(
                tokens,
                "browser-port-config-reset",
                t(language, "browser.portSettingsReset"),
                false,
                true,
                |s: &mut AppState| dispatch(s, Action::BrowserPortConfigReset),
            ))
            .child(button_sm::<AppState>(
                tokens,
                "browser-port-config-cancel",
                t(language, "browser.cancel"),
                false,
                true,
                |s: &mut AppState| dispatch(s, Action::BrowserPortConfigClose),
            ))
            .child(button_sm::<AppState>(
                tokens,
                "browser-port-config-apply",
                t(language, "browser.portSettingsApply"),
                true,
                true,
                |s: &mut AppState| dispatch(s, Action::BrowserPortConfigApply),
            )),
    );
    modal_layer(
        width,
        height,
        "browser-port-config-overlay",
        modal_scrim(
            tokens,
            width,
            height,
            "browser-port-config-scrim",
            Action::BrowserPortConfigClose,
        ),
        panel,
        420.0,
    )
}

fn port_details_overlay(
    state: &AppState,
    tokens: AdloTokens,
    width: f32,
    height: f32,
) -> Option<El> {
    let port = state.browser.port_details_open?;
    let language = state.language;
    let title = format!("{} · {port}", t(language, "browser.portDetailsTitle"));
    let mut panel = col()
        .key("browser-port-details-dialog")
        .role("dialog")
        .label(title.clone())
        .padding(16.0)
        .gap(8.0)
        .radius(8.0)
        .fill(tokens.surface)
        .border(1.0, tokens.border)
        .shadow(10.0, 24.0, rune::Color::BLACK.alpha(0.35))
        .child(modal_header(
            title,
            tokens,
            "browser-port-details-close",
            Action::BrowserPortDetailsClose,
        ));
    let details = state.browser.port_details.get(&port);
    let error = state.browser.port_details_errors.get(&port);
    if let Some(details) = details {
        let status_label = t(
            language,
            if details.is_open {
                "browser.portDetailsStatusOpen"
            } else {
                "browser.portDetailsStatusClosed"
            },
        );
        panel = panel
            .child(
                row()
                    .w_full()
                    .gap(8.0)
                    .child(txt(
                        t(language, "browser.portDetailsPort"),
                        tokens.text_secondary,
                        11.0,
                        400.0,
                    ))
                    .child(
                        txt(details.port.to_string(), tokens.text, 11.0, 500.0)
                            .key("browser-port-details-port"),
                    ),
            )
            .child(
                row()
                    .w_full()
                    .gap(8.0)
                    .child(txt(
                        t(language, "browser.portDetailsStatus"),
                        tokens.text_secondary,
                        11.0,
                        400.0,
                    ))
                    .child(
                        txt(
                            status_label,
                            if details.is_open {
                                tokens.success
                            } else {
                                tokens.danger
                            },
                            11.0,
                            500.0,
                        )
                        .key("browser-port-details-status"),
                    ),
            )
            .child(
                row()
                    .w_full()
                    .gap(8.0)
                    .child(txt(
                        t(language, "browser.portDetailsProtocol"),
                        tokens.text_secondary,
                        11.0,
                        400.0,
                    ))
                    .child(
                        txt(details.protocol.clone(), tokens.text, 11.0, 500.0)
                            .key("browser-port-details-protocol"),
                    ),
            )
            .child(
                row()
                    .w_full()
                    .gap(8.0)
                    .child(txt(
                        t(language, "browser.portDetailsLocalAddress"),
                        tokens.text_secondary,
                        11.0,
                        400.0,
                    ))
                    .child(
                        txt(details.local_address.clone(), tokens.text, 11.0, 500.0)
                            .key("browser-port-details-local-address"),
                    ),
            )
            .child(
                col()
                    .w_full()
                    .gap(4.0)
                    .child(txt(
                        t(language, "browser.portDetailsProcesses"),
                        tokens.text_secondary,
                        11.0,
                        400.0,
                    ))
                    .child(if details.processes.is_empty() {
                        txt(
                            t(
                                language,
                                if details.process_error.is_some() {
                                    "browser.portDetailsPermissionError"
                                } else {
                                    "browser.portDetailsNoProcess"
                                },
                            ),
                            tokens.text_muted,
                            11.0,
                            400.0,
                        )
                        .key("browser-port-details-processes")
                        .wrap()
                    } else {
                        let mut processes = col().key("browser-port-details-processes").gap(3.0);
                        for process in &details.processes {
                            processes = processes.child(
                                txt(
                                    format!("{}  PID: {}", process.name, process.pid),
                                    tokens.text,
                                    11.0,
                                    400.0,
                                )
                                .key(format!("browser-port-details-process-{}", process.pid)),
                            );
                        }
                        processes
                    }),
            );
    } else if let Some(error) = error {
        panel = panel.child(
            txt(error.clone(), tokens.danger, 11.0, 400.0)
                .key("browser-port-details-error")
                .wrap(),
        );
    } else {
        panel = panel.child(
            txt(
                t(language, "browser.portDetailsLoading"),
                tokens.text_secondary,
                11.0,
                400.0,
            )
            .key("browser-port-details-loading"),
        );
    }
    panel = panel.child(row().w_full().justify_end().child(button_sm::<AppState>(
        tokens,
        "browser-port-details-done",
        t(language, "browser.closeTab"),
        false,
        true,
        |s: &mut AppState| dispatch(s, Action::BrowserPortDetailsClose),
    )));
    Some(modal_layer(
        width,
        height,
        "browser-port-details-overlay",
        modal_scrim(
            tokens,
            width,
            height,
            "browser-port-details-scrim",
            Action::BrowserPortDetailsClose,
        ),
        panel,
        400.0,
    ))
}

fn open_background_picker(state: &mut AppState, tx: &mut rune::Tx) {
    let title = t(state.language, "browser.bgPickTitle").to_string();
    let filter = t(state.language, "browser.bgPickFilter").to_string();
    let language = state.language;
    tx.open_file(
        FileDialogOptions {
            title,
            ..Default::default()
        }
        .filter(filter, &["png", "jpg", "jpeg", "gif", "webp", "bmp"]),
        move |state: &mut AppState, result: rune::FileDialogResult, _tx: &mut rune::Tx| match result
        {
            Ok(Some(path)) => dispatch(
                state,
                Action::BrowserBackgroundPicked {
                    path: path.to_string_lossy().into_owned(),
                },
            ),
            Ok(None) => {}
            Err(error) => {
                let path = state
                    .browser
                    .landing
                    .background
                    .asset_path
                    .clone()
                    .unwrap_or_default();
                let generation = state.browser.background_generation;
                dispatch(
                    state,
                    Action::BrowserBackgroundFailed {
                        path,
                        generation,
                        message: format!("{}: {error}", t(language, "browser.bgPickFailed")),
                    },
                );
            }
        },
    );
}

fn fit_button(
    state: &AppState,
    tokens: AdloTokens,
    key: &str,
    fit: BrowserBackgroundFit,
    label: &str,
) -> El {
    let selected = state.browser.landing.background.fit == fit;
    let fill = if selected {
        tokens.accent_soft
    } else {
        tokens.surface
    };
    let border = if selected {
        tokens.accent
    } else {
        tokens.border
    };
    row()
        .key(key)
        .role("button")
        .label(label.to_string())
        .focusable(true)
        .h(26.0)
        .px(8.0)
        .items_center()
        .justify_center()
        .radius(4.0)
        .fill(fill)
        .border(1.0, border)
        .hover_fill(tokens.hover)
        .press_fill(tokens.pressed)
        .child(txt(
            label,
            if selected { tokens.accent } else { tokens.text },
            11.0,
            500.0,
        ))
        .on_press(move |s: &mut AppState| dispatch(s, Action::BrowserBackgroundSetFit(fit)))
}

fn background_overlay(state: &AppState, tokens: AdloTokens, width: f32, height: f32) -> El {
    let language = state.language;
    let config = &state.browser.landing.background;
    let adjust = background_adjust(config);
    let file_name = config
        .file_name
        .clone()
        .or_else(|| config.asset_path.clone())
        .unwrap_or_else(|| "—".to_string());
    let mut panel = col()
        .key("browser-bg-dialog")
        .role("dialog")
        .label(t(language, "browser.bgSettings").to_string())
        .padding(16.0)
        .gap(10.0)
        .radius(8.0)
        .fill(tokens.surface)
        .border(1.0, tokens.border)
        .shadow(10.0, 24.0, rune::Color::BLACK.alpha(0.35))
        .child(modal_header(
            t(language, "browser.bgSettings").to_string(),
            tokens,
            "browser-bg-close",
            Action::BrowserBackgroundDialogClose,
        ))
        .child(
            row()
                .w_full()
                .gap(8.0)
                .items_center()
                .flex_wrap()
                .child(
                    row()
                        .key("browser-bg-pick")
                        .role("button")
                        .label(t(language, "browser.bgPick").to_string())
                        .focusable(true)
                        .h(30.0)
                        .px(8.0)
                        .gap(4.0)
                        .items_center()
                        .justify_center()
                        .radius(4.0)
                        .fill(tokens.accent)
                        .hover_fill(tokens.accent_hover)
                        .press_fill(tokens.accent_hover)
                        .child(icon(&icons::FOLDER, 13.0).color(tokens.on_accent))
                        .child(txt(
                            t(language, "browser.bgPick"),
                            tokens.on_accent,
                            12.0,
                            500.0,
                        ))
                        .on_press(open_background_picker),
                )
                .child(button_sm::<AppState>(
                    tokens,
                    "browser-bg-clear",
                    t(language, "browser.bgClear"),
                    false,
                    true,
                    |s: &mut AppState| dispatch(s, Action::BrowserBackgroundClear),
                )),
        )
        .child(
            txt(
                format!("{}: {file_name}", t(language, "browser.bgFile")),
                tokens.text_secondary,
                11.0,
                400.0,
            )
            .key("browser-bg-file")
            .truncate(),
        );
    if config.mode == BrowserBackgroundMode::Video {
        panel = panel.child(
            txt(
                t(language, "browser.bgVideoUnsupported"),
                tokens.warning,
                11.0,
                400.0,
            )
            .key("browser-bg-video-unsupported")
            .wrap(),
        );
    }
    if state.browser.background_loading {
        panel = panel.child(
            txt(
                t(language, "browser.bgLoading"),
                tokens.text_secondary,
                11.0,
                400.0,
            )
            .key("browser-bg-loading"),
        );
    }
    if let Some(error) = &state.browser.background_error {
        panel = panel.child(
            txt(error.clone(), tokens.danger, 11.0, 400.0)
                .key("browser-bg-error")
                .wrap(),
        );
    }
    panel = panel
        .child(
            col()
                .w_full()
                .gap(4.0)
                .child(txt(
                    t(language, "browser.bgFit"),
                    tokens.text_secondary,
                    11.0,
                    500.0,
                ))
                .child(row().key("browser-bg-fit").w_full().gap(4.0).children([
                    fit_button(
                        state,
                        tokens,
                        "browser-bg-fit-cover",
                        BrowserBackgroundFit::Cover,
                        t(language, "browser.bgFitCover"),
                    ),
                    fit_button(
                        state,
                        tokens,
                        "browser-bg-fit-contain",
                        BrowserBackgroundFit::Contain,
                        t(language, "browser.bgFitContain"),
                    ),
                    fit_button(
                        state,
                        tokens,
                        "browser-bg-fit-repeat",
                        BrowserBackgroundFit::Repeat,
                        t(language, "browser.bgFitRepeat"),
                    ),
                ])),
        )
        .child(
            row()
                .w_full()
                .gap(6.0)
                .items_center()
                .flex_wrap()
                .child(
                    txt(
                        format!(
                            "{}: {:.0}%",
                            t(language, "browser.bgFit"),
                            adjust.scale * 100.0
                        ),
                        tokens.text_secondary,
                        11.0,
                        500.0,
                    )
                    .key("browser-bg-scale-value"),
                )
                .child(button_sm::<AppState>(
                    tokens,
                    "browser-bg-scale-down",
                    t(language, "browser.bgScaleDown"),
                    false,
                    true,
                    |s: &mut AppState| {
                        dispatch(s, Action::BrowserBackgroundScale { delta: -SCALE_STEP })
                    },
                ))
                .child(button_sm::<AppState>(
                    tokens,
                    "browser-bg-scale-up",
                    t(language, "browser.bgScaleUp"),
                    false,
                    true,
                    |s: &mut AppState| {
                        dispatch(s, Action::BrowserBackgroundScale { delta: SCALE_STEP })
                    },
                ))
                .child(button_sm::<AppState>(
                    tokens,
                    "browser-bg-adjust-reset",
                    t(language, "browser.bgAdjustReset"),
                    false,
                    true,
                    |s: &mut AppState| dispatch(s, Action::BrowserBackgroundResetAdjust),
                )),
        )
        .child(
            row()
                .w_full()
                .gap(6.0)
                .items_center()
                .flex_wrap()
                .child(button_sm::<AppState>(
                    tokens,
                    "browser-bg-offset-left",
                    t(language, "browser.bgOffsetLeft"),
                    false,
                    true,
                    |s: &mut AppState| {
                        dispatch(
                            s,
                            Action::BrowserBackgroundOffset {
                                dx: -OFFSET_STEP,
                                dy: 0.0,
                            },
                        )
                    },
                ))
                .child(button_sm::<AppState>(
                    tokens,
                    "browser-bg-offset-right",
                    t(language, "browser.bgOffsetRight"),
                    false,
                    true,
                    |s: &mut AppState| {
                        dispatch(
                            s,
                            Action::BrowserBackgroundOffset {
                                dx: OFFSET_STEP,
                                dy: 0.0,
                            },
                        )
                    },
                ))
                .child(button_sm::<AppState>(
                    tokens,
                    "browser-bg-offset-up",
                    t(language, "browser.bgOffsetUp"),
                    false,
                    true,
                    |s: &mut AppState| {
                        dispatch(
                            s,
                            Action::BrowserBackgroundOffset {
                                dx: 0.0,
                                dy: -OFFSET_STEP,
                            },
                        )
                    },
                ))
                .child(button_sm::<AppState>(
                    tokens,
                    "browser-bg-offset-down",
                    t(language, "browser.bgOffsetDown"),
                    false,
                    true,
                    |s: &mut AppState| {
                        dispatch(
                            s,
                            Action::BrowserBackgroundOffset {
                                dx: 0.0,
                                dy: OFFSET_STEP,
                            },
                        )
                    },
                )),
        );
    modal_layer(
        width,
        height,
        "browser-bg-overlay",
        modal_scrim(
            tokens,
            width,
            height,
            "browser-bg-scrim",
            Action::BrowserBackgroundDialogClose,
        ),
        panel,
        440.0,
    )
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
