//! R3a Changes tool: legacy 40px context toolbar, 180px change navigator with
//! tree/list modes and status filters, real empty/loading/error states and a
//! truthful placeholder in the primary pane until R3b supplies diff preview.

use rune::{El, FileDialogOptions, ScrollSpec, TextStyle, col, el, icon, row, text_input};

use crate::app::state::AppState;
use crate::app::update::{Action, dispatch};
use crate::design::theme::AdloTokens;
use crate::features::changes::{
    ChangeNode, ChangeState, ChangesMode, DiffLayout, DiffLine, DiffLineKind,
    build_side_by_side_rows, compute_line_diff,
};
use crate::i18n::t;
use crate::icons;
use crate::kit::widgets::{hint, txt};
use adlo_protocol::WorkspaceChangeKind;

fn open_workspace_dialog(state: &mut AppState, tx: &mut rune::Tx) {
    let title = t(state.language, "workspace.pickFolder").to_string();
    tx.open_folder(
        FileDialogOptions {
            title,
            ..Default::default()
        },
        |state: &mut AppState, result: rune::FileDialogResult, _tx: &mut rune::Tx| match result {
            Ok(Some(path)) => dispatch(
                state,
                Action::WorkspaceOpen(path.to_string_lossy().into_owned()),
            ),
            Ok(None) => {}
            Err(error) => dispatch(state, Action::WorkspaceFailed(error.to_string())),
        },
    );
}

fn view_button(
    tokens: AdloTokens,
    key: &str,
    label: &str,
    primary: bool,
    enabled: bool,
    handler: impl Fn(&mut AppState, &mut rune::Tx) + 'static,
) -> El {
    let fill = if primary {
        tokens.accent
    } else {
        tokens.surface
    };
    let hover = if primary {
        tokens.accent_hover
    } else {
        tokens.hover
    };
    let press = if primary {
        tokens.accent_hover
    } else {
        tokens.pressed
    };
    let border = if primary {
        tokens.accent
    } else {
        tokens.border
    };
    let color = if !enabled {
        tokens.text_muted
    } else if primary {
        tokens.on_accent
    } else {
        tokens.text
    };
    let button = row()
        .key(key)
        .role("button")
        .label(label.to_string())
        .help(label.to_string())
        .focusable(enabled)
        .disabled(!enabled)
        .h(30.0)
        .min_h(30.0)
        .px(10.0)
        .gap(4.0)
        .items_center()
        .justify_center()
        .radius(4.0)
        .fill(fill)
        .border(1.0, border)
        .hover_fill(hover)
        .press_fill(press)
        .layer_opacity(if enabled { 1.0 } else { 0.45 })
        .child(txt(label.to_string(), color, 12.0, 500.0).truncate());
    if enabled {
        button.on_press(handler)
    } else {
        button
    }
}

#[allow(clippy::too_many_arguments)]
fn icon_button(
    tokens: AdloTokens,
    key: &str,
    glyph: &'static rune::Icon,
    label: &str,
    active: bool,
    enabled: bool,
    size: f32,
    handler: impl Fn(&mut AppState, &mut rune::Tx) + 'static,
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
        .radius(2.0)
        .fill(if active {
            tokens.pressed
        } else {
            rune::Color::TRANSPARENT
        })
        .hover_fill(tokens.hover)
        .press_fill(tokens.pressed)
        .layer_opacity(if enabled { 1.0 } else { 0.4 })
        .checked(active)
        .child(icon(glyph, 14.0).color(tokens.text_secondary));
    if enabled {
        button.on_press(handler)
    } else {
        button
    }
}

fn text_toggle(
    tokens: AdloTokens,
    key: &str,
    label: &str,
    active: bool,
    enabled: bool,
    handler: impl Fn(&mut AppState, &mut rune::Tx) + 'static,
) -> El {
    let button = row()
        .key(key)
        .role("button")
        .label(label.to_string())
        .help(label.to_string())
        .focusable(enabled)
        .disabled(!enabled)
        .w(40.0)
        .min_w(40.0)
        .h(28.0)
        .min_h(28.0)
        .px(8.0)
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
        .layer_opacity(if enabled { 1.0 } else { 0.4 })
        .checked(active)
        .child(txt(label.to_string(), tokens.text_secondary, 11.0, 500.0));
    if enabled {
        button.on_press(handler)
    } else {
        button
    }
}

fn join_full_path(root: &str, relative: &str) -> String {
    if cfg!(windows) {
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
    }
}

fn open_changes_menu(state: &mut AppState, tx: &mut rune::Tx) {
    let language = state.language;
    let has_selected = state.changes.selected.is_some();
    let has_preview = state.changes.preview.is_some();
    let can_copy_full = has_selected && state.files.current.is_some();
    let menu = rune::PopupMenu::new()
        .item(
            rune::PopupItem::new("copy-relative", t(language, "workspace.copyRelativePath"))
                .enabled(has_selected),
        )
        .item(
            rune::PopupItem::new("copy-full", t(language, "workspace.copyFullPath"))
                .enabled(can_copy_full),
        )
        .separator()
        .item(
            rune::PopupItem::new("line-numbers", t(language, "workspace.lineNumbers"))
                .checked(state.changes.line_numbers),
        )
        .item(
            rune::PopupItem::new("word-wrap", t(language, "workspace.wordWrap"))
                .checked(state.changes.word_wrap),
        )
        .item(
            rune::PopupItem::new(
                "auto-collapse",
                t(language, "changes.autoCollapseUnavailable"),
            )
            .checked(true)
            .enabled(false),
        )
        .separator()
        .item(
            rune::PopupItem::new("font-increase", t(language, "workspace.fontIncrease"))
                .enabled(has_preview),
        )
        .item(
            rune::PopupItem::new("font-decrease", t(language, "workspace.fontDecrease"))
                .enabled(has_preview),
        );
    tx.popup_menu(
        menu,
        "changes-context-menu",
        |s: &mut AppState, picked: Option<&str>, tx: &mut rune::Tx| match picked {
            Some("copy-relative") => {
                if let Some(relative) = s.changes.selected.clone() {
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
                    s.changes.selected.clone(),
                ) {
                    tx.copy(join_full_path(&root, &relative));
                    s.push_toast(
                        crate::app::state::ToastKind::Info,
                        t(s.language, "workspace.pathCopied").to_string(),
                    );
                }
            }
            Some("line-numbers") => dispatch(s, Action::ChangesLineNumbersToggle),
            Some("word-wrap") => dispatch(s, Action::ChangesWordWrapToggle),
            Some("font-increase") => dispatch(s, Action::ChangesFontIncrease),
            Some("font-decrease") => dispatch(s, Action::ChangesFontDecrease),
            _ => {}
        },
    );
}

fn open_workspace_actions_menu(state: &mut AppState, tx: &mut rune::Tx) {
    let language = state.language;
    let busy = state.changes.git_busy;
    let counts = state.changes.counts();
    let has_staged = state
        .changes
        .snapshot
        .as_ref()
        .is_some_and(|snapshot| !snapshot.staged.is_empty());
    let menu = rune::PopupMenu::new()
        .item(
            rune::PopupItem::new(
                "branch-switch",
                t(language, "changes.branchSwitchUnavailable"),
            )
            .enabled(false),
        )
        .separator()
        .item(
            rune::PopupItem::new("stage-all", t(language, "changes.stageAll"))
                .enabled(!busy && counts.total > 0),
        )
        .item(
            rune::PopupItem::new("unstage-all", t(language, "changes.unstageAll"))
                .enabled(!busy && has_staged),
        )
        .item(
            rune::PopupItem::new("commit", t(language, "changes.commit"))
                .enabled(!busy && counts.total > 0),
        )
        .item(rune::PopupItem::new("push", t(language, "changes.pushUnavailable")).enabled(false))
        .item(rune::PopupItem::new("pull", t(language, "changes.pullUnavailable")).enabled(false))
        .separator()
        .item(
            rune::PopupItem::new("discard-all", t(language, "changes.discardAll"))
                .enabled(!busy && counts.total > 0),
        );
    tx.popup_menu(
        menu,
        "changes-workspace-actions",
        |s: &mut AppState, picked: Option<&str>, _tx: &mut rune::Tx| match picked {
            Some("stage-all") => dispatch(s, Action::ChangesStageAll),
            Some("unstage-all") => dispatch(s, Action::ChangesUnstageAll),
            Some("commit") => dispatch(s, Action::ChangesCommitDialogOpen),
            Some("discard-all") => dispatch(s, Action::ChangesDiscardAllRequest),
            _ => {}
        },
    );
}

fn open_change_file_menu(
    state: &mut AppState,
    tx: &mut rune::Tx,
    path: &str,
    press: rune::PointerPress,
) {
    let language = state.language;
    let busy = state.changes.git_busy;
    let Some(snapshot) = state.changes.snapshot.as_ref() else {
        return;
    };
    let staged = snapshot.staged.iter().any(|item| item == path);
    let has_changes = snapshot
        .staged
        .iter()
        .chain(snapshot.unstaged.iter())
        .chain(snapshot.untracked.iter())
        .chain(snapshot.conflicts.iter())
        .any(|item| item == path);
    let menu = rune::PopupMenu::new()
        .item(
            rune::PopupItem::new("stage-file", t(language, "changes.stage"))
                .enabled(!busy && !staged),
        )
        .item(
            rune::PopupItem::new("unstage-file", t(language, "changes.unstage"))
                .enabled(!busy && staged),
        )
        .separator()
        .item(rune::PopupItem::new(
            "copy-relative",
            t(language, "workspace.copyRelativePath"),
        ))
        .item(rune::PopupItem::new(
            "copy-full",
            t(language, "workspace.copyFullPath"),
        ))
        .separator()
        .item(
            rune::PopupItem::new("discard-file", t(language, "changes.discard"))
                .enabled(!busy && has_changes),
        );
    let path = path.to_string();
    tx.popup_menu(
        menu,
        press,
        move |s: &mut AppState, picked: Option<&str>, tx: &mut rune::Tx| match picked {
            Some("stage-file") => dispatch(s, Action::ChangesStageFile(path.clone())),
            Some("unstage-file") => dispatch(s, Action::ChangesUnstageFile(path.clone())),
            Some("discard-file") => dispatch(s, Action::ChangesDiscardFileRequest(path.clone())),
            Some("copy-relative") => {
                tx.copy(path.clone());
                s.push_toast(
                    crate::app::state::ToastKind::Info,
                    t(s.language, "workspace.pathCopied").to_string(),
                );
            }
            Some("copy-full") => {
                if let Some(root) = s
                    .files
                    .current
                    .as_ref()
                    .map(|workspace| workspace.root_path.clone())
                {
                    tx.copy(join_full_path(&root, &path));
                    s.push_toast(
                        crate::app::state::ToastKind::Info,
                        t(s.language, "workspace.pathCopied").to_string(),
                    );
                }
            }
            _ => {}
        },
    );
}

fn top_toolbar(state: &AppState, tokens: AdloTokens) -> El {
    let language = state.language;
    let collapsed = state.changes.navigator_collapsed;
    let has_preview = state.changes.preview.is_some();
    let inline_active = state.changes.diff_layout == DiffLayout::Inline;
    let preview_label = t(
        language,
        if state.changes.preview_mode {
            "workspace.edit"
        } else {
            "workspace.preview"
        },
    );
    row()
        .key("changes-toolbar")
        .role("toolbar")
        .label(t(language, "tool.changes").to_string())
        .w_full()
        .h(41.0)
        .min_h(41.0)
        .px(8.0)
        .gap(4.0)
        .items_center()
        .border_sides([0.0, 0.0, 1.0, 0.0], tokens.border_subtle)
        .child(
            row()
                .gap(10.0)
                .items_center()
                .child(icon_button(
                    tokens,
                    "changes-nav-toggle",
                    if collapsed {
                        &icons::PANEL_LEFT_CLOSE
                    } else {
                        &icons::PANEL_LEFT
                    },
                    t(language, "changes.navigatorToggle"),
                    !collapsed,
                    true,
                    28.0,
                    |s: &mut AppState, _tx: &mut rune::Tx| {
                        dispatch(s, Action::ChangesNavigatorToggle);
                    },
                ))
                .child(el().w(1.0).h(16.0).fill(tokens.border))
                .child(
                    row()
                        .gap(1.0)
                        .items_center()
                        .child(text_toggle(
                            tokens,
                            "changes-layout-inline",
                            t(language, "changes.inline"),
                            inline_active,
                            has_preview,
                            |s: &mut AppState, _tx: &mut rune::Tx| {
                                dispatch(s, Action::ChangesDiffLayoutSelected(DiffLayout::Inline));
                            },
                        ))
                        .child(text_toggle(
                            tokens,
                            "changes-layout-side-by-side",
                            t(language, "changes.sideBySide"),
                            !inline_active,
                            has_preview,
                            |s: &mut AppState, _tx: &mut rune::Tx| {
                                dispatch(
                                    s,
                                    Action::ChangesDiffLayoutSelected(DiffLayout::SideBySide),
                                );
                            },
                        )),
                ),
        )
        .child(el().grow(1.0))
        .child(icon_button(
            tokens,
            "changes-preview-toggle",
            &icons::EYE,
            preview_label,
            state.changes.preview_mode,
            has_preview,
            28.0,
            |s: &mut AppState, _tx: &mut rune::Tx| dispatch(s, Action::ChangesPreviewToggle),
        ))
        .child(icon_button(
            tokens,
            "changes-more",
            &icons::MORE_VERTICAL,
            t(language, "changes.moreActions"),
            false,
            true,
            28.0,
            open_changes_menu,
        ))
}

fn badge(key: String, label: String, background: rune::Color, foreground: rune::Color) -> El {
    row()
        .key(key)
        .role("status")
        .label(label.clone())
        .min_w(18.0)
        .h(16.0)
        .px(5.0)
        .items_center()
        .justify_center()
        .radius(8.0)
        .fill(background)
        .child(txt(label, foreground, 10.0, 600.0))
}

fn tone_colors(tokens: AdloTokens, tone: &str) -> (rune::Color, rune::Color) {
    match tone {
        "danger" => (tokens.danger_soft, tokens.danger),
        "warning" => (tokens.warning_soft, tokens.warning),
        _ => (tokens.hover, tokens.text_secondary),
    }
}

fn change_badge(tokens: AdloTokens, key: String, label: &'static str, tone: &'static str) -> El {
    let (background, foreground) = tone_colors(tokens, tone);
    badge(key, label.to_string(), background, foreground)
}

fn stat_button(
    tokens: AdloTokens,
    key: &str,
    label: &str,
    code: &str,
    count: usize,
    active: bool,
    state: ChangeState,
) -> El {
    col()
        .key(key)
        .role("button")
        .label(format!("{label} {count}"))
        .help(label.to_string())
        .focusable(true)
        .grow(1.0)
        .min_w(0.0)
        .h(44.0)
        .min_h(44.0)
        .gap(4.0)
        .items_center()
        .justify_center()
        .radius(4.0)
        .fill(if active {
            rune::Color::TRANSPARENT
        } else {
            tokens.surface
        })
        .hover_fill(tokens.hover)
        .press_fill(tokens.pressed)
        .checked(active)
        .child(txt(
            label.to_string(),
            if active {
                tokens.text
            } else {
                tokens.text_muted
            },
            10.0,
            if active { 600.0 } else { 400.0 },
        ))
        .child(
            row()
                .gap(2.0)
                .items_center()
                .justify_center()
                .child(txt(format!("{code}:"), tokens.text_muted, 11.0, 600.0))
                .child(txt(count.to_string(), tokens.text, 13.0, 600.0)),
        )
        .on_press(move |s: &mut AppState| {
            dispatch(s, Action::ChangesStatusFilterToggle(state));
        })
}

fn navigator_top(state: &AppState, tokens: AdloTokens) -> El {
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

fn navigator_modes(state: &AppState, tokens: AdloTokens) -> El {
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

fn navigator_summary(state: &AppState, tokens: AdloTokens) -> El {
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

fn navigator_small_button(
    tokens: AdloTokens,
    key: &str,
    glyph: &'static rune::Icon,
    label: &str,
    enabled: bool,
    handler: impl Fn(&mut AppState, &mut rune::Tx) + 'static,
) -> El {
    icon_button(tokens, key, glyph, label, false, enabled, 20.0, handler)
}

fn workspace_header(state: &AppState, tokens: AdloTokens) -> Option<El> {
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

fn change_row(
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

fn navigator(state: &AppState, tokens: AdloTokens) -> El {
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

fn centered(
    tokens: AdloTokens,
    key: &str,
    title: Option<&str>,
    note: Option<&str>,
    action: Option<El>,
) -> El {
    let mut body = col()
        .key(key)
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(8.0)
        .padding(16.0)
        .items_center()
        .justify_center();
    if let Some(title) = title {
        body = body.child(
            txt(title.to_string(), tokens.text, 13.0, 600.0)
                .wrap()
                .key(format!("{key}-title")),
        );
    }
    if let Some(note) = note {
        body = body.child(
            txt(note.to_string(), tokens.text_secondary, 12.0, 400.0)
                .wrap()
                .key(format!("{key}-note")),
        );
    }
    if let Some(action) = action {
        body = body.child(action);
    }
    body
}

fn error_banner(state: &AppState, tokens: AdloTokens, message: &str) -> El {
    let language = state.language;
    row()
        .key("changes-error-banner")
        .w_full()
        .px(8.0)
        .py(6.0)
        .gap(6.0)
        .items_center()
        .border_sides([0.0, 0.0, 1.0, 0.0], tokens.border_subtle)
        .child(
            txt(message.to_string(), tokens.danger, 11.0, 400.0)
                .grow(1.0)
                .wrap(),
        )
        .child(view_button(
            tokens,
            "changes-error-retry",
            t(language, "workspace.retry"),
            false,
            state.base_url.is_some() && state.files.current.is_some(),
            |s: &mut AppState, _tx: &mut rune::Tx| dispatch(s, Action::ChangesRefresh),
        ))
}

fn git_error_banner(state: &AppState, tokens: AdloTokens, message: &str) -> El {
    let language = state.language;
    row()
        .key("changes-action-error")
        .w_full()
        .px(8.0)
        .py(6.0)
        .gap(6.0)
        .items_center()
        .border_sides([0.0, 0.0, 1.0, 0.0], tokens.border_subtle)
        .child(
            txt(
                format!("{}: {message}", t(language, "changes.actionFailed")),
                tokens.danger,
                11.0,
                400.0,
            )
            .grow(1.0)
            .wrap(),
        )
        .child(icon_button(
            tokens,
            "changes-action-error-dismiss",
            &icons::CLOSE,
            t(language, "workspace.close"),
            false,
            true,
            24.0,
            |s: &mut AppState, _tx: &mut rune::Tx| dispatch(s, Action::ChangesGitErrorDismiss),
        ))
}

fn mono_txt(value: impl Into<String>, color: rune::Color, size: f32, weight: f32) -> El {
    rune::text(value.into())
        .font(TextStyle::new(size, weight).mono())
        .color(color)
}

fn change_kind_key(kind: WorkspaceChangeKind) -> &'static str {
    match kind {
        WorkspaceChangeKind::Added => "changes.kindAdded",
        WorkspaceChangeKind::Modified => "changes.kindModified",
        WorkspaceChangeKind::Deleted => "changes.kindDeleted",
    }
}

fn diff_line_background(tokens: AdloTokens, kind: DiffLineKind) -> rune::Color {
    match kind {
        DiffLineKind::Added => tokens.success_soft,
        DiffLineKind::Removed => tokens.danger_soft,
        DiffLineKind::Equal => rune::Color::TRANSPARENT,
    }
}

fn inline_diff_view(state: &AppState, tokens: AdloTokens, lines: &[DiffLine]) -> El {
    let changes = &state.changes;
    let font_size = changes.font_size;
    let line_height = font_size + 6.0;
    let mut list = col()
        .key("changes-diff-inline")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(0.0)
        .scroll(ScrollSpec::default());
    for (index, line) in lines.iter().enumerate() {
        let mut item = row()
            .key(format!("change-diff-line-{index}"))
            .w_full()
            .min_h(line_height)
            .items_start()
            .fill(diff_line_background(tokens, line.kind))
            .pr(6.0);
        if changes.line_numbers {
            for (old_number, suffix) in [(line.old_line, "old"), (line.new_line, "new")] {
                let value = old_number
                    .map(|number| number.to_string())
                    .unwrap_or_default();
                item = item.child(
                    row()
                        .key(format!("change-diff-{suffix}-{index}"))
                        .w(24.0)
                        .min_w(24.0)
                        .justify_end()
                        .pr(3.0)
                        .child(mono_txt(
                            value,
                            tokens.text_muted,
                            (font_size - 1.5).max(8.0),
                            400.0,
                        )),
                );
            }
        }
        let (prefix, prefix_color) = match line.kind {
            DiffLineKind::Added => ("+", tokens.success),
            DiffLineKind::Removed => ("-", tokens.danger),
            DiffLineKind::Equal => (" ", tokens.text_muted),
        };
        let mut content = mono_txt(line.text.clone(), tokens.text, font_size, 400.0)
            .grow(1.0)
            .min_w(0.0);
        content = if changes.word_wrap {
            content.wrap()
        } else {
            content.truncate()
        };
        item = item
            .child(row().w(12.0).min_w(12.0).justify_center().child(txt(
                prefix,
                prefix_color,
                font_size,
                600.0,
            )))
            .child(content);
        list = list.child(item);
    }
    list
}

fn side_by_side_cell(
    state: &AppState,
    tokens: AdloTokens,
    key: String,
    line: Option<(usize, String)>,
    background: rune::Color,
    line_height: f32,
    divider: bool,
) -> El {
    let changes = &state.changes;
    let font_size = changes.font_size;
    let mut cell = row()
        .key(key)
        .grow(1.0)
        .min_w(0.0)
        .min_h(line_height)
        .items_start()
        .fill(background);
    if divider {
        cell = cell.border_sides([0.0, 1.0, 0.0, 0.0], tokens.border_subtle);
    }
    if let Some((number, text)) = line {
        if changes.line_numbers {
            cell = cell.child(
                row()
                    .w(22.0)
                    .min_w(22.0)
                    .justify_end()
                    .pr(3.0)
                    .child(mono_txt(
                        number.to_string(),
                        tokens.text_muted,
                        (font_size - 1.5).max(8.0),
                        400.0,
                    )),
            );
        }
        let mut content = mono_txt(text, tokens.text, font_size, 400.0)
            .grow(1.0)
            .min_w(0.0);
        content = if changes.word_wrap {
            content.wrap()
        } else {
            content.truncate()
        };
        cell = cell.child(content);
    }
    cell
}

fn side_by_side_view(state: &AppState, tokens: AdloTokens, lines: &[DiffLine]) -> El {
    let language = state.language;
    let font_size = state.changes.font_size;
    let line_height = font_size + 6.0;
    let rows = build_side_by_side_rows(lines);
    let header = row()
        .key("changes-diff-side-header")
        .w_full()
        .h(26.0)
        .min_h(26.0)
        .items_center()
        .border_sides([0.0, 0.0, 1.0, 0.0], tokens.border_subtle)
        .child(
            row()
                .key("changes-diff-side-base")
                .grow(1.0)
                .min_w(0.0)
                .h_full()
                .px(6.0)
                .items_center()
                .border_sides([0.0, 1.0, 0.0, 0.0], tokens.border_subtle)
                .child(txt(
                    t(language, "changes.baseHead"),
                    tokens.text_secondary,
                    10.5,
                    600.0,
                )),
        )
        .child(
            row()
                .key("changes-diff-side-working")
                .grow(1.0)
                .min_w(0.0)
                .h_full()
                .px(6.0)
                .items_center()
                .child(txt(
                    t(language, "changes.working"),
                    tokens.text_secondary,
                    10.5,
                    600.0,
                )),
        );
    let mut list = col()
        .key("changes-diff-side-by-side")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(0.0)
        .scroll(ScrollSpec::default());
    for (index, pair) in rows.into_iter().enumerate() {
        let changed = pair
            .left
            .as_ref()
            .zip(pair.right.as_ref())
            .is_none_or(|(left, right)| left.1 != right.1);
        let left_background = if pair.left.is_some() && changed {
            tokens.danger_soft
        } else {
            rune::Color::TRANSPARENT
        };
        let right_background = if pair.right.is_some() && changed {
            tokens.success_soft
        } else {
            rune::Color::TRANSPARENT
        };
        list = list.child(
            row()
                .key(format!("change-side-row-{index}"))
                .w_full()
                .items_start()
                .child(side_by_side_cell(
                    state,
                    tokens,
                    format!("change-side-left-{index}"),
                    pair.left,
                    left_background,
                    line_height,
                    true,
                ))
                .child(side_by_side_cell(
                    state,
                    tokens,
                    format!("change-side-right-{index}"),
                    pair.right,
                    right_background,
                    line_height,
                    false,
                )),
        );
    }
    col()
        .key("changes-diff-side-surface")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(0.0)
        .child(header)
        .child(list)
}

fn selected_detail(state: &AppState, tokens: AdloTokens, selected: &str) -> El {
    let language = state.language;
    let changes = &state.changes;
    let entry = changes
        .entries()
        .into_iter()
        .find(|entry| entry.path == selected);
    let mut header = row()
        .key("changes-detail-header")
        .w_full()
        .h(30.0)
        .min_h(30.0)
        .px(8.0)
        .gap(6.0)
        .items_center()
        .border_sides([0.0, 0.0, 1.0, 0.0], tokens.border_subtle)
        .child(
            txt(selected.to_string(), tokens.text, 11.5, 400.0)
                .grow(1.0)
                .shrink()
                .truncate()
                .key("changes-detail-path"),
        );
    if let Some(entry) = &entry
        && let Some((label, tone)) = entry.badge()
    {
        header = header.child(change_badge(
            tokens,
            "changes-detail-badge".to_string(),
            label,
            tone,
        ));
    }
    if let Some(preview) = changes
        .preview
        .as_ref()
        .filter(|preview| preview.path == selected)
    {
        header = header.child(
            txt(
                t(language, change_kind_key(preview.change_kind)),
                tokens.text_secondary,
                10.5,
                500.0,
            )
            .key("changes-detail-kind"),
        );
    }

    let mut detail = col()
        .key("changes-detail")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(0.0)
        .child(header);
    if let Some(preview) = changes
        .preview
        .as_ref()
        .filter(|preview| preview.path == selected)
    {
        let mut body = col()
            .key("changes-detail-body")
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .gap(0.0);
        if changes.preview_loading {
            body = body.child(
                row()
                    .key("changes-preview-refreshing")
                    .w_full()
                    .px(8.0)
                    .py(4.0)
                    .child(hint(tokens, t(language, "changes.previewLoading"))),
            );
        }
        if !preview.base_exists || !preview.current_exists {
            let note = if !preview.base_exists {
                t(language, "changes.baseMissing")
            } else {
                t(language, "changes.currentMissing")
            };
            body = body.child(
                row()
                    .key("changes-diff-note")
                    .w_full()
                    .px(8.0)
                    .py(4.0)
                    .border_sides([0.0, 0.0, 1.0, 0.0], tokens.border_subtle)
                    .child(txt(note, tokens.text_secondary, 10.5, 400.0).wrap()),
            );
        }
        if changes.preview_mode {
            if !preview.current_exists {
                body = body.child(centered(
                    tokens,
                    "changes-preview-deleted",
                    None,
                    Some(t(language, "changes.deletedPreview")),
                    None,
                ));
            } else if preview.current_content.is_empty() {
                body = body.child(centered(
                    tokens,
                    "changes-preview-empty",
                    None,
                    Some(t(language, "workspace.previewEmpty")),
                    None,
                ));
            } else {
                body = body.child(
                    col()
                        .key("changes-preview-render")
                        .w_full()
                        .grow(1.0)
                        .min_h(0.0)
                        .gap(0.0)
                        .child(crate::kit::preview::view(
                            &preview.path,
                            &preview.current_content,
                            tokens,
                            language,
                        )),
                );
            }
        } else {
            let lines = compute_line_diff(&preview.base_content, &preview.current_content);
            if lines.iter().all(|line| line.kind == DiffLineKind::Equal) {
                body = body.child(centered(
                    tokens,
                    "changes-diff-empty",
                    None,
                    Some(t(language, "changes.diffEmpty")),
                    None,
                ));
            } else {
                body = body.child(match changes.diff_layout {
                    DiffLayout::Inline => inline_diff_view(state, tokens, &lines),
                    DiffLayout::SideBySide => side_by_side_view(state, tokens, &lines),
                });
            }
        }
        detail = detail.child(body);
    } else if changes.preview_loading {
        detail = detail.child(centered(
            tokens,
            "changes-preview-loading",
            None,
            Some(t(language, "changes.previewLoading")),
            None,
        ));
    } else if let Some(error) = &changes.preview_error {
        detail = detail.child(centered(
            tokens,
            "changes-preview-error",
            Some(t(language, "changes.previewError")),
            Some(error.as_str()),
            Some(view_button(
                tokens,
                "changes-preview-retry",
                t(language, "workspace.retry"),
                false,
                state.base_url.is_some(),
                |s: &mut AppState, _tx: &mut rune::Tx| {
                    dispatch(s, Action::ChangesPreviewRetry);
                },
            )),
        ));
    } else {
        detail = detail.child(centered(
            tokens,
            "changes-preview-idle",
            None,
            Some(t(language, "changes.previewHint")),
            None,
        ));
    }
    detail
}

fn primary_detail(state: &AppState, tokens: AdloTokens) -> El {
    let language = state.language;
    let changes = &state.changes;
    let mut body = if let Some(error) = &changes.error
        && changes.snapshot.is_none()
    {
        centered(
            tokens,
            "changes-error",
            Some(t(language, "changes.error")),
            Some(error.as_str()),
            Some(view_button(
                tokens,
                "changes-retry",
                t(language, "workspace.retry"),
                false,
                state.base_url.is_some() && state.files.current.is_some(),
                |s: &mut AppState, _tx: &mut rune::Tx| dispatch(s, Action::ChangesRefresh),
            )),
        )
    } else if let Some(snapshot) = &changes.snapshot {
        if !snapshot.is_repo {
            let label = if changes.init_busy {
                t(language, "changes.initBusy")
            } else {
                t(language, "changes.initAction")
            };
            let enabled =
                state.base_url.is_some() && state.files.current.is_some() && !changes.init_busy;
            let mut non_repo = centered(
                tokens,
                "changes-non-repo",
                Some(t(language, "changes.nonGitTitle")),
                Some(t(language, "changes.initHint")),
                Some(view_button(
                    tokens,
                    "changes-init-repo",
                    label,
                    false,
                    enabled,
                    |s: &mut AppState, _tx: &mut rune::Tx| {
                        dispatch(s, Action::ChangesInitRepository);
                    },
                )),
            );
            if let Some(error) = &changes.init_error {
                non_repo = non_repo.child(
                    txt(error.clone(), tokens.danger, 11.0, 400.0)
                        .wrap()
                        .key("changes-init-error"),
                );
            }
            non_repo
        } else if changes.counts().total == 0 {
            centered(
                tokens,
                "changes-clean",
                None,
                Some(t(language, "changes.empty")),
                None,
            )
        } else if let Some(selected) = &changes.selected {
            selected_detail(state, tokens, selected)
        } else {
            centered(
                tokens,
                "changes-no-selection",
                Some(t(language, "changes.selectFile")),
                Some(t(language, "changes.previewHint")),
                None,
            )
        }
    } else if !state.files.loaded && changes.loading {
        centered(
            tokens,
            "changes-primary-loading",
            None,
            Some(t(language, "changes.loading")),
            None,
        )
    } else if state.files.current.is_none() {
        centered(
            tokens,
            "changes-no-workspace",
            None,
            Some(t(language, "changes.openWorkspace")),
            Some(view_button(
                tokens,
                "changes-open-workspace",
                t(language, "workspace.openFolder"),
                false,
                true,
                open_workspace_dialog,
            )),
        )
    } else {
        centered(
            tokens,
            "changes-primary-loading",
            None,
            Some(t(language, "changes.loading")),
            None,
        )
    };

    if changes.snapshot.is_some()
        && let Some(error) = &changes.error
    {
        let banner = error_banner(state, tokens, error);
        let content = body;
        body = col()
            .key("changes-primary-body")
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .gap(0.0)
            .child(banner)
            .child(content);
    }
    if let Some(error) = &changes.action_error {
        let banner = git_error_banner(state, tokens, error);
        let content = body;
        body = col()
            .key("changes-primary-body-git")
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .gap(0.0)
            .child(banner)
            .child(content);
    }

    col()
        .key("changes-primary")
        .role("region")
        .label(t(language, "tool.changes").to_string())
        .grow(1.0)
        .min_w(0.0)
        .h_full()
        .min_h(0.0)
        .gap(0.0)
        .fill(tokens.bg)
        .child(body)
}

pub fn view(state: &AppState, tokens: AdloTokens) -> El {
    let mut surface = row()
        .key("changes-surface")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(0.0);
    if !state.changes.navigator_collapsed {
        surface = surface.child(navigator(state, tokens));
    }
    surface = surface.child(primary_detail(state, tokens));
    col()
        .key("changes-panel")
        .w_full()
        .h_full()
        .min_h(0.0)
        .gap(0.0)
        .fill(tokens.bg)
        .child(top_toolbar(state, tokens))
        .child(surface)
}

fn dialog_scrim(
    tokens: AdloTokens,
    width: f32,
    height: f32,
    key: &str,
    cancel: impl Fn(&mut AppState, &mut rune::Tx) + 'static,
) -> El {
    el().key(key)
        .absolute(0.0, 0.0)
        .w(width)
        .h(height)
        .fill(tokens.scrim)
        .on_press(cancel)
}

fn discard_file_overlay(
    state: &AppState,
    tokens: AdloTokens,
    width: f32,
    height: f32,
    path: &str,
) -> El {
    let language = state.language;
    let busy = state.changes.git_busy;
    let panel_width = (width - 120.0).clamp(320.0, 440.0).min(width - 32.0);
    let panel_height = 195.0_f32.min(height - 32.0).max(180.0);
    let panel_x = ((width - panel_width) / 2.0).max(0.0);
    let panel_y = ((height - panel_height) / 2.0).max(0.0);
    let mut panel = col()
        .key("changes-discard-file-dialog")
        .role("dialog")
        .label(t(language, "changes.discardFileTitle").to_string())
        .absolute(panel_x, panel_y)
        .w(panel_width)
        .h(panel_height)
        .padding(16.0)
        .gap(10.0)
        .radius(8.0)
        .fill(tokens.surface)
        .border(1.0, tokens.border)
        .shadow(10.0, 24.0, rune::Color::BLACK.alpha(0.35))
        .on_mount(|_s: &mut AppState, tx: &mut rune::Tx| {
            tx.focus("changes-discard-file-cancel", true);
        })
        .child(
            txt(
                t(language, "changes.discardFileTitle"),
                tokens.text,
                13.0,
                600.0,
            )
            .key("changes-discard-file-title"),
        )
        .child(
            txt(path.to_string(), tokens.text_secondary, 11.0, 400.0)
                .wrap()
                .key("changes-discard-file-path"),
        )
        .child(
            txt(
                t(language, "changes.discardFileMessage"),
                tokens.text_secondary,
                12.0,
                400.0,
            )
            .wrap()
            .key("changes-discard-file-message"),
        );
    if let Some(error) = &state.changes.action_error {
        panel = panel.child(
            txt(error.clone(), tokens.danger, 11.0, 400.0)
                .wrap()
                .key("changes-discard-file-error"),
        );
    }
    panel = panel.child(
        row()
            .w_full()
            .gap(8.0)
            .items_center()
            .justify_end()
            .child(view_button(
                tokens,
                "changes-discard-file-cancel",
                t(language, "workspace.cancel"),
                false,
                !busy,
                |s: &mut AppState, _tx: &mut rune::Tx| {
                    dispatch(s, Action::ChangesDiscardFileCancelled);
                },
            ))
            .child(view_button(
                tokens,
                "changes-discard-file-confirm",
                t(
                    language,
                    if busy {
                        "changes.processing"
                    } else {
                        "changes.discardFileConfirm"
                    },
                ),
                true,
                !busy,
                |s: &mut AppState, _tx: &mut rune::Tx| {
                    dispatch(s, Action::ChangesDiscardFileConfirmed);
                },
            )),
    );
    let scrim = dialog_scrim(
        tokens,
        width,
        height,
        "changes-discard-file-scrim",
        |s: &mut AppState, _tx: &mut rune::Tx| {
            dispatch(s, Action::ChangesDiscardFileCancelled);
        },
    );
    el().key("changes-discard-file-layer")
        .absolute(0.0, 0.0)
        .w(width)
        .h(height)
        .child(scrim)
        .child(panel)
}

fn discard_all_overlay(state: &AppState, tokens: AdloTokens, width: f32, height: f32) -> El {
    let language = state.language;
    let busy = state.changes.git_busy;
    let has_head = state
        .changes
        .snapshot
        .as_ref()
        .is_some_and(|snapshot| snapshot.head.is_some());
    let message_key = if has_head {
        "changes.discardAllMessage"
    } else {
        "changes.discardAllNoHeadMessage"
    };
    let panel_width = (width - 120.0).clamp(320.0, 440.0).min(width - 32.0);
    let panel_height = 215.0_f32.min(height - 32.0).max(190.0);
    let panel_x = ((width - panel_width) / 2.0).max(0.0);
    let panel_y = ((height - panel_height) / 2.0).max(0.0);
    let mut panel = col()
        .key("changes-discard-all-dialog")
        .role("dialog")
        .label(t(language, "changes.discardAllTitle").to_string())
        .absolute(panel_x, panel_y)
        .w(panel_width)
        .h(panel_height)
        .padding(16.0)
        .gap(10.0)
        .radius(8.0)
        .fill(tokens.surface)
        .border(1.0, tokens.border)
        .shadow(10.0, 24.0, rune::Color::BLACK.alpha(0.35))
        .on_mount(|_s: &mut AppState, tx: &mut rune::Tx| {
            tx.focus("changes-discard-all-cancel", true);
        })
        .child(
            txt(
                t(language, "changes.discardAllTitle"),
                tokens.text,
                13.0,
                600.0,
            )
            .key("changes-discard-all-title"),
        )
        .child(
            txt(t(language, message_key), tokens.text_secondary, 12.0, 400.0)
                .wrap()
                .key("changes-discard-all-message"),
        );
    if let Some(error) = &state.changes.action_error {
        panel = panel.child(
            txt(error.clone(), tokens.danger, 11.0, 400.0)
                .wrap()
                .key("changes-discard-all-error"),
        );
    }
    panel = panel.child(
        row()
            .w_full()
            .gap(8.0)
            .items_center()
            .justify_end()
            .child(view_button(
                tokens,
                "changes-discard-all-cancel",
                t(language, "workspace.cancel"),
                false,
                !busy,
                |s: &mut AppState, _tx: &mut rune::Tx| {
                    dispatch(s, Action::ChangesDiscardAllCancelled);
                },
            ))
            .child(view_button(
                tokens,
                "changes-discard-all-confirm",
                t(
                    language,
                    if busy {
                        "changes.processing"
                    } else {
                        "changes.discardAllConfirm"
                    },
                ),
                true,
                !busy,
                |s: &mut AppState, _tx: &mut rune::Tx| {
                    dispatch(s, Action::ChangesDiscardAllConfirmed);
                },
            )),
    );
    let scrim = dialog_scrim(
        tokens,
        width,
        height,
        "changes-discard-all-scrim",
        |s: &mut AppState, _tx: &mut rune::Tx| {
            dispatch(s, Action::ChangesDiscardAllCancelled);
        },
    );
    el().key("changes-discard-all-layer")
        .absolute(0.0, 0.0)
        .w(width)
        .h(height)
        .child(scrim)
        .child(panel)
}

fn commit_overlay(state: &AppState, tokens: AdloTokens, width: f32, height: f32) -> El {
    let language = state.language;
    let busy = state.changes.git_busy;
    let stage_all = state.changes.commit_stage_all;
    let panel_width = (width - 120.0).clamp(340.0, 460.0).min(width - 32.0);
    let panel_height = 235.0_f32.min(height - 32.0).max(220.0);
    let panel_x = ((width - panel_width) / 2.0).max(0.0);
    let panel_y = ((height - panel_height) / 2.0).max(0.0);
    let input = text_input(&state.changes.commit_message, TextStyle::new(12.0, 400.0))
        .key("changes-commit-input")
        .w_full()
        .h(32.0)
        .min_h(32.0)
        .padding(8.0)
        .radius(2.0)
        .fill(tokens.input_bg)
        .border(1.0, tokens.border)
        .color(tokens.text)
        .placeholder(
            t(language, "changes.commitMessagePlaceholder"),
            tokens.text_muted,
        )
        .on_edit(|s: &mut AppState| &mut s.changes.commit_message)
        .on_submit(|s: &mut AppState, _tx: &mut rune::Tx| {
            dispatch(s, Action::ChangesCommitSubmit);
        });
    let checkbox = row()
        .key("changes-commit-stage-all")
        .role("checkbox")
        .label(t(language, "changes.commitStageAll").to_string())
        .checked(stage_all)
        .focusable(!busy)
        .gap(6.0)
        .items_center()
        .child(
            el().w(14.0)
                .h(14.0)
                .radius(2.0)
                .border(1.0, tokens.border_strong)
                .fill(if stage_all { tokens.accent } else { tokens.bg }),
        )
        .child(txt(
            t(language, "changes.commitStageAll"),
            tokens.text,
            12.0,
            400.0,
        ))
        .on_press(|s: &mut AppState| dispatch(s, Action::ChangesCommitStageAllToggle));
    let mut panel = col()
        .key("changes-commit-dialog")
        .role("dialog")
        .label(t(language, "changes.commitDialogTitle").to_string())
        .absolute(panel_x, panel_y)
        .w(panel_width)
        .h(panel_height)
        .padding(16.0)
        .gap(10.0)
        .radius(8.0)
        .fill(tokens.surface)
        .border(1.0, tokens.border)
        .shadow(10.0, 24.0, rune::Color::BLACK.alpha(0.35))
        .on_mount(|_s: &mut AppState, tx: &mut rune::Tx| {
            tx.focus("changes-commit-input", true);
        })
        .child(
            txt(
                t(language, "changes.commitDialogTitle"),
                tokens.text,
                13.0,
                600.0,
            )
            .key("changes-commit-title"),
        )
        .child(
            txt(
                t(language, "changes.commitMessageLabel"),
                tokens.text_secondary,
                11.0,
                400.0,
            )
            .key("changes-commit-message-label"),
        )
        .child(input)
        .child(checkbox);
    if let Some(error) = &state.changes.commit_error {
        panel = panel.child(
            txt(error.clone(), tokens.danger, 11.0, 400.0)
                .wrap()
                .key("changes-commit-error"),
        );
    }
    panel = panel.child(
        row()
            .w_full()
            .gap(8.0)
            .items_center()
            .justify_end()
            .child(view_button(
                tokens,
                "changes-commit-cancel",
                t(language, "workspace.cancel"),
                false,
                !busy,
                |s: &mut AppState, _tx: &mut rune::Tx| {
                    dispatch(s, Action::ChangesCommitDialogClose);
                },
            ))
            .child(view_button(
                tokens,
                "changes-commit-submit",
                t(
                    language,
                    if busy {
                        "changes.commitSubmitting"
                    } else {
                        "changes.commitSubmit"
                    },
                ),
                true,
                !busy,
                |s: &mut AppState, _tx: &mut rune::Tx| {
                    dispatch(s, Action::ChangesCommitSubmit);
                },
            )),
    );
    let scrim = dialog_scrim(
        tokens,
        width,
        height,
        "changes-commit-scrim",
        |s: &mut AppState, _tx: &mut rune::Tx| {
            dispatch(s, Action::ChangesCommitDialogClose);
        },
    );
    el().key("changes-commit-layer")
        .absolute(0.0, 0.0)
        .w(width)
        .h(height)
        .child(scrim)
        .child(panel)
}

/// Full-window modal layer for Git commit and destructive-discard dialogs.
pub fn overlay(state: &AppState, tokens: AdloTokens, width: f32, height: f32) -> Option<El> {
    if let Some(path) = &state.changes.discard_file_confirm {
        Some(discard_file_overlay(state, tokens, width, height, path))
    } else if state.changes.discard_all_confirm {
        Some(discard_all_overlay(state, tokens, width, height))
    } else if state.changes.commit_open {
        Some(commit_overlay(state, tokens, width, height))
    } else {
        None
    }
}
