use super::*;

pub(super) fn modal_scrim(
    tokens: AdloTokens,
    width: f32,
    height: f32,
    key: &str,
    action: Action,
) -> El {
    el().key(key)
        .absolute(0.0, 0.0)
        .w(width)
        .h(height)
        .fill(tokens.text.alpha(0.22))
        .on_press(move |s: &mut AppState| dispatch(s, action.clone()))
}

pub(super) fn modal_layer(
    width: f32,
    height: f32,
    key: &str,
    scrim: El,
    panel: El,
    panel_width: f32,
) -> El {
    let left = ((width - panel_width) / 2.0).max(8.0);
    let top = ((height - 360.0) / 2.0).max(24.0);
    el().key(key)
        .absolute(0.0, 0.0)
        .w(width)
        .h(height)
        .child(scrim)
        .child(panel.absolute(left, top).w(panel_width))
}

pub(super) fn modal_header(
    title: String,
    tokens: AdloTokens,
    close_key: &str,
    close_action: Action,
) -> El {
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

pub(super) fn dialog_input(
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

pub(super) fn overlay_root(width: f32, height: f32, children: El) -> El {
    el().key("browser-landing-overlay")
        .absolute(0.0, 0.0)
        .w(width)
        .h(height)
        .child(children)
}

pub(super) fn shortcut_overlay(
    state: &AppState,
    tokens: AdloTokens,
    width: f32,
    height: f32,
) -> El {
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

pub(super) fn manual_port_overlay(
    state: &AppState,
    tokens: AdloTokens,
    width: f32,
    height: f32,
) -> El {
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

pub(super) fn port_rename_overlay(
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

pub(super) fn port_config_overlay(
    state: &AppState,
    tokens: AdloTokens,
    width: f32,
    height: f32,
) -> El {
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

pub(super) fn open_background_picker(state: &mut AppState, tx: &mut rune::Tx) {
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

pub(super) fn fit_button(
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
