use super::*;

pub(super) fn reset_dialog(state: &AppState, tokens: AdloTokens) -> Option<El> {
    let language = state.language;
    if let Some(group) = state.settings_ui.reset_group_pending {
        let group_label = t(language, group.label_key());
        let title = format_t(
            language,
            "settingsResetGroupConfirmTitle",
            &[("group", group_label)],
        );
        let message = format_t(
            language,
            "settingsResetGroupConfirmMessage",
            &[("group", group_label)],
        );
        return Some(
            col()
                .key("settings-reset-group-dialog")
                .role("dialog")
                .label(title.clone())
                .w(210.0)
                .gap(8.0)
                .padding(10.0)
                .fill(tokens.surface_raised)
                .border(1.0, tokens.border_strong)
                .child(txt(title, tokens.text, 13.0, 600.0))
                .child(hint(tokens, message))
                .child(
                    row()
                        .gap(6.0)
                        .items_center()
                        .child(button_sm::<AppState>(
                            tokens,
                            "settings-reset-group-cancel",
                            t(language, "common.cancel"),
                            false,
                            true,
                            |s| dispatch(s, Action::SettingsResetGroupCancelled),
                        ))
                        .child(button_sm::<AppState>(
                            tokens,
                            "settings-reset-group-confirm",
                            t(language, "settingsResetAllConfirmAction"),
                            true,
                            true,
                            |s| dispatch(s, Action::SettingsResetGroupConfirmed),
                        )),
                ),
        );
    }
    if state.settings_ui.reset_all_open {
        let running = matches!(
            state.settings_ui.reset_all_phase,
            ResetAllPhase::Running { .. }
        );
        let title = t(language, "settingsResetConfirmTitle");
        let mut dialog = col()
            .key("settings-reset-all-dialog")
            .role("dialog")
            .label(title.to_string())
            .w(210.0)
            .gap(6.0)
            .padding(10.0)
            .fill(tokens.surface_raised)
            .border(1.0, tokens.border_strong)
            .child(txt(title, tokens.text, 13.0, 600.0))
            .child(hint(tokens, t(language, "settingsResetAllConfirmMessage")))
            .child(txt(
                t(language, "settingsResetAllPlanTitle"),
                tokens.text_secondary,
                11.0,
                500.0,
            ));
        for step in model::RESET_ALL_ORDER {
            let label = t(language, step.target.label_key());
            let status = if step.available {
                t(language, "settingsResetAllStepReady")
            } else {
                t(language, "settingsResetAllStepUnavailable")
            };
            dialog = dialog.child(
                row()
                    .key(format!("settings-reset-all-step-{}", step.target.key()))
                    .w_full()
                    .h(22.0)
                    .gap(6.0)
                    .items_center()
                    .child(txt(label, tokens.text, 11.0, 500.0).grow(1.0))
                    .child(txt(status, tokens.text_muted, 10.0, 400.0)),
            );
        }
        match &state.settings_ui.reset_all_phase {
            ResetAllPhase::Idle => {}
            ResetAllPhase::Running { target } => {
                dialog = dialog.child(row().key("settings-reset-all-progress").child(txt(
                    format_t(
                        language,
                        "settingsResetAllProgress",
                        &[("group", t(language, target.label_key()))],
                    ),
                    tokens.text_secondary,
                    11.0,
                    400.0,
                )));
            }
            ResetAllPhase::Finished(summary) => {
                let done = summary
                    .done
                    .iter()
                    .map(|target| t(language, target.label_key()))
                    .collect::<Vec<_>>()
                    .join("、");
                let skipped = summary
                    .skipped
                    .iter()
                    .map(|target| t(language, target.label_key()))
                    .collect::<Vec<_>>()
                    .join("、");
                if !done.is_empty() {
                    dialog = dialog.child(row().key("settings-reset-all-summary").child(txt(
                        format_t(language, "settingsResetAllDoneList", &[("groups", &done)]),
                        tokens.success,
                        11.0,
                        500.0,
                    )));
                }
                if let Some(failed) = summary.failed {
                    let reason = summary.error.clone().unwrap_or_default();
                    dialog = dialog.child(row().key("settings-reset-all-failed").child(txt(
                        format_t(
                            language,
                            "settingsResetAllFailedSummaryNoDone",
                            &[
                                ("group", t(language, failed.label_key())),
                                ("reason", &reason),
                            ],
                        ),
                        tokens.danger,
                        11.0,
                        500.0,
                    )));
                }
                if !skipped.is_empty() {
                    dialog = dialog.child(row().key("settings-reset-all-skipped").child(txt(
                        format_t(
                            language,
                            "settingsResetAllSkippedNote",
                            &[("groups", &skipped)],
                        ),
                        tokens.text_secondary,
                        11.0,
                        400.0,
                    )));
                }
            }
        }
        let finished = matches!(
            state.settings_ui.reset_all_phase,
            ResetAllPhase::Finished(_)
        );
        let cancel_label = if finished {
            t(language, "aboutClose")
        } else {
            t(language, "common.cancel")
        };
        let cancel = row()
            .key("settings-reset-all-cancel")
            .role("button")
            .label(cancel_label.to_string())
            .focusable(!running)
            .disabled(running)
            .h(26.0)
            .px(8.0)
            .items_center()
            .justify_center()
            .radius(2.0)
            .hover_fill(tokens.hover)
            .layer_opacity(if running { 0.5 } else { 1.0 })
            .child(txt(cancel_label, tokens.text_secondary, 11.0, 500.0));
        let cancel = if running {
            cancel
        } else {
            cancel.on_press(|s: &mut AppState| dispatch(s, Action::SettingsResetAllClose))
        };
        let mut actions = row().gap(6.0).items_center().child(cancel);
        if !running && !finished {
            actions = actions.child(button_sm::<AppState>(
                tokens,
                "settings-reset-all-confirm",
                t(language, "settingsResetAllConfirmAction"),
                true,
                true,
                |s| dispatch(s, Action::SettingsResetAllConfirm),
            ));
        }
        return Some(dialog.child(actions));
    }
    None
}

pub(super) fn general(state: &AppState, tokens: AdloTokens) -> El {
    let language = state.language;
    let prefs = &state.preferences;
    let mut page = col()
        .key("settings-general")
        .role("region")
        .label(t(language, "settings.group.general").to_string())
        .w_full()
        .gap(10.0)
        .padding(12.0)
        .child(
            row()
                .w_full()
                .gap(8.0)
                .items_center()
                .child(reset_icon_button(
                    tokens,
                    "settings-general-reset-group",
                    format_t(
                        language,
                        "settingsResetGroupToDefault",
                        &[("group", t(language, "settings.group.general"))],
                    ),
                    !group_at_default(state, SettingsGroup::General),
                    22.0,
                    |s| {
                        dispatch(
                            s,
                            Action::SettingsResetGroupRequested(SettingsGroup::General),
                        )
                    },
                ))
                .child(txt(
                    t(language, "settings.group.general").to_string(),
                    tokens.text,
                    13.0,
                    600.0,
                )),
        );
    if let Some(status) = status_cards(state, tokens, language) {
        page = page.child(status);
    }

    // Theme.
    let mut theme_options = col().w_full().gap(4.0);
    for mode in [ThemeMode::System, ThemeMode::Light, ThemeMode::Dark] {
        let selected = state.theme_mode == mode;
        let key = match mode {
            ThemeMode::System => "theme-system",
            ThemeMode::Light => "theme-light",
            ThemeMode::Dark => "theme-dark",
        };
        let label = match mode {
            ThemeMode::System => t(language, "theme.system"),
            ThemeMode::Light => t(language, "theme.light"),
            ThemeMode::Dark => t(language, "theme.dark"),
        };
        theme_options = theme_options.child(option_row(
            tokens,
            key,
            label.to_string(),
            selected,
            move |s| {
                dispatch(s, Action::ThemeSelected(mode));
            },
        ));
    }
    page = page.child(
        card(tokens, "settings-theme-card").child(anchor_row(
            tokens,
            SettingsGroup::General,
            "theme",
            Some((
                "settings-general-reset-theme",
                format_t(
                    language,
                    "settingsResetGroupToDefault",
                    &[("group", t(language, "settingsTheme"))],
                ),
                prefs.theme_mode != ThemeMode::System,
                Action::SettingsResetRow(model::SettingsRow::Theme),
            )),
            col()
                .w_full()
                .gap(4.0)
                .child(txt(
                    t(language, "settingsTheme"),
                    tokens.text_secondary,
                    12.0,
                    500.0,
                ))
                .child(hint(tokens, t(language, "settingsThemeDesc")))
                .child(theme_options),
        )),
    );

    // Language (system / zh-CN / en-US).
    let mut language_options = col().w_full().gap(4.0);
    for choice in [
        LanguagePreference::System,
        LanguagePreference::ZhCn,
        LanguagePreference::EnUs,
    ] {
        let selected = prefs.language == choice;
        let key = match choice {
            LanguagePreference::System => "language-system",
            LanguagePreference::ZhCn => "language-zh-CN",
            LanguagePreference::EnUs => "language-en-US",
        };
        let label = match choice {
            LanguagePreference::System => t(language, "languageSystem").to_string(),
            LanguagePreference::ZhCn => "简体中文".to_string(),
            LanguagePreference::EnUs => "English".to_string(),
        };
        language_options =
            language_options.child(option_row(tokens, key, label, selected, move |s| {
                dispatch(s, Action::LanguagePreferenceSelected(choice))
            }));
    }
    page = page.child(
        card(tokens, "settings-language-card").child(anchor_row(
            tokens,
            SettingsGroup::General,
            "language",
            Some((
                "settings-general-reset-language",
                format_t(
                    language,
                    "settingsResetGroupToDefault",
                    &[("group", t(language, "settingsLanguage"))],
                ),
                prefs.language != LanguagePreference::System,
                Action::SettingsResetRow(model::SettingsRow::Language),
            )),
            col()
                .w_full()
                .gap(4.0)
                .child(txt(
                    t(language, "settingsLanguage"),
                    tokens.text_secondary,
                    12.0,
                    500.0,
                ))
                .child(hint(tokens, t(language, "settingsLanguageDesc")))
                .child(language_options),
        )),
    );

    // Log level.
    let mut log_options = col().w_full().gap(3.0);
    for level in [
        LogLevel::Error,
        LogLevel::Warn,
        LogLevel::Info,
        LogLevel::Debug,
        LogLevel::Trace,
    ] {
        let selected = prefs.log_level == level;
        let key = format!("settings-log-level-{}", level.as_str());
        log_options = log_options.child(option_row(
            tokens,
            &key,
            level.as_str().to_string(),
            selected,
            move |s| dispatch(s, Action::SettingsLogLevelSelected(level)),
        ));
    }
    page = page.child(
        card(tokens, "settings-log-level-card").child(anchor_row(
            tokens,
            SettingsGroup::General,
            "logLevel",
            Some((
                "settings-general-reset-log-level",
                format_t(
                    language,
                    "settingsResetGroupToDefault",
                    &[("group", t(language, "settingsLogLevel"))],
                ),
                prefs.log_level != LogLevel::Info,
                Action::SettingsResetRow(model::SettingsRow::LogLevel),
            )),
            col()
                .w_full()
                .gap(4.0)
                .child(txt(
                    t(language, "settingsLogLevel"),
                    tokens.text_secondary,
                    12.0,
                    500.0,
                ))
                .child(hint(tokens, t(language, "settingsLogLevelDesc")))
                .child(log_options),
        )),
    );

    // Terminal / debug log modes.
    for (kind, title_key, desc_key, anchor, value, reset_key, reset_enabled, prefix, row_enum) in [
        (
            LogModeKind::Terminal,
            "settingsTerminalLogMode",
            "settingsTerminalLogModeDesc",
            "terminalLogMode",
            prefs.terminal_log_mode,
            "settings-general-reset-terminal-log-mode",
            prefs.terminal_log_mode != LogMode::Overwrite,
            "settings-terminal-log-mode",
            model::SettingsRow::TerminalLogMode,
        ),
        (
            LogModeKind::Debug,
            "settingsDebugLogMode",
            "settingsDebugLogModeDesc",
            "debugLogMode",
            prefs.debug_log_mode,
            "settings-general-reset-debug-log-mode",
            prefs.debug_log_mode != LogMode::Overwrite,
            "settings-debug-log-mode",
            model::SettingsRow::DebugLogMode,
        ),
    ] {
        let mut options = col().w_full().gap(3.0);
        for mode in [LogMode::Overwrite, LogMode::Append, LogMode::Multi] {
            let selected = value == mode;
            let key = format!("{prefix}-{}", mode.as_str());
            let label = match mode {
                LogMode::Overwrite => t(language, "settingsLogModeOverwrite"),
                LogMode::Append => t(language, "settingsLogModeAppend"),
                LogMode::Multi => t(language, "settingsLogModeMulti"),
            };
            options = options.child(option_row(
                tokens,
                &key,
                label.to_string(),
                selected,
                move |s| dispatch(s, Action::SettingsLogModeSelected { kind, mode }),
            ));
        }
        page = page.child(
            card(
                tokens,
                if kind == LogModeKind::Terminal {
                    "settings-terminal-log-mode-card"
                } else {
                    "settings-debug-log-mode-card"
                },
            )
            .child(anchor_row(
                tokens,
                SettingsGroup::General,
                anchor,
                Some((
                    reset_key,
                    format_t(
                        language,
                        "settingsResetGroupToDefault",
                        &[("group", t(language, title_key))],
                    ),
                    reset_enabled,
                    Action::SettingsResetRow(row_enum),
                )),
                col()
                    .w_full()
                    .gap(4.0)
                    .child(txt(
                        t(language, title_key),
                        tokens.text_secondary,
                        12.0,
                        500.0,
                    ))
                    .child(hint(tokens, t(language, desc_key)))
                    .child(options),
            )),
        );
    }
    page = page.child(
        row()
            .key("settings-log-apply-note")
            .child(hint(tokens, t(language, "settingsLogApplyNote"))),
    );

    // Fonts (saved placeholders; truthful disabled styling/note since Rune
    // cannot apply custom fonts yet).
    let mut fonts_card = card(tokens, "settings-fonts-card").child(
        row()
            .key("settings-fonts-note")
            .gap(6.0)
            .items_center()
            .child(badge(
                tokens,
                "settings-fonts-inactive-badge",
                t(language, "settingsFontsInactive"),
                Tone::Warning,
            ))
            .child(
                hint(tokens, t(language, "settingsFontNote"))
                    .grow(1.0)
                    .min_w(0.0),
            ),
    );
    let font_rows = [
        (
            "ui",
            "settingsFontUi",
            "settingsFontUiDesc",
            "fontUi",
            "settings-general-reset-font-ui",
            model::SettingsRow::FontUi,
            prefs.fonts.ui_font.clone(),
        ),
        (
            "code",
            "settingsFontCode",
            "settingsFontCodeDesc",
            "fontCode",
            "settings-general-reset-font-code",
            model::SettingsRow::FontCode,
            prefs.fonts.code_font.clone(),
        ),
        (
            "terminal",
            "settingsFontTerminal",
            "settingsFontTerminalDesc",
            "fontTerminal",
            "settings-general-reset-font-terminal",
            model::SettingsRow::FontTerminal,
            prefs.fonts.terminal_font.clone(),
        ),
    ];
    for (index, (slug, title_key, desc_key, anchor, reset_key, row_enum, value)) in
        font_rows.into_iter().enumerate()
    {
        let input = text_input(
            &state.settings_ui.font_drafts[index],
            TextStyle::new(12.0, 400.0),
        )
        .key(format!("settings-general-font-{slug}"))
        .label(t(language, title_key).to_string())
        .w_full()
        .h(24.0)
        .padding(4.0)
        .radius(2.0)
        .fill(tokens.input_bg)
        .border(1.0, tokens.border)
        .color(tokens.text)
        .placeholder(t(language, "settingsFontDefault"), tokens.text_muted)
        .on_edit(move |s: &mut AppState| &mut s.settings_ui.font_drafts[index])
        .on_submit(move |s: &mut AppState, _tx: &mut rune::Tx| {
            dispatch(s, Action::SettingsFontCommit(index));
        });
        fonts_card = fonts_card.child(anchor_row(
            tokens,
            SettingsGroup::General,
            anchor,
            Some((
                reset_key,
                format_t(
                    language,
                    "settingsResetGroupToDefault",
                    &[("group", t(language, title_key))],
                ),
                !value.is_empty(),
                Action::SettingsResetRow(row_enum),
            )),
            col()
                .w_full()
                .gap(4.0)
                .child(txt(
                    t(language, title_key),
                    tokens.text_secondary,
                    12.0,
                    500.0,
                ))
                .child(hint(tokens, t(language, desc_key)))
                .child(input),
        ));
    }
    page = page.child(fonts_card);
    page
}
