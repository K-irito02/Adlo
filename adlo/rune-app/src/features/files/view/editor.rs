use super::*;

pub(super) fn detail_shell(tokens: AdloTokens, header: &str, key: &str, body: El) -> El {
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

pub(super) fn result_note(tokens: AdloTokens, key: &str, text: &str) -> El {
    row()
        .key(key)
        .w_full()
        .padding(8.0)
        .child(hint(tokens, text))
}

pub(super) fn search_more_control(tokens: AdloTokens, language: adlo_protocol::Language) -> El {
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

pub(super) fn editor_detail(
    tokens: AdloTokens,
    language: adlo_protocol::Language,
    editor: &FileEditor,
) -> El {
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

pub(super) fn detail(state: &AppState, tokens: AdloTokens) -> Option<El> {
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
