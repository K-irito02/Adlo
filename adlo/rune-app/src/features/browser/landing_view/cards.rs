use super::*;

pub(super) fn mini_icon_button(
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

pub(super) fn background_layer(state: &AppState, prefix: &str, host: &str) -> Option<El> {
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

pub(super) fn shortcut_card(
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

pub(super) fn shortcut_section(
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

pub(super) fn port_card(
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

pub(super) fn ports_section(
    state: &AppState,
    tokens: AdloTokens,
    prefix: &str,
    tab_id: Option<String>,
) -> El {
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
