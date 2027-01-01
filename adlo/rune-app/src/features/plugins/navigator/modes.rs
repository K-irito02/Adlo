use super::*;

pub(super) fn tree_nodes(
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

pub(super) fn tree_mode(state: &AppState, tokens: AdloTokens) -> El {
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

pub(super) fn list_mode(state: &AppState, tokens: AdloTokens) -> El {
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

pub(super) fn search_mode(state: &AppState, tokens: AdloTokens) -> El {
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

pub(super) fn hints_row(tokens: AdloTokens, key: &str, message: &str) -> El {
    row()
        .key(key)
        .w_full()
        .padding(12.0)
        .child(txt(message.to_string(), tokens.text_muted, 11.0, 400.0).wrap())
}
