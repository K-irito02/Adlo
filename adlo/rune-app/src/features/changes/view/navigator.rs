use super::*;

pub(super) fn navigator_top(state: &AppState, tokens: AdloTokens) -> El {
    let language = state.language;
    let changes = &state.changes;
    let counts = changes.counts();
    let directories = changes.directory_paths();
    let all_expanded = !directories.is_empty()
        && directories
            .iter()
            .all(|path| changes.expanded.contains(path));
    let structure_label = t(
        language,
        if all_expanded {
            "changes.collapseAll"
        } else {
            "changes.expandAll"
        },
    );
    let can_toggle_structure =
        !directories.is_empty() && changes.snapshot.as_ref().is_some_and(|s| s.is_repo);
    let can_refresh = state.base_url.is_some()
        && state.files.current.is_some()
        && !changes.init_busy
        && !changes.git_busy;
    row()
        .key("changes-navigator-top")
        .w_full()
        .min_h(34.0)
        .px(6.0)
        .gap(2.0)
        .items_center()
        .child(icon_button(
            tokens,
            "changes-structure-toggle",
            if all_expanded {
                &icons::FOLD_VERTICAL
            } else {
                &icons::UNFOLD_VERTICAL
            },
            structure_label,
            false,
            can_toggle_structure,
            24.0,
            move |s: &mut AppState, _tx: &mut rune::Tx| {
                dispatch(
                    s,
                    if all_expanded {
                        Action::ChangesCollapseAll
                    } else {
                        Action::ChangesExpandAll
                    },
                );
            },
        ))
        .child(
            txt(
                t(
                    language,
                    match changes.mode {
                        ChangesMode::Tree => "changes.modeTree",
                        ChangesMode::List => "changes.modeList",
                    },
                ),
                tokens.text_secondary,
                11.5,
                500.0,
            )
            .grow(1.0)
            .shrink()
            .truncate()
            .key("changes-navigator-title"),
        )
        .child(
            txt(counts.total.to_string(), tokens.text_secondary, 10.0, 600.0).key("changes-count"),
        )
        .child(icon_button(
            tokens,
            "changes-refresh",
            &icons::REFRESH,
            t(language, "changes.refresh"),
            false,
            can_refresh,
            24.0,
            |s: &mut AppState, _tx: &mut rune::Tx| dispatch(s, Action::ChangesRefresh),
        ))
}

pub(super) fn navigator_modes(state: &AppState, tokens: AdloTokens) -> El {
    let language = state.language;
    let mode = state.changes.mode;
    row()
        .key("changes-navigator-modes")
        .w_full()
        .min_h(34.0)
        .px(6.0)
        .gap(2.0)
        .items_center()
        .border_sides([0.0, 0.0, 1.0, 0.0], tokens.border_subtle)
        .child(icon_button(
            tokens,
            "changes-mode-tree",
            &icons::FILES,
            t(language, "changes.modeTree"),
            mode == ChangesMode::Tree,
            true,
            24.0,
            |s: &mut AppState, _tx: &mut rune::Tx| {
                dispatch(s, Action::ChangesModeSelected(ChangesMode::Tree));
            },
        ))
        .child(icon_button(
            tokens,
            "changes-mode-list",
            &icons::FILE_TEXT,
            t(language, "changes.modeList"),
            mode == ChangesMode::List,
            true,
            24.0,
            |s: &mut AppState, _tx: &mut rune::Tx| {
                dispatch(s, Action::ChangesModeSelected(ChangesMode::List));
            },
        ))
        .child(icon_button(
            tokens,
            "changes-mode-outline",
            &icons::LIST,
            t(language, "changes.outlineUnavailable"),
            false,
            false,
            24.0,
            |_s: &mut AppState, _tx: &mut rune::Tx| {},
        ))
        .child(el().grow(1.0))
        .child(icon_button(
            tokens,
            "changes-git-visualization",
            &icons::GIT_FORK,
            t(language, "changes.gitVisUnavailable"),
            false,
            false,
            24.0,
            |_s: &mut AppState, _tx: &mut rune::Tx| {},
        ))
}

pub(super) fn navigator_summary(state: &AppState, tokens: AdloTokens) -> El {
    let language = state.language;
    let counts = state.changes.counts();
    let filters = &state.changes.filters;
    row()
        .key("changes-summary")
        .w_full()
        .px(8.0)
        .pt(8.0)
        .pb(9.0)
        .gap(6.0)
        .items_center()
        .border_sides([0.0, 0.0, 1.0, 0.0], tokens.border_subtle)
        .child(stat_button(
            tokens,
            "changes-filter-staged",
            t(language, "changes.staged"),
            "S",
            counts.staged,
            filters.contains(&ChangeState::Staged),
            ChangeState::Staged,
        ))
        .child(stat_button(
            tokens,
            "changes-filter-modified",
            t(language, "changes.modified"),
            "M",
            counts.unstaged,
            filters.contains(&ChangeState::Modified),
            ChangeState::Modified,
        ))
        .child(stat_button(
            tokens,
            "changes-filter-untracked",
            t(language, "changes.untracked"),
            "U",
            counts.untracked,
            filters.contains(&ChangeState::Untracked),
            ChangeState::Untracked,
        ))
}

pub(super) fn navigator_small_button(
    tokens: AdloTokens,
    key: &str,
    glyph: &'static rune::Icon,
    label: &str,
    enabled: bool,
    handler: impl Fn(&mut AppState, &mut rune::Tx) + 'static,
) -> El {
    icon_button(tokens, key, glyph, label, false, enabled, 20.0, handler)
}

pub(super) fn workspace_header(state: &AppState, tokens: AdloTokens) -> Option<El> {
    let workspace = state.files.current.as_ref()?;
    let language = state.language;
    let counts = state.changes.counts();
    let can_refresh =
        state.base_url.is_some() && !state.changes.init_busy && !state.changes.git_busy;
    let branch = state
        .changes
        .snapshot
        .as_ref()
        .filter(|snapshot| snapshot.is_repo)
        .and_then(|snapshot| {
            let mut parts = Vec::new();
            if let Some(branch) = &snapshot.branch {
                parts.push(branch.clone());
            }
            if let Some(head) = &snapshot.head {
                parts.push(head.clone());
            }
            (!parts.is_empty()).then(|| parts.join(" · "))
        });
    let mut title = col().grow(1.0).min_w(0.0).gap(0.0).child(
        txt(workspace.name.clone(), tokens.text, 11.5, 500.0)
            .w_full()
            .truncate()
            .key("changes-workspace-name"),
    );
    if let Some(branch) = branch {
        title = title.child(
            txt(branch, tokens.text_muted, 10.0, 400.0)
                .w_full()
                .truncate()
                .key("changes-branch-text"),
        );
    }
    Some(
        row()
            .key("changes-workspace-header")
            .w_full()
            .h(34.0)
            .min_h(34.0)
            .px(6.0)
            .gap(4.0)
            .items_center()
            .fill(tokens.hover)
            .child(icon(&icons::FOLDER, 14.0).color(tokens.text_secondary))
            .child(title)
            .child(
                txt(counts.total.to_string(), tokens.text_muted, 10.0, 600.0)
                    .key("changes-workspace-count"),
            )
            .child(navigator_small_button(
                tokens,
                "changes-workspace-refresh",
                &icons::REFRESH,
                t(language, "changes.refresh"),
                can_refresh,
                |s: &mut AppState, _tx: &mut rune::Tx| dispatch(s, Action::ChangesRefresh),
            ))
            .child(navigator_small_button(
                tokens,
                "changes-workspace-more",
                &icons::MORE_VERTICAL,
                t(language, "changes.moreActions"),
                !state.changes.git_busy,
                open_workspace_actions_menu,
            )),
    )
}

pub(super) fn change_row(
    tokens: AdloTokens,
    node: &ChangeNode,
    depth: usize,
    selected: bool,
    expanded: bool,
) -> El {
    let indent = 6.0 + depth as f32 * 12.0;
    let key = format!("change-node-{}", node.path.replace('/', ":"));
    let mut item = row()
        .key(key.clone())
        .role("treeitem")
        .label(node.name.clone())
        .focusable(true)
        .w_full()
        .h(28.0)
        .min_h(28.0)
        .pl(indent)
        .pr(6.0)
        .gap(4.0)
        .items_center()
        .fill(if selected {
            tokens.pressed
        } else {
            rune::Color::TRANSPARENT
        })
        .hover_fill(tokens.hover)
        .a11y_selected(selected);
    if node.is_directory {
        item = item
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
        item = item
            .child(el().w(12.0))
            .child(icon(&icons::FILE, 14.0).color(tokens.text_secondary));
    }
    let count_label = if node.is_directory {
        node.file_count.to_string()
    } else {
        "1".to_string()
    };
    item = item
        .child(
            txt(
                node.name.clone(),
                tokens.text,
                12.0,
                if node.is_directory { 500.0 } else { 400.0 },
            )
            .grow(1.0)
            .shrink()
            .truncate(),
        )
        .child(badge(
            format!("change-count-{}", node.path.replace('/', ":")),
            count_label,
            tokens.hover,
            tokens.text_muted,
        ));
    if let Some((label, tone)) = node.badge() {
        item = item.child(change_badge(
            tokens,
            format!("change-badge-{}", node.path.replace('/', ":")),
            label,
            tone,
        ))
    }
    let path = node.path.clone();
    let is_directory = node.is_directory;
    let mut element = item.on_press(move |s: &mut AppState| {
        dispatch(
            s,
            if is_directory {
                Action::ChangesNodeToggle(path.clone())
            } else {
                Action::ChangesNodeSelect(path.clone())
            },
        );
    });
    if !is_directory {
        let context_path = node.path.clone();
        element = element.on_secondary_press(
            move |s: &mut AppState, press: rune::PointerPress, tx: &mut rune::Tx| {
                open_change_file_menu(s, tx, &context_path, press);
            },
        );
    }
    element
}

pub(super) fn navigator(state: &AppState, tokens: AdloTokens) -> El {
    let language = state.language;
    let changes = &state.changes;
    let mut scroll = col()
        .key("changes-navigator-scroll")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .pt(4.0)
        .gap(0.0)
        .scroll(ScrollSpec::default());
    if let Some(header) = workspace_header(state, tokens) {
        scroll = scroll.child(header);
    }
    if let Some(error) = &changes.error
        && changes.snapshot.is_some()
    {
        scroll = scroll.child(
            col()
                .key("changes-refresh-error")
                .w_full()
                .px(8.0)
                .py(6.0)
                .gap(4.0)
                .child(txt(error.clone(), tokens.danger, 10.5, 400.0).wrap())
                .child(view_button(
                    tokens,
                    "changes-refresh-retry",
                    t(language, "workspace.retry"),
                    false,
                    state.base_url.is_some() && state.files.current.is_some(),
                    |s: &mut AppState, _tx: &mut rune::Tx| dispatch(s, Action::ChangesRefresh),
                )),
        );
    }
    if changes.loading && changes.snapshot.is_none() {
        scroll = scroll.child(
            row()
                .key("changes-loading")
                .w_full()
                .padding(12.0)
                .child(hint(tokens, t(language, "changes.loading"))),
        );
    } else if let Some(snapshot) = &changes.snapshot {
        if !snapshot.is_repo {
            scroll = scroll.child(
                row()
                    .key("changes-navigator-non-repo")
                    .w_full()
                    .padding(12.0)
                    .child(hint(tokens, t(language, "changes.nonGitTitle"))),
            );
        } else {
            let rows = changes.visible_rows();
            if rows.is_empty() {
                let key = if changes.counts().total == 0 {
                    "changes-empty"
                } else {
                    "changes-filter-empty"
                };
                let message = if changes.counts().total == 0 {
                    t(language, "changes.empty")
                } else {
                    t(language, "changes.noFilterMatch")
                };
                scroll = scroll.child(
                    row()
                        .key(key)
                        .w_full()
                        .padding(12.0)
                        .child(hint(tokens, message)),
                );
            } else {
                let mut list = col()
                    .key("changes-tree")
                    .role("tree")
                    .label(t(language, "tool.changes").to_string())
                    .w_full()
                    .padding(0.0)
                    .gap(0.0);
                for (node, depth) in rows {
                    let selected = !node.is_directory
                        && changes.selected.as_deref() == Some(node.path.as_str());
                    let expanded = node.is_directory && changes.expanded.contains(&node.path);
                    list = list.child(change_row(tokens, &node, depth, selected, expanded));
                }
                scroll = scroll.child(list);
            }
        }
    } else if changes.error.is_none() && state.files.current.is_none() {
        scroll = scroll.child(
            row()
                .key("changes-navigator-no-workspace")
                .w_full()
                .padding(12.0)
                .child(hint(tokens, t(language, "changes.openWorkspace"))),
        );
    }

    col()
        .key("changes-navigator")
        .role("region")
        .label(t(language, "tool.changes").to_string())
        .w(180.0)
        .min_w(180.0)
        .h_full()
        .min_h(0.0)
        .gap(0.0)
        .border_sides([0.0, 1.0, 0.0, 0.0], tokens.border_subtle)
        .child(navigator_top(state, tokens))
        .child(navigator_modes(state, tokens))
        .child(navigator_summary(state, tokens))
        .child(scroll)
}
