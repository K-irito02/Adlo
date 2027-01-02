use super::*;

pub(super) fn browser_navigator_header(state: &AppState, tokens: AdloTokens) -> El {
    let language = state.language;
    let mode = state.shell.browser_navigator_mode;
    let all_expanded = !state.browser.folders.is_empty()
        && state.browser.folders.iter().all(|folder| {
            state
                .browser
                .nav_expanded
                .get(&folder.id)
                .copied()
                .unwrap_or(true)
        });
    let expand_label = if all_expanded {
        t(language, "browser.collapseAll")
    } else {
        t(language, "browser.expandAll")
    };
    let mut header = row()
        .key("browser-navigator-header")
        .role("toolbar")
        .label(t(language, "browser.navigator").to_string())
        .w_full()
        .h(32.0)
        .min_h(32.0)
        .px(6.0)
        .gap(2.0)
        .items_center()
        .border_sides([0.0, 0.0, 1.0, 0.0], tokens.border_subtle)
        .child(small_icon_button(
            tokens,
            "browser-nav-expand-toggle".into(),
            if all_expanded {
                &icons::FOLD_VERTICAL
            } else {
                &icons::UNFOLD_VERTICAL
            },
            expand_label.to_string(),
            false,
            24.0,
            move |s: &mut AppState| {
                if all_expanded {
                    dispatch(s, Action::BrowserNavCollapseAll);
                } else {
                    dispatch(s, Action::BrowserNavExpandAll);
                }
            },
        ))
        .child(
            txt(
                t(language, "browser.navigator"),
                tokens.text_secondary,
                11.0,
                600.0,
            )
            .grow(1.0)
            .truncate(),
        );
    let modes = [
        (
            BrowserNavMode::Tabs,
            "browser-nav-mode-tabs",
            "browser.navModeTabs",
            &icons::LIST,
        ),
        (
            BrowserNavMode::Bookmarks,
            "browser-nav-mode-bookmarks",
            "browser.navModeBookmarks",
            &icons::FOLDER,
        ),
        (
            BrowserNavMode::History,
            "browser-nav-mode-history",
            "browser.navModeHistory",
            &icons::FILE_TEXT,
        ),
        (
            BrowserNavMode::Search,
            "browser-nav-mode-search",
            "browser.navModeSearch",
            &icons::SEARCH,
        ),
    ];
    for (target, key, label_key, glyph) in modes {
        let label = t(language, label_key).to_string();
        header = header.child(small_icon_button(
            tokens,
            key.into(),
            glyph,
            label,
            mode == target,
            24.0,
            move |s: &mut AppState| {
                dispatch(s, Action::BrowserNavigatorModeSelected(target));
            },
        ));
    }
    header
}

pub(super) fn navigator_actions(state: &AppState, tokens: AdloTokens) -> Option<El> {
    let language = state.language;
    let mode = state.shell.browser_navigator_mode;
    let mut row = row()
        .key("browser-nav-actions")
        .w_full()
        .h(28.0)
        .min_h(28.0)
        .px(6.0)
        .gap(4.0)
        .items_center()
        .border_sides([0.0, 0.0, 1.0, 0.0], tokens.border_subtle);
    match mode {
        BrowserNavMode::Tabs => {
            row = row
                .child(link_button(
                    tokens,
                    "browser-nav-close-others".into(),
                    t(language, "browser.closeOtherTabs").to_string(),
                    !state.browser.tabs.is_empty(),
                    false,
                    |s: &mut AppState| {
                        dispatch(s, Action::BrowserCloseOthers { keep_tab_id: None });
                    },
                ))
                .child(link_button(
                    tokens,
                    "browser-nav-close-all".into(),
                    t(language, "browser.closeAllTabs").to_string(),
                    !state.browser.tabs.is_empty(),
                    false,
                    |s: &mut AppState| dispatch(s, Action::BrowserCloseAll),
                ));
        }
        BrowserNavMode::Bookmarks => {
            let selected = state.shell.browser_selected_folder_id.clone();
            row = row
                .child(link_button(
                    tokens,
                    "browser-nav-new-folder".into(),
                    t(language, "browser.newFolder").to_string(),
                    true,
                    false,
                    move |s: &mut AppState| {
                        dispatch(
                            s,
                            Action::BrowserNewFolderStart {
                                parent_id: selected.clone(),
                            },
                        );
                    },
                ))
                .child(link_button(
                    tokens,
                    "browser-nav-delete-all".into(),
                    t(language, "browser.deleteAllBookmarks").to_string(),
                    !state.browser.bookmarks.is_empty()
                        || !state.browser.folders.is_empty()
                        || !state.browser.workspace_bookmarks.is_empty(),
                    false,
                    |s: &mut AppState| dispatch(s, Action::BrowserDeleteAllBookmarksRequest),
                ))
                .child(link_button_tx(
                    tokens,
                    "browser-nav-import-bookmarks".into(),
                    t(language, "browser.importBookmarks").to_string(),
                    true,
                    |s: &mut AppState, tx: &mut rune::Tx| {
                        let title = t(s.language, "browser.importBookmarks").to_string();
                        let filter = t(s.language, "browser.bookmarksFileFilter").to_string();
                        tx.open_file(
                            FileDialogOptions {
                                title,
                                filters: vec![(filter, vec!["html".into(), "htm".into()])],
                                ..Default::default()
                            },
                            |state: &mut AppState,
                             result: rune::FileDialogResult,
                             _tx: &mut rune::Tx| match result {
                                Ok(Some(path)) => dispatch(
                                    state,
                                    Action::BrowserBookmarksImportFile(
                                        path.to_string_lossy().into_owned(),
                                    ),
                                ),
                                Ok(None) => {}
                                Err(error) => dispatch(
                                    state,
                                    Action::BrowserBookmarksTransferFailed(error.to_string()),
                                ),
                            },
                        );
                    },
                ))
                .child(link_button_tx(
                    tokens,
                    "browser-nav-export-bookmarks".into(),
                    t(language, "browser.exportBookmarks").to_string(),
                    !state.browser.bookmarks.is_empty()
                        || !state.browser.folders.is_empty()
                        || !state.browser.workspace_bookmarks.is_empty(),
                    |s: &mut AppState, tx: &mut rune::Tx| {
                        let title = t(s.language, "browser.exportBookmarks").to_string();
                        let filter = t(s.language, "browser.bookmarksFileFilter").to_string();
                        tx.save_file(
                            FileDialogOptions {
                                title,
                                file_name: Some("bookmarks.html".into()),
                                filters: vec![(filter, vec!["html".into(), "htm".into()])],
                                ..Default::default()
                            },
                            |state: &mut AppState,
                             result: rune::FileDialogResult,
                             _tx: &mut rune::Tx| match result {
                                Ok(Some(path)) => dispatch(
                                    state,
                                    Action::BrowserBookmarksExportFile(
                                        path.to_string_lossy().into_owned(),
                                    ),
                                ),
                                Ok(None) => {}
                                Err(error) => dispatch(
                                    state,
                                    Action::BrowserBookmarksTransferFailed(error.to_string()),
                                ),
                            },
                        );
                    },
                ));
        }
        BrowserNavMode::History => {
            row = row.child(link_button(
                tokens,
                "browser-nav-clear-history".into(),
                t(language, "browser.clearHistory").to_string(),
                !state.browser.history.is_empty(),
                false,
                |s: &mut AppState| dispatch(s, Action::BrowserHistoryClear),
            ));
        }
        BrowserNavMode::Search => {
            let scope = state.browser.nav_scope;
            for (target, key, label_key) in [
                (
                    BrowserSearchScope::All,
                    "browser-nav-scope-all",
                    "browser.searchAll",
                ),
                (
                    BrowserSearchScope::Bookmarks,
                    "browser-nav-scope-bookmarks",
                    "browser.searchBookmarks",
                ),
                (
                    BrowserSearchScope::History,
                    "browser-nav-scope-history",
                    "browser.searchHistory",
                ),
            ] {
                row = row.child(link_button(
                    tokens,
                    key.into(),
                    t(language, label_key).to_string(),
                    true,
                    scope == target,
                    move |s: &mut AppState| dispatch(s, Action::BrowserNavScopeSelected(target)),
                ));
            }
        }
    }
    Some(row)
}

pub(super) fn bookmark_entry_row(
    state: &AppState,
    tokens: AdloTokens,
    entry: &adlo_protocol::BrowserBookmarkEntry,
    unbookmarked: bool,
) -> El {
    let language = state.language;
    let title = if entry.title.trim().is_empty() {
        entry.url.clone()
    } else {
        entry.title.clone()
    };
    let open_url = entry.url.clone();
    let new_url = entry.url.clone();
    let center_url = entry.url.clone();
    let remove_id = entry.id.clone();
    let remove_url = entry.url.clone();
    let star_url = entry.url.clone();
    let star_title = entry.title.clone();
    let star = is_url_bookmarked(&state.browser.bookmarks, &entry.url);
    let leading = match state.browser.favicon_for_url(&entry.url) {
        Some(pixels) => favicon_image(
            format!("browser-bookmark-favicon-{}", entry.id),
            pixels,
            12.0,
        ),
        None => icon(&icons::FOLDER, 12.0).color(tokens.text_muted),
    };
    let entry_row = row()
        .key(format!("browser-bookmark-{}", entry.id))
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
            format!("browser-bookmark-newtab-{}", entry.id),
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
            format!("browser-bookmark-center-{}", entry.id),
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
            format!("browser-bookmark-remove-{}", entry.id),
            &icons::TRASH,
            t(language, "browser.remove").to_string(),
            false,
            20.0,
            move |s: &mut AppState| {
                if unbookmarked {
                    dispatch(s, Action::BrowserBookmarkRemoveUrl(remove_url.clone()));
                } else {
                    dispatch(
                        s,
                        Action::BrowserBookmarkRemove {
                            id: remove_id.clone(),
                            url: remove_url.clone(),
                        },
                    );
                }
            },
        ))
        .child(small_icon_button(
            tokens,
            format!("browser-bookmark-toggle-{}", entry.id),
            &icons::BOOKMARK,
            t(
                language,
                if star {
                    "browser.unbookmark"
                } else {
                    "browser.bookmark"
                },
            )
            .to_string(),
            star,
            20.0,
            move |s: &mut AppState| {
                if is_url_bookmarked(&s.browser.bookmarks, &star_url) {
                    dispatch(s, Action::BrowserBookmarkRemoveUrl(star_url.clone()));
                } else {
                    dispatch(
                        s,
                        Action::BrowserBookmarkToggle {
                            url: star_url.clone(),
                            title: star_title.clone(),
                        },
                    );
                }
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
        });
    attach_nav_drag(entry_row, "bookmark", entry.id.clone())
}

pub(super) fn folder_tree(
    state: &AppState,
    tokens: AdloTokens,
    parent_id: Option<&str>,
    depth: usize,
) -> El {
    let language = state.language;
    let mut tree = col().w_full().gap(1.0);
    let selected_folder = state.shell.browser_selected_folder_id.clone();
    let folders: Vec<&adlo_protocol::BrowserBookmarkFolder> = state
        .browser
        .folders
        .iter()
        .filter(|folder| {
            folder.parent_type.as_deref() != Some("workspace")
                && folder.parent_id.as_deref() == parent_id
        })
        .collect();
    for folder in folders {
        let id = folder.id.clone();
        let name = folder.name.clone();
        let expanded = state.browser.nav_expanded.get(&id).copied().unwrap_or(true);
        let selected = selected_folder.as_deref() == Some(id.as_str());
        let toggle_id = id.clone();
        let delete_id = id.clone();
        let rename_id = id.clone();
        let row = row()
            .key(format!("browser-folder-{id}"))
            .role("treeitem")
            .label(name.clone())
            .a11y_selected(selected)
            .focusable(true)
            .w_full()
            .h(26.0)
            .min_h(26.0)
            .pl(6.0 + depth as f32 * 12.0)
            .pr(4.0)
            .gap(3.0)
            .items_center()
            .radius(3.0)
            .fill(if selected {
                tokens.hover
            } else {
                rune::Color::TRANSPARENT
            })
            .hover_fill(tokens.hover)
            .child(small_icon_button(
                tokens,
                format!("browser-folder-toggle-{id}"),
                if expanded {
                    &icons::CHEVRON_DOWN
                } else {
                    &icons::CHEVRON_RIGHT
                },
                t(
                    language,
                    if expanded {
                        "browser.collapseAll"
                    } else {
                        "browser.expandAll"
                    },
                )
                .to_string(),
                false,
                18.0,
                move |s: &mut AppState| {
                    dispatch(s, Action::BrowserNavFolderToggle(toggle_id.clone()));
                },
            ))
            .child(
                icon(
                    if expanded {
                        &icons::FOLDER_OPEN
                    } else {
                        &icons::FOLDER
                    },
                    12.0,
                )
                .color(tokens.text_secondary),
            )
            .child(
                txt(
                    name,
                    tokens.text,
                    11.0,
                    if selected { 600.0 } else { 400.0 },
                )
                .grow(1.0)
                .truncate(),
            )
            .child(small_icon_button(
                tokens,
                format!("browser-folder-rename-{id}"),
                &icons::EDIT,
                t(language, "browser.rename").to_string(),
                false,
                18.0,
                move |s: &mut AppState| {
                    dispatch(s, Action::BrowserFolderRenameStart(rename_id.clone()));
                },
            ))
            .child(small_icon_button(
                tokens,
                format!("browser-folder-delete-{id}"),
                &icons::TRASH,
                t(language, "browser.delete").to_string(),
                false,
                18.0,
                move |s: &mut AppState| {
                    dispatch(s, Action::BrowserFolderDelete(delete_id.clone()));
                },
            ))
            .on_press(move |s: &mut AppState| {
                dispatch(s, Action::BrowserNavFolderSelect(Some(id.clone())));
            });
        tree = tree.child(attach_nav_drag(row, "folder", folder.id.clone()));
        if expanded {
            if !folder.entries.is_empty() {
                let mut entries_col = col().w_full().gap(1.0).pl(18.0);
                for entry in &folder.entries {
                    entries_col =
                        entries_col.child(bookmark_entry_row(state, tokens, entry, false));
                }
                tree = tree.child(entries_col);
            }
            let has_child_folders = state.browser.folders.iter().any(|candidate| {
                candidate.parent_id.as_deref() == Some(folder.id.as_str())
                    && candidate.parent_type.as_deref() != Some("workspace")
            });
            if has_child_folders {
                tree = tree.child(folder_tree(
                    state,
                    tokens,
                    Some(folder.id.as_str()),
                    depth + 1,
                ));
            }
        }
    }
    tree
}

pub(super) fn folder_rename_row(state: &AppState, tokens: AdloTokens) -> Option<El> {
    let rename = state.browser.folder_rename.as_ref()?;
    let language = state.language;
    let id = rename.id.clone();
    Some(
        row()
            .key("browser-folder-rename-row")
            .w_full()
            .px(8.0)
            .py(2.0)
            .gap(4.0)
            .items_center()
            .child(
                text_input(&rename.name, TextStyle::new(11.0, 400.0))
                    .key("browser-folder-rename-input")
                    .label(t(language, "browser.folderName").to_string())
                    .grow(1.0)
                    .h(24.0)
                    .padding(2.0)
                    .radius(3.0)
                    .fill(tokens.input_bg)
                    .border(1.0, tokens.border)
                    .color(tokens.text)
                    .on_edit(|s: &mut AppState| {
                        &mut s.browser.folder_rename.as_mut().expect("rename draft").name
                    })
                    .on_submit(|s: &mut AppState, _tx: &mut rune::Tx| {
                        dispatch(s, Action::BrowserFolderRenameSubmit);
                    }),
            )
            .child(link_button(
                tokens,
                "browser-folder-rename-submit".into(),
                t(language, "browser.rename").to_string(),
                true,
                true,
                |s: &mut AppState| dispatch(s, Action::BrowserFolderRenameSubmit),
            ))
            .child(link_button(
                tokens,
                "browser-folder-rename-cancel".into(),
                t(language, "common.cancel").to_string(),
                true,
                false,
                move |s: &mut AppState| {
                    let _ = &id;
                    dispatch(s, Action::BrowserFolderRenameCancel);
                },
            )),
    )
}

pub(super) fn new_folder_row(state: &AppState, tokens: AdloTokens) -> Option<El> {
    let create = state.browser.folder_create.as_ref()?;
    let language = state.language;
    let _ = create;
    Some(
        row()
            .key("browser-new-folder-row")
            .w_full()
            .px(8.0)
            .py(2.0)
            .gap(4.0)
            .items_center()
            .child(
                text_input(
                    &state
                        .browser
                        .folder_create
                        .as_ref()
                        .expect("folder draft")
                        .name,
                    TextStyle::new(11.0, 400.0),
                )
                .key("browser-new-folder-input")
                .label(t(language, "browser.folderName").to_string())
                .grow(1.0)
                .h(24.0)
                .padding(2.0)
                .radius(3.0)
                .fill(tokens.input_bg)
                .border(1.0, tokens.border)
                .color(tokens.text)
                .placeholder(t(language, "browser.folderName"), tokens.text_muted)
                .on_edit(|s: &mut AppState| {
                    &mut s.browser.folder_create.as_mut().expect("folder draft").name
                })
                .on_submit(|s: &mut AppState, _tx: &mut rune::Tx| {
                    dispatch(s, Action::BrowserNewFolderSubmit);
                }),
            )
            .child(link_button(
                tokens,
                "browser-new-folder-submit".into(),
                t(language, "common.continue").to_string(),
                true,
                true,
                |s: &mut AppState| dispatch(s, Action::BrowserNewFolderSubmit),
            ))
            .child(link_button(
                tokens,
                "browser-new-folder-cancel".into(),
                t(language, "common.cancel").to_string(),
                true,
                false,
                |s: &mut AppState| dispatch(s, Action::BrowserNewFolderCancel),
            )),
    )
}

pub(super) fn navigator(state: &AppState, tokens: AdloTokens) -> El {
    let language = state.language;
    let collapsed = state.shell.browser_navigator_collapsed;
    let mut nav = col()
        .key("browser-navigator")
        .role("region")
        .label(t(language, "browser.navigator").to_string())
        .h_full()
        .min_h(0.0)
        .gap(0.0)
        .fill(tokens.bg)
        .border(1.0, tokens.border_subtle);
    if collapsed {
        nav = nav
            .w(0.0)
            .min_w(0.0)
            .max_w(0.0)
            .border(0.0, tokens.border_subtle)
            .shrink_by(100.0)
            .clip_soft(0.0);
    } else {
        nav = nav.w(220.0).min_w(220.0).max_w(220.0);
    }
    nav = nav.child(browser_navigator_header(state, tokens));
    if let Some(actions) = navigator_actions(state, tokens) {
        nav = nav.child(actions);
    }
    if state.browser.library_loading && !state.browser.library_loaded {
        nav = nav.child(
            hint(tokens, t(language, "common.loading"))
                .key("browser-nav-loading")
                .padding(8.0),
        );
    }
    if let Some(error) = state.browser.library_error.clone() {
        nav = nav.child(
            txt(error, tokens.danger, 11.0, 400.0)
                .key("browser-nav-error")
                .w_full()
                .padding(6.0)
                .wrap(),
        );
    }
    let content = match state.shell.browser_navigator_mode {
        BrowserNavMode::Tabs => tabs_mode(state, tokens),
        BrowserNavMode::Bookmarks => bookmarks_mode(state, tokens),
        BrowserNavMode::History => history_mode(state, tokens),
        BrowserNavMode::Search => search_mode(state, tokens),
    };
    nav.child(content)
}
