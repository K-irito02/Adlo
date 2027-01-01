use super::*;

pub(super) fn diff_line_background(tokens: AdloTokens, kind: DiffLineKind) -> rune::Color {
    match kind {
        DiffLineKind::Added => tokens.success_soft,
        DiffLineKind::Removed => tokens.danger_soft,
        DiffLineKind::Equal => rune::Color::TRANSPARENT,
    }
}

pub(super) fn inline_diff_view(state: &AppState, tokens: AdloTokens, lines: &[DiffLine]) -> El {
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

pub(super) fn side_by_side_cell(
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

pub(super) fn side_by_side_view(state: &AppState, tokens: AdloTokens, lines: &[DiffLine]) -> El {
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

pub(super) fn selected_detail(state: &AppState, tokens: AdloTokens, selected: &str) -> El {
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

pub(super) fn primary_detail(state: &AppState, tokens: AdloTokens) -> El {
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
