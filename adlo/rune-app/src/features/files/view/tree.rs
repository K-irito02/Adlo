use super::*;

pub(super) fn node_row(
    state: &AppState,
    tokens: AdloTokens,
    node: &WorkspaceTreeNode,
    depth: usize,
) -> El {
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

pub(super) fn tree(state: &AppState, tokens: AdloTokens) -> El {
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

pub(super) fn rows_empty(nodes: &[WorkspaceTreeNode]) -> bool {
    nodes.is_empty()
}

pub(super) fn navigator_panel(state: &AppState, tokens: AdloTokens) -> El {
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

pub(super) fn primary_panel(state: &AppState, tokens: AdloTokens) -> El {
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
