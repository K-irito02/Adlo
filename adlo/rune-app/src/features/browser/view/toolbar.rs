use super::*;

pub(super) fn address_input(
    state: &AppState,
    tokens: AdloTokens,
    prefix: &str,
    tab_id: Option<String>,
) -> El {
    let language = state.language;
    let submit_tab = tab_id;
    text_input(&state.browser.address, TextStyle::new(12.0, 400.0))
        .key(format!("{prefix}-address"))
        .label(t(language, "browser.address").to_string())
        .w_full()
        .grow(1.0)
        .min_w(0.0)
        .h(26.0)
        .min_h(26.0)
        .padding(4.0)
        .radius(3.0)
        .fill(tokens.input_bg)
        .border(1.0, tokens.border)
        .color(tokens.text)
        .placeholder(t(language, "browser.address"), tokens.text_muted)
        .on_edit(|s: &mut AppState| &mut s.browser.address)
        .on_submit(move |s: &mut AppState, _tx: &mut rune::Tx| {
            let url = s.browser.address.text.trim().to_string();
            if url.is_empty() {
                return;
            }
            dispatch(
                s,
                Action::BrowserNavigate {
                    tab_id: submit_tab.clone(),
                    url,
                },
            );
        })
}

pub(super) fn downloads_button(
    state: &AppState,
    tokens: AdloTokens,
    prefix: &str,
    center: bool,
    size: f32,
) -> El {
    let language = state.language;
    let label = t(language, "browser.downloadTitle").to_string();
    let active_count = state.browser.downloads.active_count();
    let key = if center {
        format!("{prefix}-downloads-button")
    } else {
        "browser-downloads-button".to_string()
    };
    let mut button = row()
        .key(key)
        .role("button")
        .label(label.clone())
        .help(label)
        .focusable(true)
        .size(size, size)
        .items_center()
        .justify_center()
        .radius(3.0)
        .fill(if state.browser.downloads.open {
            tokens.pressed
        } else {
            rune::Color::TRANSPARENT
        })
        .hover_fill(tokens.hover)
        .press_fill(tokens.pressed)
        .child(icon(&icons::DOWNLOAD, 14.0).color(tokens.text_secondary))
        .on_press(|s: &mut AppState| dispatch(s, Action::BrowserDownloadsToggle));
    if active_count > 0 {
        button = button.child(
            row()
                .key(if center {
                    format!("{prefix}-downloads-badge")
                } else {
                    "browser-downloads-badge".to_string()
                })
                .role("status")
                .label(active_count.to_string())
                .absolute(size - 8.0, 0.0)
                .min_w(14.0)
                .h(14.0)
                .padding(2.0)
                .items_center()
                .justify_center()
                .radius(7.0)
                .fill(tokens.accent)
                .child(txt(active_count.to_string(), tokens.on_accent, 9.0, 600.0)),
        );
    }
    button
}

pub(super) fn browser_toolbar(
    state: &AppState,
    tokens: AdloTokens,
    prefix: &str,
    center: bool,
    tab_id: Option<String>,
    tab: Option<&adlo_protocol::BrowserTab>,
) -> El {
    let language = state.language;
    let has_tab = tab_id.is_some();
    let tab_loading = tab.is_some_and(|tab| tab.loading);
    let can_go_back = tab.is_some_and(|tab| tab.can_go_back);
    let can_go_forward = tab.is_some_and(|tab| tab.can_go_forward);
    let connected = state.browser.connected;
    let height = if center { 31.0 } else { 40.0 };
    let button_size = if center { 26.0 } else { 28.0 };
    let back_tab = tab_id.clone();
    let forward_tab = tab_id.clone();
    let reload_tab = tab_id.clone();
    let stop_tab = tab_id.clone();
    let tab_url = tab.map(|tab| tab.url.clone()).unwrap_or_default();
    let tab_title = tab
        .map(|tab| display_title(&tab.title, &tab.url))
        .unwrap_or_default();
    let can_bookmark = has_tab && connected && !is_new_tab_url(&tab_url);
    let bookmarked = is_url_bookmarked(&state.browser.bookmarks, &tab_url);
    let bookmark_label = if bookmarked {
        t(language, "browser.unbookmark")
    } else {
        t(language, "browser.bookmark")
    };
    let engine_name = state.browser.current_engine().name;
    let star_url = tab_url.clone();
    let star_title = tab_title.clone();
    let mut toolbar = row()
        .key(format!("{prefix}-toolbar"))
        .role("toolbar")
        .label(t(language, "browser.title").to_string())
        .w_full()
        .h(height)
        .min_h(height)
        .px(8.0)
        .gap(4.0)
        .items_center()
        .fill(tokens.bg)
        .border_sides([0.0, 0.0, 1.0, 0.0], tokens.border_subtle);
    if !center {
        toolbar = toolbar
            .child(nav_button(
                tokens,
                &format!("{prefix}-nav-toggle"),
                &icons::PANEL_LEFT,
                t(language, "browser.navToggle"),
                !state.shell.browser_navigator_collapsed,
                button_size,
                |s: &mut AppState| dispatch(s, Action::BrowserNavigatorToggle),
            ))
            .child(downloads_button(state, tokens, prefix, center, button_size));
    }
    toolbar = toolbar
        .child(
            row()
                .key(format!("{prefix}-engine-button"))
                .role("button")
                .label(format!("{}: {engine_name}", t(language, "browser.engine")))
                .focusable(true)
                .h(26.0)
                .px(5.0)
                .gap(2.0)
                .max_w(92.0)
                .items_center()
                .radius(3.0)
                .fill(tokens.input_bg)
                .border(1.0, tokens.border)
                .hover_fill(tokens.hover)
                .child(
                    txt(engine_name, tokens.text_secondary, 11.0, 500.0)
                        .grow(1.0)
                        .truncate(),
                )
                .child(icon(&icons::CHEVRON_DOWN, 10.0).color(tokens.text_muted))
                .on_press(|s: &mut AppState| {
                    dispatch(s, Action::BrowserSearchEngineMenuToggle);
                }),
        )
        .child(nav_button(
            tokens,
            &format!("{prefix}-back"),
            &icons::ARROW_LEFT,
            t(language, "browser.back"),
            has_tab && connected && can_go_back,
            button_size,
            move |s: &mut AppState| {
                dispatch(
                    s,
                    Action::BrowserBack {
                        tab_id: back_tab.clone(),
                    },
                );
            },
        ))
        .child(nav_button(
            tokens,
            &format!("{prefix}-forward"),
            &icons::ARROW_RIGHT,
            t(language, "browser.forward"),
            has_tab && connected && can_go_forward,
            button_size,
            move |s: &mut AppState| {
                dispatch(
                    s,
                    Action::BrowserForward {
                        tab_id: forward_tab.clone(),
                    },
                );
            },
        ))
        .child(nav_button(
            tokens,
            &format!("{prefix}-reload"),
            &icons::REFRESH,
            t(language, "browser.reload"),
            has_tab && connected,
            button_size,
            move |s: &mut AppState| {
                dispatch(
                    s,
                    Action::BrowserReload {
                        tab_id: reload_tab.clone(),
                    },
                );
            },
        ))
        .child(nav_button(
            tokens,
            &format!("{prefix}-stop"),
            &icons::CLOSE,
            t(language, "browser.stop"),
            has_tab && connected && tab_loading,
            button_size,
            move |s: &mut AppState| {
                dispatch(
                    s,
                    Action::BrowserStop {
                        tab_id: stop_tab.clone(),
                    },
                );
            },
        ))
        .child(address_input(state, tokens, prefix, tab_id))
        .child(
            row()
                .key(format!("{prefix}-bookmark-star"))
                .role("button")
                .label(bookmark_label.to_string())
                .help(bookmark_label.to_string())
                .focusable(can_bookmark)
                .disabled(!can_bookmark)
                .size(button_size, button_size)
                .items_center()
                .justify_center()
                .radius(3.0)
                .fill(if bookmarked {
                    tokens.accent_soft
                } else {
                    rune::Color::TRANSPARENT
                })
                .hover_fill(tokens.hover)
                .press_fill(tokens.pressed)
                .layer_opacity(if can_bookmark { 1.0 } else { 0.45 })
                .child(icon(&icons::BOOKMARK, 13.0).color(if bookmarked {
                    tokens.accent
                } else if can_bookmark {
                    tokens.text_secondary
                } else {
                    tokens.text_muted
                }))
                .on_press(move |s: &mut AppState| {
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
                }),
        )
        .child(nav_button(
            tokens,
            &format!("{prefix}-bookmark-to-folder"),
            &icons::FOLDER_PLUS,
            t(language, "browser.bookmarkDialogTitle"),
            can_bookmark,
            button_size,
            |s: &mut AppState| dispatch(s, Action::BrowserBookmarkDialogOpen),
        ));
    if center {
        toolbar = toolbar.child(downloads_button(state, tokens, prefix, center, button_size));
    }
    if !center {
        toolbar = toolbar.child(nav_button(
            tokens,
            &format!("{prefix}-new-tab"),
            &icons::PLUS,
            t(language, "browser.newTabAction"),
            connected && !state.browser.creating,
            button_size,
            |s: &mut AppState| dispatch(s, Action::BrowserNewTab),
        ));
    }
    toolbar
}

pub(super) fn engine_menu(state: &AppState, tokens: AdloTokens, prefix: &str) -> El {
    let language = state.language;
    let engines = if state.browser.search_engines.is_empty() {
        adlo_protocol::builtin_search_engines()
    } else {
        state.browser.search_engines.clone()
    };
    let default_id = if state.browser.default_search_engine_id.is_empty() {
        engines
            .iter()
            .find(|engine| engine.is_default)
            .map(|engine| engine.id.clone())
            .unwrap_or_else(|| "google".to_string())
    } else {
        state.browser.default_search_engine_id.clone()
    };
    let mut menu = col()
        .key(format!("{prefix}-engine-menu"))
        .role("menu")
        .label(t(language, "browser.engineMenu").to_string())
        .w_full()
        .max_h(480.0)
        .gap(2.0)
        .padding(8.0)
        .fill(tokens.surface)
        .border(1.0, tokens.border)
        .scroll(ScrollSpec::default());
    let builtins: Vec<_> = engines.iter().filter(|engine| engine.is_built_in).collect();
    let customs: Vec<_> = engines
        .iter()
        .filter(|engine| !engine.is_built_in)
        .collect();
    menu = menu.child(
        txt(
            t(language, "browser.engineBuiltIn"),
            tokens.text_muted,
            10.0,
            600.0,
        )
        .padding(2.0),
    );
    for engine in builtins {
        let engine_id = engine.id.clone();
        let selected = engine.id == default_id;
        menu = menu.child(
            row()
                .key(format!("{prefix}-engine-{engine_id}"))
                .role("menuitemradio")
                .label(engine.name.clone())
                .a11y_selected(selected)
                .focusable(true)
                .w_full()
                .h(26.0)
                .px(6.0)
                .gap(4.0)
                .items_center()
                .radius(3.0)
                .fill(if selected {
                    tokens.hover
                } else {
                    rune::Color::TRANSPARENT
                })
                .hover_fill(tokens.hover)
                .child(
                    txt(
                        engine.name.clone(),
                        if selected {
                            tokens.text
                        } else {
                            tokens.text_secondary
                        },
                        11.0,
                        if selected { 600.0 } else { 400.0 },
                    )
                    .grow(1.0)
                    .truncate(),
                )
                .on_press(move |s: &mut AppState| {
                    dispatch(s, Action::BrowserSelectSearchEngine(engine_id.clone()));
                }),
        );
    }
    if !customs.is_empty() {
        menu = menu.child(
            txt(
                t(language, "browser.engineCustom"),
                tokens.text_muted,
                10.0,
                600.0,
            )
            .padding(2.0),
        );
        for engine in customs {
            let engine_id = engine.id.clone();
            let select_id = engine.id.clone();
            let edit_id = engine.id.clone();
            let delete_id = engine.id.clone();
            let selected = engine.id == default_id;
            menu = menu.child(
                row()
                    .key(format!("{prefix}-engine-{engine_id}"))
                    .role("menuitemradio")
                    .label(engine.name.clone())
                    .a11y_selected(selected)
                    .focusable(true)
                    .w_full()
                    .h(26.0)
                    .px(6.0)
                    .gap(4.0)
                    .items_center()
                    .radius(3.0)
                    .fill(if selected {
                        tokens.hover
                    } else {
                        rune::Color::TRANSPARENT
                    })
                    .hover_fill(tokens.hover)
                    .child(
                        txt(
                            engine.name.clone(),
                            if selected {
                                tokens.text
                            } else {
                                tokens.text_secondary
                            },
                            11.0,
                            if selected { 600.0 } else { 400.0 },
                        )
                        .grow(1.0)
                        .truncate(),
                    )
                    .child(small_icon_button(
                        tokens,
                        format!("{prefix}-engine-edit-{engine_id}"),
                        &icons::EDIT,
                        t(language, "browser.engineEdit").to_string(),
                        false,
                        20.0,
                        move |s: &mut AppState| {
                            dispatch(s, Action::BrowserSearchEngineEditStart(edit_id.clone()));
                        },
                    ))
                    .child(small_icon_button(
                        tokens,
                        format!("{prefix}-engine-delete-{engine_id}"),
                        &icons::TRASH,
                        t(language, "browser.engineDelete").to_string(),
                        false,
                        20.0,
                        move |s: &mut AppState| {
                            dispatch(s, Action::BrowserSearchEngineDelete(delete_id.clone()));
                        },
                    ))
                    .on_press(move |s: &mut AppState| {
                        dispatch(s, Action::BrowserSelectSearchEngine(select_id.clone()));
                    }),
            );
        }
    }
    menu = menu.child(
        row()
            .key(format!("{prefix}-engine-add"))
            .role("button")
            .label(t(language, "browser.engineAdd").to_string())
            .focusable(true)
            .w_full()
            .h(26.0)
            .px(6.0)
            .gap(4.0)
            .items_center()
            .radius(3.0)
            .hover_fill(tokens.hover)
            .child(icon(&icons::PLUS, 12.0).color(tokens.text_secondary))
            .child(txt(t(language, "browser.engineAdd"), tokens.text, 11.0, 400.0).grow(1.0))
            .on_press(|s: &mut AppState| dispatch(s, Action::BrowserSearchEngineAddStart)),
    );
    if let Some(form) = state.browser.search_engine_form.as_ref() {
        let mut form_col = col()
            .key(format!("{prefix}-engine-form"))
            .w_full()
            .gap(4.0)
            .padding(4.0)
            .radius(3.0)
            .fill(tokens.input_bg)
            .border(1.0, tokens.border)
            .child(
                text_input(&form.name, TextStyle::new(11.0, 400.0))
                    .key(format!("{prefix}-engine-form-name"))
                    .label(t(language, "browser.engineName").to_string())
                    .w_full()
                    .h(24.0)
                    .padding(2.0)
                    .radius(2.0)
                    .fill(tokens.bg)
                    .border(1.0, tokens.border)
                    .color(tokens.text)
                    .placeholder(t(language, "browser.engineName"), tokens.text_muted)
                    .on_edit(|s: &mut AppState| {
                        &mut s
                            .browser
                            .search_engine_form
                            .as_mut()
                            .expect("search engine form")
                            .name
                    }),
            )
            .child(
                text_input(&form.url_template, TextStyle::new(11.0, 400.0))
                    .key(format!("{prefix}-engine-form-url"))
                    .label(t(language, "browser.engineUrl").to_string())
                    .w_full()
                    .h(24.0)
                    .padding(2.0)
                    .radius(2.0)
                    .fill(tokens.bg)
                    .border(1.0, tokens.border)
                    .color(tokens.text)
                    .placeholder(t(language, "browser.engineUrlRequired"), tokens.text_muted)
                    .on_edit(|s: &mut AppState| {
                        &mut s
                            .browser
                            .search_engine_form
                            .as_mut()
                            .expect("search engine form")
                            .url_template
                    })
                    .on_submit(|s: &mut AppState, _tx: &mut rune::Tx| {
                        dispatch(s, Action::BrowserSearchEngineFormSave);
                    }),
            )
            .child(
                txt(
                    t(language, "browser.engineManageHint"),
                    tokens.text_muted,
                    10.0,
                    400.0,
                )
                .key(format!("{prefix}-engine-form-hint"))
                .wrap(),
            );
        if let Some(error) = form.error.clone() {
            form_col = form_col.child(
                txt(error, tokens.danger, 10.0, 400.0)
                    .key(format!("{prefix}-engine-form-error"))
                    .wrap(),
            );
        }
        form_col = form_col.child(
            row()
                .w_full()
                .gap(4.0)
                .items_center()
                .child(link_button(
                    tokens,
                    format!("{prefix}-engine-form-save"),
                    t(language, "browser.engineSave").to_string(),
                    true,
                    true,
                    |s: &mut AppState| dispatch(s, Action::BrowserSearchEngineFormSave),
                ))
                .child(link_button(
                    tokens,
                    format!("{prefix}-engine-form-cancel"),
                    t(language, "browser.engineCancel").to_string(),
                    true,
                    false,
                    |s: &mut AppState| dispatch(s, Action::BrowserSearchEngineFormCancel),
                )),
        );
        menu = menu.child(form_col);
    }
    menu
}

pub(super) fn browser_tab_strip(state: &AppState, tokens: AdloTokens, prefix: &str) -> El {
    let language = state.language;
    let active = state.browser.active_tab_id.clone();
    let mut strip = row()
        .key(format!("{prefix}-tab-strip"))
        .role("tablist")
        .label(t(language, "browser.tabs").to_string())
        .w_full()
        .h(28.0)
        .min_h(28.0)
        .px(6.0)
        .gap(4.0)
        .items_center()
        .fill(tokens.bg)
        .border_sides([0.0, 0.0, 1.0, 0.0], tokens.border_subtle)
        .scroll_x();
    for (index, tab) in state.browser.tabs.iter().enumerate() {
        let selected = active.as_deref() == Some(tab.id.as_str());
        let title = if !tab.title.trim().is_empty() {
            tab.title.clone()
        } else if !is_new_tab_url(&tab.url) {
            tab.url.clone()
        } else {
            t(language, "browser.newTab").to_string()
        };
        let select_id = tab.id.clone();
        let close_id = tab.id.clone();
        let mut tab_el = row()
            .key(format!("{prefix}-tab-{index}"))
            .role("tab")
            .label(title.clone())
            .a11y_selected(selected)
            .focusable(true)
            .focus_group_item(true)
            .h(22.0)
            .max_w(160.0)
            .px(6.0)
            .gap(4.0)
            .items_center()
            .radius(4.0)
            .fill(if selected {
                tokens.pressed
            } else {
                rune::Color::TRANSPARENT
            })
            .hover_fill(if selected {
                tokens.pressed
            } else {
                tokens.hover
            });
        if let Some(pixels) = state.browser.favicon_for_url(&tab.url) {
            tab_el = tab_el.child(favicon_image(
                format!("{prefix}-tab-favicon-{index}"),
                pixels,
                12.0,
            ));
        }
        tab_el = tab_el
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
                .shrink()
                .truncate(),
            )
            .child(
                row()
                    .key(format!("{prefix}-tab-close-{index}"))
                    .role("button")
                    .label(t(language, "browser.closeTab").to_string())
                    .focusable(true)
                    .size(16.0, 16.0)
                    .items_center()
                    .justify_center()
                    .radius(2.0)
                    .hover_fill(tokens.hover)
                    .child(icon(&icons::CLOSE, 10.0).color(tokens.text_secondary))
                    .on_press(move |s: &mut AppState| {
                        dispatch(
                            s,
                            Action::BrowserClose {
                                tab_id: close_id.clone(),
                            },
                        );
                    }),
            )
            .on_press(move |s: &mut AppState| {
                dispatch(s, Action::BrowserSelectTab(select_id.clone()));
            });
        strip = strip.child(tab_el);
    }
    strip
}
