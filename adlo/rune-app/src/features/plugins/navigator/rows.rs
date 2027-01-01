use super::*;

pub(super) fn section_wrapper_key(category_id: &str) -> String {
    if category_id == DEFAULT_PLUGIN_CATEGORY {
        "plugins-group-default".to_string()
    } else {
        format!("plugins-group-{category_id}")
    }
}

pub(super) fn old_header_key(category_id: &str) -> String {
    if category_id == DEFAULT_PLUGIN_CATEGORY {
        "plugins-group-default-header".to_string()
    } else {
        format!("plugins-group-{category_id}-header")
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn category_header_row(
    state: &AppState,
    tokens: AdloTokens,
    category_id: &str,
    name: &str,
    count: Option<usize>,
    depth: usize,
    selected: bool,
    expanded: bool,
    top_level: bool,
) -> El {
    let language = state.language;
    let expand_label = t(
        language,
        if expanded {
            "plugins.category.collapse"
        } else {
            "plugins.category.expand"
        },
    );
    let menu_label = t(language, "plugins.category.menu");
    let toggle_id = category_id.to_string();
    let select_id = category_id.to_string();
    let menu_id = category_id.to_string();
    let context_id = category_id.to_string();
    let measure_id = format!("category:{category_id}");
    let menu_key = format!("plugins-category-menu-{category_id}");
    let toggle_key = format!("plugins-category-toggle-{category_id}");
    let title_key = if top_level {
        old_header_key(category_id)
    } else {
        format!("plugins-category-title-{category_id}")
    };
    let drag_payload = crate::features::plugins::PluginDragPayload::category(category_id);
    let mut row_element = row()
        .key(format!("plugins-category-{category_id}"))
        .role("button")
        .label(name.to_string())
        .help(name.to_string())
        .a11y_selected(selected)
        .focusable(true)
        .w_full()
        .h(28.0)
        .min_h(28.0)
        .pl(6.0 + depth as f32 * 12.0)
        .pr(6.0)
        .gap(4.0)
        .items_center()
        .fill(if selected {
            tokens.accent_soft
        } else {
            rune::Color::TRANSPARENT
        })
        .hover_fill(if selected {
            tokens.accent_soft
        } else {
            tokens.hover
        })
        .press_fill(tokens.pressed)
        .child(
            row()
                .key(toggle_key)
                .role("button")
                .label(expand_label.to_string())
                .help(expand_label.to_string())
                .focusable(true)
                .size(18.0, 18.0)
                .items_center()
                .justify_center()
                .radius(3.0)
                .hover_fill(tokens.hover)
                .child(
                    icon(
                        if expanded {
                            &icons::CHEVRON_DOWN
                        } else {
                            &icons::CHEVRON_RIGHT
                        },
                        11.0,
                    )
                    .color(tokens.text_muted),
                )
                .on_press(move |s: &mut AppState| {
                    dispatch(s, Action::PluginCategoryToggleExpanded(toggle_id.clone()));
                }),
        )
        .child(
            row()
                .key(title_key)
                .grow(1.0)
                .min_w(0.0)
                .child(txt(name.to_string(), tokens.text_secondary, 11.0, 600.0).truncate()),
        );
    if let Some(count) = count {
        row_element = row_element.child(
            txt(count.to_string(), tokens.text_muted, 10.0, 400.0)
                .key(format!("plugins-category-count-{category_id}")),
        );
    }
    row_element = row_element.child(icon_button(
        tokens,
        menu_key,
        &icons::MORE_VERTICAL,
        menu_label.to_string(),
        false,
        true,
        20.0,
        move |s, _tx| {
            dispatch(s, Action::PluginOpenCategoryMenu(menu_id.clone()));
        },
    ));
    row_element
        .on_press(move |s: &mut AppState| {
            dispatch(s, Action::PluginCategorySelect(Some(select_id.clone())));
        })
        .on_secondary_press(move |s: &mut AppState, _press, _tx| {
            dispatch(s, Action::PluginOpenCategoryMenu(context_id.clone()));
        })
        .on_layout(move |s: &mut AppState, rect: [f32; 4]| {
            dispatch(
                s,
                Action::PluginRowMeasured {
                    node_key: measure_id.clone(),
                    rect,
                },
            );
        })
        .on_drag(
            move |s: &mut AppState, drag: &mut Drag, _tx: &mut rune::Tx| match drag.phase {
                Phase::Down => {
                    let [x, y] = drag.window_point();
                    dispatch(
                        s,
                        Action::PluginDragStart {
                            payload: drag_payload.clone(),
                            x,
                            y,
                        },
                    );
                }
                Phase::Move => {
                    let [x, y] = drag.window_point();
                    dispatch(s, Action::PluginDragMove { x, y });
                }
                Phase::Up => {
                    let [x, y] = drag.window_point();
                    dispatch(
                        s,
                        Action::PluginDragEnd {
                            x,
                            y,
                            cancelled: drag.cancelled(),
                        },
                    );
                }
            },
        )
}

pub(super) fn empty_category_row(
    language: Language,
    tokens: AdloTokens,
    category_id: &str,
    depth: usize,
) -> El {
    let label = t(language, "plugins.emptyCategory").to_string();
    let category = category_id.to_string();
    row()
        .key(format!("plugins-empty-category-{category_id}"))
        .role("button")
        .label(label.clone())
        .help(label.clone())
        .focusable(true)
        .w_full()
        .h(28.0)
        .min_h(28.0)
        .pl(26.0 + depth as f32 * 12.0)
        .pr(8.0)
        .gap(6.0)
        .items_center()
        .hover_fill(tokens.hover)
        .child(txt(label, tokens.text_muted, 11.0, 400.0).truncate())
        .on_press(move |s: &mut AppState, tx: &mut rune::Tx| {
            dispatch(s, Action::PluginCategorySelect(Some(category.clone())));
            open_import_dialog(s, tx, Some(category.clone()));
        })
}

pub(super) fn status_color(tokens: AdloTokens, status: PluginStatus) -> rune::Color {
    match status {
        PluginStatus::Enabled => tokens.success,
        PluginStatus::Stopped => tokens.warning,
        PluginStatus::Disabled => tokens.text_muted,
    }
}

pub(super) fn plugin_row(
    state: &AppState,
    tokens: AdloTokens,
    plugin: &PluginSummary,
    depth: usize,
    show_path: bool,
) -> El {
    let language = state.language;
    let selected = state.plugins.selected.as_deref() == Some(plugin.id.as_str());
    let status_label = t(
        language,
        crate::features::plugins::status_label_key(plugin.status),
    );
    let consent_label = t(
        language,
        if plugin.consented {
            "plugins.consent.granted"
        } else {
            "plugins.consent.pending"
        },
    );
    let path = plugin_category_path(
        &state.plugins.categories,
        &state.plugins.category_by_plugin,
        &plugin.id,
        t(language, "plugins.category.default"),
    );
    let a11y = format!(
        "{} · v{} · {} · {}",
        plugin.name, plugin.version, status_label, consent_label
    );
    let help = format!("{} · v{} · {}", plugin.id, plugin.version, status_label);
    let select_id = plugin.id.clone();
    let menu_id = plugin.id.clone();
    let context_id = plugin.id.clone();
    let menu_key = format!("plugin-row-menu-{}", plugin.id);
    let measure_key = format!("plugin:{}", plugin.id);
    let drag_payload = crate::features::plugins::PluginDragPayload::plugin(plugin.id.clone());
    let mut element = row()
        .key(format!("plugin-row-{}", plugin.id))
        .role("button")
        .label(a11y)
        .help(help)
        .a11y_selected(selected)
        .focusable(true)
        .w_full()
        .h(34.0)
        .min_h(34.0)
        .pl(8.0 + depth as f32 * 12.0)
        .pr(6.0)
        .gap(6.0)
        .items_center()
        .fill(if selected {
            tokens.accent_soft
        } else {
            rune::Color::TRANSPARENT
        })
        .hover_fill(if selected {
            tokens.accent_soft
        } else {
            tokens.hover
        })
        .press_fill(tokens.pressed);
    if let Some(pixels) = state.plugins.icons.get(&plugin.id) {
        element = element.child(
            el().size(18.0, 18.0)
                .radius(3.0)
                .pixels_fit(pixels, rune::SurfaceFit::Fit),
        );
    } else {
        element = element.child(icon(&icons::PLUG, 14.0).color(if selected {
            tokens.accent
        } else {
            tokens.text_secondary
        }));
    }
    let mut text_col = col().grow(1.0).min_w(0.0).gap(0.0).child(
        txt(
            plugin.name.clone(),
            if selected {
                tokens.text
            } else {
                tokens.text_secondary
            },
            12.0,
            if selected { 600.0 } else { 400.0 },
        )
        .truncate(),
    );
    if show_path {
        text_col = text_col.child(txt(path, tokens.text_muted, 10.0, 400.0).truncate());
    } else {
        text_col = text_col.child(
            txt(
                format!("v{}", plugin.version),
                tokens.text_muted,
                10.0,
                400.0,
            )
            .truncate(),
        );
    }
    element = element
        .child(text_col)
        .child(
            txt(
                if plugin.consented { "✓" } else { "!" },
                if plugin.consented {
                    tokens.success
                } else {
                    tokens.warning
                },
                11.0,
                600.0,
            )
            .key(format!("plugin-consent-{}", plugin.id))
            .help(consent_label.to_string()),
        )
        .child(
            el().key(format!("plugin-status-dot-{}", plugin.id))
                .role("img")
                .label(status_label.to_string())
                .size(6.0, 6.0)
                .radius(3.0)
                .fill(status_color(tokens, plugin.status)),
        )
        .child(
            row()
                .key(menu_key)
                .role("button")
                .label(t(language, "plugins.moreActions").to_string())
                .help(t(language, "plugins.moreActions").to_string())
                .focusable(true)
                .size(20.0, 20.0)
                .items_center()
                .justify_center()
                .radius(3.0)
                .hover_fill(tokens.hover)
                .press_fill(tokens.pressed)
                .child(icon(&icons::MORE_VERTICAL, 12.0).color(tokens.text_muted))
                .on_press(move |s: &mut AppState, _tx: &mut rune::Tx| {
                    dispatch(s, Action::PluginOpenPluginMenu(menu_id.clone()));
                }),
        )
        .on_press(move |s: &mut AppState| {
            dispatch(s, Action::PluginSelect(select_id.clone()));
        })
        .on_secondary_press(move |s: &mut AppState, _press, _tx| {
            dispatch(s, Action::PluginOpenPluginMenu(context_id.clone()));
        })
        .on_layout(move |s: &mut AppState, rect: [f32; 4]| {
            dispatch(
                s,
                Action::PluginRowMeasured {
                    node_key: measure_key.clone(),
                    rect,
                },
            );
        });
    element.on_drag(
        move |s: &mut AppState, drag: &mut Drag, _tx: &mut rune::Tx| match drag.phase {
            Phase::Down => {
                let [x, y] = drag.window_point();
                dispatch(
                    s,
                    Action::PluginDragStart {
                        payload: drag_payload.clone(),
                        x,
                        y,
                    },
                );
            }
            Phase::Move => {
                let [x, y] = drag.window_point();
                dispatch(s, Action::PluginDragMove { x, y });
            }
            Phase::Up => {
                let [x, y] = drag.window_point();
                dispatch(
                    s,
                    Action::PluginDragEnd {
                        x,
                        y,
                        cancelled: drag.cancelled(),
                    },
                );
            }
        },
    )
}

pub(super) fn tombstone_row(
    state: &AppState,
    tokens: AdloTokens,
    entry: &PluginBuiltin,
    depth: usize,
) -> El {
    let language = state.language;
    let selected = state.plugins.selected.as_deref() == Some(entry.id.as_str());
    let id = entry.id.clone();
    let restore_id = entry.id.clone();
    let measure_key = format!("plugin:{}", entry.id);
    row()
        .key(format!("plugin-tombstone-{}", entry.id))
        .role("button")
        .label(entry.name.clone())
        .help(format!(
            "{} · {}",
            entry.id,
            t(language, "plugins.status.uninstalled")
        ))
        .a11y_selected(selected)
        .focusable(true)
        .w_full()
        .h(34.0)
        .min_h(34.0)
        .pl(8.0 + depth as f32 * 12.0)
        .pr(6.0)
        .gap(6.0)
        .items_center()
        .fill(if selected {
            tokens.accent_soft
        } else {
            rune::Color::TRANSPARENT
        })
        .hover_fill(tokens.hover)
        .press_fill(tokens.pressed)
        .child(icon(&icons::TRASH, 13.0).color(tokens.text_muted))
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(1.0)
                .child(
                    txt(
                        entry.name.clone(),
                        if selected {
                            tokens.text
                        } else {
                            tokens.text_muted
                        },
                        11.0,
                        400.0,
                    )
                    .truncate(),
                )
                .child(
                    txt(
                        t(language, "plugins.status.uninstalled"),
                        tokens.text_muted,
                        10.0,
                        400.0,
                    )
                    .truncate(),
                ),
        )
        .child(
            txt("!", tokens.text_muted, 11.0, 600.0)
                .key(format!("plugin-status-dot-{}", entry.id))
                .help(t(language, "plugins.status.uninstalled").to_string()),
        )
        .child(
            row()
                .key(format!("plugin-tombstone-restore-{}", entry.id))
                .role("button")
                .label(t(language, "plugins.restore").to_string())
                .help(t(language, "plugins.restore").to_string())
                .focusable(true)
                .h(22.0)
                .min_h(22.0)
                .px(6.0)
                .items_center()
                .justify_center()
                .radius(3.0)
                .fill(tokens.surface)
                .border(1.0, tokens.border)
                .hover_fill(tokens.hover)
                .child(txt(
                    t(language, "plugins.action.restoreShort"),
                    tokens.text_secondary,
                    10.0,
                    500.0,
                ))
                .on_press(move |s: &mut AppState, _tx: &mut rune::Tx| {
                    dispatch(s, Action::PluginRestoreRequested(restore_id.clone()));
                }),
        )
        .on_press(move |s: &mut AppState| {
            dispatch(s, Action::PluginSelect(id.clone()));
        })
        .on_layout(move |s: &mut AppState, rect: [f32; 4]| {
            dispatch(
                s,
                Action::PluginRowMeasured {
                    node_key: measure_key.clone(),
                    rect,
                },
            );
        })
}
