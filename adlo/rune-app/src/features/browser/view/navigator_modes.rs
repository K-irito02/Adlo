use super::*;

pub(super) fn tabs_mode(state: &AppState, tokens: AdloTokens) -> El {
    let language = state.language;
    if state.browser.tabs.is_empty() {
        return col()
            .key("browser-nav-empty-tabs")
            .w_full()
            .padding(12.0)
            .child(hint(tokens, t(language, "browser.tabsEmpty")).key("browser-nav-empty"));
    }
    let active = state.browser.active_tab_id.clone();
    let mut list = col()
        .key("browser-nav-tabs-list")
        .w_full()
        .grow(1.0)
        .gap(1.0)
        .padding(4.0)
        .scroll(ScrollSpec::default());
    for (index, tab) in state.browser.tabs.iter().enumerate() {
        let selected = active.as_deref() == Some(tab.id.as_str());
        let title = display_title(&tab.title, &tab.url);
        let select_id = tab.id.clone();
        let close_id = tab.id.clone();
        let bookmark_id = tab.id.clone();
        let bookmark_url = tab.url.clone();
        let bookmark_title = title.clone();
        let bookmarked = is_url_bookmarked(&state.browser.bookmarks, &tab.url);
        let mut tab_row = row()
            .key(format!("browser-tab-nav-{index}"))
            .role("tab")
            .label(title.clone())
            .a11y_selected(selected)
            .focusable(true)
            .w_full()
            .h(27.0)
            .min_h(27.0)
            .px(6.0)
            .gap(4.0)
            .items_center()
            .radius(3.0)
            .fill(if selected {
                tokens.pressed
            } else {
                rune::Color::TRANSPARENT
            })
            .hover_fill(tokens.hover);
        if let Some(pixels) = state.browser.favicon_for_url(&tab.url) {
            tab_row = tab_row.child(favicon_image(
                format!("browser-tab-nav-favicon-{index}"),
                pixels,
                12.0,
            ));
        }
        let tab_row = tab_row
            .child(
                txt(
                    title,
                    if selected {
                        tokens.text
                    } else {
                        tokens.text_secondary
                    },
                    11.0,
                    400.0,
                )
                .grow(1.0)
                .truncate(),
            )
            .child(small_icon_button(
                tokens,
                format!("browser-tab-nav-bookmark-{index}"),
                &icons::BOOKMARK,
                t(language, "browser.bookmark").to_string(),
                bookmarked,
                20.0,
                move |s: &mut AppState| {
                    if is_url_bookmarked(&s.browser.bookmarks, &bookmark_url) {
                        dispatch(s, Action::BrowserBookmarkRemoveUrl(bookmark_url.clone()));
                    } else {
                        dispatch(
                            s,
                            Action::BrowserBookmarkToggle {
                                url: bookmark_url.clone(),
                                title: bookmark_title.clone(),
                            },
                        );
                    }
                },
            ))
            .child(small_icon_button(
                tokens,
                format!("browser-tab-nav-close-{index}"),
                &icons::CLOSE,
                t(language, "browser.closeTab").to_string(),
                false,
                20.0,
                move |s: &mut AppState| {
                    dispatch(
                        s,
                        Action::BrowserClose {
                            tab_id: close_id.clone(),
                        },
                    );
                },
            ))
            .on_press(move |s: &mut AppState| {
                let _ = &bookmark_id;
                dispatch(s, Action::BrowserSelectTab(select_id.clone()));
            });
        list = list.child(attach_nav_drag(tab_row, "tab", tab.id.clone()));
    }
    list
}

pub(super) fn bookmarks_mode(state: &AppState, tokens: AdloTokens) -> El {
    let language = state.language;
    let mut content = col()
        .key("browser-nav-bookmarks")
        .w_full()
        .grow(1.0)
        .gap(2.0)
        .padding(4.0)
        .scroll(ScrollSpec::default());
    if let Some(rename_row) = folder_rename_row(state, tokens) {
        content = content.child(rename_row);
    }
    if let Some(create_row) = new_folder_row(state, tokens) {
        content = content.child(create_row);
    }
    if let Some(message) = state.browser.bookmark_transfer_summary.clone() {
        content = content.child(
            row()
                .key("browser-bookmarks-transfer-summary")
                .w_full()
                .px(6.0)
                .py(4.0)
                .gap(4.0)
                .items_center()
                .radius(3.0)
                .fill(tokens.accent_soft)
                .child(txt(message, tokens.text, 11.0, 400.0).grow(1.0).wrap())
                .child(small_icon_button(
                    tokens,
                    "browser-bookmarks-transfer-dismiss".into(),
                    &icons::CLOSE,
                    t(language, "browser.bookmarkTransferDismiss").to_string(),
                    false,
                    20.0,
                    |s: &mut AppState| dispatch(s, Action::BrowserBookmarksTransferDismiss),
                )),
        );
    }
    if let Some(message) = state.browser.bookmark_transfer_error.clone() {
        content = content.child(
            row()
                .key("browser-bookmarks-transfer-error")
                .w_full()
                .px(6.0)
                .py(4.0)
                .gap(4.0)
                .items_center()
                .radius(3.0)
                .fill(tokens.danger_soft)
                .child(txt(message, tokens.danger, 11.0, 400.0).grow(1.0).wrap())
                .child(small_icon_button(
                    tokens,
                    "browser-bookmarks-transfer-error-dismiss".into(),
                    &icons::CLOSE,
                    t(language, "browser.bookmarkTransferDismiss").to_string(),
                    false,
                    20.0,
                    |s: &mut AppState| dispatch(s, Action::BrowserBookmarksTransferDismiss),
                )),
        );
    }

    let mut has_any = false;
    // Workspace bookmarks (grouped by workspace key).
    for (workspace_id, entries) in &state.browser.workspace_bookmarks {
        if entries.is_empty() {
            continue;
        }
        has_any = true;
        content = content.child(
            txt(
                format!(
                    "{} · {workspace_id}",
                    t(language, "browser.workspaceBookmarks")
                ),
                tokens.text_muted,
                10.0,
                600.0,
            )
            .key(format!("browser-workspace-{workspace_id}"))
            .padding(4.0),
        );
        for entry in entries {
            content = content.child(bookmark_entry_row(state, tokens, entry, false));
        }
    }
    // Custom folder tree.
    let has_folders = state.browser.folders.iter().any(|folder| {
        folder.parent_type.as_deref() != Some("workspace") && folder.parent_id.is_none()
    });
    if has_folders {
        has_any = true;
        content = content.child(folder_tree(state, tokens, None, 0));
    }
    // Global index entries not represented in any folder/workspace.
    let mut known: std::collections::BTreeSet<(String, String)> = std::collections::BTreeSet::new();
    for folder in &state.browser.folders {
        for entry in &folder.entries {
            known.insert((entry.url.clone(), entry.title.clone()));
        }
    }
    for entries in state.browser.workspace_bookmarks.values() {
        for entry in entries {
            known.insert((entry.url.clone(), entry.title.clone()));
        }
    }
    let ungrouped: Vec<&adlo_protocol::BrowserBookmarkIndexEntry> = state
        .browser
        .bookmarks
        .iter()
        .filter(|entry| !known.contains(&(entry.url.clone(), entry.title.clone())))
        .collect();
    if !ungrouped.is_empty() {
        has_any = true;
        content = content.child(
            txt(
                t(language, "browser.bookmarks"),
                tokens.text_muted,
                10.0,
                600.0,
            )
            .padding(4.0),
        );
        for (index, entry) in ungrouped.iter().enumerate() {
            let open_url = entry.url.clone();
            let remove_url = entry.url.clone();
            let new_url = entry.url.clone();
            let center_url = entry.url.clone();
            let title = if entry.title.trim().is_empty() {
                entry.url.clone()
            } else {
                entry.title.clone()
            };
            let leading = match state.browser.favicon_for_url(&entry.url) {
                Some(pixels) => favicon_image(
                    format!("browser-bookmark-index-favicon-{index}"),
                    pixels,
                    12.0,
                ),
                None => icon(&icons::BOOKMARK, 12.0).color(tokens.accent),
            };
            content = content.child(
                row()
                    .key(format!("browser-bookmark-index-{index}"))
                    .role("button")
                    .label(format!("{title} — {}", entry.url))
                    .focusable(true)
                    .w_full()
                    .h(26.0)
                    .min_h(26.0)
                    .px(6.0)
                    .gap(4.0)
                    .items_center()
                    .radius(3.0)
                    .hover_fill(tokens.hover)
                    .child(leading)
                    .child(txt(title, tokens.text, 11.0, 400.0).grow(1.0).truncate())
                    .child(small_icon_button(
                        tokens,
                        format!("browser-bookmark-index-newtab-{index}"),
                        &icons::PLUS,
                        t(language, "browser.openNewTab").to_string(),
                        false,
                        20.0,
                        move |s: &mut AppState| {
                            dispatch(
                                s,
                                Action::BrowserOpenUrl {
                                    url: new_url.clone(),
                                    mode: super::super::BrowserOpenMode::NewTab,
                                },
                            );
                        },
                    ))
                    .child(small_icon_button(
                        tokens,
                        format!("browser-bookmark-index-center-{index}"),
                        &icons::PANEL_RIGHT,
                        t(language, "browser.openCenter").to_string(),
                        false,
                        20.0,
                        move |s: &mut AppState| {
                            dispatch(
                                s,
                                Action::BrowserOpenUrl {
                                    url: center_url.clone(),
                                    mode: super::super::BrowserOpenMode::Center,
                                },
                            );
                        },
                    ))
                    .child(small_icon_button(
                        tokens,
                        format!("browser-bookmark-index-remove-{index}"),
                        &icons::TRASH,
                        t(language, "browser.unbookmark").to_string(),
                        false,
                        20.0,
                        move |s: &mut AppState| {
                            dispatch(s, Action::BrowserBookmarkRemoveUrl(remove_url.clone()));
                        },
                    ))
                    .on_press(move |s: &mut AppState| {
                        dispatch(
                            s,
                            Action::BrowserOpenUrl {
                                url: open_url.clone(),
                                mode: super::super::BrowserOpenMode::Current,
                            },
                        );
                    }),
            );
        }
    }
    if !has_any {
        content = content.child(
            hint(tokens, t(language, "browser.bookmarksEmpty"))
                .key("browser-nav-empty-bookmarks")
                .padding(8.0),
        );
    }
    content
}

pub(super) fn history_mode(state: &AppState, tokens: AdloTokens) -> El {
    let language = state.language;
    if state.browser.history.is_empty() {
        return col()
            .key("browser-nav-empty-history")
            .w_full()
            .padding(12.0)
            .gap(6.0)
            .child(hint(tokens, t(language, "browser.historyEmpty")))
            .child(hint(tokens, t(language, "browser.retentionHint")));
    }
    let mut list = col()
        .key("browser-nav-history")
        .w_full()
        .grow(1.0)
        .gap(1.0)
        .padding(4.0)
        .scroll(ScrollSpec::default());
    let mut current_day = String::new();
    for entry in &state.browser.history {
        let day = adlo_protocol::history_day_key(entry.visited_at);
        if day != current_day {
            current_day = day.clone();
            let day_key = day.clone();
            list = list.child(
                row()
                    .key(format!("browser-history-day-{day}"))
                    .w_full()
                    .h(22.0)
                    .px(4.0)
                    .gap(4.0)
                    .items_center()
                    .child(txt(day.clone(), tokens.text_muted, 10.0, 600.0).grow(1.0))
                    .child(small_icon_button(
                        tokens,
                        format!("browser-history-delete-day-{day}"),
                        &icons::TRASH,
                        t(language, "browser.deleteHistoryDay").to_string(),
                        false,
                        18.0,
                        move |s: &mut AppState| {
                            dispatch(
                                s,
                                Action::BrowserHistoryDeleteLevel {
                                    level: "day".into(),
                                    key: day_key.clone(),
                                },
                            );
                        },
                    )),
            );
        }
        let title = display_title(&entry.title, &entry.url);
        let open_url = entry.url.clone();
        let new_url = entry.url.clone();
        let center_url = entry.url.clone();
        let entry_id = entry.id.clone();
        list = list.child(
            row()
                .key(format!("browser-history-{}", entry.id))
                .role("button")
                .label(format!("{title} — {}", entry.url))
                .focusable(true)
                .w_full()
                .h(26.0)
                .min_h(26.0)
                .px(6.0)
                .gap(4.0)
                .items_center()
                .radius(3.0)
                .hover_fill(tokens.hover)
                .child(txt(title, tokens.text, 11.0, 400.0).grow(1.0).truncate())
                .child(small_icon_button(
                    tokens,
                    format!("browser-history-newtab-{}", entry.id),
                    &icons::PLUS,
                    t(language, "browser.openNewTab").to_string(),
                    false,
                    20.0,
                    move |s: &mut AppState| {
                        dispatch(
                            s,
                            Action::BrowserOpenUrl {
                                url: new_url.clone(),
                                mode: super::super::BrowserOpenMode::NewTab,
                            },
                        );
                    },
                ))
                .child(small_icon_button(
                    tokens,
                    format!("browser-history-center-{}", entry.id),
                    &icons::PANEL_RIGHT,
                    t(language, "browser.openCenter").to_string(),
                    false,
                    20.0,
                    move |s: &mut AppState| {
                        dispatch(
                            s,
                            Action::BrowserOpenUrl {
                                url: center_url.clone(),
                                mode: super::super::BrowserOpenMode::Center,
                            },
                        );
                    },
                ))
                .child(small_icon_button(
                    tokens,
                    format!("browser-history-delete-{}", entry.id),
                    &icons::TRASH,
                    t(language, "browser.deleteHistory").to_string(),
                    false,
                    20.0,
                    move |s: &mut AppState| {
                        dispatch(s, Action::BrowserHistoryDelete(entry_id.clone()));
                    },
                ))
                .on_press(move |s: &mut AppState| {
                    dispatch(
                        s,
                        Action::BrowserOpenUrl {
                            url: open_url.clone(),
                            mode: super::super::BrowserOpenMode::Current,
                        },
                    );
                }),
        );
    }
    list
}

pub(super) fn search_mode(state: &AppState, tokens: AdloTokens) -> El {
    let language = state.language;
    let mut pane = col()
        .key("browser-nav-search-pane")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(4.0)
        .padding(4.0);
    let input = text_input(&state.browser.nav_query, TextStyle::new(11.0, 400.0))
        .key("browser-nav-search")
        .label(t(language, "browser.navSearchPlaceholder").to_string())
        .w_full()
        .h(26.0)
        .min_h(26.0)
        .padding(4.0)
        .radius(3.0)
        .fill(tokens.input_bg)
        .border(1.0, tokens.border)
        .color(tokens.text)
        .placeholder(
            t(language, "browser.navSearchPlaceholder"),
            tokens.text_muted,
        )
        .on_edit(|s: &mut AppState| &mut s.browser.nav_query);
    pane = pane.child(input);
    if state.browser.nav_query.text.trim().is_empty() {
        return pane.child(
            hint(tokens, t(language, "browser.searchHint"))
                .key("browser-nav-search-hint")
                .padding(6.0),
        );
    }
    let results = state.browser.search_results();
    if results.is_empty() {
        return pane.child(
            hint(tokens, t(language, "browser.searchNoResults"))
                .key("browser-nav-search-empty")
                .padding(6.0),
        );
    }
    let mut list = col()
        .key("browser-nav-search-results")
        .w_full()
        .grow(1.0)
        .gap(1.0)
        .scroll(ScrollSpec::default());
    for (index, result) in results.iter().enumerate() {
        let title = if result.title.trim().is_empty() {
            result.url.clone()
        } else {
            result.title.clone()
        };
        let open_url = result.url.clone();
        let new_url = result.url.clone();
        let center_url = result.url.clone();
        let history_id = result.history_id.clone();
        let badge_label = t(language, result.source.label_key()).to_string();
        let badge_fill = match result.source {
            BrowserSearchSource::OpenTab => tokens.accent_soft,
            BrowserSearchSource::Bookmark => tokens.success_soft,
            BrowserSearchSource::History => tokens.hover,
        };
        let badge_fg = match result.source {
            BrowserSearchSource::OpenTab => tokens.accent,
            BrowserSearchSource::Bookmark => tokens.success,
            BrowserSearchSource::History => tokens.text_secondary,
        };
        let mut row_el = row()
            .key(format!("browser-search-result-{index}"))
            .role("button")
            .label(format!("{title} — {}", result.url))
            .focusable(true)
            .w_full()
            .h(28.0)
            .min_h(28.0)
            .px(6.0)
            .gap(4.0)
            .items_center()
            .radius(3.0)
            .hover_fill(tokens.hover)
            .child(txt(title, tokens.text, 11.0, 400.0).grow(1.0).truncate())
            .child(
                row()
                    .key(format!("browser-search-result-badge-{index}"))
                    .role("status")
                    .label(badge_label.clone())
                    .px(4.0)
                    .py(1.0)
                    .radius(2.0)
                    .fill(badge_fill)
                    .child(txt(badge_label, badge_fg, 9.0, 600.0)),
            )
            .child(small_icon_button(
                tokens,
                format!("browser-search-result-new-{index}"),
                &icons::PLUS,
                t(language, "browser.openNewTab").to_string(),
                false,
                20.0,
                move |s: &mut AppState| {
                    dispatch(
                        s,
                        Action::BrowserOpenUrl {
                            url: new_url.clone(),
                            mode: super::super::BrowserOpenMode::NewTab,
                        },
                    );
                },
            ))
            .child(small_icon_button(
                tokens,
                format!("browser-search-result-center-{index}"),
                &icons::PANEL_RIGHT,
                t(language, "browser.openCenter").to_string(),
                false,
                20.0,
                move |s: &mut AppState| {
                    dispatch(
                        s,
                        Action::BrowserOpenUrl {
                            url: center_url.clone(),
                            mode: super::super::BrowserOpenMode::Center,
                        },
                    );
                },
            ));
        if let Some(history_id) = history_id {
            row_el = row_el.child(small_icon_button(
                tokens,
                format!("browser-search-result-delete-{index}"),
                &icons::TRASH,
                t(language, "browser.deleteHistory").to_string(),
                false,
                20.0,
                move |s: &mut AppState| {
                    dispatch(s, Action::BrowserHistoryDelete(history_id.clone()));
                },
            ));
        }
        row_el = row_el.on_press(move |s: &mut AppState| {
            dispatch(
                s,
                Action::BrowserOpenUrl {
                    url: open_url.clone(),
                    mode: super::super::BrowserOpenMode::Current,
                },
            );
        });
        list = list.child(row_el);
    }
    pane.child(list)
}
