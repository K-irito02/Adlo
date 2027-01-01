use super::*;

pub(super) fn shortcuts_page(state: &AppState, tokens: AdloTokens) -> El {
    let language = state.language;
    let prefs = &state.preferences;
    let query = state.settings_ui.shortcut_search.text.clone();
    let capturing_search = matches!(
        state
            .settings_ui
            .shortcut_capture
            .as_ref()
            .map(|capture| &capture.target),
        Some(ShortcutCaptureTarget::Search)
    );
    let mut page = col()
        .key("settings-shortcuts")
        .role("region")
        .label(t(language, "settings.group.shortcuts").to_string())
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
                    "settings-shortcuts-reset-all",
                    format_t(
                        language,
                        "settingsResetGroupToDefault",
                        &[("group", t(language, "settings.group.shortcuts"))],
                    ),
                    !shortcuts::keybinds_at_default(prefs),
                    22.0,
                    |s| {
                        dispatch(
                            s,
                            Action::SettingsResetGroupRequested(SettingsGroup::Shortcuts),
                        )
                    },
                ))
                .child(txt(
                    t(language, "settings.group.shortcuts").to_string(),
                    tokens.text,
                    13.0,
                    600.0,
                )),
        );
    if let Some(status) = status_cards(state, tokens, language) {
        page = page.child(status);
    }

    // Search toolbar + keypress capture button.
    let search_input = text_input(
        &state.settings_ui.shortcut_search,
        TextStyle::new(12.0, 400.0),
    )
    .key("settings-shortcuts-search")
    .label(t(language, "settingsShortcutsSearchLabel").to_string())
    .grow(1.0)
    .min_w(0.0)
    .h(24.0)
    .padding(4.0)
    .radius(2.0)
    .fill(tokens.input_bg)
    .border(1.0, tokens.border)
    .color(tokens.text)
    .placeholder(
        if capturing_search {
            t(language, "settingsShortcutsSearchCapturing")
        } else {
            t(language, "settingsShortcutsSearchLabel")
        },
        tokens.text_muted,
    )
    .on_edit(|s: &mut AppState| &mut s.settings_ui.shortcut_search);
    let toolbar = row()
        .key("settings-shortcuts-toolbar")
        .w(190.0)
        .gap(4.0)
        .items_center()
        .child(search_input)
        .child(
            row()
                .key("settings-shortcuts-search-capture")
                .role("button")
                .label(t(language, "settingsShortcutsSearchByKeypress").to_string())
                .help(t(language, "settingsShortcutsSearchByKeypress").to_string())
                .a11y_selected(capturing_search)
                .focusable(true)
                .size(24.0, 24.0)
                .items_center()
                .justify_center()
                .radius(2.0)
                .fill(if capturing_search {
                    tokens.accent_soft
                } else {
                    rune::Color::TRANSPARENT
                })
                .hover_fill(tokens.hover)
                .child(icon(&icons::SEARCH, 12.0).color(tokens.text_secondary))
                .on_press(|s: &mut AppState| {
                    dispatch(s, Action::SettingsShortcutCaptureStart("__search__".into()));
                }),
        );
    page = page.child(toolbar);
    if let Some(capture) = &state.settings_ui.shortcut_capture {
        let target_label = match &capture.target {
            ShortcutCaptureTarget::Search => {
                t(language, "settingsShortcutsSearchLabel").to_string()
            }
            ShortcutCaptureTarget::Command(id) => shortcuts::command(id)
                .map(|command| t(language, command.title_key).to_string())
                .unwrap_or_else(|| id.clone()),
        };
        let preview = if capture.preview.is_empty() {
            t(language, "settingsShortcutsPressKeys").to_string()
        } else {
            capture.preview.clone()
        };
        page = page.child(
            row()
                .key("settings-shortcuts-capturing")
                .w_full()
                .gap(6.0)
                .items_center()
                .padding(6.0)
                .radius(3.0)
                .fill(tokens.accent_soft)
                .child(
                    txt(
                        format!("{target_label}: {preview}"),
                        tokens.accent,
                        11.0,
                        500.0,
                    )
                    .key("settings-shortcuts-capture-preview")
                    .grow(1.0),
                )
                .child(
                    row()
                        .key("settings-shortcuts-capture-cancel")
                        .role("button")
                        .label(t(language, "common.cancel").to_string())
                        .focusable(true)
                        .h(20.0)
                        .px(6.0)
                        .items_center()
                        .radius(2.0)
                        .hover_fill(tokens.hover)
                        .child(txt(
                            t(language, "common.cancel"),
                            tokens.text_secondary,
                            11.0,
                            400.0,
                        ))
                        .on_press(|s: &mut AppState| {
                            dispatch(s, Action::SettingsShortcutCaptureCancel)
                        }),
                ),
        );
    }
    if let Some(warning) = &state.settings_ui.shortcut_warning {
        page = page.child(
            row()
                .key("settings-shortcuts-warning")
                .role("status")
                .label(warning.clone())
                .w_full()
                .padding(6.0)
                .radius(3.0)
                .fill(tokens.warning_soft)
                .child(txt(warning.clone(), tokens.warning, 11.0, 500.0).wrap()),
        );
    }

    let active_id = match state
        .settings_ui
        .shortcut_capture
        .as_ref()
        .map(|c| &c.target)
    {
        Some(ShortcutCaptureTarget::Command(id)) => Some(id.clone()),
        _ => None,
    };
    let mut rendered = 0usize;
    for group in CommandGroup::ALL {
        let commands: Vec<&CommandDef> = shortcuts::DEFAULT_COMMANDS
            .iter()
            .filter(|command| command.group == group)
            .filter(|command| {
                shortcuts::matches_shortcut_query(
                    command,
                    prefs,
                    t(language, command.title_key),
                    &query,
                )
            })
            .collect();
        if commands.is_empty() {
            continue;
        }
        rendered += commands.len();
        let group_default = shortcuts::is_group_at_default(prefs, group);
        let mut section = col()
            .key(format!("settings-shortcuts-group-{}", group.key()))
            .w_full()
            .gap(4.0);
        section = section.child(
            row()
                .w_full()
                .gap(6.0)
                .items_center()
                .child(reset_icon_button(
                    tokens,
                    format!("settings-shortcuts-reset-group-{}", group.key()),
                    format_t(
                        language,
                        "settingsResetGroupToDefault",
                        &[("group", t(language, group.label_key()))],
                    ),
                    !group_default,
                    22.0,
                    move |s| {
                        dispatch(s, Action::SettingsShortcutResetGroup(group));
                    },
                ))
                .child(txt(
                    t(language, group.label_key()).to_string(),
                    tokens.text_secondary,
                    12.0,
                    500.0,
                )),
        );
        let mut card = card(tokens, &format!("settings-shortcuts-card-{}", group.key()))
            .gap(2.0)
            .padding(8.0);
        for command in commands {
            let id = command.id.to_string();
            let current = shortcuts::effective_binding(prefs, command.id);
            let default_binding = command.default_keybind.unwrap_or("none").to_string();
            let is_default = current == default_binding;
            let title = t(language, command.title_key).to_string();
            let recording = active_id.as_deref() == Some(command.id);
            let control_label = if recording {
                t(language, "settingsShortcutsPressKeys").to_string()
            } else if current == "none" {
                t(language, "settingsShortcutsUnassigned").to_string()
            } else {
                shortcuts::format_keybind(&current)
            };
            let reset_label = format_t(
                language,
                "settingsShortcutsResetOneFor",
                &[("name", &title)],
            );
            let press_id = id.clone();
            let reset_id = id.clone();
            let command_row = row()
                .key(format!("settings-shortcuts-row-{}", command.id))
                .w(190.0)
                .h(28.0)
                .gap(4.0)
                .items_center()
                .child(
                    txt(title.clone(), tokens.text, 12.0, 400.0)
                        .grow(1.0)
                        .min_w(0.0)
                        .truncate(),
                )
                .child(
                    row()
                        .key(format!("settings-shortcuts-reset-{}", command.id))
                        .role("button")
                        .label(reset_label.clone())
                        .help(reset_label)
                        .focusable(!is_default)
                        .disabled(is_default)
                        .size(20.0, 20.0)
                        .items_center()
                        .justify_center()
                        .radius(2.0)
                        .hover_fill(tokens.hover)
                        .layer_opacity(if is_default { 0.35 } else { 1.0 })
                        .child(icon(&icons::REFRESH, 11.0).color(tokens.text_secondary))
                        .on_press(move |s: &mut AppState| {
                            dispatch(s, Action::SettingsShortcutResetOne(reset_id.clone()));
                        }),
                )
                .child(
                    row()
                        .key(format!("settings-shortcuts-keybind-{}", command.id))
                        .role("button")
                        .label(control_label.clone())
                        .a11y_selected(recording)
                        .focusable(true)
                        .min_w(62.0)
                        .h(22.0)
                        .px(6.0)
                        .items_center()
                        .justify_center()
                        .radius(3.0)
                        .fill(if recording {
                            tokens.accent_soft
                        } else {
                            tokens.surface_raised
                        })
                        .border(
                            1.0,
                            if recording {
                                tokens.accent
                            } else {
                                tokens.border
                            },
                        )
                        .hover_fill(tokens.hover)
                        .child(txt(
                            control_label,
                            if recording {
                                tokens.accent
                            } else if current == "none" {
                                tokens.text_muted
                            } else {
                                tokens.text
                            },
                            11.0,
                            500.0,
                        ))
                        .on_press(move |s: &mut AppState| {
                            dispatch(s, Action::SettingsShortcutCaptureStart(press_id.clone()));
                        }),
                );
            card = card.child(
                col()
                    .key(format!("settings-anchor-shortcuts-{}", command.id))
                    .w_full()
                    .child(command_row),
            );
        }
        section = section.child(card);
        page = page.child(section);
    }
    if rendered == 0 {
        page = page
            .child(hint(tokens, t(language, "settingsNoResults")).key("settings-shortcuts-empty"));
    }
    page
}
