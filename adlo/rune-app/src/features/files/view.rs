//! R2b right-panel Files tool: real workspace tree, explicit file-operation
//! forms, filename/content search, outline and a read-only document preview.
//! Full editing and previews remain R2c work.

use adlo_protocol::WorkspaceTreeNode;
use rune::{El, FileDialogOptions, ScrollSpec, TextStyle, col, el, icon, row, text_input};

use crate::app::state::AppState;
use crate::app::update::{Action, dispatch};
use crate::design::theme::AdloTokens;
use crate::features::files::{FileEditor, FileOpKind, FilesNavigatorMode, FilesSearchMode};
use crate::i18n::t;
use crate::icons;
use crate::kit::widgets::{button_sm, hint, txt};

fn open_folder_dialog(state: &mut AppState, tx: &mut rune::Tx) {
    let title = t(state.language, "workspace.pickFolder").to_string();
    tx.open_folder(
        FileDialogOptions {
            title,
            ..Default::default()
        },
        |state: &mut AppState, result: rune::FileDialogResult, _tx: &mut rune::Tx| match result {
            Ok(Some(path)) => {
                dispatch(
                    state,
                    Action::WorkspaceOpen(path.to_string_lossy().into_owned()),
                );
            }
            Ok(None) => {}
            Err(error) => dispatch(state, Action::WorkspaceFailed(error.to_string())),
        },
    );
}

fn open_files_menu(state: &mut AppState, tx: &mut rune::Tx) {
    let language = state.language;
    let has_selected = state.files.selected.is_some();
    let has_editor = state.files.editor.is_some();
    let word_wrap = state
        .files
        .editor
        .as_ref()
        .is_some_and(|editor| editor.word_wrap);
    let line_numbers = state
        .files
        .editor
        .as_ref()
        .is_some_and(|editor| editor.show_line_numbers);
    let menu = rune::PopupMenu::new()
        .item(
            rune::PopupItem::new("copy-relative", t(language, "workspace.copyRelativePath"))
                .enabled(has_selected),
        )
        .item(
            rune::PopupItem::new("copy-full", t(language, "workspace.copyFullPath"))
                .enabled(has_selected),
        )
        .separator()
        .item(
            rune::PopupItem::new("word-wrap", t(language, "workspace.wordWrap"))
                .checked(word_wrap)
                .enabled(has_editor),
        )
        .item(
            rune::PopupItem::new("line-numbers", t(language, "workspace.lineNumbers"))
                .checked(line_numbers)
                .enabled(has_editor),
        )
        .item(rune::PopupItem::new("find", t(language, "workspace.find")).enabled(has_editor))
        .separator()
        .item(
            rune::PopupItem::new("font-increase", t(language, "workspace.fontIncrease"))
                .enabled(has_editor),
        )
        .item(
            rune::PopupItem::new("font-decrease", t(language, "workspace.fontDecrease"))
                .enabled(has_editor),
        );
    tx.popup_menu(
        menu,
        "files-context-menu",
        |s: &mut AppState, picked: Option<&str>, tx: &mut rune::Tx| match picked {
            Some("copy-relative") => {
                if let Some(relative) = s.files.selected.clone() {
                    tx.copy(relative);
                    s.push_toast(
                        crate::app::state::ToastKind::Info,
                        t(s.language, "workspace.pathCopied").to_string(),
                    );
                }
            }
            Some("copy-full") => {
                if let (Some(root), Some(relative)) = (
                    s.files
                        .current
                        .as_ref()
                        .map(|workspace| workspace.root_path.clone()),
                    s.files.selected.clone(),
                ) {
                    let full = if cfg!(windows) {
                        format!(
                            "{}\\{}",
                            root.trim_end_matches(['/', '\\']).replace('/', "\\"),
                            relative.replace('/', "\\")
                        )
                    } else {
                        format!(
                            "{}/{}",
                            root.trim_end_matches('/'),
                            relative.trim_start_matches('/')
                        )
                    };
                    tx.copy(full);
                    s.push_toast(
                        crate::app::state::ToastKind::Info,
                        t(s.language, "workspace.pathCopied").to_string(),
                    );
                }
            }
            Some("word-wrap") => {
                dispatch(s, Action::WorkspaceWordWrapToggle);
            }
            Some("line-numbers") => {
                dispatch(s, Action::WorkspaceLineNumbersToggle);
            }
            Some("find") => {
                dispatch(s, Action::WorkspaceEditorFindToggle);
                if s.files
                    .editor
                    .as_ref()
                    .is_some_and(|editor| editor.find_open)
                {
                    tx.focus("files-editor-find-input", true);
                }
            }
            Some("font-increase") => {
                dispatch(s, Action::WorkspaceEditorFontIncrease);
            }
            Some("font-decrease") => {
                dispatch(s, Action::WorkspaceEditorFontDecrease);
            }
            _ => {}
        },
    );
}

fn open_workspace_menu(state: &mut AppState, tx: &mut rune::Tx) {
    let mut list = state.files.workspaces.clone();
    if list.is_empty()
        && let Some(current) = state.files.current.clone()
    {
        list.push(current);
    }
    let current_id = state
        .files
        .current
        .as_ref()
        .map(|workspace| workspace.id.clone());
    let mut menu = rune::PopupMenu::new();
    for workspace in &list {
        menu = menu.item(
            rune::PopupItem::new(workspace.id.clone(), workspace.name.clone())
                .checked(current_id.as_deref() == Some(workspace.id.as_str())),
        );
    }
    tx.popup_menu(
        menu,
        "files-workspace-switcher",
        move |s: &mut AppState, picked: Option<&str>, _tx: &mut rune::Tx| {
            if let Some(id) = picked {
                let path = s
                    .files
                    .workspaces
                    .iter()
                    .find(|workspace| workspace.id == id)
                    .or_else(|| {
                        s.files
                            .current
                            .as_ref()
                            .filter(|workspace| workspace.id == id)
                    })
                    .map(|workspace| workspace.path.clone());
                if let Some(path) = path {
                    dispatch(s, Action::WorkspaceOpen(path));
                }
            }
        },
    );
}

fn open_op_target_menu(state: &mut AppState, tx: &mut rune::Tx) {
    let Some(form) = state.files.op.as_ref() else {
        return;
    };
    let selected = form.target_workspace_id.clone();
    let mut workspaces = state.files.workspaces.clone();
    if workspaces.is_empty()
        && let Some(current) = state.files.current.clone()
    {
        workspaces.push(current);
    }
    let mut menu = rune::PopupMenu::new();
    for workspace in &workspaces {
        menu = menu.item(
            rune::PopupItem::new(workspace.id.clone(), workspace.name.clone())
                .checked(selected.as_deref() == Some(workspace.id.as_str())),
        );
    }
    tx.popup_menu(
        menu,
        "files-op-target",
        move |s: &mut AppState, picked: Option<&str>, _tx: &mut rune::Tx| {
            if let Some(id) = picked {
                dispatch(s, Action::WorkspaceOpTargetSelected(id.to_string()));
            }
        },
    );
}

fn small_button(
    tokens: AdloTokens,
    key: &str,
    label: &str,
    active: bool,
    enabled: bool,
    handler: impl Fn(&mut AppState, &mut rune::Tx) + 'static,
) -> El {
    row()
        .key(key)
        .role("button")
        .label(label.to_string())
        .help(label.to_string())
        .focusable(enabled)
        .h(24.0)
        .px(5.0)
        .items_center()
        .radius(2.0)
        .fill(if active {
            tokens.pressed
        } else {
            rune::Color::TRANSPARENT
        })
        .hover_fill(tokens.hover)
        .press_fill(tokens.pressed)
        .disabled(!enabled)
        .layer_opacity(if enabled { 1.0 } else { 0.45 })
        .child(txt(label.to_string(), tokens.text_secondary, 11.0, 500.0))
        .on_press(handler)
}

fn icon_button(
    tokens: AdloTokens,
    key: &str,
    glyph: &'static rune::Icon,
    label: &str,
    handler: impl Fn(&mut AppState, &mut rune::Tx) + 'static,
) -> El {
    row()
        .key(key)
        .role("button")
        .label(label.to_string())
        .help(label.to_string())
        .focusable(true)
        .size(28.0, 28.0)
        .items_center()
        .justify_center()
        .radius(2.0)
        .hover_fill(tokens.hover)
        .press_fill(tokens.pressed)
        .child(icon(glyph, 14.0).color(tokens.text_secondary))
        .on_press(handler)
}

fn context_button(
    tokens: AdloTokens,
    key: &str,
    glyph: &'static rune::Icon,
    label: &str,
    active: bool,
    enabled: bool,
    handler: impl Fn(&mut AppState, &mut rune::Tx) + 'static,
) -> El {
    row()
        .key(key)
        .role("button")
        .label(label.to_string())
        .help(label.to_string())
        .focusable(enabled)
        .size(28.0, 28.0)
        .items_center()
        .justify_center()
        .radius(2.0)
        .fill(if active {
            tokens.pressed
        } else {
            rune::Color::TRANSPARENT
        })
        .hover_fill(tokens.hover)
        .press_fill(tokens.pressed)
        .disabled(!enabled)
        .layer_opacity(if enabled { 1.0 } else { 0.45 })
        .child(icon(glyph, 14.0).color(tokens.text_secondary))
        .on_press(handler)
}

fn toolbar(state: &AppState, tokens: AdloTokens) -> El {
    let language = state.language;
    let back_enabled = state.files.history_index.is_some_and(|index| index > 0);
    let forward_enabled = state
        .files
        .history_index
        .is_some_and(|index| index + 1 < state.files.file_history.len());
    row()
        .key("rightpanel-toolbar")
        .role("toolbar")
        .label(t(language, "workspace.title").to_string())
        .w_full()
        .h(40.0)
        .min_h(40.0)
        .px(8.0)
        .gap(4.0)
        .items_center()
        .border_sides([0.0, 0.0, 1.0, 0.0], tokens.border_subtle)
        .child(context_button(
            tokens,
            "files-nav-toggle",
            if state.files.navigator_collapsed {
                &icons::PANEL_LEFT
            } else {
                &icons::PANEL_LEFT_CLOSE
            },
            t(language, "workspace.navToggle"),
            false,
            true,
            |s: &mut AppState, _tx: &mut rune::Tx| dispatch(s, Action::WorkspaceNavigatorToggle),
        ))
        .child(el().w(1.0).h(16.0).fill(tokens.border))
        .child(context_button(
            tokens,
            "files-search-toggle",
            &icons::SEARCH,
            t(language, "workspace.searchToggle"),
            state.files.navigator_mode == FilesNavigatorMode::Search,
            true,
            |s: &mut AppState, _tx: &mut rune::Tx| {
                dispatch(s, Action::WorkspaceNavigatorSearchToggle)
            },
        ))
        .child(context_button(
            tokens,
            "files-history-back",
            &icons::ARROW_LEFT,
            t(language, "workspace.historyBack"),
            false,
            back_enabled,
            |s: &mut AppState, _tx: &mut rune::Tx| dispatch(s, Action::WorkspaceHistoryBack),
        ))
        .child(context_button(
            tokens,
            "files-history-forward",
            &icons::ARROW_RIGHT,
            t(language, "workspace.historyForward"),
            false,
            forward_enabled,
            |s: &mut AppState, _tx: &mut rune::Tx| dispatch(s, Action::WorkspaceHistoryForward),
        ))
        .child(el().grow(1.0))
        .child(context_button(
            tokens,
            "files-preview-toggle",
            &icons::EYE,
            if state.files.preview_mode {
                t(language, "workspace.edit")
            } else {
                t(language, "workspace.preview")
            },
            state.files.preview_mode,
            true,
            |s: &mut AppState, _tx: &mut rune::Tx| dispatch(s, Action::WorkspacePreviewToggle),
        ))
        .child(context_button(
            tokens,
            "files-context-menu",
            &icons::MORE_VERTICAL,
            t(language, "workspace.moreActions"),
            false,
            true,
            open_files_menu,
        ))
}

fn navigator_header(state: &AppState, tokens: AdloTokens) -> El {
    let language = state.language;
    let title = state
        .files
        .current
        .as_ref()
        .map(|workspace| workspace.name.clone())
        .unwrap_or_else(|| t(language, "workspace.title").to_string());
    row()
        .key("files-navigator-header")
        .w_full()
        .h(34.0)
        .min_h(34.0)
        .px(8.0)
        .gap(4.0)
        .items_center()
        .child(
            row()
                .key("files-workspace-switcher")
                .role("button")
                .label(t(language, "workspace.switchWorkspace").to_string())
                .help(t(language, "workspace.switchWorkspace").to_string())
                .focusable(true)
                .grow(1.0)
                .min_w(0.0)
                .gap(4.0)
                .items_center()
                .radius(2.0)
                .hover_fill(tokens.hover)
                .press_fill(tokens.pressed)
                .child(
                    txt(title, tokens.text, 12.0, 600.0)
                        .grow(1.0)
                        .shrink()
                        .truncate()
                        .key("files-workspace-name"),
                )
                .child(icon(&icons::CHEVRON_DOWN, 12.0).color(tokens.text_muted))
                .on_press(open_workspace_menu),
        )
        .child(icon_button(
            tokens,
            "files-refresh",
            &icons::CHEVRON_DOWN,
            t(language, "workspace.refresh"),
            |s: &mut AppState, _tx: &mut rune::Tx| dispatch(s, Action::WorkspaceRefresh),
        ))
        .child(icon_button(
            tokens,
            "files-open-folder",
            &icons::FOLDER_PLUS,
            t(language, "workspace.openFolder"),
            open_folder_dialog,
        ))
}

fn workspace_sidebar(state: &AppState, tokens: AdloTokens) -> Option<El> {
    if state.files.workspaces.len() <= 1 {
        return None;
    }
    let language = state.language;
    let mut list = col()
        .key("files-workspace-sidebar")
        .w_full()
        .gap(0.0)
        .border_sides([0.0, 0.0, 1.0, 0.0], tokens.border_subtle)
        .child(
            row().w_full().h(24.0).px(8.0).items_center().child(
                txt(
                    format!(
                        "{} · {}",
                        t(language, "workspace.title"),
                        state.files.workspaces.len()
                    ),
                    tokens.text_secondary,
                    10.0,
                    600.0,
                )
                .truncate(),
            ),
        );
    for workspace in &state.files.workspaces {
        let active = state
            .files
            .current
            .as_ref()
            .is_some_and(|current| current.id == workspace.id);
        let path = workspace.path.clone();
        list = list.child(
            row()
                .key(format!("files-workspace-row-{}", workspace.id))
                .role("button")
                .label(workspace.name.clone())
                .help(workspace.path.clone())
                .focusable(true)
                .w_full()
                .h(24.0)
                .px(8.0)
                .items_center()
                .fill(if active {
                    tokens.pressed
                } else {
                    rune::Color::TRANSPARENT
                })
                .hover_fill(tokens.hover)
                .press_fill(tokens.pressed)
                .child(
                    txt(
                        workspace.name.clone(),
                        if active {
                            tokens.text
                        } else {
                            tokens.text_secondary
                        },
                        11.0,
                        if active { 600.0 } else { 400.0 },
                    )
                    .grow(1.0)
                    .truncate(),
                )
                .on_press(move |s: &mut AppState| {
                    dispatch(s, Action::WorkspaceOpen(path.clone()));
                }),
        );
    }
    Some(list)
}

fn search_panel(state: &AppState, tokens: AdloTokens) -> El {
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

fn navigator_search_results(state: &AppState, tokens: AdloTokens) -> El {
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

fn short_label_key(kind: FileOpKind) -> &'static str {
    match kind {
        FileOpKind::NewFile => "workspace.newFileShort",
        FileOpKind::NewFolder => "workspace.newFolderShort",
        FileOpKind::Rename => "workspace.renameShort",
        FileOpKind::Duplicate => "workspace.duplicateShort",
        FileOpKind::Move => "workspace.moveShort",
        FileOpKind::Delete => "workspace.deleteShort",
    }
}

fn navigator_actions(state: &AppState, tokens: AdloTokens) -> El {
    let language = state.language;
    let mut first = row()
        .key("files-actions")
        .w_full()
        .px(8.0)
        .pb(2.0)
        .gap(2.0)
        .items_center();
    for kind in [
        FileOpKind::NewFile,
        FileOpKind::NewFolder,
        FileOpKind::Rename,
        FileOpKind::Move,
    ] {
        let enabled = !kind.needs_selection() || state.files.selected.is_some();
        first = first.child(small_button(
            tokens,
            &format!("files-action-{}", kind.key()),
            t(language, short_label_key(kind)),
            false,
            enabled,
            move |s: &mut AppState, _tx: &mut rune::Tx| {
                dispatch(s, Action::WorkspaceOpOpen(kind));
            },
        ));
    }
    let mut second = row()
        .key("files-actions-secondary")
        .w_full()
        .px(8.0)
        .pb(4.0)
        .gap(2.0)
        .items_center();
    for kind in [FileOpKind::Duplicate, FileOpKind::Delete] {
        let enabled = state.files.selected.is_some();
        second = second.child(small_button(
            tokens,
            &format!("files-action-{}", kind.key()),
            t(language, short_label_key(kind)),
            false,
            enabled,
            move |s: &mut AppState, _tx: &mut rune::Tx| {
                dispatch(s, Action::WorkspaceOpOpen(kind));
            },
        ));
    }
    let outline_enabled = state
        .files
        .selected
        .as_deref()
        .is_some_and(|path| !path.is_empty());
    second = second.child(small_button(
        tokens,
        "files-action-outline",
        t(language, "workspace.outlineShort"),
        false,
        outline_enabled,
        |s: &mut AppState, _tx: &mut rune::Tx| {
            if let Some(path) = s.files.selected.clone() {
                dispatch(s, Action::WorkspaceOutlineRequest(path));
            }
        },
    ));
    let mut root = col()
        .key("files-actions-panel")
        .w_full()
        .gap(0.0)
        .child(first)
        .child(second);
    if let Some(error) = &state.files.action_error {
        root = root.child(
            row()
                .key("files-action-error")
                .w_full()
                .px(8.0)
                .pb(4.0)
                .child(txt(error.clone(), tokens.danger, 11.0, 400.0).wrap()),
        );
    }
    root
}

fn op_form(state: &AppState, tokens: AdloTokens) -> Option<El> {
    let form = state.files.op.as_ref()?;
    let language = state.language;
    let title = t(language, form.kind.label_key());
    let mut root = col()
        .key("files-op-form")
        .w_full()
        .px(8.0)
        .py(6.0)
        .gap(4.0)
        .border_sides([1.0, 0.0, 0.0, 0.0], tokens.border_subtle)
        .child(txt(title.to_string(), tokens.text, 12.0, 600.0).key("files-op-title"));
    if matches!(form.kind, FileOpKind::Duplicate | FileOpKind::Move) {
        let target_name = form
            .target_workspace_id
            .as_deref()
            .and_then(|id| {
                state
                    .files
                    .workspaces
                    .iter()
                    .find(|workspace| workspace.id == id)
                    .map(|workspace| workspace.name.clone())
            })
            .or_else(|| {
                state
                    .files
                    .current
                    .as_ref()
                    .map(|workspace| workspace.name.clone())
            })
            .unwrap_or_default();
        root = root.child(
            row()
                .w_full()
                .gap(4.0)
                .items_center()
                .child(txt(
                    t(language, "workspace.targetWorkspace").to_string(),
                    tokens.text_secondary,
                    10.0,
                    400.0,
                ))
                .child(
                    row()
                        .key("files-op-target")
                        .role("button")
                        .label(t(language, "workspace.targetWorkspace").to_string())
                        .focusable(true)
                        .grow(1.0)
                        .min_w(0.0)
                        .gap(4.0)
                        .items_center()
                        .radius(2.0)
                        .px(4.0)
                        .h(24.0)
                        .hover_fill(tokens.hover)
                        .press_fill(tokens.pressed)
                        .child(
                            txt(target_name, tokens.text, 11.0, 400.0)
                                .grow(1.0)
                                .truncate(),
                        )
                        .child(icon(&icons::CHEVRON_DOWN, 12.0).color(tokens.text_muted))
                        .on_press(open_op_target_menu),
                ),
        );
    }
    if form.kind == FileOpKind::Delete {
        root = root
            .child(hint(tokens, t(language, "workspace.deleteHint")).key("files-op-delete-hint"))
            .child(
                txt(
                    state.files.selected.clone().unwrap_or_default(),
                    tokens.text_secondary,
                    11.0,
                    400.0,
                )
                .wrap()
                .key("files-op-delete-path"),
            );
    } else {
        let (label_key, placeholder_key) = if form.kind == FileOpKind::Rename {
            ("workspace.newNameLabel", "workspace.newNameLabel")
        } else {
            ("workspace.pathLabel", "workspace.pathLabel")
        };
        let input = text_input(&form.input, TextStyle::new(12.0, 400.0))
            .key("files-op-input")
            .label(t(language, label_key).to_string())
            .w_full()
            .h(26.0)
            .padding(4.0)
            .radius(2.0)
            .fill(tokens.input_bg)
            .border(1.0, tokens.border)
            .color(tokens.text)
            .placeholder(t(language, placeholder_key), tokens.text_muted)
            .disabled(state.files.op_busy)
            .on_edit(|s: &mut AppState| match s.files.op.as_mut() {
                Some(form) => &mut form.input,
                None => unreachable!("operation form was rendered"),
            })
            .on_mount(|_s: &mut AppState, tx: &mut rune::Tx| {
                tx.focus("files-op-input", true);
            });
        root = root.child(input);
    }
    if let Some(error) = &form.error {
        root = root.child(
            txt(error.clone(), tokens.danger, 11.0, 400.0)
                .wrap()
                .key("files-op-error"),
        );
    }
    let confirm = if form.kind == FileOpKind::Delete {
        "workspace.confirmDelete"
    } else {
        "workspace.confirm"
    };
    Some(
        root.child(
            row()
                .key("files-op-actions")
                .w_full()
                .gap(4.0)
                .items_center()
                .child(small_button(
                    tokens,
                    "files-op-confirm",
                    t(language, confirm),
                    true,
                    !state.files.op_busy,
                    |s: &mut AppState, _tx: &mut rune::Tx| {
                        dispatch(s, Action::WorkspaceOpSubmit);
                    },
                ))
                .child(small_button(
                    tokens,
                    "files-op-cancel",
                    t(language, "workspace.cancel"),
                    false,
                    !state.files.op_busy,
                    |s: &mut AppState, _tx: &mut rune::Tx| {
                        dispatch(s, Action::WorkspaceOpCancel);
                    },
                )),
        ),
    )
}

fn empty(state: &AppState, tokens: AdloTokens) -> El {
    let language = state.language;
    let mut root = col()
        .key("files-empty")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .padding(16.0)
        .gap(10.0)
        .items_center()
        .justify_center()
        .child(txt(
            t(language, "workspace.empty"),
            tokens.text,
            13.0,
            600.0,
        ))
        .child(hint(tokens, t(language, "workspace.emptyHint")));
    if let Some(error) = &state.files.error {
        root = root.child(txt(error.clone(), tokens.danger, 11.0, 400.0).wrap());
    }
    root.child(
        row()
            .key("files-open-folder-empty")
            .role("button")
            .label(t(language, "workspace.openFolder").to_string())
            .help(t(language, "workspace.openFolder").to_string())
            .focusable(true)
            .h(30.0)
            .px(10.0)
            .items_center()
            .gap(4.0)
            .radius(2.0)
            .hover_fill(tokens.hover)
            .press_fill(tokens.pressed)
            .child(icon(&icons::FOLDER_PLUS, 14.0).color(tokens.text_secondary))
            .child(txt(
                t(language, "workspace.openFolder"),
                tokens.text,
                12.0,
                400.0,
            ))
            .on_press(open_folder_dialog),
    )
}

fn node_row(state: &AppState, tokens: AdloTokens, node: &WorkspaceTreeNode, depth: usize) -> El {
    let expanded = node.kind == "directory" && state.files.expanded.contains(&node.path);
    let selected = state.files.selected.as_deref() == Some(node.path.as_str());
    let indent = 6.0 + depth as f32 * 12.0;
    let key = format!("file-node-{}", node.path.replace('/', ":"));
    let mut row = row()
        .key(key)
        .role("treeitem")
        .label(node.name.clone())
        .focusable(true)
        .w_full()
        .h(24.0)
        .pl(indent)
        .pr(6.0)
        .gap(4.0)
        .items_center()
        .fill(if selected {
            tokens.pressed
        } else {
            rune::Color::TRANSPARENT
        })
        .hover_fill(tokens.hover);
    if node.kind == "directory" {
        row = row
            .child(
                icon(
                    if expanded {
                        &icons::CHEVRON_DOWN
                    } else {
                        &icons::CHEVRON_RIGHT
                    },
                    12.0,
                )
                .color(tokens.text_muted),
            )
            .child(icon(&icons::FOLDER, 14.0).color(tokens.text_secondary));
    } else {
        row = row
            .child(el().w(12.0))
            .child(icon(&icons::FILE, 14.0).color(tokens.text_secondary));
    }
    row.child(
        txt(node.name.clone(), tokens.text, 12.0, 400.0)
            .grow(1.0)
            .shrink()
            .truncate(),
    )
    .on_press({
        let path = node.path.clone();
        let directory = node.kind == "directory";
        move |s: &mut AppState| {
            if directory {
                dispatch(s, Action::WorkspaceNodeToggle(path.clone()));
            } else {
                dispatch(s, Action::WorkspaceNodeSelect(path.clone()));
            }
        }
    })
}

fn tree(state: &AppState, tokens: AdloTokens) -> El {
    let language = state.language;
    let rows = state.files.visible_rows();
    let mut list = col()
        .key("file-tree")
        .role("tree")
        .label(t(language, "workspace.files").to_string())
        .w_full()
        .padding(0.0)
        .gap(0.0);
    for (node, depth) in rows {
        list = list.child(node_row(state, tokens, &node, depth));
    }
    if let Some(error) = &state.files.tree_error {
        list = list.child(
            col()
                .w_full()
                .padding(8.0)
                .gap(6.0)
                .child(txt(error.clone(), tokens.danger, 11.0, 400.0).wrap())
                .child(button_sm::<AppState>(
                    tokens,
                    "files-tree-retry",
                    t(language, "workspace.retry"),
                    false,
                    true,
                    |s| dispatch(s, Action::WorkspaceRefresh),
                )),
        );
    }
    if state.files.tree_loading {
        list = list.child(
            row()
                .key("files-tree-loading")
                .w_full()
                .padding(8.0)
                .child(hint(tokens, t(language, "workspace.loading"))),
        );
    }
    if rows_empty(&state.files.root_children) && !state.files.tree_loading {
        list = list.child(
            row()
                .key("files-tree-empty")
                .w_full()
                .padding(12.0)
                .child(hint(tokens, t(language, "workspace.emptyDirectory"))),
        );
    }
    col()
        .key("files-tree-scroll")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .child(list)
}

fn detail_shell(tokens: AdloTokens, header: &str, key: &str, body: El) -> El {
    col()
        .key("files-detail")
        .w_full()
        .h_full()
        .min_h(0.0)
        .grow(1.0)
        .gap(0.0)
        .child(
            row()
                .key(key)
                .w_full()
                .h(26.0)
                .min_h(26.0)
                .px(8.0)
                .items_center()
                .border_sides([0.0, 0.0, 1.0, 0.0], tokens.border_subtle)
                .child(
                    txt(header.to_string(), tokens.text_secondary, 11.0, 600.0)
                        .grow(1.0)
                        .truncate(),
                ),
        )
        .child(
            col()
                .key("files-detail-scroll")
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .scroll(ScrollSpec::default())
                .child(body),
        )
}

fn result_note(tokens: AdloTokens, key: &str, text: &str) -> El {
    row()
        .key(key)
        .w_full()
        .padding(8.0)
        .child(hint(tokens, text))
}

fn search_more_control(tokens: AdloTokens, language: adlo_protocol::Language) -> El {
    col()
        .key("files-search-more")
        .w_full()
        .px(8.0)
        .pb(4.0)
        .gap(4.0)
        .child(hint(tokens, t(language, "workspace.searchMore")))
        .child(small_button(
            tokens,
            "files-search-load-more",
            t(language, "workspace.loadMore"),
            false,
            true,
            |s: &mut AppState, _tx: &mut rune::Tx| {
                dispatch(s, Action::WorkspaceSearchMore);
            },
        ))
}

fn editor_detail(tokens: AdloTokens, language: adlo_protocol::Language, editor: &FileEditor) -> El {
    let save_label = if editor.saving {
        t(language, "workspace.saving")
    } else {
        t(language, "workspace.save")
    };
    let mut header = row()
        .key("files-document-path")
        .w_full()
        .h(30.0)
        .min_h(30.0)
        .px(8.0)
        .gap(6.0)
        .items_center()
        .border_sides([0.0, 0.0, 1.0, 0.0], tokens.border_subtle)
        .child(
            txt(editor.path.clone(), tokens.text, 11.0, 600.0)
                .grow(1.0)
                .truncate(),
        );
    if editor.dirty {
        header = header.child(
            txt(
                t(language, "workspace.unsaved"),
                tokens.text_secondary,
                10.0,
                500.0,
            )
            .key("files-editor-dirty"),
        );
    }
    if editor.external_change {
        header = header.child(
            txt(
                t(language, "workspace.externalChanged"),
                tokens.warning,
                10.0,
                500.0,
            )
            .key("files-editor-external"),
        );
    }
    header = header.child(small_button(
        tokens,
        "files-editor-save",
        save_label,
        false,
        editor.dirty && !editor.saving,
        |s: &mut AppState, _tx: &mut rune::Tx| {
            dispatch(s, Action::WorkspaceEditorSave);
        },
    ));
    let mut root = col()
        .key("files-detail")
        .w_full()
        .h_full()
        .min_h(0.0)
        .grow(1.0)
        .gap(0.0)
        .child(header);
    if editor.find_open {
        let find_input = text_input(&editor.find_query, TextStyle::new(11.0, 400.0))
            .key("files-editor-find-input")
            .label(t(language, "workspace.findPlaceholder").to_string())
            .grow(1.0)
            .min_w(0.0)
            .h(24.0)
            .padding(4.0)
            .radius(2.0)
            .fill(tokens.input_bg)
            .border(1.0, tokens.border)
            .color(tokens.text)
            .placeholder(t(language, "workspace.findPlaceholder"), tokens.text_muted)
            .on_edit(|s: &mut AppState| match s.files.editor.as_mut() {
                Some(editor) => &mut editor.find_query,
                None => unreachable!("editor was rendered"),
            })
            .on_submit(|s: &mut AppState, tx: &mut rune::Tx| {
                dispatch(s, Action::WorkspaceEditorFindNext);
                tx.focus("files-editor-input", true);
            });
        root = root.child(
            row()
                .key("files-editor-find")
                .w_full()
                .px(8.0)
                .pb(4.0)
                .gap(4.0)
                .items_center()
                .child(find_input)
                .child(small_button(
                    tokens,
                    "files-editor-find-next",
                    t(language, "workspace.findNext"),
                    false,
                    true,
                    |s: &mut AppState, tx: &mut rune::Tx| {
                        dispatch(s, Action::WorkspaceEditorFindNext);
                        tx.focus("files-editor-input", true);
                    },
                ))
                .child(small_button(
                    tokens,
                    "files-editor-find-close",
                    t(language, "workspace.close"),
                    false,
                    true,
                    |s: &mut AppState, _tx: &mut rune::Tx| {
                        dispatch(s, Action::WorkspaceEditorFindToggle);
                    },
                )),
        );
    }
    if let Some(error) = &editor.error {
        root = root.child(
            row()
                .key("files-editor-error")
                .w_full()
                .px(8.0)
                .py(4.0)
                .gap(6.0)
                .items_center()
                .child(
                    txt(error.clone(), tokens.danger, 11.0, 400.0)
                        .grow(1.0)
                        .wrap(),
                )
                .child(small_button(
                    tokens,
                    "files-editor-reload",
                    t(language, "workspace.reload"),
                    false,
                    !editor.saving,
                    |s: &mut AppState, _tx: &mut rune::Tx| {
                        dispatch(s, Action::WorkspaceEditorReload);
                    },
                )),
        );
    }
    let line_height = editor.font_size + 6.0;
    let input = text_input(
        &editor.text,
        TextStyle::new(editor.font_size, 400.0).lh(line_height),
    )
    .key("files-editor-input")
    .label(editor.path.clone())
    .grow(1.0)
    .min_w(0.0)
    .min_h(180.0)
    .padding(8.0)
    .radius(0.0)
    .fill(tokens.bg)
    .border(0.0, rune::Color::TRANSPARENT)
    .color(tokens.text)
    .return_inserts_newline(true)
    .on_edit(|s: &mut AppState| match s.files.editor.as_mut() {
        Some(editor) => &mut editor.text,
        None => unreachable!("editor was rendered"),
    })
    .on_input_change(|s: &mut AppState, _tx: &mut rune::Tx| {
        dispatch(s, Action::WorkspaceEditorChanged);
    })
    .on_input_key(
        |s: &mut AppState, event: &rune::KeyEvent, _tx: &mut rune::Tx| {
            let save = event.mods.cmd
                && match &event.key {
                    rune::Key::Command('s') => true,
                    rune::Key::Text(text) => text.eq_ignore_ascii_case("s"),
                    _ => false,
                };
            if save {
                dispatch(s, Action::WorkspaceEditorSave);
                true
            } else {
                false
            }
        },
    )
    .on_mount(|_s: &mut AppState, tx: &mut rune::Tx| {
        tx.focus("files-editor-input", true);
    });
    let input = if editor.word_wrap {
        input
    } else {
        input.nowrap()
    };
    let mut code = row().key("files-editor-code").w_full().items_start();
    if editor.show_line_numbers {
        let count = editor.text.text.lines().count().max(1);
        let mut gutter = col()
            .key("files-editor-gutter")
            .w(36.0)
            .min_w(36.0)
            .pt(8.0)
            .gap(0.0);
        for line in 1..=count {
            gutter = gutter.child(
                row()
                    .key(format!("files-editor-line-{line}"))
                    .w_full()
                    .h(line_height)
                    .items_center()
                    .justify_end()
                    .pr(6.0)
                    .child(txt(
                        line.to_string(),
                        tokens.text_muted,
                        (editor.font_size - 1.0).max(8.0),
                        400.0,
                    )),
            );
        }
        code = code.child(gutter);
    }
    let code = code.child(input);
    root.child(
        col()
            .key("files-editor-surface")
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .scroll(ScrollSpec::default())
            .child(code),
    )
}

fn detail(state: &AppState, tokens: AdloTokens) -> Option<El> {
    let language = state.language;
    let files = &state.files;
    let search_in_navigator = files.navigator_mode == FilesNavigatorMode::Search;
    if files.document_loading
        || files.outline_loading
        || (!search_in_navigator && files.search_loading)
    {
        let text = if files.document_loading {
            t(language, "workspace.reading")
        } else if files.outline_loading {
            t(language, "workspace.outlineLoading")
        } else {
            t(language, "workspace.searching")
        };
        return Some(
            col()
                .key("files-detail")
                .w_full()
                .h(54.0)
                .min_h(54.0)
                .justify_center()
                .padding(8.0)
                .child(hint(tokens, text)),
        );
    }
    let search_error = if search_in_navigator {
        None
    } else {
        files.search_error.as_ref()
    };
    if let Some(error) = search_error
        .or(files.outline_error.as_ref())
        .or(files.document_error.as_ref())
    {
        return Some(
            col()
                .key("files-detail")
                .w_full()
                .h(64.0)
                .min_h(64.0)
                .justify_center()
                .padding(8.0)
                .child(txt(error.clone(), tokens.danger, 11.0, 400.0).wrap()),
        );
    }
    if !search_in_navigator && let Some(response) = &files.name_hits {
        let mut body = col().key("files-search-results").w_full().gap(0.0);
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
        return Some(detail_shell(
            tokens,
            &format!(
                "{} · {}",
                t(language, "workspace.searchResults"),
                response.hits.len()
            ),
            "files-search-results-header",
            body,
        ));
    }
    if !search_in_navigator && let Some(response) = &files.content_hits {
        let mut body = col().key("files-search-results").w_full().gap(0.0);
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
                        11.0,
                        600.0,
                    ))
                    .child(txt(hit.preview.clone(), tokens.text_secondary, 11.0, 400.0).truncate()),
            );
        }
        if response.has_more {
            body = body.child(search_more_control(tokens, language));
        }
        return Some(detail_shell(
            tokens,
            &format!(
                "{} · {}",
                t(language, "workspace.searchResults"),
                response.hits.len()
            ),
            "files-search-results-header",
            body,
        ));
    }
    if let Some((path, items)) = &files.outline {
        let mut body = col().key("files-outline").w_full().gap(0.0);
        if items.is_empty() {
            body = body.child(result_note(
                tokens,
                "files-outline-empty",
                t(language, "workspace.outlineEmpty"),
            ));
        }
        for item in items {
            body = body.child(
                row()
                    .key(format!("files-outline-{}", item.id))
                    .w_full()
                    .h(22.0)
                    .px(8.0)
                    .gap(6.0)
                    .items_center()
                    .child(txt(
                        format!("{}:{}", item.kind, item.line),
                        tokens.text_muted,
                        10.0,
                        400.0,
                    ))
                    .child(
                        txt(item.label.clone(), tokens.text, 11.0, 400.0)
                            .grow(1.0)
                            .truncate(),
                    ),
            );
        }
        return Some(detail_shell(
            tokens,
            &format!("{} · {path}", t(language, "workspace.outline")),
            "files-outline-header",
            body,
        ));
    }
    if let Some(editor) = &files.editor {
        return Some(editor_detail(tokens, language, editor));
    }
    if let Some(document) = &files.document {
        let body = col().key("files-document").w_full().padding(8.0).child(
            txt(document.content.clone(), tokens.text, 12.0, 400.0)
                .wrap()
                .key("files-document-content"),
        );
        return Some(detail_shell(
            tokens,
            &document.path,
            "files-document-path",
            body,
        ));
    }
    None
}

fn rows_empty(nodes: &[WorkspaceTreeNode]) -> bool {
    nodes.is_empty()
}

fn navigator_panel(state: &AppState, tokens: AdloTokens) -> El {
    let mut navigator = col()
        .key("files-navigator")
        .w(180.0)
        .min_w(180.0)
        .h_full()
        .min_h(0.0)
        .gap(0.0)
        .border_sides([0.0, 1.0, 0.0, 0.0], tokens.border_subtle)
        .child(navigator_header(state, tokens));
    if state.files.navigator_mode == FilesNavigatorMode::Search {
        navigator = navigator
            .child(search_panel(state, tokens))
            .child(navigator_search_results(state, tokens));
    } else {
        if let Some(sidebar) = workspace_sidebar(state, tokens) {
            navigator = navigator.child(sidebar);
        }
        navigator = navigator.child(navigator_actions(state, tokens));
        if let Some(form) = op_form(state, tokens) {
            navigator = navigator.child(form);
        }
        navigator = navigator.child(tree(state, tokens));
        if let Some(selected) = &state.files.selected {
            navigator = navigator.child(
                row()
                    .key("files-selection")
                    .w_full()
                    .h(24.0)
                    .min_h(24.0)
                    .px(8.0)
                    .items_center()
                    .border_sides([1.0, 0.0, 0.0, 0.0], tokens.border_subtle)
                    .child(
                        txt(selected.clone(), tokens.text_secondary, 10.0, 400.0)
                            .grow(1.0)
                            .truncate(),
                    ),
            );
        }
    }
    navigator
}

fn primary_panel(state: &AppState, tokens: AdloTokens) -> El {
    let language = state.language;
    let mut pane = col()
        .key("files-primary")
        .grow(1.0)
        .min_w(0.0)
        .h_full()
        .min_h(0.0)
        .gap(0.0);
    if state.files.media_loading {
        pane = pane.child(
            col()
                .key("files-preview-image-loading")
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .items_center()
                .justify_center()
                .child(hint(tokens, t(language, "workspace.reading"))),
        );
    } else if let Some((_, pixels)) = &state.files.media_preview {
        pane = pane.child(
            col()
                .key("files-preview-image")
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .items_center()
                .justify_center()
                .padding(8.0)
                .child(
                    el().key("files-preview-image-canvas")
                        .w_full()
                        .grow(1.0)
                        .min_h(0.0)
                        .pixels_fit(pixels, rune::SurfaceFit::Fit),
                ),
        );
    } else if let Some(error) = &state.files.media_error {
        pane = pane.child(
            col()
                .key("files-preview-image-error")
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .items_center()
                .justify_center()
                .padding(8.0)
                .child(txt(error.clone(), tokens.danger, 11.0, 400.0).wrap()),
        );
    } else if state.files.preview_mode {
        pane = if let Some(editor) = &state.files.editor {
            pane.child(crate::kit::preview::view(
                &editor.path,
                &editor.text.text,
                tokens,
                language,
            ))
        } else {
            pane.child(
                col()
                    .key("files-preview-placeholder")
                    .w_full()
                    .grow(1.0)
                    .min_h(0.0)
                    .items_center()
                    .justify_center()
                    .child(hint(tokens, t(language, "workspace.previewPending"))),
            )
        };
    } else if state.files.opening && !state.files.loaded {
        pane = pane.child(
            col()
                .key("files-loading")
                .w_full()
                .grow(1.0)
                .items_center()
                .justify_center()
                .child(hint(tokens, t(language, "workspace.loading"))),
        );
    } else if let Some(error) = &state.files.error {
        pane = pane.child(
            col()
                .key("files-error")
                .w_full()
                .grow(1.0)
                .padding(16.0)
                .gap(8.0)
                .items_center()
                .justify_center()
                .child(txt(error.clone(), tokens.danger, 12.0, 400.0).wrap()),
        );
    } else if let Some(detail) = detail(state, tokens) {
        pane = pane.child(detail);
    } else {
        pane = pane.child(
            col()
                .key("files-primary-empty")
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .items_center()
                .justify_center()
                .child(hint(tokens, t(language, "workspace.selectFileHint"))),
        );
    }
    let footer_key = if state.files.preview_mode {
        "workspace.previewFooter"
    } else if state.files.editor.is_some() {
        "workspace.editorSaveHintCompact"
    } else {
        "workspace.editorPending"
    };
    pane.child(
        row()
            .key("files-editor-footer")
            .w_full()
            .h(30.0)
            .min_h(30.0)
            .px(8.0)
            .items_center()
            .border_sides([1.0, 0.0, 0.0, 0.0], tokens.border_subtle)
            .child(hint(tokens, t(language, footer_key))),
    )
}

pub fn view(state: &AppState, tokens: AdloTokens) -> El {
    let language = state.language;
    let mut root = col()
        .key("files-panel")
        .role("region")
        .label(t(language, "workspace.files").to_string())
        .w_full()
        .h_full()
        .min_h(0.0)
        .gap(0.0);
    if !state
        .shell
        .toolbar_is_collapsed(crate::app::state::ToolId::Files)
    {
        root = root.child(toolbar(state, tokens));
    }
    if state.files.current.is_none() {
        return root.child(empty(state, tokens));
    }
    let mut surface = row()
        .key("files-surface")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(0.0)
        .child(primary_panel(state, tokens));
    if !state.files.navigator_collapsed {
        surface = row()
            .key("files-surface")
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .gap(0.0)
            .child(navigator_panel(state, tokens))
            .child(primary_panel(state, tokens));
    }
    root.child(surface)
}

/// Legacy-style workspace removal confirmation. The dialog sits above every
/// other shell layer and traps Escape; confirming flushes a dirty editor first.
pub fn remove_overlay(state: &AppState, tokens: AdloTokens, width: f32, height: f32) -> Option<El> {
    let id = state.files.workspace_remove_confirm.as_ref()?;
    let name = state
        .files
        .current
        .as_ref()
        .filter(|workspace| &workspace.id == id)
        .or_else(|| {
            state
                .files
                .workspaces
                .iter()
                .find(|workspace| &workspace.id == id)
        })
        .map(|workspace| workspace.name.clone())
        .unwrap_or_default();
    let language = state.language;
    let title = t(language, "workspace.removeConfirmTitle").to_string();
    let message = crate::i18n::format_t(
        language,
        "workspace.removeConfirmMessage",
        &[("name", &name)],
    );
    let (cancel_fg, cancel_border, confirm_fg, confirm_bg, confirm_border) = if tokens.dark {
        (
            rune::Color::srgb(0xc2bcb0),
            rune::Color::srgb(0xece9e2).alpha(0.2),
            rune::Color::srgb(0xe79a8e),
            rune::Color::srgb(0xd9776a).alpha(0.16),
            rune::Color::srgb(0xd9776a).alpha(0.42),
        )
    } else {
        (
            rune::Color::srgb(0x55524b),
            rune::Color::srgb(0x1f1e1b).alpha(0.18),
            rune::Color::srgb(0x8a2f21),
            rune::Color::srgb(0xa33a2a).alpha(0.1),
            rune::Color::srgb(0xa33a2a).alpha(0.35),
        )
    };
    let cancel = row()
        .key("workspace-remove-cancel")
        .role("button")
        .label(t(language, "workspace.cancel").to_string())
        .focusable(true)
        .h(28.39)
        .px(13.0)
        .items_center()
        .justify_center()
        .radius(2.0)
        .fill(rune::Color::TRANSPARENT)
        .border(1.0, cancel_border)
        .hover_brightness(0.96)
        .focus_ring(3.0, 0.0, tokens.focus)
        .child(
            txt(t(language, "workspace.cancel"), cancel_fg, 12.0, 500.0)
                .font(TextStyle::new(12.0, 500.0).lh(14.4)),
        )
        .on_press(|s: &mut AppState| dispatch(s, Action::WorkspaceRemoveCancelled));
    let confirm = row()
        .key("workspace-remove-confirm")
        .role("button")
        .label(t(language, "terminal.removeFromWorkspace").to_string())
        .focusable(true)
        .h(28.39)
        .px(13.0)
        .items_center()
        .justify_center()
        .radius(2.0)
        .fill(confirm_bg)
        .border(1.0, confirm_border)
        .hover_brightness(0.96)
        .focus_ring(3.0, 0.0, tokens.focus)
        .child(
            txt(
                t(language, "terminal.removeFromWorkspace"),
                confirm_fg,
                12.0,
                500.0,
            )
            .font(TextStyle::new(12.0, 500.0).lh(14.4)),
        )
        .on_press(|s: &mut AppState| dispatch(s, Action::WorkspaceRemoveConfirmed));
    let dialog = col()
        .key("workspace-remove-dialog")
        .role("dialog")
        .label(title.clone())
        .absolute(
            ((width - 480.0) / 2.0).max(0.0),
            ((height - 174.58) / 2.0).max(0.0),
        )
        .w(480.0)
        .min_h(174.58)
        .padding(16.0)
        .radius(6.0)
        .fill(tokens.card)
        .border(1.0, tokens.border_subtle)
        .shadow(10.0, 15.0, rune::Color::BLACK.alpha(0.35))
        .on_mount(|_s: &mut AppState, tx: &mut rune::Tx| {
            tx.focus("workspace-remove-confirm", true);
        })
        .child(
            txt(title.clone(), tokens.text, 14.0, 600.0)
                .key("workspace-remove-title")
                .font(TextStyle::new(14.0, 600.0).lh(21.0))
                .h(21.0),
        )
        .child(el().w_full().h(8.0).shrink())
        .child(
            txt(message, tokens.text_secondary, 12.0, 400.0)
                .key("workspace-remove-message")
                .font(TextStyle::new(12.0, 400.0).lh(16.8))
                .wrap(),
        )
        .child(el().w_full().h(16.0).shrink())
        .child(
            row()
                .w_full()
                .h(28.39)
                .gap(8.0)
                .items_center()
                .justify_end()
                .child(cancel)
                .child(confirm),
        );
    let scrim = el()
        .key("workspace-remove-scrim")
        .absolute(0.0, 0.0)
        .w(width)
        .h(height)
        .fill(tokens.text.alpha(0.2))
        .on_press(|s: &mut AppState| dispatch(s, Action::WorkspaceRemoveCancelled));
    Some(
        el().key("workspace-remove-layer")
            .absolute(0.0, 0.0)
            .w(width)
            .h(height)
            .child(scrim)
            .child(dialog),
    )
}
