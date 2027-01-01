use super::*;

pub(super) fn settings_dialog(state: &AppState, tokens: AdloTokens) -> El {
    let language = state.language;
    let downloads = &state.browser.downloads;
    let settings = &downloads.settings;
    let busy = downloads.settings_loading;
    let migrate = settings.migrate_tracked_on_change;
    let path_text = if settings.default_dir.trim().is_empty() {
        "—".to_string()
    } else {
        settings.default_dir.clone()
    };

    let mut panel = col()
        .key("browser-download-settings")
        .role("dialog")
        .label(t(language, "browser.downloadSettingsTitle").to_string())
        .w(440.0)
        .padding(16.0)
        .gap(10.0)
        .radius(8.0)
        .fill(tokens.surface)
        .border(1.0, tokens.border)
        .shadow(10.0, 24.0, rune::Color::BLACK.alpha(0.35));

    let header = row()
        .w_full()
        .gap(8.0)
        .items_center()
        .child(
            txt(
                t(language, "browser.downloadSettingsTitle"),
                tokens.text,
                13.0,
                600.0,
            )
            .grow(1.0),
        )
        .child(icon_action_button(
            tokens,
            "browser-download-settings-close".to_string(),
            &icons::CLOSE,
            "Close".to_string(),
            true,
            Action::BrowserDownloadSettingsDialogClose,
        ));
    panel = panel.child(header);

    panel = panel.child(
        col()
            .w_full()
            .gap(4.0)
            .child(txt(
                t(language, "browser.downloadSettingsMode"),
                tokens.text_secondary,
                11.0,
                500.0,
            ))
            .child(
                row()
                    .key("browser-download-settings-mode")
                    .w_full()
                    .gap(6.0)
                    .items_center()
                    .child(mode_option(
                        tokens,
                        "browser-download-settings-mode-auto",
                        t(language, "browser.downloadSettingsModeAuto").to_string(),
                        settings.mode == BrowserDownloadMode::Auto,
                        BrowserDownloadMode::Auto,
                    ))
                    .child(mode_option(
                        tokens,
                        "browser-download-settings-mode-ask",
                        t(language, "browser.downloadSettingsModeAsk").to_string(),
                        settings.mode == BrowserDownloadMode::Ask,
                        BrowserDownloadMode::Ask,
                    )),
            ),
    );

    panel = panel.child(
        col()
            .w_full()
            .gap(4.0)
            .child(txt(
                t(language, "browser.downloadSettingsPath"),
                tokens.text_secondary,
                11.0,
                500.0,
            ))
            .child(
                row()
                    .w_full()
                    .gap(6.0)
                    .items_center()
                    .child(
                        txt(path_text, tokens.text, 11.5, 400.0)
                            .key("browser-download-settings-path")
                            .grow(1.0)
                            .min_w(0.0)
                            .truncate(),
                    )
                    .child({
                        let pick = row()
                            .key("browser-download-settings-pick")
                            .role("button")
                            .label(t(language, "browser.downloadSettingsPick").to_string())
                            .focusable(!busy)
                            .disabled(busy)
                            .h(30.0)
                            .min_h(30.0)
                            .px(8.0)
                            .items_center()
                            .justify_center()
                            .radius(4.0)
                            .fill(tokens.surface)
                            .border(1.0, tokens.border)
                            .hover_fill(tokens.hover)
                            .press_fill(tokens.pressed)
                            .layer_opacity(if busy { 0.45 } else { 1.0 })
                            .child(txt(
                                t(language, "browser.downloadSettingsPick"),
                                tokens.text,
                                12.0,
                                500.0,
                            ));
                        if busy {
                            pick
                        } else {
                            pick.on_press(open_download_dir_picker)
                        }
                    }),
            )
            .child(hint(
                tokens,
                t(language, "browser.downloadSettingsPathHint"),
            )),
    );

    let migrate_toggle = row()
        .key("browser-download-settings-migrate")
        .role("switch")
        .label(t(language, "browser.downloadSettingsMigrate").to_string())
        .checked(migrate)
        .focusable(!busy)
        .disabled(busy)
        .w_full()
        .padding(4.0)
        .gap(8.0)
        .items_center()
        .radius(4.0)
        .hover_fill(tokens.hover)
        .child(
            txt(
                t(language, "browser.downloadSettingsMigrate"),
                tokens.text,
                12.0,
                400.0,
            )
            .grow(1.0),
        )
        .child(switch_track(tokens, migrate));
    let migrate_toggle = if busy {
        migrate_toggle
    } else {
        migrate_toggle
            .on_press(|s: &mut AppState| dispatch(s, Action::BrowserDownloadSettingsMigrateToggle))
    };
    panel = panel.child(migrate_toggle);

    if let Some(error) = downloads.settings_error.clone() {
        panel = panel.child(
            txt(error, tokens.danger, 11.0, 400.0)
                .key("browser-download-settings-error")
                .wrap(),
        );
    }
    if let Some(error) = downloads.action_error.clone() {
        panel = panel.child(
            txt(error, tokens.danger, 11.0, 400.0)
                .key("browser-download-settings-action-error")
                .wrap(),
        );
    }

    panel = panel.child(
        row()
            .w_full()
            .gap(6.0)
            .items_center()
            .child(button_sm::<AppState>(
                tokens,
                "browser-download-settings-clear",
                t(language, "browser.downloadClearHistory"),
                false,
                !busy && !downloads.records.is_empty(),
                |s: &mut AppState| dispatch(s, Action::BrowserDownloadsClear),
            ))
            .child(el().grow(1.0))
            .child(button_sm::<AppState>(
                tokens,
                "browser-download-settings-done",
                "OK",
                true,
                true,
                |s: &mut AppState| dispatch(s, Action::BrowserDownloadSettingsDialogClose),
            )),
    );
    panel
}

pub(super) fn pause_dialog(state: &AppState, tokens: AdloTokens) -> El {
    let language = state.language;
    let filename = state
        .browser
        .downloads
        .pause_confirm
        .as_deref()
        .and_then(|id| state.browser.downloads.record(id))
        .map(|record| record.filename.clone())
        .unwrap_or_default();
    col()
        .key("browser-download-pause-dialog")
        .role("dialog")
        .label(t(language, "browser.downloadPauseDialogTitle").to_string())
        .w(380.0)
        .padding(16.0)
        .gap(10.0)
        .radius(8.0)
        .fill(tokens.surface)
        .border(1.0, tokens.border)
        .shadow(10.0, 24.0, rune::Color::BLACK.alpha(0.35))
        .on_mount(|_s: &mut AppState, tx: &mut rune::Tx| {
            tx.focus("browser-download-pause-confirm", true);
        })
        .child(txt(
            t(language, "browser.downloadPauseDialogTitle"),
            tokens.text,
            13.0,
            600.0,
        ))
        .child(
            txt(
                t(language, "browser.downloadPauseDialogDesc"),
                tokens.text_secondary,
                12.0,
                400.0,
            )
            .wrap(),
        )
        .child(
            txt(filename, tokens.text, 12.0, 500.0)
                .key("browser-download-pause-file")
                .truncate(),
        )
        .child(
            row()
                .w_full()
                .gap(8.0)
                .justify_end()
                .child(labeled_action_button(
                    tokens,
                    "browser-download-pause-cancel".to_string(),
                    t(language, "browser.downloadPauseDialogCancel").to_string(),
                    false,
                    false,
                    true,
                    Action::BrowserDownloadPauseCancel,
                ))
                .child(labeled_action_button(
                    tokens,
                    "browser-download-pause-confirm".to_string(),
                    t(language, "browser.downloadPauseDialogConfirm").to_string(),
                    false,
                    true,
                    true,
                    Action::BrowserDownloadPauseConfirm,
                )),
        )
}
