use super::*;

pub(super) fn popover(state: &AppState, tokens: AdloTokens, height: f32) -> El {
    let language = state.language;
    let downloads = &state.browser.downloads;
    let auto_save = downloads.settings.mode == BrowserDownloadMode::Auto;
    let next_mode = if auto_save {
        BrowserDownloadMode::Ask
    } else {
        BrowserDownloadMode::Auto
    };
    let mode_title = if auto_save {
        t(language, "browser.downloadAutoSave")
    } else {
        t(language, "browser.downloadAskSave")
    };
    let mode_toggle = row()
        .key("browser-download-settings-mode-toggle")
        .role("switch")
        .label(t(language, "browser.downloadSettingsMode").to_string())
        .help(mode_title.to_string())
        .checked(auto_save)
        .focusable(true)
        .gap(4.0)
        .items_center()
        .child(txt(mode_title, tokens.text_secondary, 10.5, 400.0))
        .child(switch_track(tokens, auto_save))
        .on_press(move |s: &mut AppState| {
            dispatch(s, Action::BrowserDownloadSettingsModeSelected(next_mode))
        });
    let mut panel = col()
        .key("browser-downloads-menu")
        .role("menu")
        .label(t(language, "browser.downloadTitle").to_string())
        .anchored(
            downloads_anchor(state),
            rune::Side::Bottom,
            rune::Align::End,
            2.0,
        )
        .w(360.0)
        .max_h((height - 80.0).clamp(220.0, 460.0))
        .padding(8.0)
        .gap(6.0)
        .radius(6.0)
        .fill(tokens.surface)
        .border(1.0, tokens.border)
        .shadow(10.0, 18.0, rune::Color::BLACK.alpha(0.35));

    let header = row()
        .w_full()
        .gap(8.0)
        .items_center()
        .child(
            txt(
                t(language, "browser.downloadTitle"),
                tokens.text,
                13.0,
                600.0,
            )
            .key("browser-downloads-title")
            .grow(1.0),
        )
        .child(mode_toggle);
    panel = panel.child(header);

    let search = text_input(&downloads.search, TextStyle::new(12.0, 400.0))
        .key("browser-downloads-search")
        .label(t(language, "browser.downloadSearch").to_string())
        .w_full()
        .h(26.0)
        .min_h(26.0)
        .padding(5.0)
        .radius(3.0)
        .fill(tokens.input_bg)
        .border(1.0, tokens.border)
        .color(tokens.text)
        .placeholder(t(language, "browser.downloadSearch"), tokens.text_muted)
        .on_edit(|s: &mut AppState| &mut s.browser.downloads.search);
    panel = panel.child(search);

    if let Some(error) = downloads.error.clone() {
        panel = panel.child(
            txt(error, tokens.danger, 11.0, 400.0)
                .key("browser-downloads-error")
                .wrap(),
        );
    }
    if let Some(error) = downloads.action_error.clone() {
        panel = panel.child(
            txt(error, tokens.danger, 11.0, 400.0)
                .key("browser-download-action-error")
                .wrap(),
        );
    }
    if let Some(notice) = downloads.notice.clone() {
        panel = panel.child(
            txt(notice, tokens.text_secondary, 10.5, 400.0)
                .key("browser-downloads-notice")
                .truncate(),
        );
    }

    let visible: Vec<BrowserDownloadRecord> =
        downloads.visible_records().into_iter().cloned().collect();
    if downloads.loading && visible.is_empty() {
        panel = panel.child(
            txt(
                t(language, "browser.downloadInProgress"),
                tokens.text_secondary,
                11.0,
                400.0,
            )
            .key("browser-downloads-loading"),
        );
    } else if downloads.records.is_empty() {
        panel = panel.child(
            col()
                .key("browser-downloads-empty")
                .w_full()
                .padding(18.0)
                .gap(6.0)
                .items_center()
                .justify_center()
                .child(icon(&icons::DOWNLOAD, 28.0).color(tokens.text_muted))
                .child(txt(
                    t(language, "browser.downloadNoRecords"),
                    tokens.text_muted,
                    12.0,
                    400.0,
                )),
        );
    } else if visible.is_empty() {
        panel = panel.child(
            txt(
                t(language, "browser.downloadNoResults"),
                tokens.text_muted,
                11.0,
                400.0,
            )
            .key("browser-downloads-no-results")
            .padding(12.0),
        );
    } else {
        let mut list = col()
            .key("browser-downloads-list")
            .w_full()
            .min_w(0.0)
            .min_h(0.0)
            .gap(2.0)
            .scroll(ScrollSpec::default());
        for record in &visible {
            list = list.child(download_item(state, tokens, record));
        }
        panel = panel.child(list);
    }

    let footer = row()
        .key("browser-downloads-footer")
        .w_full()
        .gap(4.0)
        .items_center()
        .flex_wrap()
        .child(button_sm::<AppState>(
            tokens,
            "browser-downloads-settings",
            t(language, "browser.downloadSettingsTitle"),
            false,
            true,
            |s: &mut AppState| dispatch(s, Action::BrowserDownloadSettingsDialogOpen),
        ))
        .child(button_sm::<AppState>(
            tokens,
            "browser-downloads-clear",
            t(language, "browser.downloadClearHistory"),
            false,
            !downloads.records.is_empty(),
            |s: &mut AppState| dispatch(s, Action::BrowserDownloadsClear),
        ))
        .child(button_sm::<AppState>(
            tokens,
            "browser-downloads-open-folder",
            t(language, "browser.downloadOpenFolder"),
            false,
            true,
            |s: &mut AppState| dispatch(s, Action::BrowserDownloadsOpenFolder),
        ));
    panel.child(footer)
}

pub(super) fn open_download_dir_picker(state: &mut AppState, tx: &mut rune::Tx) {
    let language = state.language;
    let title = t(language, "browser.downloadSettingsPickTitle").to_string();
    tx.open_folder(
        FileDialogOptions {
            title,
            ..Default::default()
        },
        move |state: &mut AppState, result: rune::FileDialogResult, _tx: &mut rune::Tx| match result
        {
            Ok(Some(path)) => dispatch(
                state,
                Action::BrowserDownloadSettingsDefaultDirPicked {
                    path: path.to_string_lossy().into_owned(),
                },
            ),
            Ok(None) => {}
            Err(error) => dispatch(
                state,
                Action::BrowserDownloadActionFailed {
                    id: None,
                    message: format!(
                        "{}: {error}",
                        t(language, "browser.downloadSettingsPickFailed")
                    ),
                },
            ),
        },
    );
}

pub(super) fn mode_option(
    tokens: AdloTokens,
    key: &str,
    label: String,
    selected: bool,
    mode: BrowserDownloadMode,
) -> El {
    row()
        .key(key)
        .role("radio")
        .label(label.clone())
        .a11y_selected(selected)
        .focusable(true)
        .h(26.0)
        .px(10.0)
        .items_center()
        .justify_center()
        .radius(4.0)
        .fill(if selected {
            tokens.accent_soft
        } else {
            tokens.surface
        })
        .border(
            1.0,
            if selected {
                tokens.accent
            } else {
                tokens.border
            },
        )
        .hover_fill(tokens.hover)
        .press_fill(tokens.pressed)
        .child(txt(
            label,
            if selected { tokens.accent } else { tokens.text },
            11.5,
            500.0,
        ))
        .on_press(move |s: &mut AppState| {
            dispatch(s, Action::BrowserDownloadSettingsModeSelected(mode))
        })
}
