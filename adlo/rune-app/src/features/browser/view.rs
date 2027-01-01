//! R5a browser hosts for the right panel and the center area.
//!
//! The view only draws real runtime metadata/frames. Unavailable CEF, offline
//! transport and frame-wait states are shown explicitly instead of a fake page.

use adlo_protocol::{
    BrowserImeAction, BrowserImeInput, BrowserKeyAction, BrowserKeyInput, BrowserModifiers,
    BrowserPointerAction, BrowserPointerButton, BrowserPointerInput, BrowserWheelInput,
};
use rune::{El, Icon, PointerButton, ScrollSpec, TextStyle, col, el, icon, row, text_input};

use crate::app::state::{AppState, CenterTabKind};
use crate::app::update::{Action, dispatch};
use crate::design::theme::AdloTokens;
use crate::i18n::t;
use crate::icons;
use crate::kit::widgets::{button_sm, hint, txt};

use super::{
    BROWSER_HOST_CENTER, BROWSER_HOST_PANEL, BrowserNavMode, BrowserSearchScope,
    BrowserSearchSource, display_title, is_new_tab_url, is_url_bookmarked,
};

/// Right-panel browser tool host: legacy navigator column plus the browser
/// content host. Center browser hosts never render the navigator.
pub fn panel(state: &AppState, tokens: AdloTokens, toolbar_collapsed: bool) -> El {
    row()
        .key("browser-panel-shell")
        .w_full()
        .h_full()
        .min_w(0.0)
        .min_h(0.0)
        .gap(0.0)
        .fill(tokens.bg)
        .child(navigator(state, tokens))
        .child(host_view(
            state,
            tokens,
            BROWSER_HOST_PANEL,
            false,
            toolbar_collapsed,
        ))
}

/// Center `CenterTabKind::Browser` host.
pub fn center(state: &AppState, tokens: AdloTokens) -> El {
    host_view(state, tokens, BROWSER_HOST_CENTER, true, false)
}

pub(crate) fn browser_modifiers(mods: rune::Mods) -> BrowserModifiers {
    BrowserModifiers {
        ctrl: mods.ctrl,
        shift: mods.shift,
        alt: mods.alt,
        super_key: mods.logo || (mods.cmd && !mods.ctrl),
    }
}

fn browser_pointer_button(button: PointerButton) -> BrowserPointerButton {
    match button {
        PointerButton::Secondary => BrowserPointerButton::Right,
        PointerButton::Middle => BrowserPointerButton::Middle,
        _ => BrowserPointerButton::Left,
    }
}

fn clamp_point(x: f32, y: f32, w: f32, h: f32) -> (f32, f32) {
    let max_x = if w.is_finite() { w.max(0.0) } else { 0.0 };
    let max_y = if h.is_finite() { h.max(0.0) } else { 0.0 };
    let x = if x.is_finite() {
        x.clamp(0.0, max_x)
    } else {
        0.0
    };
    let y = if y.is_finite() {
        y.clamp(0.0, max_y)
    } else {
        0.0
    };
    (x, y)
}

/// Translate a Rune key event into the engine's logical `key` and printable
/// `text` fields. Returns `None` for keys the page does not receive.
pub(crate) fn browser_key_fields(event: &rune::KeyEvent) -> Option<(String, Option<String>)> {
    match &event.key {
        rune::Key::Text(text) => {
            if text.is_empty() || text.chars().any(char::is_control) {
                None
            } else if text == " " {
                Some(("space".to_string(), Some(" ".to_string())))
            } else {
                Some((text.clone(), Some(text.clone())))
            }
        }
        rune::Key::Enter => Some(("enter".to_string(), None)),
        rune::Key::Backspace => Some(("backspace".to_string(), None)),
        rune::Key::Delete => Some(("delete".to_string(), None)),
        rune::Key::Left => Some(("arrowleft".to_string(), None)),
        rune::Key::Right => Some(("arrowright".to_string(), None)),
        rune::Key::Up => Some(("arrowup".to_string(), None)),
        rune::Key::Down => Some(("arrowdown".to_string(), None)),
        rune::Key::Home => Some(("home".to_string(), None)),
        rune::Key::End => Some(("end".to_string(), None)),
        rune::Key::PageUp => Some(("pageup".to_string(), None)),
        rune::Key::PageDown => Some(("pagedown".to_string(), None)),
        rune::Key::Insert => Some(("insert".to_string(), None)),
        rune::Key::Escape => Some(("escape".to_string(), None)),
        rune::Key::Tab => Some(("tab".to_string(), None)),
        rune::Key::Function(number) => Some((format!("f{number}"), None)),
        rune::Key::Command(ch) => Some((ch.to_ascii_lowercase().to_string(), None)),
        _ => None,
    }
}

/// `App::on_ime` hook for browser page composition. Returns `true` when the
/// focused browser frame consumed the event.
pub fn browser_on_ime(state: &mut AppState, event: &rune::Ime, _tx: &mut rune::Tx) -> bool {
    let Some(tab_id) = state.browser.page_focus_tab.clone() else {
        return false;
    };
    let send = |state: &mut AppState, action: BrowserImeAction, text: String| {
        dispatch(
            state,
            Action::BrowserImeInput(BrowserImeInput {
                tab_id: tab_id.clone(),
                action,
                text,
            }),
        );
    };
    match event {
        rune::Ime::Preedit(text, _cursor, _clauses) => {
            if text.is_empty() {
                if state.browser.ime_composing(&tab_id) {
                    state.browser.clear_ime();
                    send(state, BrowserImeAction::Cancel, String::new());
                }
            } else {
                let action = if state.browser.ime_composing(&tab_id) {
                    BrowserImeAction::Update
                } else {
                    BrowserImeAction::Start
                };
                send(state, action, text.clone());
            }
            true
        }
        rune::Ime::Commit(text) => {
            let composing = state.browser.ime_composing(&tab_id);
            state.browser.clear_ime();
            if !text.is_empty() {
                send(state, BrowserImeAction::Commit, text.clone());
            } else if composing {
                send(state, BrowserImeAction::Cancel, String::new());
            }
            true
        }
        rune::Ime::Enabled => true,
        rune::Ime::Disabled => {
            if state.browser.ime_composing(&tab_id) {
                state.browser.clear_ime();
                send(state, BrowserImeAction::Cancel, String::new());
            }
            true
        }
        rune::Ime::Select(_) => false,
    }
}

fn track_layout(element: El, host: &str) -> El {
    let host = host.to_string();
    element.on_layout_tx(move |s: &mut AppState, rect, tx: &mut rune::Tx| {
        let scale = tx.scale();
        dispatch(
            s,
            Action::BrowserLayoutMeasured {
                host: host.clone(),
                rect,
                scale,
            },
        );
    })
}

fn nav_button(
    tokens: AdloTokens,
    key: &str,
    glyph: &'static Icon,
    label: &str,
    enabled: bool,
    size: f32,
    handler: impl Fn(&mut AppState) + 'static,
) -> El {
    let button = row()
        .key(key)
        .role("button")
        .label(label.to_string())
        .help(label.to_string())
        .focusable(enabled)
        .disabled(!enabled)
        .size(size, size)
        .items_center()
        .justify_center()
        .radius(3.0)
        .hover_fill(tokens.hover)
        .press_fill(tokens.pressed)
        .layer_opacity(if enabled { 1.0 } else { 0.45 })
        .child(icon(glyph, 14.0).color(if enabled {
            tokens.text_secondary
        } else {
            tokens.text_muted
        }));
    if enabled {
        button.on_press(handler)
    } else {
        button
    }
}

fn unavailable_view(state: &AppState, tokens: AdloTokens, prefix: &str, message: String) -> El {
    let language = state.language;
    let mut viewport = col()
        .key(format!("{prefix}-viewport"))
        .w_full()
        .grow(1.0)
        .min_w(0.0)
        .min_h(0.0)
        .fill(tokens.bg)
        .items_center()
        .justify_center()
        .padding(16.0);
    let mut card = col()
        .key(format!("{prefix}-unavailable"))
        .role("region")
        .label(t(language, "browser.unavailable").to_string())
        .max_w(420.0)
        .padding(16.0)
        .gap(8.0)
        .items_center()
        .radius(6.0)
        .fill(tokens.surface)
        .border(1.0, tokens.border)
        .child(txt(
            t(language, "browser.unavailable"),
            tokens.text,
            14.0,
            600.0,
        ))
        .child(
            txt(message, tokens.danger, 12.0, 400.0)
                .key(format!("{prefix}-error"))
                .wrap(),
        );
    if state.base_url.is_some() {
        card = card.child(button_sm::<AppState>(
            tokens,
            &format!("{prefix}-retry"),
            t(language, "browser.retry"),
            false,
            true,
            |s: &mut AppState| dispatch(s, Action::BrowserFetchState { silent: false }),
        ));
    }
    viewport = viewport.child(card);
    track_layout(viewport, prefix)
}

fn connecting_view(state: &AppState, tokens: AdloTokens, prefix: &str) -> El {
    let language = state.language;
    let mut viewport = col()
        .key(format!("{prefix}-viewport"))
        .w_full()
        .grow(1.0)
        .min_w(0.0)
        .min_h(0.0)
        .fill(tokens.bg)
        .items_center()
        .justify_center()
        .padding(16.0);
    let mut body = col()
        .key(format!("{prefix}-connecting"))
        .gap(6.0)
        .items_center()
        .child(txt(
            t(language, "browser.connecting"),
            tokens.text_secondary,
            12.0,
            400.0,
        ))
        .child(hint(tokens, t(language, "browser.newTabHint")));
    if state.base_url.is_some() && state.browser.error.is_some() {
        body = body.child(
            txt(
                state.browser.error.clone().unwrap_or_default(),
                tokens.danger,
                12.0,
                400.0,
            )
            .key(format!("{prefix}-error"))
            .wrap(),
        );
    }
    viewport = viewport.child(body);
    track_layout(viewport, prefix)
}

fn small_icon_button(
    tokens: AdloTokens,
    key: String,
    glyph: &'static Icon,
    label: String,
    active: bool,
    size: f32,
    handler: impl Fn(&mut AppState) + 'static,
) -> El {
    row()
        .key(key)
        .role("button")
        .label(label)
        .focusable(true)
        .size(size, size)
        .items_center()
        .justify_center()
        .radius(3.0)
        .fill(if active {
            tokens.pressed
        } else {
            rune::Color::TRANSPARENT
        })
        .hover_fill(tokens.hover)
        .press_fill(tokens.pressed)
        .child(icon(glyph, 12.0).color(if active {
            tokens.text
        } else {
            tokens.text_secondary
        }))
        .on_press(handler)
}

fn link_button(
    tokens: AdloTokens,
    key: String,
    label: String,
    enabled: bool,
    primary: bool,
    handler: impl Fn(&mut AppState) + 'static,
) -> El {
    let button = row()
        .key(key)
        .role("button")
        .label(label.clone())
        .focusable(enabled)
        .disabled(!enabled)
        .h(26.0)
        .px(8.0)
        .items_center()
        .justify_center()
        .radius(3.0)
        .fill(if primary {
            tokens.accent
        } else {
            tokens.surface
        })
        .border(
            1.0,
            if primary {
                tokens.accent
            } else {
                tokens.border
            },
        )
        .hover_fill(if primary {
            tokens.accent_hover
        } else {
            tokens.hover
        })
        .child(txt(
            label,
            if !enabled {
                tokens.text_muted
            } else if primary {
                tokens.on_accent
            } else {
                tokens.text
            },
            11.0,
            500.0,
        ));
    if enabled {
        button.on_press(handler)
    } else {
        button
    }
}

fn browser_navigator_header(state: &AppState, tokens: AdloTokens) -> El {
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

fn navigator_actions(state: &AppState, tokens: AdloTokens) -> Option<El> {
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

fn bookmark_entry_row(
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
    row()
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
        .child(icon(&icons::FOLDER, 12.0).color(tokens.text_muted))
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
                        mode: super::BrowserOpenMode::NewTab,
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
                        mode: super::BrowserOpenMode::Center,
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
                    mode: super::BrowserOpenMode::Current,
                },
            );
        })
}

fn folder_tree(state: &AppState, tokens: AdloTokens, parent_id: Option<&str>, depth: usize) -> El {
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
        tree = tree.child(row);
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

fn folder_rename_row(state: &AppState, tokens: AdloTokens) -> Option<El> {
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

fn new_folder_row(state: &AppState, tokens: AdloTokens) -> Option<El> {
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

fn tabs_mode(state: &AppState, tokens: AdloTokens) -> El {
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
        list = list.child(
            row()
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
                .hover_fill(tokens.hover)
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
                }),
        );
    }
    list
}

fn bookmarks_mode(state: &AppState, tokens: AdloTokens) -> El {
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
                    .child(icon(&icons::BOOKMARK, 12.0).color(tokens.accent))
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
                                    mode: super::BrowserOpenMode::NewTab,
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
                                    mode: super::BrowserOpenMode::Center,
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
                                mode: super::BrowserOpenMode::Current,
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

fn history_mode(state: &AppState, tokens: AdloTokens) -> El {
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
                                mode: super::BrowserOpenMode::NewTab,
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
                                mode: super::BrowserOpenMode::Center,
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
                            mode: super::BrowserOpenMode::Current,
                        },
                    );
                }),
        );
    }
    list
}

fn search_mode(state: &AppState, tokens: AdloTokens) -> El {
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
                            mode: super::BrowserOpenMode::NewTab,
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
                            mode: super::BrowserOpenMode::Center,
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
                    mode: super::BrowserOpenMode::Current,
                },
            );
        });
        list = list.child(row_el);
    }
    pane.child(list)
}

fn navigator(state: &AppState, tokens: AdloTokens) -> El {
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

fn address_input(state: &AppState, tokens: AdloTokens, prefix: &str, tab_id: Option<String>) -> El {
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

fn downloads_button(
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

fn browser_toolbar(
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

fn engine_menu(state: &AppState, tokens: AdloTokens, prefix: &str) -> El {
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

fn browser_tab_strip(state: &AppState, tokens: AdloTokens, prefix: &str) -> El {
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
        strip = strip.child(
            row()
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
                })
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
                }),
        );
    }
    strip
}

fn frame_view(frame: El, state: &AppState, prefix: &str, tab_id: &str, label: String) -> El {
    let frame_key = format!("{prefix}-frame");
    let focused = state.browser.page_focused(tab_id);
    let mut frame = frame
        .role("document")
        .label(label)
        .focusable(true)
        .pointer_buttons([PointerButton::Secondary, PointerButton::Middle]);
    if focused {
        frame = frame.ime_cursor();
    }

    let focus_tab = tab_id.to_string();
    frame = frame.on_focus_change(move |s: &mut AppState, focused: bool, _tx: &mut rune::Tx| {
        dispatch(
            s,
            Action::BrowserPageFocus {
                tab_id: focus_tab.clone(),
                focused,
            },
        );
    });

    let drag_tab = tab_id.to_string();
    let drag_key = frame_key.clone();
    frame = frame.on_drag(
        move |s: &mut AppState, drag: &mut rune::Drag, tx: &mut rune::Tx| {
            let tab = drag_tab.clone();
            let (x, y) = clamp_point(drag.x, drag.y, drag.w, drag.h);
            let modifiers = browser_modifiers(tx.mods());
            let button = browser_pointer_button(tx.button());
            let clicks = drag.clicks.max(1);
            match drag.phase {
                rune::Phase::Down => {
                    tx.focus(drag_key.clone(), true);
                    dispatch(
                        s,
                        Action::BrowserPageFocus {
                            tab_id: tab.clone(),
                            focused: true,
                        },
                    );
                    dispatch(
                        s,
                        Action::BrowserPointerInput(BrowserPointerInput {
                            tab_id: tab,
                            action: BrowserPointerAction::Down,
                            x,
                            y,
                            button,
                            modifiers,
                            click_count: clicks,
                        }),
                    );
                }
                rune::Phase::Move => {
                    dispatch(
                        s,
                        Action::BrowserPointerInput(BrowserPointerInput {
                            tab_id: tab,
                            action: BrowserPointerAction::Move,
                            x,
                            y,
                            button,
                            modifiers,
                            click_count: clicks,
                        }),
                    );
                }
                rune::Phase::Up => {
                    dispatch(
                        s,
                        Action::BrowserPointerInput(BrowserPointerInput {
                            tab_id: tab,
                            action: BrowserPointerAction::Up,
                            x,
                            y,
                            button,
                            modifiers,
                            click_count: clicks,
                        }),
                    );
                }
            }
        },
    );

    let move_tab = tab_id.to_string();
    frame = frame.on_pointer_move_local(move |s: &mut AppState, event, tx: &mut rune::Tx| {
        if event.pressing {
            return;
        }
        let (x, y) = clamp_point(event.x, event.y, event.w, event.h);
        dispatch(
            s,
            Action::BrowserPointerInput(BrowserPointerInput {
                tab_id: move_tab.clone(),
                action: BrowserPointerAction::Move,
                x,
                y,
                button: BrowserPointerButton::Left,
                modifiers: browser_modifiers(tx.mods()),
                click_count: 1,
            }),
        );
    });

    let wheel_tab = tab_id.to_string();
    frame = frame.on_wheel(
        move |s: &mut AppState, event: rune::WheelEvent, _tx: &mut rune::Tx| {
            dispatch(
                s,
                Action::BrowserWheelInput(BrowserWheelInput {
                    tab_id: wheel_tab.clone(),
                    x: if event.x.is_finite() {
                        event.x.max(0.0)
                    } else {
                        0.0
                    },
                    y: if event.y.is_finite() {
                        event.y.max(0.0)
                    } else {
                        0.0
                    },
                    delta_x: event.dx,
                    delta_y: event.dy,
                    modifiers: browser_modifiers(event.mods),
                }),
            );
            true
        },
    );

    let hover_tab = tab_id.to_string();
    frame = frame.on_hover_change(move |s: &mut AppState, inside: bool, _tx: &mut rune::Tx| {
        if !inside {
            dispatch(
                s,
                Action::BrowserPointerLeave {
                    tab_id: hover_tab.clone(),
                },
            );
        }
    });

    let key_tab = tab_id.to_string();
    frame = frame.on_key(
        move |s: &mut AppState, event: &rune::KeyEvent, tx: &mut rune::Tx| {
            if s.browser.ime_composing(&key_tab) || !s.browser.page_focused(&key_tab) {
                return true;
            }
            let Some((key, text)) = browser_key_fields(event) else {
                return true;
            };
            dispatch(
                s,
                Action::BrowserKeyInput(BrowserKeyInput {
                    tab_id: key_tab.clone(),
                    action: BrowserKeyAction::Press,
                    key,
                    text,
                    modifiers: browser_modifiers(event.mods),
                    repeat: tx.key_repeat(),
                }),
            );
            true
        },
    );

    let key_up_tab = tab_id.to_string();
    frame = frame.on_key_up(
        move |s: &mut AppState, event: &rune::KeyEvent, _tx: &mut rune::Tx| {
            if s.browser.ime_composing(&key_up_tab) || !s.browser.page_focused(&key_up_tab) {
                return true;
            }
            let Some((key, _)) = browser_key_fields(event) else {
                return true;
            };
            dispatch(
                s,
                Action::BrowserKeyInput(BrowserKeyInput {
                    tab_id: key_up_tab.clone(),
                    action: BrowserKeyAction::Release,
                    key,
                    text: None,
                    modifiers: browser_modifiers(event.mods),
                    repeat: false,
                }),
            );
            true
        },
    );

    frame
}

fn host_view(
    state: &AppState,
    tokens: AdloTokens,
    prefix: &str,
    center: bool,
    toolbar_collapsed: bool,
) -> El {
    let language = state.language;
    let root_key = format!("{prefix}-panel");
    let root = col()
        .key(root_key)
        .role("region")
        .label(t(language, "browser.title").to_string())
        .grow(1.0)
        .h_full()
        .min_w(0.0)
        .min_h(0.0)
        .gap(0.0)
        .fill(tokens.bg);

    let offline = state.base_url.is_none() && !state.browser.loaded && !state.browser.connected;
    let unavailable_error: Option<String> = if offline {
        Some(t(language, "browser.offline").to_string())
    } else if state.browser.connected {
        None
    } else if let Some(error) = state.browser.error.clone() {
        Some(error)
    } else if state.browser.loaded {
        Some(t(language, "browser.unavailable").to_string())
    } else {
        None
    };
    if let Some(error) = unavailable_error {
        return root.child(unavailable_view(state, tokens, prefix, error));
    }
    if !state.browser.connected {
        return root.child(connecting_view(state, tokens, prefix));
    }

    let tab_id: Option<String> = if center {
        state
            .shell
            .active_center_tab()
            .filter(|tab| tab.kind == CenterTabKind::Browser)
            .and_then(|tab| tab.ref_id.clone())
            .filter(|id| state.browser.tab(id).is_some())
    } else {
        state.browser.panel_tab_id()
    };
    let tab = tab_id
        .as_deref()
        .and_then(|id| state.browser.tab(id))
        .cloned();
    let tab_loading = tab.as_ref().is_some_and(|tab| tab.loading);

    let mut root = root;
    if !toolbar_collapsed {
        root = root.child(browser_toolbar(
            state,
            tokens,
            prefix,
            center,
            tab_id.clone(),
            tab.as_ref(),
        ));
        if !center && !state.browser.tabs.is_empty() {
            root = root.child(browser_tab_strip(state, tokens, prefix));
        }
    }
    if state.browser.search_engine_menu_open {
        root = root.child(engine_menu(state, tokens, prefix));
    }
    if let Some(error) = state.browser.error.clone()
        && state.browser.connected
    {
        root = root.child(
            row()
                .key(format!("{prefix}-error"))
                .w_full()
                .px(8.0)
                .py(6.0)
                .fill(tokens.danger_soft)
                .border_sides([0.0, 0.0, 1.0, 0.0], tokens.danger)
                .child(txt(error, tokens.danger, 12.0, 400.0).wrap()),
        );
    }
    if let Some(error) = state.browser.library_error.clone() {
        root = root.child(
            row()
                .key(format!("{prefix}-library-error"))
                .w_full()
                .px(8.0)
                .py(4.0)
                .fill(tokens.danger_soft)
                .border_sides([0.0, 0.0, 1.0, 0.0], tokens.danger)
                .child(txt(error, tokens.danger, 11.0, 400.0).wrap()),
        );
    }

    let mut viewport = col()
        .key(format!("{prefix}-viewport"))
        .w_full()
        .grow(1.0)
        .min_w(0.0)
        .min_h(0.0)
        .gap(0.0)
        .fill(tokens.bg);

    let frame_pixels = tab_id.as_deref().and_then(|id| state.browser.frame_for(id));
    let new_tab = tab.as_ref().is_none_or(|tab| is_new_tab_url(&tab.url));
    let pending_for_tab = tab_id
        .as_deref()
        .is_some_and(|id| state.browser.frame_pending_for(id));
    let landing_host = if center {
        BROWSER_HOST_CENTER
    } else {
        BROWSER_HOST_PANEL
    };

    if let (Some(tab), Some(frame)) = (tab.as_ref(), frame_pixels)
        && !new_tab
    {
        let label = if !tab.title.trim().is_empty() {
            tab.title.clone()
        } else if !tab.url.trim().is_empty() {
            tab.url.clone()
        } else {
            t(language, "browser.pageContent").to_string()
        };
        let frame_el = el()
            .key(format!("{prefix}-frame"))
            .w_full()
            .h_full()
            .pixels_fit(&frame.pixels, rune::SurfaceFit::Fill);
        viewport = viewport.child(frame_view(frame_el, state, prefix, &tab.id, label));
        let stale_frame = !frame.url.is_empty() && frame.url != tab.url;
        if tab.loading || pending_for_tab || stale_frame {
            viewport = viewport.child(
                row()
                    .key(format!("{prefix}-loading"))
                    .absolute(8.0, 8.0)
                    .padding(6.0)
                    .radius(4.0)
                    .fill(tokens.surface)
                    .border(1.0, tokens.border)
                    .child(txt(
                        t(language, "browser.loading"),
                        tokens.text_secondary,
                        11.0,
                        400.0,
                    )),
            );
        }
    } else if tab.is_none() {
        if state.browser.creating {
            viewport = viewport.child(
                col()
                    .key(format!("{prefix}-loading"))
                    .w_full()
                    .grow(1.0)
                    .items_center()
                    .justify_center()
                    .child(hint(tokens, t(language, "browser.creating"))),
            );
        } else {
            viewport = viewport.child(super::landing_view::landing(
                state,
                tokens,
                prefix,
                landing_host,
                None,
            ));
        }
    } else if new_tab {
        viewport = viewport.child(super::landing_view::landing(
            state,
            tokens,
            prefix,
            landing_host,
            tab_id.clone(),
        ));
    } else if tab_loading || pending_for_tab {
        viewport = viewport.child(
            col()
                .key(format!("{prefix}-loading"))
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .items_center()
                .justify_center()
                .gap(6.0)
                .padding(16.0)
                .child(txt(
                    t(language, "browser.loading"),
                    tokens.text_secondary,
                    12.0,
                    400.0,
                )),
        );
    } else {
        viewport = viewport.child(
            col()
                .key(format!("{prefix}-waiting"))
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .items_center()
                .justify_center()
                .gap(6.0)
                .padding(16.0)
                .child(hint(tokens, t(language, "browser.waiting"))),
        );
    }
    if let Some(message) = state.browser.frame_error.clone() {
        viewport = viewport.child(
            row()
                .key(format!("{prefix}-frame-error"))
                .absolute(8.0, 36.0)
                .padding(6.0)
                .radius(4.0)
                .fill(tokens.danger_soft)
                .border(1.0, tokens.danger)
                .child(txt(message, tokens.danger, 11.0, 400.0)),
        );
    }
    root = root.child(track_layout(viewport, prefix));
    root
}

fn collect_folder_options(
    state: &AppState,
    parent_id: Option<&str>,
    depth: usize,
    out: &mut Vec<(String, String, usize)>,
) {
    let mut folders: Vec<&adlo_protocol::BrowserBookmarkFolder> = state
        .browser
        .folders
        .iter()
        .filter(|folder| {
            folder.parent_type.as_deref() != Some("workspace")
                && folder.parent_id.as_deref() == parent_id
        })
        .collect();
    folders.sort_by(|left, right| left.name.cmp(&right.name));
    for folder in folders {
        out.push((folder.id.clone(), folder.name.clone(), depth));
        collect_folder_options(state, Some(folder.id.as_str()), depth + 1, out);
    }
}

fn bookmark_dialog_overlay(
    state: &AppState,
    tokens: AdloTokens,
    width: f32,
    height: f32,
) -> Option<El> {
    let dialog = state.browser.bookmark_dialog.as_ref()?;
    let language = state.language;
    let dialog_height = (height - 40.0).clamp(240.0, 420.0);
    let left = ((width - 460.0) / 2.0).max(0.0);
    let top = ((height - dialog_height) / 2.0).max(0.0);
    let mut body = col()
        .key("browser-bookmark-dialog")
        .role("dialog")
        .label(t(language, "browser.bookmarkDialogTitle").to_string())
        .absolute(left, top)
        .w(460.0)
        .h(dialog_height)
        .padding(16.0)
        .gap(8.0)
        .radius(6.0)
        .fill(tokens.card)
        .border(1.0, tokens.border_subtle)
        .shadow(10.0, 15.0, rune::Color::BLACK.alpha(0.35))
        .child(
            txt(
                t(language, "browser.bookmarkDialogTitle"),
                tokens.text,
                14.0,
                600.0,
            )
            .key("browser-bookmark-dialog-title"),
        )
        .child(
            txt(dialog.url.clone(), tokens.text_secondary, 11.0, 400.0)
                .key("browser-bookmark-dialog-url")
                .truncate(),
        )
        .child(txt(
            t(language, "browser.bookmarkName"),
            tokens.text_secondary,
            11.0,
            500.0,
        ))
        .child(
            text_input(&dialog.title_input, TextStyle::new(12.0, 400.0))
                .key("browser-bookmark-dialog-title-input")
                .label(t(language, "browser.bookmarkName").to_string())
                .w_full()
                .h(28.0)
                .padding(4.0)
                .radius(3.0)
                .fill(tokens.input_bg)
                .border(1.0, tokens.border)
                .color(tokens.text)
                .placeholder(t(language, "browser.bookmarkName"), tokens.text_muted)
                .on_edit(|s: &mut AppState| {
                    &mut s
                        .browser
                        .bookmark_dialog
                        .as_mut()
                        .expect("bookmark dialog")
                        .title_input
                }),
        );
    let mut folders = Vec::new();
    collect_folder_options(state, None, 0, &mut folders);
    let mut folder_list = col()
        .key("browser-bookmark-dialog-folders")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(1.0)
        .scroll(ScrollSpec::default());
    if folders.is_empty() {
        folder_list = folder_list.child(
            hint(tokens, t(language, "browser.noFolders"))
                .key("browser-bookmark-dialog-empty")
                .padding(6.0),
        );
    }
    for (id, name, depth) in folders {
        let selected =
            !dialog.creating_folder && dialog.selected_folder_id.as_deref() == Some(id.as_str());
        let select_id = id.clone();
        folder_list = folder_list.child(
            row()
                .key(format!("browser-bookmark-folder-option-{id}"))
                .role("option")
                .label(name.clone())
                .a11y_selected(selected)
                .focusable(true)
                .w_full()
                .h(26.0)
                .min_h(26.0)
                .pl(6.0 + depth as f32 * 14.0)
                .pr(6.0)
                .gap(4.0)
                .items_center()
                .radius(3.0)
                .fill(if selected {
                    tokens.accent_soft
                } else {
                    rune::Color::TRANSPARENT
                })
                .hover_fill(tokens.hover)
                .child(icon(&icons::FOLDER, 12.0).color(tokens.text_secondary))
                .child(
                    txt(
                        name,
                        if selected { tokens.accent } else { tokens.text },
                        11.0,
                        if selected { 600.0 } else { 400.0 },
                    )
                    .grow(1.0)
                    .truncate(),
                )
                .on_press(move |s: &mut AppState| {
                    dispatch(
                        s,
                        Action::BrowserBookmarkDialogSelectFolder(Some(select_id.clone())),
                    );
                }),
        );
    }
    body = body.child(folder_list);
    body = body.child(
        row()
            .w_full()
            .gap(6.0)
            .items_center()
            .child(link_button(
                tokens,
                "browser-bookmark-dialog-new-folder".into(),
                t(language, "browser.newFolderToggle").to_string(),
                true,
                dialog.creating_folder,
                |s: &mut AppState| dispatch(s, Action::BrowserBookmarkDialogNewFolderToggle),
            ))
            .child(el().grow(1.0)),
    );
    if dialog.creating_folder {
        body = body.child(
            text_input(&dialog.new_folder_name, TextStyle::new(12.0, 400.0))
                .key("browser-bookmark-dialog-new-folder-name")
                .label(t(language, "browser.folderName").to_string())
                .w_full()
                .h(26.0)
                .padding(4.0)
                .radius(3.0)
                .fill(tokens.input_bg)
                .border(1.0, tokens.border)
                .color(tokens.text)
                .placeholder(t(language, "browser.folderName"), tokens.text_muted)
                .on_edit(|s: &mut AppState| {
                    &mut s
                        .browser
                        .bookmark_dialog
                        .as_mut()
                        .expect("bookmark dialog")
                        .new_folder_name
                }),
        );
    }
    body = body.child(
        row()
            .w_full()
            .h(30.0)
            .gap(8.0)
            .items_center()
            .justify_end()
            .child(link_button(
                tokens,
                "browser-bookmark-dialog-cancel".into(),
                t(language, "common.cancel").to_string(),
                true,
                false,
                |s: &mut AppState| dispatch(s, Action::BrowserBookmarkDialogClose),
            ))
            .child(link_button(
                tokens,
                "browser-bookmark-dialog-save".into(),
                t(language, "browser.saveOnly").to_string(),
                true,
                false,
                |s: &mut AppState| {
                    dispatch(s, Action::BrowserBookmarkDialogSubmit { open_after: false });
                },
            ))
            .child(link_button(
                tokens,
                "browser-bookmark-dialog-save-open".into(),
                t(language, "browser.saveAndOpen").to_string(),
                true,
                true,
                |s: &mut AppState| {
                    dispatch(s, Action::BrowserBookmarkDialogSubmit { open_after: true });
                },
            )),
    );
    let scrim = el()
        .key("browser-bookmark-dialog-scrim")
        .absolute(0.0, 0.0)
        .w(width)
        .h(height)
        .fill(tokens.text.alpha(0.2))
        .on_press(|s: &mut AppState| dispatch(s, Action::BrowserBookmarkDialogClose));
    Some(
        el().key("browser-dialog-layer")
            .absolute(0.0, 0.0)
            .w(width)
            .h(height)
            .child(scrim)
            .child(body),
    )
}

fn delete_all_dialog_overlay(
    state: &AppState,
    tokens: AdloTokens,
    width: f32,
    height: f32,
) -> Option<El> {
    if !state.browser.delete_all_confirm {
        return None;
    }
    let language = state.language;
    let left = ((width - 440.0) / 2.0).max(0.0);
    let top = ((height - 180.0) / 2.0).max(0.0);
    let body = col()
        .key("browser-delete-all-dialog")
        .role("alertdialog")
        .label(t(language, "browser.deleteAllBookmarksConfirmTitle").to_string())
        .absolute(left, top)
        .w(440.0)
        .min_h(180.0)
        .padding(16.0)
        .gap(8.0)
        .radius(6.0)
        .fill(tokens.card)
        .border(1.0, tokens.border_subtle)
        .shadow(10.0, 15.0, rune::Color::BLACK.alpha(0.35))
        .child(
            txt(
                t(language, "browser.deleteAllBookmarksConfirmTitle"),
                tokens.text,
                14.0,
                600.0,
            )
            .key("browser-delete-all-title"),
        )
        .child(
            txt(
                t(language, "browser.deleteAllBookmarksConfirmMessage"),
                tokens.text_secondary,
                12.0,
                400.0,
            )
            .key("browser-delete-all-message")
            .wrap(),
        )
        .child(el().grow(1.0))
        .child(
            row()
                .w_full()
                .h(30.0)
                .gap(8.0)
                .items_center()
                .justify_end()
                .child(link_button(
                    tokens,
                    "browser-delete-all-cancel".into(),
                    t(language, "common.cancel").to_string(),
                    true,
                    false,
                    |s: &mut AppState| dispatch(s, Action::BrowserDeleteAllBookmarksCancel),
                ))
                .child(link_button(
                    tokens,
                    "browser-delete-all-confirm".into(),
                    t(language, "browser.deleteAllBookmarksConfirmAction").to_string(),
                    true,
                    true,
                    |s: &mut AppState| dispatch(s, Action::BrowserDeleteAllBookmarksConfirm),
                )),
        );
    let scrim = el()
        .key("browser-delete-all-scrim")
        .absolute(0.0, 0.0)
        .w(width)
        .h(height)
        .fill(tokens.text.alpha(0.2))
        .on_press(|s: &mut AppState| dispatch(s, Action::BrowserDeleteAllBookmarksCancel));
    Some(
        el().key("browser-delete-all-layer")
            .absolute(0.0, 0.0)
            .w(width)
            .h(height)
            .child(scrim)
            .child(body),
    )
}

/// Full-window modal overlay for browser bookmark and delete-all dialogs.
pub fn overlay(state: &AppState, tokens: AdloTokens, width: f32, height: f32) -> Option<El> {
    if let Some(dialog) = delete_all_dialog_overlay(state, tokens, width, height) {
        return Some(dialog);
    }
    bookmark_dialog_overlay(state, tokens, width, height)
}
