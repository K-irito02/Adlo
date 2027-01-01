use super::*;

pub(super) fn small_button(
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

pub(super) fn icon_button(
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

pub(super) fn context_button(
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

pub(super) fn toolbar(state: &AppState, tokens: AdloTokens) -> El {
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

pub(super) fn navigator_header(state: &AppState, tokens: AdloTokens) -> El {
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

pub(super) fn workspace_sidebar(state: &AppState, tokens: AdloTokens) -> Option<El> {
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

pub(super) fn short_label_key(kind: FileOpKind) -> &'static str {
    match kind {
        FileOpKind::NewFile => "workspace.newFileShort",
        FileOpKind::NewFolder => "workspace.newFolderShort",
        FileOpKind::Rename => "workspace.renameShort",
        FileOpKind::Duplicate => "workspace.duplicateShort",
        FileOpKind::Move => "workspace.moveShort",
        FileOpKind::Delete => "workspace.deleteShort",
    }
}

pub(super) fn navigator_actions(state: &AppState, tokens: AdloTokens) -> El {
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

pub(super) fn op_form(state: &AppState, tokens: AdloTokens) -> Option<El> {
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

pub(super) fn empty(state: &AppState, tokens: AdloTokens) -> El {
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
