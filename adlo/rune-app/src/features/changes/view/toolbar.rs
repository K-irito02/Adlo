use super::*;

pub(super) fn open_changes_menu(state: &mut AppState, tx: &mut rune::Tx) {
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

pub(super) fn open_workspace_actions_menu(state: &mut AppState, tx: &mut rune::Tx) {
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

pub(super) fn open_change_file_menu(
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

pub(super) fn top_toolbar(state: &AppState, tokens: AdloTokens) -> El {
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

pub(super) fn stat_button(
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
