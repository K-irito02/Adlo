use super::*;

pub(super) fn status_cards(state: &AppState, tokens: AdloTokens, language: Language) -> Option<El> {
    if let Some(error) = &state.preferences_error {
        Some(
            card(tokens, "settings-preferences-error-card")
                .child(txt(
                    t(language, "common.unavailable"),
                    tokens.danger,
                    12.0,
                    600.0,
                ))
                .child(hint(tokens, error.clone()))
                .child(button_sm::<AppState>(
                    tokens,
                    "settings-preferences-retry",
                    t(language, "common.retry"),
                    false,
                    true,
                    |s| dispatch(s, Action::RetryBootstrap),
                )),
        )
    } else if !state.preferences_loaded {
        Some(
            col()
                .key("settings-general-loading")
                .child(hint(tokens, t(language, "common.loading"))),
        )
    } else {
        None
    }
}

pub(super) fn search_history_card(state: &AppState, tokens: AdloTokens) -> El {
    let language = state.language;
    let mut card_el = col()
        .key("settings-search-history")
        .role("group")
        .label(t(language, "settingsSearchHistory").to_string())
        .w(210.0)
        .gap(4.0)
        .padding(8.0)
        .radius(6.0)
        .fill(tokens.surface)
        .border(1.0, tokens.border)
        .child(
            row()
                .w_full()
                .items_center()
                .justify_between()
                .child(txt(
                    t(language, "settingsSearchHistory"),
                    tokens.text_secondary,
                    11.0,
                    500.0,
                ))
                .child(
                    row()
                        .key("settings-search-history-clear")
                        .role("button")
                        .label(t(language, "settingsSearchHistoryClear").to_string())
                        .focusable(true)
                        .h(20.0)
                        .px(6.0)
                        .items_center()
                        .radius(2.0)
                        .hover_fill(tokens.hover)
                        .child(txt(
                            t(language, "settingsSearchHistoryClear"),
                            tokens.text_secondary,
                            11.0,
                            400.0,
                        ))
                        .on_press(|s: &mut AppState| {
                            dispatch(s, Action::SettingsSearchHistoryClear)
                        }),
                ),
        );
    for (index, item) in state.settings_ui.history.iter().enumerate() {
        let value = item.clone();
        let remove_value = value.clone();
        let remove_label = format_t(
            language,
            "settingsSearchHistoryRemoveLabel",
            &[("name", &value)],
        );
        card_el = card_el.child(
            row()
                .key(format!("settings-search-history-item-{index}"))
                .role("button")
                .label(value.clone())
                .focusable(true)
                .w(190.0)
                .h(24.0)
                .items_center()
                .gap(4.0)
                .px(4.0)
                .radius(2.0)
                .hover_fill(tokens.hover)
                .child(
                    txt(value.clone(), tokens.text, 12.0, 400.0)
                        .grow(1.0)
                        .truncate(),
                )
                .on_press(move |s: &mut AppState| {
                    dispatch(s, Action::SettingsSearchHistoryPick(value.clone()))
                })
                .child(
                    row()
                        .key(format!("settings-search-history-remove-{index}"))
                        .role("button")
                        .label(remove_label)
                        .help(t(language, "settingsSearchHistoryRemoveTitle").to_string())
                        .focusable(true)
                        .size(18.0, 18.0)
                        .items_center()
                        .justify_center()
                        .radius(2.0)
                        .hover_fill(tokens.hover)
                        .child(icon(&icons::TRASH, 11.0).color(tokens.text_muted))
                        .on_press(move |s: &mut AppState| {
                            dispatch(s, Action::SettingsSearchHistoryRemove(remove_value.clone()))
                        }),
                ),
        );
    }
    card_el
}

pub(super) fn search_results(state: &AppState, tokens: AdloTokens) -> El {
    let language = state.language;
    let index = search::build_index(language, &state.preferences);
    let entries = search::filter_index(&index, &state.settings_search.text);
    let mut results = col()
        .key("settings-search-results")
        .w_full()
        .gap(2.0)
        .padding(12.0);
    if entries.is_empty() {
        return results
            .child(hint(tokens, t(language, "settings.searchEmpty")).key("settings-search-empty"));
    }
    let selected = state
        .settings_ui
        .search_index
        .min(entries.len().saturating_sub(1));
    for (position, entry) in entries.iter().enumerate() {
        results = results.child(search_result_row(
            state,
            tokens,
            entry,
            position == selected,
        ));
    }
    results
}

pub(super) fn search_result_row(
    state: &AppState,
    tokens: AdloTokens,
    entry: &SearchEntry,
    selected: bool,
) -> El {
    let language = state.language;
    let query = state.settings_search.text.clone();
    let group = entry.group;
    let anchor = entry.anchor.clone();
    let is_group = entry.is_group;
    let detail = search::matched_detail(entry, &query);
    let mut row_el = row()
        .key(entry.result_key())
        .role("button")
        .label(entry.label.clone())
        .a11y_selected(selected)
        .focusable(true)
        .w_full()
        .gap(8.0)
        .padding(6.0)
        .items_center()
        .radius(4.0)
        .fill(if selected {
            tokens.pressed
        } else {
            rune::Color::TRANSPARENT
        })
        .hover_fill(tokens.hover)
        .press_fill(tokens.pressed)
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(2.0)
                .child(txt(entry.label.clone(), tokens.text, 12.0, 500.0))
                .child(txt(
                    t(language, group.label_key()),
                    tokens.text_muted,
                    10.0,
                    400.0,
                )),
        );
    if let Some(detail) = detail {
        row_el = row_el.child(txt(detail, tokens.text_secondary, 11.0, 400.0).truncate());
    }
    row_el.on_press(move |s: &mut AppState| {
        dispatch(
            s,
            Action::SettingsSearchActivate {
                group,
                anchor: anchor.clone(),
                is_group,
            },
        )
    })
}
