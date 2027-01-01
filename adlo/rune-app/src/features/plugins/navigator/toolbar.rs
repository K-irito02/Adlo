use super::*;

pub(super) fn selected_import_target(state: &AppState) -> Option<String> {
    state
        .plugins
        .selected_category
        .clone()
        .filter(|id| id != DEFAULT_PLUGIN_CATEGORY)
}

pub(super) fn toolbar_button(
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

pub(super) fn mode_button(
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
pub(super) fn icon_button(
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

pub(super) fn navigator_header(state: &AppState, tokens: AdloTokens) -> El {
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

pub(super) fn navigator_modes(state: &AppState, tokens: AdloTokens) -> El {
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
