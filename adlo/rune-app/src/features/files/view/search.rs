use super::*;

pub(super) fn search_panel(state: &AppState, tokens: AdloTokens) -> El {
    let language = state.language;
    let input = text_input(&state.files.search, TextStyle::new(12.0, 400.0))
        .key("files-search-input")
        .label(t(language, "workspace.searchPlaceholder").to_string())
        .grow(1.0)
        .min_w(0.0)
        .h(26.0)
        .padding(4.0)
        .radius(2.0)
        .fill(tokens.input_bg)
        .border(1.0, tokens.border)
        .color(tokens.text)
        .placeholder(
            t(language, "workspace.searchPlaceholder"),
            tokens.text_muted,
        )
        .on_edit(|s: &mut AppState| &mut s.files.search)
        .on_submit(|s: &mut AppState, _tx: &mut rune::Tx| {
            dispatch(s, Action::WorkspaceSearchSubmitted);
        });
    let mut first = row()
        .key("files-search")
        .w_full()
        .px(8.0)
        .pt(6.0)
        .pb(2.0)
        .gap(4.0)
        .items_center()
        .child(input)
        .child(icon_button(
            tokens,
            "files-search-submit",
            &icons::SEARCH,
            t(language, "workspace.searchSubmit"),
            |s: &mut AppState, _tx: &mut rune::Tx| dispatch(s, Action::WorkspaceSearchSubmitted),
        ));
    if !state.files.search.text.is_empty()
        || state.files.name_hits.is_some()
        || state.files.content_hits.is_some()
        || state.files.search_error.is_some()
    {
        first = first.child(icon_button(
            tokens,
            "files-search-clear",
            &icons::CLOSE,
            t(language, "workspace.searchClear"),
            |s: &mut AppState, _tx: &mut rune::Tx| dispatch(s, Action::WorkspaceSearchClear),
        ));
    }
    let modes = row()
        .key("files-search-modes")
        .w_full()
        .gap(4.0)
        .items_center()
        .child(small_button(
            tokens,
            "files-search-mode-names",
            t(language, "workspace.searchNames"),
            state.files.search_mode == FilesSearchMode::FileNames,
            true,
            |s: &mut AppState, _tx: &mut rune::Tx| {
                dispatch(
                    s,
                    Action::WorkspaceSearchModeSelected(FilesSearchMode::FileNames),
                )
            },
        ))
        .child(small_button(
            tokens,
            "files-search-mode-content",
            t(language, "workspace.searchContent"),
            state.files.search_mode == FilesSearchMode::Content,
            true,
            |s: &mut AppState, _tx: &mut rune::Tx| {
                dispatch(
                    s,
                    Action::WorkspaceSearchModeSelected(FilesSearchMode::Content),
                )
            },
        ));
    let mut options = col()
        .key("files-search-options")
        .w_full()
        .px(8.0)
        .pb(4.0)
        .gap(4.0)
        .child(modes);
    if state.files.search_mode == FilesSearchMode::Content {
        options = options.child(
            row()
                .key("files-search-toggles")
                .w_full()
                .gap(4.0)
                .items_center()
                .child(small_button(
                    tokens,
                    "files-search-match-case",
                    t(language, "workspace.matchCaseShort"),
                    state.files.search_match_case,
                    true,
                    |s: &mut AppState, _tx: &mut rune::Tx| {
                        dispatch(s, Action::WorkspaceSearchMatchCaseToggle)
                    },
                ))
                .child(small_button(
                    tokens,
                    "files-search-whole-word",
                    t(language, "workspace.wholeWordShort"),
                    state.files.search_whole_word,
                    true,
                    |s: &mut AppState, _tx: &mut rune::Tx| {
                        dispatch(s, Action::WorkspaceSearchWholeWordToggle)
                    },
                ))
                .child(small_button(
                    tokens,
                    "files-search-use-regex",
                    t(language, "workspace.regexShort"),
                    state.files.search_use_regex,
                    true,
                    |s: &mut AppState, _tx: &mut rune::Tx| {
                        dispatch(s, Action::WorkspaceSearchUseRegexToggle)
                    },
                )),
        );
    }
    let mut panel = col()
        .key("files-search-panel")
        .w_full()
        .gap(0.0)
        .child(first)
        .child(options);
    let exclude = text_input(&state.files.search_exclude, TextStyle::new(11.0, 400.0))
        .key("files-search-exclude")
        .label(t(language, "workspace.excludePlaceholder").to_string())
        .w_full()
        .h(26.0)
        .padding(4.0)
        .radius(2.0)
        .fill(tokens.input_bg)
        .border(1.0, tokens.border)
        .color(tokens.text)
        .placeholder(
            t(language, "workspace.excludePlaceholder"),
            tokens.text_muted,
        )
        .on_edit(|s: &mut AppState| &mut s.files.search_exclude);
    panel = panel.child(
        row()
            .key("files-search-exclude-row")
            .w_full()
            .px(8.0)
            .pb(4.0)
            .child(exclude),
    );
    if let Some(error) = &state.files.search_error {
        panel = panel.child(
            row()
                .key("files-search-error")
                .w_full()
                .px(8.0)
                .pb(4.0)
                .child(txt(error.clone(), tokens.danger, 11.0, 400.0).wrap()),
        );
    }
    panel
}

pub(super) fn navigator_search_results(state: &AppState, tokens: AdloTokens) -> El {
    let language = state.language;
    let files = &state.files;
    if files.search_loading {
        return row()
            .key("files-search-loading")
            .w_full()
            .px(8.0)
            .py(4.0)
            .gap(6.0)
            .items_center()
            .child(hint(tokens, t(language, "workspace.searching")))
            .child(small_button(
                tokens,
                "files-search-cancel",
                t(language, "workspace.cancel"),
                false,
                true,
                |s: &mut AppState, _tx: &mut rune::Tx| {
                    dispatch(s, Action::WorkspaceSearchCancel);
                },
            ));
    }
    let mut body = col().key("files-search-results").w_full().gap(0.0);
    let mut count = None;
    if let Some(response) = &files.name_hits {
        count = Some(response.hits.len());
        if response.hits.is_empty() {
            body = body.child(result_note(
                tokens,
                "files-search-empty",
                t(language, "workspace.searchEmpty"),
            ));
        }
        for (index, hit) in response.hits.iter().enumerate() {
            body = body.child(
                row()
                    .key(format!("files-search-hit-{index}"))
                    .w_full()
                    .h(24.0)
                    .px(8.0)
                    .items_center()
                    .child(
                        txt(hit.path.clone(), tokens.text_secondary, 11.0, 400.0)
                            .grow(1.0)
                            .truncate(),
                    ),
            );
        }
        if response.has_more {
            body = body.child(search_more_control(tokens, language));
        }
    } else if let Some(response) = &files.content_hits {
        count = Some(response.hits.len());
        if response.hits.is_empty() {
            body = body.child(result_note(
                tokens,
                "files-search-empty",
                t(language, "workspace.searchEmpty"),
            ));
        }
        for (index, hit) in response.hits.iter().enumerate() {
            body = body.child(
                col()
                    .key(format!("files-search-hit-{index}"))
                    .w_full()
                    .px(8.0)
                    .py(2.0)
                    .gap(0.0)
                    .child(txt(
                        format!("{}:{}", hit.path, hit.line),
                        tokens.text,
                        10.0,
                        600.0,
                    ))
                    .child(txt(hit.preview.clone(), tokens.text_secondary, 10.0, 400.0).truncate()),
            );
        }
        if response.has_more {
            body = body.child(search_more_control(tokens, language));
        }
    } else {
        body = body.child(result_note(
            tokens,
            "files-search-hint",
            if files.search.text.trim().is_empty() {
                t(language, "workspace.searchHint")
            } else {
                t(language, "workspace.searching")
            },
        ));
    }
    let mut root = col()
        .key("files-search-results-scroll")
        .w_full()
        .grow(1.0)
        .min_h(0.0);
    if let Some(count) = count {
        root = root.child(
            row()
                .key("files-search-results-header")
                .w_full()
                .h(26.0)
                .px(8.0)
                .items_center()
                .border_sides([0.0, 0.0, 1.0, 0.0], tokens.border_subtle)
                .child(
                    txt(
                        format!("{} · {count}", t(language, "workspace.searchResults")),
                        tokens.text_secondary,
                        11.0,
                        600.0,
                    )
                    .truncate(),
                ),
        );
    }
    root.scroll(ScrollSpec::default()).child(body)
}
