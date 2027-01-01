use super::*;

pub(super) fn reset_block_button(
    tokens: AdloTokens,
    key: &str,
    enabled: bool,
    row: SettingsRow,
) -> El {
    button_sm::<AppState>(tokens, key, "↺", false, enabled, move |s| {
        dispatch(s, Action::SettingsResetRow(row))
    })
}

#[allow(clippy::too_many_arguments)]
pub(super) fn toggle_row(
    tokens: AdloTokens,
    key: &str,
    label: String,
    desc: Option<String>,
    on: bool,
    on_label: &str,
    off_label: &str,
    handler: impl Fn(&mut AppState) + 'static,
) -> El {
    let mut row_el = row()
        .key(key)
        .role("switch")
        .label(label.clone())
        .checked(on)
        .focusable(true)
        .w_full()
        .gap(8.0)
        .items_center()
        .padding(6.0)
        .radius(3.0)
        .fill(tokens.surface)
        .border(1.0, tokens.border_subtle)
        .hover_fill(tokens.hover)
        .press_fill(tokens.pressed)
        .on_press(handler);
    let mut label_col =
        col()
            .grow(1.0)
            .min_w(0.0)
            .gap(1.0)
            .child(txt(label, tokens.text, 12.0, 500.0));
    if let Some(desc) = desc {
        label_col = label_col.child(hint(tokens, desc));
    }
    row_el = row_el.child(label_col).child(badge(
        tokens,
        format!("{key}-state"),
        if on { on_label } else { off_label },
        if on { Tone::Accent } else { Tone::Neutral },
    ));
    row_el
}

#[allow(clippy::too_many_arguments)]
pub(super) fn locked_toggle_row(
    tokens: AdloTokens,
    key: &str,
    label: String,
    desc: String,
    on_label: &str,
    off_label: &str,
    unavailable_label: String,
) -> El {
    row()
        .key(key)
        .role("switch")
        .label(label.clone())
        .checked(false)
        .disabled(true)
        .focusable(false)
        .w_full()
        .gap(8.0)
        .items_center()
        .padding(6.0)
        .radius(3.0)
        .fill(tokens.surface)
        .border(1.0, tokens.border_subtle)
        .layer_opacity(0.55)
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(1.0)
                .child(txt(label, tokens.text, 12.0, 500.0))
                .child(hint(tokens, desc)),
        )
        .child(badge(
            tokens,
            format!("{key}-state"),
            unavailable_label,
            Tone::Neutral,
        ))
        .help(format!("{on_label} / {off_label}"))
}

pub(super) fn anchor_wrap(anchor: &str, body: El) -> El {
    col().key(anchor).w_full().child(body)
}

pub(super) fn browser_default_block(
    state: &AppState,
    tokens: AdloTokens,
    language: Language,
) -> El {
    let prefs = &state.preferences;
    let ui = &state.browser_settings;
    let mut block = card(tokens, "settings-browser-default")
        .child(
            row()
                .w_full()
                .items_center()
                .gap(6.0)
                .child(section_title(tokens, t(language, "browserDefaultBrowserTitle")).grow(1.0))
                .child(button_sm::<AppState>(
                    tokens,
                    "settings-browser-default-refresh",
                    t(language, "browserDefaultBrowserRefresh"),
                    false,
                    !ui.default_loading,
                    |s| dispatch(s, Action::BrowserDefaultStatusRefresh),
                )),
        )
        .child(hint(tokens, t(language, "browserDefaultBrowserToggleDesc")));

    match &ui.default_status {
        Some(status) => {
            let (summary_key, tone) = default_browser_summary(status);
            block = block.child(
                row()
                    .w_full()
                    .gap(4.0)
                    .items_center()
                    .child(
                        badge(
                            tokens,
                            "settings-browser-default-overall",
                            t(language, summary_key),
                            tone,
                        )
                        .key("settings-browser-default-overall"),
                    )
                    .child(
                        badge(
                            tokens,
                            "settings-browser-default-http",
                            format!(
                                "{} {}",
                                t(language, "browserDefaultHttp"),
                                if status.http_default { "✓" } else { "✗" }
                            ),
                            if status.http_default {
                                Tone::Success
                            } else {
                                Tone::Neutral
                            },
                        )
                        .key("settings-browser-default-http"),
                    )
                    .child(
                        badge(
                            tokens,
                            "settings-browser-default-https",
                            format!(
                                "{} {}",
                                t(language, "browserDefaultHttps"),
                                if status.https_default { "✓" } else { "✗" }
                            ),
                            if status.https_default {
                                Tone::Success
                            } else {
                                Tone::Neutral
                            },
                        )
                        .key("settings-browser-default-https"),
                    )
                    .child(
                        badge(
                            tokens,
                            "settings-browser-default-html",
                            format!(
                                "{} {}",
                                t(language, "browserDefaultHtml"),
                                if status.html_default { "✓" } else { "✗" }
                            ),
                            if status.html_default {
                                Tone::Success
                            } else {
                                Tone::Neutral
                            },
                        )
                        .key("settings-browser-default-html"),
                    ),
            );
            if !status.supported {
                block = block.child(
                    hint(tokens, t(language, "browserDefaultBrowserWindowsOnly"))
                        .key("settings-browser-default-unsupported"),
                );
            }
            let supported = status.supported;
            block = block.child(
                button_sm::<AppState>(
                    tokens,
                    "settings-browser-default-register",
                    if ui.default_busy {
                        t(language, "browserDefaultBrowserRegistering")
                    } else {
                        t(language, "browserDefaultBrowserOpenSettings")
                    },
                    true,
                    supported && !ui.default_busy,
                    |s| dispatch(s, Action::BrowserDefaultRegister),
                )
                .w_full(),
            );
        }
        None => {
            block = block.child(
                hint(
                    tokens,
                    if ui.default_loading {
                        t(language, "common.loading")
                    } else {
                        t(language, "browserDefaultBrowserWindowsOnly")
                    },
                )
                .key("settings-browser-default-status-pending"),
            );
        }
    }
    if let Some(error) = &ui.default_error {
        block = block.child(
            txt(
                format_t(language, "browserDefaultBrowserError", &[("error", error)]),
                tokens.danger,
                11.0,
                500.0,
            )
            .key("settings-browser-default-error")
            .wrap(),
        );
    }

    // Default open target (persisted even without default association).
    block = block.child(
        col()
            .key("settings-browser-open-target")
            .w_full()
            .gap(3.0)
            .child(
                row()
                    .w_full()
                    .items_center()
                    .gap(6.0)
                    .child(
                        txt(
                            t(language, "browserDefaultOpenTarget"),
                            tokens.text,
                            12.0,
                            500.0,
                        )
                        .grow(1.0),
                    )
                    .child(reset_block_button(
                        tokens,
                        "settings-browser-reset-open-target",
                        prefs.browser_default_open_location != BrowserDefaultOpenLocation::Center,
                        SettingsRow::BrowserDefaultOpenLocation,
                    )),
            )
            .child(hint(tokens, t(language, "browserDefaultOpenTargetDesc")))
            .child(
                row()
                    .w_full()
                    .gap(6.0)
                    .child(
                        button_sm::<AppState>(
                            tokens,
                            "settings-browser-open-center",
                            t(language, "browserDefaultOpenCenter"),
                            prefs.browser_default_open_location
                                == BrowserDefaultOpenLocation::Center,
                            true,
                            |s| {
                                dispatch(
                                    s,
                                    Action::BrowserSettingsDefaultOpenLocation(
                                        BrowserDefaultOpenLocation::Center,
                                    ),
                                )
                            },
                        )
                        .grow(1.0),
                    )
                    .child(
                        button_sm::<AppState>(
                            tokens,
                            "settings-browser-open-panel",
                            t(language, "browserDefaultOpenPanel"),
                            prefs.browser_default_open_location
                                == BrowserDefaultOpenLocation::Panel,
                            true,
                            |s| {
                                dispatch(
                                    s,
                                    Action::BrowserSettingsDefaultOpenLocation(
                                        BrowserDefaultOpenLocation::Panel,
                                    ),
                                )
                            },
                        )
                        .grow(1.0),
                    ),
            ),
    );
    anchor_wrap("settings-anchor-browser-defaultBrowser", block)
}

pub(super) fn browser_profile_block(
    state: &AppState,
    tokens: AdloTokens,
    language: Language,
) -> El {
    let prefs = &state.preferences;
    let block = card(tokens, "settings-browser-profile")
        .child(
            row()
                .w_full()
                .items_center()
                .gap(6.0)
                .child(section_title(tokens, t(language, "browserShareProfileTitle")).grow(1.0))
                .child(reset_block_button(
                    tokens,
                    "settings-browser-reset-profile",
                    !prefs.browser_share_profile,
                    SettingsRow::BrowserShareProfile,
                )),
        )
        .child(toggle_row(
            tokens,
            "settings-browser-share-profile",
            t(language, "browserShareProfile").to_string(),
            Some(t(language, "browserShareProfileDesc").to_string()),
            prefs.browser_share_profile,
            t(language, "browserShareProfileOn"),
            t(language, "browserShareProfileOff"),
            |s| dispatch(s, Action::BrowserSettingsShareProfileToggle),
        ));
    anchor_wrap("settings-anchor-browser-profile", block)
}

pub(super) fn browser_performance_block(
    state: &AppState,
    tokens: AdloTokens,
    language: Language,
) -> El {
    let prefs = &state.preferences;
    let ui = &state.browser_settings;
    let current_ms = prefs.browser_inactive_tab_suspend_ms;
    let show_custom = ui.suspend_custom || !is_suspend_preset(current_ms);
    let suspend_at_default = current_ms == DEFAULT_BROWSER_INACTIVE_TAB_SUSPEND_MS
        && !prefs.browser_suspend_whitelist_enabled
        && prefs.browser_suspend_whitelist.is_empty();
    let mut block = card(tokens, "settings-browser-performance")
        .child(
            row()
                .w_full()
                .items_center()
                .gap(6.0)
                .child(section_title(tokens, t(language, "browserSettingsSuspendTitle")).grow(1.0))
                .child(reset_block_button(
                    tokens,
                    "settings-browser-reset-suspend",
                    !suspend_at_default,
                    SettingsRow::BrowserSuspend,
                )),
        )
        .child(hint(tokens, t(language, "browserSettingsSuspendDesc")));

    let mut presets = row().w_full().gap(4.0).items_center();
    for ms in SUSPEND_PRESET_MS {
        let selected = !show_custom && current_ms == ms;
        let key = if ms == 0 {
            "settings-browser-suspend-off".to_string()
        } else {
            format!("settings-browser-suspend-{}m", ms / 60_000)
        };
        let label = if ms == 0 {
            t(language, "browserSettingsSuspendOff").to_string()
        } else {
            format_t(
                language,
                "browserSettingsSuspendMin",
                &[("n", &(ms / 60_000).to_string())],
            )
        };
        presets = presets.child(
            button_sm::<AppState>(tokens, &key, label, selected, true, move |s| {
                dispatch(s, Action::BrowserSettingsSuspendPreset(ms))
            })
            .grow(1.0),
        );
    }
    block = block.child(presets);
    block = block.child(
        row().w_full().gap(6.0).items_center().child(
            button_sm::<AppState>(
                tokens,
                "settings-browser-suspend-custom",
                t(language, "browserSettingsSuspendCustom"),
                show_custom,
                true,
                |s| dispatch(s, Action::BrowserSettingsSuspendCustomMode),
            )
            .grow(1.0),
        ),
    );
    if show_custom {
        let input = text_input(&ui.suspend_value, TextStyle::new(12.0, 400.0))
            .key("settings-browser-suspend-custom-input")
            .label(t(language, "browserSettingsSuspendCustom").to_string())
            .w(72.0)
            .h(24.0)
            .padding(4.0)
            .radius(2.0)
            .fill(tokens.input_bg)
            .border(1.0, tokens.border)
            .color(tokens.text)
            .on_edit(|s: &mut AppState| &mut s.browser_settings.suspend_value);
        let mut unit_row = row().w_full().gap(4.0).items_center().child(input);
        for unit in SuspendUnit::ALL {
            let selected = ui.suspend_unit == unit;
            unit_row = unit_row.child(
                button_sm::<AppState>(
                    tokens,
                    &format!("settings-browser-suspend-unit-{}", unit.key()),
                    t(language, unit.label_key()),
                    selected,
                    true,
                    move |s| dispatch(s, Action::BrowserSettingsSuspendUnit(unit)),
                )
                .h(24.0),
            );
        }
        unit_row = unit_row.child(button_sm::<AppState>(
            tokens,
            "settings-browser-suspend-apply",
            t(language, "browserSettingsSuspendApply"),
            true,
            true,
            |s| dispatch(s, Action::BrowserSettingsSuspendApply),
        ));
        block = block.child(unit_row);
    }
    if let Some(error) = &ui.suspend_error {
        block = block.child(
            txt(error.clone(), tokens.danger, 11.0, 500.0)
                .key("settings-browser-suspend-error")
                .wrap(),
        );
    }
    block = block.child(toggle_row(
        tokens,
        "settings-browser-whitelist-toggle",
        t(language, "browserSuspendWhitelistEnabled").to_string(),
        Some(t(language, "browserSuspendWhitelistEnabledDesc").to_string()),
        prefs.browser_suspend_whitelist_enabled,
        t(language, "browserShareProfileOn"),
        t(language, "browserShareProfileOff"),
        |s| dispatch(s, Action::BrowserSettingsWhitelistToggle),
    ));
    if prefs.browser_suspend_whitelist_enabled {
        let input = text_input(&ui.whitelist_draft, TextStyle::new(12.0, 400.0))
            .key("settings-browser-whitelist-input")
            .label(t(language, "browserSuspendWhitelist").to_string())
            .grow(1.0)
            .min_w(0.0)
            .h(24.0)
            .padding(4.0)
            .radius(2.0)
            .fill(tokens.input_bg)
            .border(1.0, tokens.border)
            .color(tokens.text)
            .placeholder(
                t(language, "browserSuspendWhitelistPlaceholder"),
                tokens.text_muted,
            )
            .on_edit(|s: &mut AppState| &mut s.browser_settings.whitelist_draft)
            .on_submit(|s: &mut AppState, _tx: &mut rune::Tx| {
                dispatch(s, Action::BrowserSettingsWhitelistAdd);
            });
        block = block
            .child(row().w_full().gap(4.0).items_center().child(input).child(
                button_sm::<AppState>(
                    tokens,
                    "settings-browser-whitelist-add",
                    t(language, "browserSuspendWhitelistAdd"),
                    false,
                    true,
                    |s| dispatch(s, Action::BrowserSettingsWhitelistAdd),
                ),
            ))
            .child(hint(tokens, t(language, "browserSuspendWhitelistDesc")));
        if let Some(error) = &ui.whitelist_error {
            block = block.child(
                txt(error.clone(), tokens.danger, 11.0, 500.0)
                    .key("settings-browser-whitelist-error")
                    .wrap(),
            );
        }
        if prefs.browser_suspend_whitelist.is_empty() {
            block = block.child(
                hint(tokens, t(language, "browserSuspendWhitelistEmpty"))
                    .key("settings-browser-whitelist-empty"),
            );
        }
        for (index, origin) in prefs.browser_suspend_whitelist.iter().enumerate() {
            let remove_origin = origin.clone();
            block = block.child(
                row()
                    .key(format!("settings-browser-whitelist-item-{index}"))
                    .w_full()
                    .gap(4.0)
                    .items_center()
                    .child(
                        txt(origin.clone(), tokens.text, 11.0, 400.0)
                            .grow(1.0)
                            .truncate(),
                    )
                    .child(button_sm::<AppState>(
                        tokens,
                        &format!("settings-browser-whitelist-remove-{index}"),
                        t(language, "browserSuspendWhitelistRemove"),
                        false,
                        true,
                        move |s| {
                            dispatch(
                                s,
                                Action::BrowserSettingsWhitelistRemove(remove_origin.clone()),
                            )
                        },
                    )),
            );
        }
    }
    anchor_wrap("settings-anchor-browser-performance", block)
}

pub(super) fn browser_download_block(
    state: &AppState,
    tokens: AdloTokens,
    language: Language,
) -> El {
    let prefs = &state.preferences;
    let ui = &state.browser_settings;
    let mut block = card(tokens, "settings-browser-download")
        .child(
            row()
                .w_full()
                .items_center()
                .gap(6.0)
                .child(section_title(tokens, t(language, "browserDownloadSettingsTitle")).grow(1.0))
                .child(reset_block_button(
                    tokens,
                    "settings-browser-reset-download-mode",
                    prefs.download_mode != BrowserDownloadMode::Auto,
                    SettingsRow::BrowserDownloadMode,
                )),
        )
        .child(hint(tokens, t(language, "browserDownloadSettingsModeHint")))
        .child(
            row()
                .w_full()
                .gap(6.0)
                .child(
                    button_sm::<AppState>(
                        tokens,
                        "settings-browser-download-auto",
                        t(language, "browserDownloadSettingsModeAuto"),
                        prefs.download_mode == BrowserDownloadMode::Auto,
                        true,
                        |s| {
                            dispatch(
                                s,
                                Action::BrowserSettingsDownloadMode(BrowserDownloadMode::Auto),
                            )
                        },
                    )
                    .grow(1.0),
                )
                .child(
                    button_sm::<AppState>(
                        tokens,
                        "settings-browser-download-ask",
                        t(language, "browserDownloadSettingsModeAsk"),
                        prefs.download_mode == BrowserDownloadMode::Ask,
                        true,
                        |s| {
                            dispatch(
                                s,
                                Action::BrowserSettingsDownloadMode(BrowserDownloadMode::Ask),
                            )
                        },
                    )
                    .grow(1.0),
                ),
        )
        .child(
            row()
                .w_full()
                .items_center()
                .gap(6.0)
                .child(
                    txt(
                        t(language, "browserDownloadSettingsPath"),
                        tokens.text,
                        12.0,
                        500.0,
                    )
                    .grow(1.0),
                )
                .child(reset_block_button(
                    tokens,
                    "settings-browser-reset-download-path",
                    prefs.download_default_dir.is_some() || prefs.migrate_tracked_on_change,
                    SettingsRow::BrowserDownloadDir,
                )),
        )
        .child(hint(tokens, t(language, "browserDownloadSettingsPathDesc")));
    let input = text_input(&ui.download_dir_draft, TextStyle::new(12.0, 400.0))
        .key("settings-browser-download-dir-input")
        .label(t(language, "browserDownloadSettingsPath").to_string())
        .w_full()
        .h(26.0)
        .padding(5.0)
        .radius(2.0)
        .fill(tokens.input_bg)
        .border(1.0, tokens.border)
        .color(tokens.text)
        .placeholder(
            t(language, "browserDownloadSettingsPathPlaceholder"),
            tokens.text_muted,
        )
        .on_edit(|s: &mut AppState| &mut s.browser_settings.download_dir_draft)
        .on_submit(|s: &mut AppState, _tx: &mut rune::Tx| {
            dispatch(s, Action::BrowserSettingsDownloadDirApply);
        });
    block = block
        .child(input)
        .child(
            row()
                .w_full()
                .gap(4.0)
                .items_center()
                .child(
                    button_sm::<AppState>(
                        tokens,
                        "settings-browser-download-dir-apply",
                        t(language, "browserDownloadApplyPath"),
                        true,
                        true,
                        |s| dispatch(s, Action::BrowserSettingsDownloadDirApply),
                    )
                    .grow(1.0),
                )
                .child(
                    row()
                        .key("settings-browser-download-dir-pick")
                        .role("button")
                        .label(t(language, "browserDownloadPick").to_string())
                        .focusable(true)
                        .h(30.0)
                        .min_h(30.0)
                        .padding(8.0)
                        .grow(1.0)
                        .items_center()
                        .justify_center()
                        .radius(3.0)
                        .fill(tokens.surface)
                        .border(1.0, tokens.border)
                        .hover_fill(tokens.hover)
                        .press_fill(tokens.pressed)
                        .child(
                            txt(t(language, "browserDownloadPick"), tokens.text, 12.0, 500.0)
                                .truncate(),
                        )
                        .on_press(move |s: &mut AppState, tx: &mut rune::Tx| {
                            let language = s.language;
                            let title = t(language, "browserDownloadSettingsPath").to_string();
                            tx.open_folder(
                                FileDialogOptions {
                                    title,
                                    ..Default::default()
                                },
                                move |state: &mut AppState,
                                      result: rune::FileDialogResult,
                                      _tx: &mut rune::Tx| {
                                    match result {
                                        Ok(Some(path)) => dispatch(
                                            state,
                                            Action::BrowserSettingsDownloadDirPicked(
                                                path.to_string_lossy().into_owned(),
                                            ),
                                        ),
                                        Ok(None) => {}
                                        Err(error) => {
                                            state.browser_settings.download_dir_error =
                                                Some(format!(
                                                    "{}: {error}",
                                                    t(language, "browserDownloadSettingsPath")
                                                ));
                                        }
                                    }
                                },
                            );
                        }),
                )
                .child(
                    button_sm::<AppState>(
                        tokens,
                        "settings-browser-download-dir-clear",
                        t(language, "browserDownloadClearPath"),
                        false,
                        true,
                        |s| dispatch(s, Action::BrowserSettingsDownloadDirClear),
                    )
                    .grow(1.0),
                ),
        )
        .child(
            hint(tokens, t(language, "browserDownloadPickUnavailable"))
                .key("settings-browser-download-dir-pick-note"),
        );
    if let Some(error) = &ui.download_dir_error {
        block = block.child(
            txt(error.clone(), tokens.danger, 11.0, 500.0)
                .key("settings-browser-download-dir-error")
                .wrap(),
        );
    }
    block = block
        .child(toggle_row(
            tokens,
            "settings-browser-download-migrate",
            t(language, "browserDownloadMigrateLabel").to_string(),
            Some(t(language, "browserDownloadMigrateHint").to_string()),
            prefs.migrate_tracked_on_change,
            t(language, "browserShareProfileOn"),
            t(language, "browserShareProfileOff"),
            |s| dispatch(s, Action::BrowserSettingsMigrateToggle),
        ))
        .child(
            hint(tokens, t(language, "browserDownloadMigrateHint"))
                .key("settings-browser-download-runtime-note"),
        );
    anchor_wrap("settings-anchor-browser-download", block)
}
