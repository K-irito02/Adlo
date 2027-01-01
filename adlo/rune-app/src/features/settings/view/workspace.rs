use super::*;

pub(super) fn workspace(state: &AppState, tokens: AdloTokens) -> El {
    let language = state.language;
    let prefs = &state.preferences;
    let workspaces = &state.files.workspaces;
    let name_for = |id: &str| -> String {
        workspaces
            .iter()
            .find(|workspace| workspace.id == id)
            .map(|workspace| workspace.name.clone())
            .unwrap_or_else(|| id.to_string())
    };
    let visible_ids: Vec<String> = workspaces.iter().map(|w| w.id.clone()).collect();
    let priority = prefs.workspace_priority_ids.clone();
    let deferred = prefs.workspace_deferred_ids.clone();
    let natural = model::sync_natural_order(
        &visible_ids,
        &priority,
        &deferred,
        &prefs.workspace_natural_order,
    );
    let is_default = group_at_default(state, SettingsGroup::Workspace);
    let mut page = col()
        .key("settings-workspace")
        .role("region")
        .label(t(language, "settings.group.workspace").to_string())
        .w_full()
        .gap(10.0)
        .padding(12.0)
        .child(
            row()
                .w_full()
                .gap(8.0)
                .items_center()
                .child(reset_icon_button(
                    tokens,
                    "settings-workspace-reset-group",
                    format_t(
                        language,
                        "settingsResetGroupToDefault",
                        &[("group", t(language, "settingsWorkspaceLoad"))],
                    ),
                    !is_default,
                    22.0,
                    |s| {
                        dispatch(
                            s,
                            Action::SettingsResetGroupRequested(SettingsGroup::Workspace),
                        )
                    },
                ))
                .child(txt(
                    t(language, "settingsWorkspaceLoad").to_string(),
                    tokens.text,
                    13.0,
                    600.0,
                )),
        );
    if let Some(status) = status_cards(state, tokens, language) {
        page = page.child(status);
    }

    let max_input = text_input(
        &state.settings_ui.workspace_max_input,
        TextStyle::new(12.0, 400.0),
    )
    .key("settings-workspace-max-input")
    .label(t(language, "settingsWorkspaceMaxValue").to_string())
    .w(58.0)
    .h(24.0)
    .padding(4.0)
    .radius(2.0)
    .fill(tokens.input_bg)
    .border(1.0, tokens.border)
    .color(tokens.text)
    .on_edit(|s: &mut AppState| &mut s.settings_ui.workspace_max_input)
    .on_submit(|s: &mut AppState, _tx: &mut rune::Tx| {
        let parsed = s
            .settings_ui
            .workspace_max_input
            .text
            .trim()
            .parse::<i64>()
            .unwrap_or(adlo_protocol::DEFAULT_MAX_CONCURRENT_WORKSPACES as i64);
        let clamped = model::clamp_max_concurrent(parsed);
        dispatch(s, Action::SettingsWorkspaceMaxChanged(clamped));
    });
    let max_controls = row()
        .gap(6.0)
        .items_center()
        .child(
            row()
                .key("settings-workspace-max-decrease")
                .role("button")
                .label(t(language, "settingsWorkspaceDecreaseMax").to_string())
                .focusable(true)
                .size(22.0, 22.0)
                .items_center()
                .justify_center()
                .radius(2.0)
                .hover_fill(tokens.hover)
                .child(txt("-", tokens.text_secondary, 13.0, 600.0))
                .on_press(|s: &mut AppState| {
                    dispatch(s, Action::SettingsWorkspaceMaxStep(-1));
                }),
        )
        .child(max_input)
        .child(
            row()
                .key("settings-workspace-max-increase")
                .role("button")
                .label(t(language, "settingsWorkspaceIncreaseMax").to_string())
                .focusable(true)
                .size(22.0, 22.0)
                .items_center()
                .justify_center()
                .radius(2.0)
                .hover_fill(tokens.hover)
                .child(txt("+", tokens.text_secondary, 13.0, 600.0))
                .on_press(|s: &mut AppState| {
                    dispatch(s, Action::SettingsWorkspaceMaxStep(1));
                }),
        );
    let max_row = col()
        .w_full()
        .gap(4.0)
        .child(
            col()
                .w_full()
                .gap(2.0)
                .child(txt(
                    t(language, "maxConcurrentWorkspaces"),
                    tokens.text_secondary,
                    12.0,
                    500.0,
                ))
                .child(hint(tokens, t(language, "maxConcurrentWorkspacesDesc"))),
        )
        .child(max_controls);
    page = page.child(
        card(tokens, "settings-workspace-max-card").child(anchor_row(
            tokens,
            SettingsGroup::Workspace,
            "maxConcurrentWorkspaces",
            Some((
                "settings-workspace-reset-max",
                format_t(
                    language,
                    "settingsResetGroupToDefault",
                    &[("group", t(language, "maxConcurrentWorkspaces"))],
                ),
                prefs.max_concurrent_workspaces != adlo_protocol::DEFAULT_MAX_CONCURRENT_WORKSPACES,
                Action::SettingsResetRow(model::SettingsRow::MaxConcurrent),
            )),
            max_row,
        )),
    );

    if workspaces.is_empty() {
        page = page.child(
            hint(tokens, t(language, "settingsWorkspaceNoWorkspaces"))
                .key("settings-workspace-no-workspaces"),
        );
        return page;
    }

    // Priority list.
    let priority_card = workspace_list_card(
        state,
        tokens,
        WorkspaceListKind::Priority,
        "priorityList",
        "priorityListDesc",
        "priorityListEmpty",
        &priority,
        &name_for,
        true,
    );
    page = page.child(priority_card);
    let deferred_card = workspace_list_card(
        state,
        tokens,
        WorkspaceListKind::Deferred,
        "deferredList",
        "deferredListDesc",
        "deferredListEmpty",
        &deferred,
        &name_for,
        true,
    );
    page = page.child(deferred_card);
    let natural_card = workspace_list_card(
        state,
        tokens,
        WorkspaceListKind::Natural,
        "workspaceTagList",
        "workspaceTagListDesc",
        "workspaceTagListEmpty",
        &natural,
        &name_for,
        false,
    );
    page = page.child(natural_card);
    page
}

#[allow(clippy::too_many_arguments)]
pub(super) fn workspace_list_card(
    state: &AppState,
    tokens: AdloTokens,
    kind: WorkspaceListKind,
    title_key: &'static str,
    desc_key: &'static str,
    empty_key: &'static str,
    ids: &[String],
    name_for: &impl Fn(&str) -> String,
    special: bool,
) -> El {
    let language = state.language;
    let anchor = match kind {
        WorkspaceListKind::Priority => "priorityList",
        WorkspaceListKind::Deferred => "deferredList",
        WorkspaceListKind::Natural => "naturalList",
    };
    let reset_row = match kind {
        WorkspaceListKind::Priority => Some((
            "settings-workspace-reset-priority",
            Action::SettingsResetRow(model::SettingsRow::PriorityList),
            state.preferences.workspace_priority_ids.is_empty(),
        )),
        WorkspaceListKind::Deferred => Some((
            "settings-workspace-reset-deferred",
            Action::SettingsResetRow(model::SettingsRow::DeferredList),
            state.preferences.workspace_deferred_ids.is_empty(),
        )),
        WorkspaceListKind::Natural => Some((
            "settings-workspace-reset-natural",
            Action::SettingsResetRow(model::SettingsRow::NaturalOrder),
            state.preferences.workspace_natural_order.is_empty(),
        )),
    };
    let mut list = col()
        .key(format!("settings-workspace-{}-card", kind.key()))
        .w_full()
        .gap(4.0);
    let reset_arg = reset_row.map(|(key, action, disabled)| {
        (
            key,
            format_t(
                language,
                "settingsResetGroupToDefault",
                &[("group", t(language, title_key))],
            ),
            !disabled,
            action,
        )
    });
    let mut header = col()
        .w_full()
        .gap(2.0)
        .child(txt(
            t(language, title_key).to_string(),
            tokens.text,
            12.0,
            600.0,
        ))
        .child(hint(tokens, t(language, desc_key)));
    let _ = &mut header;
    list = list.child(anchor_row(
        tokens,
        SettingsGroup::Workspace,
        anchor,
        reset_arg,
        header,
    ));
    if ids.is_empty() {
        list = list.child(
            hint(tokens, t(language, empty_key))
                .key(format!("settings-workspace-{}-empty", kind.key())),
        );
        return list;
    }
    for (index, id) in ids.iter().enumerate() {
        let name = name_for(id);
        let mut row_el = row()
            .key(format!("settings-workspace-{}-{id}", kind.key()))
            .role("listitem")
            .label(name.clone())
            .w(190.0)
            .h(28.0)
            .gap(4.0)
            .items_center()
            .px(4.0)
            .radius(3.0)
            .fill(tokens.surface)
            .child(
                txt(name.clone(), tokens.text, 12.0, 400.0)
                    .grow(1.0)
                    .truncate(),
            );
        let move_id = id.clone();
        row_el = row_el.child(small_action(
            tokens,
            format!("settings-workspace-{}-up-{id}", kind.key()),
            "↑".to_string(),
            t(language, "moveUp").to_string(),
            index > 0,
            move |s| {
                dispatch(
                    s,
                    Action::SettingsWorkspaceMove {
                        list: kind,
                        id: move_id.clone(),
                        up: true,
                    },
                )
            },
        ));
        let move_id = id.clone();
        row_el = row_el.child(small_action(
            tokens,
            format!("settings-workspace-{}-down-{id}", kind.key()),
            "↓".to_string(),
            t(language, "moveDown").to_string(),
            index + 1 < ids.len(),
            move |s| {
                dispatch(
                    s,
                    Action::SettingsWorkspaceMove {
                        list: kind,
                        id: move_id.clone(),
                        up: false,
                    },
                )
            },
        ));
        if special {
            let remove_id = id.clone();
            let remove_label = format_t(language, "removeWorkspace", &[("name", &name)]);
            row_el = row_el.child(small_action(
                tokens,
                format!("settings-workspace-{}-remove-{id}", kind.key()),
                "×".to_string(),
                remove_label,
                true,
                move |s| {
                    dispatch(
                        s,
                        Action::SettingsWorkspaceRemove {
                            list: kind,
                            id: remove_id.clone(),
                        },
                    )
                },
            ));
            // Offer the opposite special list for quick reassignment.
            let target = if kind == WorkspaceListKind::Priority {
                WorkspaceListKind::Deferred
            } else {
                WorkspaceListKind::Priority
            };
            let assign_id = id.clone();
            let assign_label = if target == WorkspaceListKind::Priority {
                t(language, "settingsWorkspacePrioritize")
            } else {
                t(language, "settingsWorkspaceDefer")
            };
            row_el = row_el.child(small_action(
                tokens,
                format!("settings-workspace-{}-to-{}-{id}", kind.key(), target.key()),
                if target == WorkspaceListKind::Priority {
                    "P".to_string()
                } else {
                    "D".to_string()
                },
                assign_label.to_string(),
                true,
                move |s| {
                    dispatch(
                        s,
                        Action::SettingsWorkspaceAssign {
                            list: target,
                            id: assign_id.clone(),
                        },
                    )
                },
            ));
        } else {
            let priority_id = id.clone();
            row_el = row_el.child(small_action(
                tokens,
                format!("settings-workspace-natural-prioritize-{id}"),
                "P".to_string(),
                t(language, "settingsWorkspacePrioritize").to_string(),
                true,
                move |s| {
                    dispatch(
                        s,
                        Action::SettingsWorkspaceAssign {
                            list: WorkspaceListKind::Priority,
                            id: priority_id.clone(),
                        },
                    )
                },
            ));
            let deferred_id = id.clone();
            row_el = row_el.child(small_action(
                tokens,
                format!("settings-workspace-natural-defer-{id}"),
                "D".to_string(),
                t(language, "settingsWorkspaceDefer").to_string(),
                true,
                move |s| {
                    dispatch(
                        s,
                        Action::SettingsWorkspaceAssign {
                            list: WorkspaceListKind::Deferred,
                            id: deferred_id.clone(),
                        },
                    )
                },
            ));
        }
        list = list.child(row_el);
    }
    list
}
