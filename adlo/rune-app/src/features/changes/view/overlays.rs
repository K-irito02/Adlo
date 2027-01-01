use super::*;

pub(super) fn dialog_scrim(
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

pub(super) fn discard_file_overlay(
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

pub(super) fn discard_all_overlay(
    state: &AppState,
    tokens: AdloTokens,
    width: f32,
    height: f32,
) -> El {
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

pub(super) fn commit_overlay(state: &AppState, tokens: AdloTokens, width: f32, height: f32) -> El {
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
