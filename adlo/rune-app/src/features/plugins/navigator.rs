//! R7b plugin navigator: toolbar, tree/list/search modes, category menus,
//! naming/delete/restore overlays and pointer drag/drop presentation.

use adlo_protocol::{Language, PluginBuiltin, PluginStatus, PluginSummary};
use rune::{
    Drag, El, FileDialogOptions, Phase, ScrollSpec, TextStyle, col, el, icon, row, text_input,
};

use crate::app::state::AppState;
use crate::app::update::{Action, dispatch};
use crate::design::theme::AdloTokens;
use crate::features::plugins::model::{
    CategoryDialogMode, DEFAULT_PLUGIN_CATEGORY, PluginNavigationInput, PluginNavigatorMode,
    PluginNodeType, PluginStatusFilter, PluginTreeNode, build_plugin_list_groups,
    build_plugin_sections, filter_plugin_search_results, plugin_category_cascade_ids,
    plugin_category_path, plugin_status_counts, restorable_removed_builtins,
};
use crate::i18n::t;
use crate::icons;
use crate::kit::widgets::{button_sm, hint, txt};

pub(super) fn open_import_dialog(state: &mut AppState, tx: &mut rune::Tx, target: Option<String>) {
    state.plugins.import_target = target.filter(|id| id != DEFAULT_PLUGIN_CATEGORY);
    let title = t(state.language, "plugins.importTitle").to_string();
    tx.open_folder(
        FileDialogOptions {
            title,
            ..Default::default()
        },
        |state: &mut AppState, result: rune::FileDialogResult, _tx: &mut rune::Tx| match result {
            Ok(Some(path)) => dispatch(
                state,
                Action::PluginImport(path.to_string_lossy().into_owned()),
            ),
            Ok(None) => {
                state.plugins.import_target = None;
            }
            Err(error) => dispatch(state, Action::PluginImportFailed(error.to_string())),
        },
    );
}

fn selected_import_target(state: &AppState) -> Option<String> {
    state
        .plugins
        .selected_category
        .clone()
        .filter(|id| id != DEFAULT_PLUGIN_CATEGORY)
}

fn toolbar_button(
    tokens: AdloTokens,
    key: &str,
    glyph: &'static rune::Icon,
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
        .size(28.0, 28.0)
        .items_center()
        .justify_center()
        .radius(4.0)
        .fill(if active {
            tokens.accent_soft
        } else {
            rune::Color::TRANSPARENT
        })
        .hover_fill(tokens.hover)
        .press_fill(tokens.pressed)
        .child(icon(glyph, 14.0).color(if !enabled {
            tokens.text_muted
        } else if active {
            tokens.accent
        } else {
            tokens.text_secondary
        }));
    if enabled {
        button.on_press(handler)
    } else {
        button
    }
}

fn mode_button(
    tokens: AdloTokens,
    key: &str,
    glyph: &'static rune::Icon,
    label: &str,
    active: bool,
    mode: PluginNavigatorMode,
) -> El {
    row()
        .key(key)
        .role("button")
        .label(label.to_string())
        .help(label.to_string())
        .a11y_selected(active)
        .focusable(true)
        .size(26.0, 26.0)
        .items_center()
        .justify_center()
        .radius(4.0)
        .fill(if active {
            tokens.accent_soft
        } else {
            rune::Color::TRANSPARENT
        })
        .hover_fill(tokens.hover)
        .press_fill(tokens.pressed)
        .child(icon(glyph, 14.0).color(if active {
            tokens.accent
        } else {
            tokens.text_secondary
        }))
        .on_press(move |s: &mut AppState| {
            dispatch(s, Action::PluginNavigatorModeSelected(mode));
        })
}

#[allow(clippy::too_many_arguments)]
fn icon_button(
    tokens: AdloTokens,
    key: String,
    glyph: &'static rune::Icon,
    label: String,
    active: bool,
    enabled: bool,
    size: f32,
    handler: impl Fn(&mut AppState, &mut rune::Tx) + 'static,
) -> El {
    let button = row()
        .key(key)
        .role("button")
        .label(label.clone())
        .help(label)
        .a11y_selected(active)
        .focusable(enabled)
        .disabled(!enabled)
        .size(size, size)
        .items_center()
        .justify_center()
        .radius(4.0)
        .fill(if active {
            tokens.accent_soft
        } else {
            rune::Color::TRANSPARENT
        })
        .hover_fill(tokens.hover)
        .press_fill(tokens.pressed)
        .child(icon(glyph, 13.0).color(if !enabled {
            tokens.text_muted
        } else if active {
            tokens.accent
        } else {
            tokens.text_secondary
        }));
    if enabled {
        button.on_press(handler)
    } else {
        button
    }
}

pub(super) fn toolbar(state: &AppState, tokens: AdloTokens) -> El {
    let language = state.language;
    let online = state.base_url.is_some();
    let navigator_label = t(language, "plugins.navigatorToggle");
    let import_label = t(language, "plugins.import");
    let refresh_label = t(language, "plugins.refresh");
    row()
        .key("plugins-toolbar")
        .role("toolbar")
        .label(t(language, "tool.plugins").to_string())
        .w_full()
        .h(40.0)
        .min_h(40.0)
        .padding(8.0)
        .gap(4.0)
        .items_center()
        .border_sides([0.0, 0.0, 1.0, 0.0], tokens.border_subtle)
        .child(toolbar_button(
            tokens,
            "plugins-nav-toggle",
            &icons::PANEL_LEFT,
            navigator_label,
            !state.plugins.navigator_collapsed,
            true,
            |s, _tx| dispatch(s, Action::PluginNavigatorToggle),
        ))
        .child(
            row()
                .gap(6.0)
                .items_center()
                .child(icon(&icons::PLUG, 15.0).color(tokens.text_secondary))
                .child(txt(t(language, "tool.plugins"), tokens.text, 12.0, 600.0)),
        )
        .child(el().grow(1.0))
        .child(toolbar_button(
            tokens,
            "plugin-import",
            &icons::PLUS,
            import_label,
            false,
            online && !state.plugins.import_pending,
            |s, tx| {
                let target = selected_import_target(s);
                open_import_dialog(s, tx, target);
            },
        ))
        .child(toolbar_button(
            tokens,
            "plugin-refresh",
            &icons::REFRESH,
            refresh_label,
            false,
            online,
            |s, _tx| dispatch(s, Action::PluginRefresh),
        ))
}

fn navigator_header(state: &AppState, tokens: AdloTokens) -> El {
    let language = state.language;
    let mut header = row()
        .key("plugins-navigator-header")
        .w_full()
        .h(30.0)
        .min_h(30.0)
        .px(8.0)
        .gap(4.0)
        .items_center();
    if state.plugins.navigator_mode == PluginNavigatorMode::Tree {
        let mut category_ids = vec![DEFAULT_PLUGIN_CATEGORY.to_string()];
        category_ids.extend(
            state
                .plugins
                .categories
                .iter()
                .map(|category| category.id.clone()),
        );
        let all_expanded = category_ids
            .iter()
            .all(|category_id| state.plugins.is_expanded(category_id));
        let label = t(
            language,
            if all_expanded {
                "plugins.collapseAll"
            } else {
                "plugins.expandAll"
            },
        );
        header = header.child(icon_button(
            tokens,
            "plugins-expand-all".to_string(),
            if all_expanded {
                &icons::FOLD_VERTICAL
            } else {
                &icons::UNFOLD_VERTICAL
            },
            label.to_string(),
            false,
            true,
            22.0,
            |s, _tx| dispatch(s, Action::PluginToggleExpandAll),
        ));
    }
    header
        .child(
            txt(
                t(language, "plugins.navigatorTitle"),
                tokens.text,
                12.0,
                600.0,
            )
            .grow(1.0)
            .min_w(0.0)
            .truncate(),
        )
        .child(
            txt(
                state.plugins.plugins.len().to_string(),
                tokens.text_muted,
                11.0,
                400.0,
            )
            .key("plugins-count"),
        )
}

fn navigator_modes(state: &AppState, tokens: AdloTokens) -> El {
    let language = state.language;
    let mode = state.plugins.navigator_mode;
    let mut modes = row()
        .key("plugins-navigator-modes")
        .w_full()
        .h(32.0)
        .min_h(32.0)
        .px(6.0)
        .gap(2.0)
        .items_center()
        .border_sides([0.0, 0.0, 1.0, 0.0], tokens.border_subtle);
    for (candidate, glyph) in [
        (PluginNavigatorMode::Tree, &icons::FOLDER),
        (PluginNavigatorMode::List, &icons::LIST),
        (PluginNavigatorMode::Search, &icons::SEARCH),
    ] {
        modes = modes.child(mode_button(
            tokens,
            &format!("plugins-mode-{}", candidate.as_str()),
            glyph,
            t(language, candidate.label_key()),
            mode == candidate,
            candidate,
        ));
    }
    modes = modes.child(el().grow(1.0));
    if matches!(mode, PluginNavigatorMode::Tree | PluginNavigatorMode::List) {
        let new_label = t(language, "plugins.category.new");
        let parent = if mode == PluginNavigatorMode::Tree {
            None
        } else {
            Some(None)
        };
        modes = modes.child(
            row()
                .key("plugins-new-category")
                .role("button")
                .label(new_label.to_string())
                .help(new_label.to_string())
                .focusable(true)
                .size(24.0, 24.0)
                .items_center()
                .justify_center()
                .radius(4.0)
                .hover_fill(tokens.hover)
                .press_fill(tokens.pressed)
                .child(icon(&icons::FOLDER_PLUS, 13.0).color(tokens.text_secondary))
                .on_press(move |s: &mut AppState| {
                    dispatch(
                        s,
                        Action::PluginCategoryDialogOpen(
                            crate::features::plugins::CategoryDialogState {
                                mode: CategoryDialogMode::Create {
                                    parent: parent.clone(),
                                },
                            },
                        ),
                    );
                }),
        );
    }
    modes
}

pub(super) fn navigator(state: &AppState, tokens: AdloTokens) -> El {
    let width = state.plugins.navigator_width;
    let mut content = col()
        .key("plugins-navigator")
        .w_full()
        .grow(1.0)
        .min_w(0.0)
        .h_full()
        .min_h(0.0)
        .gap(0.0)
        .child(navigator_header(state, tokens))
        .child(navigator_modes(state, tokens));
    content = match state.plugins.navigator_mode {
        PluginNavigatorMode::Tree => content.child(tree_mode(state, tokens)),
        PluginNavigatorMode::List => content.child(list_mode(state, tokens)),
        PluginNavigatorMode::Search => content.child(search_mode(state, tokens)),
    };
    row()
        .key("plugins-navigator-wrap")
        .w(width)
        .h_full()
        .min_h(0.0)
        .gap(0.0)
        .border_sides([0.0, 0.0, 1.0, 0.0], tokens.border_subtle)
        .child(content)
        .child(
            el().key("plugins-navigator-resize")
                .role("separator")
                .label(t(state.language, "plugins.resizeNavigator").to_string())
                .w(3.0)
                .h_full()
                .fill(rune::Color::TRANSPARENT)
                .hover_fill(tokens.accent.alpha(0.25))
                .on_drag(|s: &mut AppState, drag: &mut Drag, _tx: &mut rune::Tx| {
                    match drag.phase {
                        Phase::Down => {
                            drag.data = s.plugins.navigator_width;
                        }
                        Phase::Move => {
                            dispatch(s, Action::PluginSetNavigatorWidth(drag.data + drag.dx));
                        }
                        Phase::Up => {
                            dispatch(s, Action::PersistShell);
                        }
                    }
                }),
        )
}

fn section_wrapper_key(category_id: &str) -> String {
    if category_id == DEFAULT_PLUGIN_CATEGORY {
        "plugins-group-default".to_string()
    } else {
        format!("plugins-group-{category_id}")
    }
}

fn old_header_key(category_id: &str) -> String {
    if category_id == DEFAULT_PLUGIN_CATEGORY {
        "plugins-group-default-header".to_string()
    } else {
        format!("plugins-group-{category_id}-header")
    }
}

#[allow(clippy::too_many_arguments)]
fn category_header_row(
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

fn empty_category_row(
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

fn status_color(tokens: AdloTokens, status: PluginStatus) -> rune::Color {
    match status {
        PluginStatus::Enabled => tokens.success,
        PluginStatus::Stopped => tokens.warning,
        PluginStatus::Disabled => tokens.text_muted,
    }
}

fn plugin_row(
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

fn tombstone_row(state: &AppState, tokens: AdloTokens, entry: &PluginBuiltin, depth: usize) -> El {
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

fn tree_nodes(
    state: &AppState,
    tokens: AdloTokens,
    nodes: &[PluginTreeNode],
    depth: usize,
) -> Vec<El> {
    let mut out = Vec::new();
    for node in nodes {
        match node.node_type {
            PluginNodeType::Category => {
                let Some(category_id) = node.category_id.as_deref() else {
                    continue;
                };
                let expanded = state.plugins.is_expanded(category_id);
                let selected = state
                    .plugins
                    .selected_category
                    .as_deref()
                    .is_some_and(|id| id == category_id);
                out.push(category_header_row(
                    state,
                    tokens,
                    category_id,
                    &node.name,
                    node.plugin_count,
                    depth,
                    selected,
                    expanded,
                    false,
                ));
                if expanded {
                    if node.children.is_empty() {
                        out.push(empty_category_row(
                            state.language,
                            tokens,
                            category_id,
                            depth + 1,
                        ));
                    } else {
                        out.extend(tree_nodes(state, tokens, &node.children, depth + 1));
                    }
                }
            }
            PluginNodeType::Plugin => {
                let Some(plugin_id) = node.plugin_id.as_deref() else {
                    continue;
                };
                if node.removed {
                    if let Some(entry) = state
                        .plugins
                        .builtins
                        .iter()
                        .find(|entry| entry.id == plugin_id)
                    {
                        out.push(tombstone_row(state, tokens, entry, depth));
                    }
                } else if let Some(plugin) = state.plugins.plugin(plugin_id) {
                    out.push(plugin_row(state, tokens, plugin, depth, false));
                }
            }
        }
    }
    out
}

fn tree_mode(state: &AppState, tokens: AdloTokens) -> El {
    let language = state.language;
    let default_name = t(language, "plugins.category.default").to_string();
    let removed = restorable_removed_builtins(&state.plugins.builtins, &state.plugins.plugins);
    let input = PluginNavigationInput {
        categories: &state.plugins.categories,
        plugins: &state.plugins.plugins,
        category_by_plugin: &state.plugins.category_by_plugin,
        category_order: &state.plugins.category_order,
        default_category_name: &default_name,
        removed_builtins: &removed,
    };
    let sections = build_plugin_sections(&input);
    let mut content = col()
        .key("plugins-tree")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(0.0)
        .on_background_press(|s: &mut AppState| {
            dispatch(s, Action::PluginCategorySelect(None));
        })
        .on_layout(|s: &mut AppState, rect: [f32; 4]| {
            dispatch(s, Action::PluginTreeMeasured { rect });
        });
    for section in &sections {
        let mut wrapper = col()
            .key(section_wrapper_key(&section.id))
            .w_full()
            .gap(0.0);
        let selected = state
            .plugins
            .selected_category
            .as_deref()
            .is_some_and(|id| id == section.id);
        let expanded = state.plugins.is_expanded(&section.id);
        wrapper = wrapper.child(category_header_row(
            state,
            tokens,
            &section.id,
            &section.name,
            Some(section.plugin_count),
            0,
            selected,
            expanded,
            true,
        ));
        if expanded {
            if section.nodes.is_empty() {
                wrapper = wrapper.child(empty_category_row(language, tokens, &section.id, 1));
            } else {
                for child in tree_nodes(state, tokens, &section.nodes, 1) {
                    wrapper = wrapper.child(child);
                }
            }
        }
        content = content.child(wrapper);
    }
    if let Some(drag) = &state.plugins.drag
        && let Some(indicator) = drag.indicator
    {
        let (left, top) = match state.plugins.tree_rect {
            Some(tree) => (indicator.left - tree.left, indicator.top - tree.top),
            None => (indicator.left, indicator.top),
        };
        let color = match indicator.kind {
            crate::features::plugins::PluginDndIndicatorKind::Invalid => tokens.danger,
            _ => tokens.accent,
        };
        let label_key = match indicator.kind {
            crate::features::plugins::PluginDndIndicatorKind::Insert => "plugins.drop.insert",
            crate::features::plugins::PluginDndIndicatorKind::Into => "plugins.drop.into",
            crate::features::plugins::PluginDndIndicatorKind::Invalid => "plugins.drop.invalid",
        };
        let height = indicator.height.max(2.0);
        let mut marker = el()
            .key("plugins-drop-indicator")
            .role("status")
            .label(t(language, label_key).to_string())
            .absolute(left.max(0.0), top.max(0.0))
            .w(indicator.width.max(2.0))
            .h(height);
        if indicator.kind == crate::features::plugins::PluginDndIndicatorKind::Into {
            marker = marker.fill(color.alpha(0.12)).border(1.0, color);
        } else {
            marker = marker.fill(color);
        }
        content = content.child(marker);
    }
    col()
        .key("plugins-list")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(0.0)
        .scroll(ScrollSpec::default())
        .child(content)
}

fn list_mode(state: &AppState, tokens: AdloTokens) -> El {
    let language = state.language;
    let default_name = t(language, "plugins.category.default").to_string();
    let removed = restorable_removed_builtins(&state.plugins.builtins, &state.plugins.plugins);
    let input = PluginNavigationInput {
        categories: &state.plugins.categories,
        plugins: &state.plugins.plugins,
        category_by_plugin: &state.plugins.category_by_plugin,
        category_order: &state.plugins.category_order,
        default_category_name: &default_name,
        removed_builtins: &removed,
    };
    let groups = build_plugin_list_groups(&input, false);
    let mut scroll = col()
        .key("plugins-list-mode")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(0.0)
        .scroll(ScrollSpec::default());
    if groups.is_empty() {
        scroll = scroll.child(
            hint(tokens, t(language, "plugins.emptyHint"))
                .key("plugins-list-empty")
                .w_full()
                .padding(10.0),
        );
    }
    for group in groups {
        scroll = scroll.child(
            row()
                .key(format!("plugins-list-group-{}", group.category_id))
                .w_full()
                .h(24.0)
                .min_h(24.0)
                .px(8.0)
                .gap(6.0)
                .items_center()
                .child(
                    txt(group.path, tokens.text_secondary, 10.0, 600.0)
                        .grow(1.0)
                        .min_w(0.0)
                        .truncate(),
                )
                .child(txt(
                    (group.plugins.len() + group.removed_builtins.len()).to_string(),
                    tokens.text_muted,
                    10.0,
                    400.0,
                )),
        );
        for plugin in &group.plugins {
            scroll = scroll.child(plugin_row(state, tokens, plugin, 0, true));
        }
        for entry in &group.removed_builtins {
            scroll = scroll.child(tombstone_row(state, tokens, entry, 0));
        }
    }
    scroll
}

fn search_mode(state: &AppState, tokens: AdloTokens) -> El {
    let language = state.language;
    let counts = plugin_status_counts(&state.plugins.plugins);
    let mut chip_row = row()
        .key("plugins-status-filters")
        .role("group")
        .label(t(language, "plugins.search.filters").to_string())
        .gap(4.0)
        .items_center();
    for filter in PluginStatusFilter::ALL {
        let active = state.plugins.status_filter.contains(&filter);
        let count = counts.get(filter);
        chip_row = chip_row.child(status_filter_chip_lang(
            tokens, language, filter, active, count,
        ));
    }
    let filter_row = row()
        .w_full()
        .px(8.0)
        .pt(6.0)
        .pb(4.0)
        .items_center()
        .child(chip_row);
    let input = text_input(&state.plugins.search_input, TextStyle::new(12.0, 400.0))
        .key("plugins-search-input")
        .label(t(language, "plugins.mode.search").to_string())
        .grow(1.0)
        .min_w(0.0)
        .h(26.0)
        .min_h(26.0)
        .px(8.0)
        .radius(4.0)
        .fill(tokens.surface)
        .border(1.0, tokens.border)
        .color(tokens.text)
        .placeholder(t(language, "plugins.search.placeholder"), tokens.text_muted)
        .on_edit(|s: &mut AppState| &mut s.plugins.search_input)
        .on_input_change(|s: &mut AppState, _tx: &mut rune::Tx| {
            dispatch(s, Action::PluginSearchQueryChanged);
        })
        .on_input_key(
            |s: &mut AppState, event: &rune::KeyEvent, _tx: &mut rune::Tx| {
                if event.key == rune::Key::Escape {
                    s.plugins.search_input = rune::TextEdit::default();
                    true
                } else {
                    false
                }
            },
        );
    let search_bar = row()
        .key("plugins-search-bar")
        .w_full()
        .px(8.0)
        .pb(6.0)
        .gap(6.0)
        .items_center()
        .child(icon(&icons::SEARCH, 12.0).color(tokens.text_muted))
        .child(input);
    let mut results = col()
        .key("plugins-search")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(0.0)
        .scroll(ScrollSpec::default());
    let query = state.plugins.search_input.text.trim();
    if query.is_empty() {
        results = results.child(hints_row(
            tokens,
            "plugins-search-hint",
            t(language, "plugins.search.hint"),
        ));
    } else {
        let found = filter_plugin_search_results(
            &state.plugins.plugins,
            query,
            &state.plugins.status_filter,
        );
        if found.is_empty() {
            results = results.child(hints_row(
                tokens,
                "plugins-search-empty",
                t(language, "plugins.search.noResults"),
            ));
        } else {
            for plugin in found {
                results = results.child(plugin_row(state, tokens, plugin, 0, true));
            }
        }
    }
    col()
        .key("plugins-search-mode")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(0.0)
        .child(filter_row)
        .child(search_bar)
        .child(results)
}

fn hints_row(tokens: AdloTokens, key: &str, message: &str) -> El {
    row()
        .key(key)
        .w_full()
        .padding(12.0)
        .child(txt(message.to_string(), tokens.text_muted, 11.0, 400.0).wrap())
}

fn status_filter_chip_lang(
    tokens: AdloTokens,
    language: Language,
    filter: PluginStatusFilter,
    active: bool,
    count: usize,
) -> El {
    let label = t(language, filter.label_key());
    row()
        .key(format!("plugins-status-filter-{}", filter.as_str()))
        .role("button")
        .label(format!("{label} {count}"))
        .a11y_selected(active)
        .focusable(true)
        .h(24.0)
        .min_h(24.0)
        .px(7.0)
        .gap(4.0)
        .items_center()
        .radius(4.0)
        .fill(if active {
            tokens.accent_soft
        } else {
            tokens.surface
        })
        .border(1.0, if active { tokens.accent } else { tokens.border })
        .hover_fill(tokens.hover)
        .child(txt(
            label,
            if active {
                tokens.accent
            } else {
                tokens.text_secondary
            },
            10.0,
            500.0,
        ))
        .child(txt(count.to_string(), tokens.text_muted, 10.0, 600.0))
        .on_press(move |s: &mut AppState| {
            dispatch(s, Action::PluginStatusFilterToggle(filter));
        })
}

type MenuHandler = Box<dyn Fn(&mut AppState, &mut rune::Tx) + 'static>;

fn menu_item(
    tokens: AdloTokens,
    key: String,
    label: String,
    glyph: Option<&'static rune::Icon>,
    enabled: bool,
    danger: bool,
    on_press: Option<MenuHandler>,
) -> El {
    let mut item = row()
        .key(key)
        .role("menuitem")
        .label(label.clone())
        .aria_disabled(!enabled)
        .h(30.0)
        .min_h(30.0)
        .px(8.0)
        .gap(8.0)
        .items_center()
        .radius(4.0)
        .fill(rune::Color::TRANSPARENT)
        .hover_fill(tokens.hover)
        .press_fill(tokens.pressed)
        .layer_opacity(if enabled { 1.0 } else { 0.42 });
    if let Some(glyph) = glyph {
        item = item.child(icon(glyph, 13.0).color(if danger {
            tokens.danger
        } else if enabled {
            tokens.text_secondary
        } else {
            tokens.text_muted
        }));
    }
    item = item.child(
        txt(
            label,
            if danger && enabled {
                tokens.danger
            } else if enabled {
                tokens.text
            } else {
                tokens.text_muted
            },
            12.0,
            400.0,
        )
        .grow(1.0)
        .min_w(0.0)
        .truncate(),
    );
    if enabled && let Some(handler) = on_press {
        item = item
            .focusable(true)
            .on_press(move |s: &mut AppState, tx: &mut rune::Tx| handler(s, tx));
    } else {
        item = item
            .focusable(false)
            .aria_disabled_pressable(true)
            .on_press(|_s: &mut AppState| {});
    }
    item
}

fn menu_separator(tokens: AdloTokens) -> El {
    row()
        .w_full()
        .h(1.0)
        .my(4.0)
        .mx(4.0)
        .fill(tokens.border_subtle)
}

fn scrim(key: &str, tokens: AdloTokens, handler: impl Fn(&mut AppState) + 'static) -> El {
    let _ = tokens;
    el().key(key)
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .on_press(handler)
}

fn category_menu_overlay(state: &AppState, tokens: AdloTokens) -> Vec<El> {
    let language = state.language;
    let Some(category_id) = state.plugins.category_menu.as_ref() else {
        return Vec::new();
    };
    let is_default = category_id == DEFAULT_PLUGIN_CATEGORY;
    let category_id_for_new = category_id.clone();
    let category_id_for_add = category_id.clone();
    let category_id_for_rename = category_id.clone();
    let category_id_for_delete = category_id.clone();
    let menu = col()
        .key("plugins-category-menu")
        .role("menu")
        .label(t(language, "plugins.category.menu").to_string())
        .anchored(
            format!("plugins-category-{category_id}"),
            rune::Side::Bottom,
            rune::Align::Start,
            2.0,
        )
        .w(196.0)
        .padding(4.0)
        .gap(0.0)
        .radius(6.0)
        .fill(tokens.card)
        .border(1.0, tokens.border)
        .shadow(10.0, 15.0, rune::Color::BLACK.alpha(0.35))
        .child(menu_item(
            tokens,
            "plugins-category-new".to_string(),
            t(language, "plugins.category.newSubcategory").to_string(),
            Some(&icons::FOLDER_PLUS),
            true,
            false,
            Some(Box::new(move |s: &mut AppState, _tx: &mut rune::Tx| {
                dispatch(
                    s,
                    Action::PluginCategoryDialogOpen(
                        crate::features::plugins::CategoryDialogState {
                            mode: CategoryDialogMode::Create {
                                parent: Some(Some(category_id_for_new.clone())),
                            },
                        },
                    ),
                );
            }) as MenuHandler),
        ))
        .child(menu_item(
            tokens,
            "plugins-category-add-plugin".to_string(),
            t(language, "plugins.category.addPluginHere").to_string(),
            Some(&icons::PLUS),
            true,
            false,
            Some(Box::new(move |s: &mut AppState, tx: &mut rune::Tx| {
                let target = category_id_for_add.clone();
                dispatch(s, Action::PluginCategorySelect(Some(target.clone())));
                dispatch(s, Action::PluginCloseCategoryMenu);
                open_import_dialog(s, tx, Some(target));
            }) as MenuHandler),
        ))
        .child(menu_separator(tokens))
        .child(menu_item(
            tokens,
            "plugins-category-rename".to_string(),
            t(language, "plugins.category.rename").to_string(),
            Some(&icons::EDIT),
            !is_default,
            false,
            (!is_default).then(|| {
                Box::new(move |s: &mut AppState, _tx: &mut rune::Tx| {
                    dispatch(
                        s,
                        Action::PluginCategoryDialogOpen(
                            crate::features::plugins::CategoryDialogState {
                                mode: CategoryDialogMode::Rename {
                                    category_id: category_id_for_rename.clone(),
                                },
                            },
                        ),
                    );
                }) as MenuHandler
            }),
        ))
        .child(menu_item(
            tokens,
            "plugins-category-delete".to_string(),
            t(language, "plugins.category.delete").to_string(),
            Some(&icons::TRASH),
            !is_default,
            true,
            (!is_default).then(|| {
                Box::new(move |s: &mut AppState, _tx: &mut rune::Tx| {
                    dispatch(
                        s,
                        Action::PluginCategoryDeleteRequested(category_id_for_delete.clone()),
                    );
                }) as MenuHandler
            }),
        ));
    vec![
        scrim("plugins-category-menu-scrim", tokens, |s| {
            dispatch(s, Action::PluginCloseCategoryMenu);
        }),
        menu,
    ]
}

fn plugin_menu_overlay(state: &AppState, tokens: AdloTokens) -> Vec<El> {
    let language = state.language;
    let Some(plugin_id) = state.plugins.plugin_menu.as_ref() else {
        return Vec::new();
    };
    let Some(plugin) = state.plugins.plugin(plugin_id) else {
        return Vec::new();
    };
    let status = plugin.status;
    let menu_id = plugin_id.clone();
    let make_status = |key: &'static str,
                       label_key: &'static str,
                       glyph: &'static rune::Icon,
                       target: PluginStatus,
                       enabled: bool| {
        let id = menu_id.clone();
        menu_item(
            tokens,
            format!("plugins-plugin-menu-{key}"),
            t(language, label_key).to_string(),
            Some(glyph),
            enabled,
            false,
            enabled.then(|| {
                Box::new(move |s: &mut AppState, _tx: &mut rune::Tx| {
                    dispatch(&mut *s, Action::PluginClosePluginMenu);
                    dispatch(&mut *s, Action::PluginSelect(id.clone()));
                    dispatch(
                        &mut *s,
                        Action::PluginSetStatus {
                            id: id.clone(),
                            status: target,
                        },
                    );
                }) as MenuHandler
            }),
        )
    };
    let id_copy = menu_id.clone();
    let id_clear = menu_id.clone();
    let id_uninstall = menu_id.clone();
    let menu = col()
        .key("plugins-plugin-menu")
        .role("menu")
        .label(t(language, "plugins.moreActions").to_string())
        .anchored(
            format!("plugin-row-{plugin_id}"),
            rune::Side::Bottom,
            rune::Align::End,
            2.0,
        )
        .w(196.0)
        .padding(4.0)
        .gap(0.0)
        .radius(6.0)
        .fill(tokens.card)
        .border(1.0, tokens.border)
        .shadow(10.0, 15.0, rune::Color::BLACK.alpha(0.35))
        .child(make_status(
            "enable",
            "plugins.action.enable",
            &icons::POWER,
            PluginStatus::Enabled,
            status != PluginStatus::Enabled,
        ))
        .child(make_status(
            "stop",
            "plugins.action.stop",
            &icons::PANEL_LEFT,
            PluginStatus::Stopped,
            status != PluginStatus::Stopped,
        ))
        .child(make_status(
            "disable",
            "plugins.action.disable",
            &icons::CLOSE,
            PluginStatus::Disabled,
            status != PluginStatus::Disabled,
        ))
        .child(menu_separator(tokens))
        .child(menu_item(
            tokens,
            "plugins-plugin-menu-copy-id".to_string(),
            t(language, "plugins.action.copyId").to_string(),
            Some(&icons::CLIPBOARD),
            true,
            false,
            Some(Box::new(move |s: &mut AppState, tx: &mut rune::Tx| {
                dispatch(s, Action::PluginClosePluginMenu);
                tx.copy(id_copy.clone());
                s.push_toast(
                    crate::app::state::ToastKind::Info,
                    t(s.language, "plugins.action.idCopied").to_string(),
                );
            }) as MenuHandler),
        ))
        .child(menu_separator(tokens))
        .child(menu_item(
            tokens,
            "plugins-plugin-menu-clear-data".to_string(),
            t(language, "plugins.clearData").to_string(),
            Some(&icons::REFRESH),
            true,
            false,
            Some(Box::new(move |s: &mut AppState, _tx: &mut rune::Tx| {
                dispatch(&mut *s, Action::PluginClosePluginMenu);
                dispatch(&mut *s, Action::PluginSelect(id_clear.clone()));
                dispatch(&mut *s, Action::PluginClearDataRequested(id_clear.clone()));
            }) as MenuHandler),
        ))
        .child(menu_item(
            tokens,
            "plugins-plugin-menu-uninstall".to_string(),
            t(language, "plugins.uninstall").to_string(),
            Some(&icons::TRASH),
            true,
            true,
            Some(Box::new(move |s: &mut AppState, _tx: &mut rune::Tx| {
                dispatch(&mut *s, Action::PluginClosePluginMenu);
                dispatch(&mut *s, Action::PluginSelect(id_uninstall.clone()));
                dispatch(
                    &mut *s,
                    Action::PluginUninstallRequested(id_uninstall.clone()),
                );
            }) as MenuHandler),
        ));
    vec![
        scrim("plugins-plugin-menu-scrim", tokens, |s| {
            dispatch(s, Action::PluginClosePluginMenu);
        }),
        menu,
    ]
}

fn category_dialog_overlay(state: &AppState, tokens: AdloTokens) -> Vec<El> {
    let language = state.language;
    let Some(dialog) = state.plugins.category_dialog.as_ref() else {
        return Vec::new();
    };
    let title = t(
        language,
        match &dialog.mode {
            CategoryDialogMode::Create { .. } => "plugins.category.new",
            CategoryDialogMode::Rename { .. } => "plugins.category.rename",
        },
    )
    .to_string();
    let input = text_input(
        &state.plugins.category_dialog_input,
        TextStyle::new(12.0, 400.0),
    )
    .key("plugins-category-dialog-input")
    .label(title.clone())
    .w_full()
    .h(32.0)
    .min_h(32.0)
    .px(8.0)
    .radius(4.0)
    .fill(tokens.bg)
    .border(1.0, tokens.border)
    .color(tokens.text)
    .placeholder(
        t(language, "plugins.category.namePlaceholder"),
        tokens.text_muted,
    )
    .on_edit(|s: &mut AppState| &mut s.plugins.category_dialog_input)
    .on_submit(|s: &mut AppState, _tx: &mut rune::Tx| {
        dispatch(s, Action::PluginCategoryDialogSubmit);
    })
    .on_input_key(
        |s: &mut AppState, event: &rune::KeyEvent, _tx: &mut rune::Tx| {
            if event.key == rune::Key::Escape {
                dispatch(s, Action::PluginCategoryDialogCancel);
                true
            } else {
                false
            }
        },
    )
    .on_mount(|_s: &mut AppState, tx: &mut rune::Tx| {
        tx.focus("plugins-category-dialog-input", true);
    });
    let panel = col()
        .key("plugins-category-dialog")
        .role("dialog")
        .label(title.clone())
        .a11y_modal()
        .anchored(
            "plugins-toolbar",
            rune::Side::Bottom,
            rune::Align::Center,
            8.0,
        )
        .w(320.0)
        .padding(14.0)
        .gap(10.0)
        .radius(8.0)
        .fill(tokens.surface)
        .border(1.0, tokens.border)
        .shadow(12.0, 24.0, rune::Color::BLACK.alpha(0.35))
        .child(txt(title, tokens.text, 13.0, 600.0))
        .child(input)
        .child(
            row()
                .w_full()
                .gap(8.0)
                .items_center()
                .justify_end()
                .child(button_sm::<AppState>(
                    tokens,
                    "plugins-category-dialog-cancel",
                    t(language, "common.cancel"),
                    false,
                    true,
                    |s| dispatch(s, Action::PluginCategoryDialogCancel),
                ))
                .child(button_sm::<AppState>(
                    tokens,
                    "plugins-category-dialog-confirm",
                    t(language, "common.confirm"),
                    true,
                    true,
                    |s| dispatch(s, Action::PluginCategoryDialogSubmit),
                )),
        );
    vec![
        scrim("plugins-category-dialog-scrim", tokens, |s| {
            dispatch(s, Action::PluginCategoryDialogCancel);
        }),
        panel,
    ]
}

fn delete_confirm_overlay(state: &AppState, tokens: AdloTokens) -> Vec<El> {
    let language = state.language;
    let Some(category_id) = state.plugins.pending_delete_category.as_ref() else {
        return Vec::new();
    };
    let name = state
        .plugins
        .categories
        .iter()
        .find(|category| &category.id == category_id)
        .map(|category| category.name.clone())
        .unwrap_or_else(|| category_id.clone());
    let affected = plugin_category_cascade_ids(&state.plugins.categories, category_id).len();
    let title = t(language, "plugins.category.deleteConfirmTitle").to_string();
    let panel = col()
        .key("plugins-category-delete-confirm")
        .role("alertdialog")
        .label(title.clone())
        .a11y_modal()
        .anchored(
            "plugins-toolbar",
            rune::Side::Bottom,
            rune::Align::Center,
            8.0,
        )
        .w(340.0)
        .padding(14.0)
        .gap(10.0)
        .radius(8.0)
        .fill(tokens.surface)
        .border(1.0, tokens.border)
        .shadow(12.0, 24.0, rune::Color::BLACK.alpha(0.35))
        .child(txt(title, tokens.text, 13.0, 600.0))
        .child(
            txt(
                t(language, "plugins.category.deleteConfirmMessage"),
                tokens.text_secondary,
                12.0,
                400.0,
            )
            .wrap(),
        )
        .child(
            txt(
                format!(
                    "{} · {}",
                    name,
                    crate::i18n::format_t(
                        language,
                        "plugins.category.deleteAffected",
                        &[("count", &affected.to_string())],
                    )
                ),
                tokens.text,
                12.0,
                600.0,
            )
            .wrap(),
        )
        .child(
            row()
                .w_full()
                .gap(8.0)
                .items_center()
                .justify_end()
                .child(button_sm::<AppState>(
                    tokens,
                    "plugins-category-delete-cancel",
                    t(language, "common.cancel"),
                    false,
                    true,
                    |s| dispatch(s, Action::PluginCategoryDeleteCancelled),
                ))
                .child(button_sm::<AppState>(
                    tokens,
                    "plugins-category-delete-confirm-button",
                    t(language, "plugins.category.delete"),
                    true,
                    true,
                    |s| dispatch(s, Action::PluginCategoryDeleteConfirmed),
                )),
        );
    let _ = name;
    vec![
        scrim("plugins-category-delete-scrim", tokens, |s| {
            dispatch(s, Action::PluginCategoryDeleteCancelled);
        }),
        panel,
    ]
}

fn restore_confirm_overlay(state: &AppState, tokens: AdloTokens) -> Vec<El> {
    let language = state.language;
    let Some(plugin_id) = state.plugins.confirm_restore.as_ref() else {
        return Vec::new();
    };
    let Some(entry) = state
        .plugins
        .tombstones()
        .into_iter()
        .find(|entry| &entry.id == plugin_id)
        .cloned()
    else {
        return Vec::new();
    };
    let title = t(language, "plugins.restoreConfirm.title").to_string();
    let panel = col()
        .key("plugins-restore-confirm")
        .role("alertdialog")
        .label(title.clone())
        .a11y_modal()
        .anchored(
            "plugins-toolbar",
            rune::Side::Bottom,
            rune::Align::Center,
            8.0,
        )
        .w(340.0)
        .padding(14.0)
        .gap(10.0)
        .radius(8.0)
        .fill(tokens.surface)
        .border(1.0, tokens.border)
        .shadow(12.0, 24.0, rune::Color::BLACK.alpha(0.35))
        .child(txt(title, tokens.text, 13.0, 600.0))
        .child(
            txt(
                t(language, "plugins.restoreConfirm.message"),
                tokens.text_secondary,
                12.0,
                400.0,
            )
            .wrap(),
        )
        .child(
            txt(
                format!("{} · v{}", entry.name, entry.version),
                tokens.text,
                12.0,
                600.0,
            )
            .wrap(),
        )
        .child(
            row()
                .w_full()
                .gap(8.0)
                .items_center()
                .justify_end()
                .child(button_sm::<AppState>(
                    tokens,
                    "plugins-restore-cancel",
                    t(language, "common.cancel"),
                    false,
                    true,
                    |s| dispatch(s, Action::PluginRestoreCancelled),
                ))
                .child(button_sm::<AppState>(
                    tokens,
                    "plugins-restore-confirm-button",
                    t(language, "plugins.action.restoreShort"),
                    true,
                    true,
                    |s| dispatch(s, Action::PluginRestoreConfirmed),
                )),
        );
    vec![
        scrim("plugins-restore-scrim", tokens, |s| {
            dispatch(s, Action::PluginRestoreCancelled);
        }),
        panel,
    ]
}

fn drag_ghost_overlay(state: &AppState, tokens: AdloTokens) -> Option<El> {
    let drag = state.plugins.drag.as_ref()?;
    if !drag.active {
        return None;
    }
    let pointer = drag.pointer;
    Some(
        row()
            .key("plugins-drag-ghost")
            .role("status")
            .label(drag.payload.id.clone())
            .anchored_rect(
                [pointer[0] + 8.0, pointer[1] + 8.0, 0.0, 0.0],
                rune::Side::Bottom,
                rune::Align::Start,
                0.0,
            )
            .px(8.0)
            .py(4.0)
            .radius(4.0)
            .fill(tokens.card)
            .border(1.0, tokens.border)
            .shadow(6.0, 12.0, rune::Color::BLACK.alpha(0.3))
            .child(txt(drag.payload.id.clone(), tokens.text, 11.0, 500.0)),
    )
}

pub(super) fn overlays(state: &AppState, tokens: AdloTokens) -> Vec<El> {
    let mut els = Vec::new();
    els.extend(category_menu_overlay(state, tokens));
    els.extend(plugin_menu_overlay(state, tokens));
    els.extend(category_dialog_overlay(state, tokens));
    els.extend(delete_confirm_overlay(state, tokens));
    els.extend(restore_confirm_overlay(state, tokens));
    if let Some(ghost) = drag_ghost_overlay(state, tokens) {
        els.push(ghost);
    }
    els
}
