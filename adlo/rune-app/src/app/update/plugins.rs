//! R7a/R7b plugins panel actions, refreshes, category/tree/search preferences,
//! pointer drag/drop and icon loading.

use super::shared::*;
use super::*;

use crate::features::plugins::PluginsUiState;
use crate::features::plugins::dnd::{
    PluginDragSession, PluginDropRect, PluginGapRow, compute_plugin_drop_at_pointer,
};
use crate::features::plugins::model::{
    CategoryDialogMode, DEFAULT_PLUGIN_CATEGORY, DEFAULT_PLUGINS_NAVIGATOR_WIDTH,
    PLUGIN_NODE_KEY_PREFIX, PLUGINS_NAVIGATOR_WIDTH_MAX, PLUGINS_NAVIGATOR_WIDTH_MIN,
    PluginCategoryDeleteState, PluginNavigationInput, PluginNodeType, PluginTreeNode,
    build_plugin_sections, create_category, delete_plugin_category,
    prune_preferences_against_plugins, rename_category, resolve_new_category_parent,
    restorable_removed_builtins,
};

fn offline_message(state: &AppState) -> String {
    i18n::t(state.language, "plugins.offline").to_string()
}

pub(super) fn reject_offline(state: &mut AppState) -> Vec<Effect> {
    let message = offline_message(state);
    state.plugins.action_error = Some(message.clone());
    toast(state, ToastKind::Error, message);
    Vec::new()
}

fn begin_fetch(state: &mut AppState) -> Vec<Effect> {
    if state.base_url.is_none() {
        state.plugins.loading = false;
        state.plugins.error = None;
        state.plugins.unavailable = Some(offline_message(state));
        return Vec::new();
    }
    state.plugins.list_generation = state.plugins.list_generation.wrapping_add(1);
    state.plugins.loading = true;
    state.plugins.error = None;
    state.plugins.unavailable = None;
    vec![Effect::FetchPlugins {
        generation: state.plugins.list_generation,
    }]
}

/// Force a fresh list/builtin request (used by server change events/refresh).
pub(crate) fn request_refresh(state: &mut AppState) -> Vec<Effect> {
    begin_fetch(state)
}

/// Fetch plugins when the Plugins tool becomes visible and no fresh list exists.
pub(crate) fn fetch_if_needed(state: &mut AppState) -> Vec<Effect> {
    if state.shell.active_tool != ToolId::Plugins {
        return Vec::new();
    }
    if state.base_url.is_none() {
        state.plugins.loading = false;
        state.plugins.unavailable = Some(offline_message(state));
        return Vec::new();
    }
    if state.plugins.loading {
        return Vec::new();
    }
    if state.plugins.loaded && state.plugins.error.is_none() && state.plugins.unavailable.is_none()
    {
        return Vec::new();
    }
    begin_fetch(state)
}

fn icon_effect(state: &mut AppState, id: &str) -> Vec<Effect> {
    if state.base_url.is_none() {
        return Vec::new();
    }
    let Some(path) = state
        .plugins
        .plugin(id)
        .and_then(|plugin| plugin.icon.clone())
    else {
        return Vec::new();
    };
    if state.plugins.icons.contains_key(id)
        || state.plugins.icon_requested.contains(id)
        || state.plugins.icon_failed.contains(id)
    {
        return Vec::new();
    }
    state.plugins.icon_requested.insert(id.to_string());
    vec![Effect::FetchPluginIcon {
        id: id.to_string(),
        path,
    }]
}

fn clear_confirmations(state: &mut AppState) {
    state.plugins.confirm_clear = None;
    state.plugins.confirm_uninstall = None;
    state.plugins.confirm_restore = None;
}

fn collect_visible_nodes(
    nodes: &[PluginTreeNode],
    expanded: &BTreeMap<String, bool>,
    default_expanded: bool,
) -> Vec<(String, bool)> {
    let mut out = Vec::new();
    for node in nodes {
        match node.node_type {
            PluginNodeType::Category => {
                let Some(category_id) = node.category_id.as_deref() else {
                    continue;
                };
                out.push((format!("category:{category_id}"), true));
                let is_expanded = expanded
                    .get(category_id)
                    .copied()
                    .unwrap_or(default_expanded);
                if is_expanded {
                    out.extend(collect_visible_nodes(
                        &node.children,
                        expanded,
                        default_expanded,
                    ));
                }
            }
            PluginNodeType::Plugin => {
                if node.removed {
                    continue;
                }
                if let Some(plugin_id) = node.plugin_id.as_deref() {
                    out.push((format!("plugin:{plugin_id}"), true));
                }
            }
        }
    }
    out
}

/// Current visible drag-target rows ordered by rendered top/left.
fn visible_drag_rows(state: &PluginsUiState, default_name: &str) -> Vec<PluginGapRow> {
    let removed = state.tombstones().into_iter().cloned().collect::<Vec<_>>();
    let removed = restorable_removed_builtins(&removed, &state.plugins);
    let input = PluginNavigationInput {
        categories: &state.categories,
        plugins: &state.plugins,
        category_by_plugin: &state.category_by_plugin,
        category_order: &state.category_order,
        default_category_name: default_name,
        removed_builtins: &removed,
    };
    let sections = build_plugin_sections(&input);
    let mut rows = Vec::new();
    for section in &sections {
        let key = format!("category:{}", section.id);
        if let Some(rect) = state.row_rects.get(&key) {
            rows.push(PluginGapRow {
                anchor: PluginDragPayload::category(section.id.clone()),
                rect: *rect,
            });
        }
        if state.is_expanded(&section.id) {
            for (node_key, _) in
                collect_visible_nodes(&section.nodes, &state.category_expanded, true)
            {
                if let Some(rect) = state.row_rects.get(&node_key) {
                    let anchor = if let Some(id) = node_key.strip_prefix("category:") {
                        PluginDragPayload::category(id)
                    } else if let Some(id) = node_key.strip_prefix(PLUGIN_NODE_KEY_PREFIX) {
                        PluginDragPayload::plugin(id)
                    } else {
                        continue;
                    };
                    rows.push(PluginGapRow {
                        anchor,
                        rect: *rect,
                    });
                }
            }
        }
    }
    rows.sort_by(|left, right| {
        left.rect
            .top
            .total_cmp(&right.rect.top)
            .then_with(|| left.rect.left.total_cmp(&right.rect.left))
            .then_with(|| left.anchor.node_key().cmp(&right.anchor.node_key()))
    });
    rows
}

fn recompute_drag(state: &mut AppState) {
    let Some((payload, pointer, active)) = state
        .plugins
        .drag
        .as_ref()
        .map(|drag| (drag.payload.clone(), drag.pointer, drag.active))
    else {
        return;
    };
    if !active {
        if let Some(drag) = state.plugins.drag.as_mut() {
            drag.clear_computation();
        }
        return;
    }
    let default_name = i18n::t(state.language, "plugins.category.default").to_string();
    let move_state = state.plugins.move_state();
    let rows = visible_drag_rows(&state.plugins, &default_name);
    let tree_rect = state.plugins.tree_rect;
    let computation =
        compute_plugin_drop_at_pointer(&move_state, &payload, &rows, tree_rect, pointer);
    if let Some(drag) = state.plugins.drag.as_mut() {
        drag.set_computation(computation);
    }
}

fn remove_plugin_from_preferences(state: &mut AppState, id: &str) {
    state.plugins.category_by_plugin.remove(id);
    let plugin_key = format!("{PLUGIN_NODE_KEY_PREFIX}{id}");
    for keys in state.plugins.category_order.values_mut() {
        keys.retain(|key| key != &plugin_key);
    }
    state.plugins.row_rects.remove(&format!("plugin:{id}"));
}

/// Set an imported plugin's category target from the pending import context.
fn apply_import_target(state: &mut AppState, plugin_id: &str) -> bool {
    let Some(target) = state.plugins.import_target.take() else {
        return false;
    };
    if target == DEFAULT_PLUGIN_CATEGORY
        || !state
            .plugins
            .categories
            .iter()
            .any(|category| category.id == target)
    {
        return false;
    }
    let previous = state
        .plugins
        .category_by_plugin
        .insert(plugin_id.to_string(), target.clone());
    if previous.as_deref() != Some(target.as_str()) {
        // Ensure the target is expanded so the imported row is visible.
        state.plugins.category_expanded.insert(target, true);
        true
    } else {
        false
    }
}

pub(super) fn reduce(state: &mut AppState, action: Action) -> Vec<Effect> {
    match action {
        Action::PluginSelect(id) => {
            state.plugins.selected = Some(id.clone());
            state.plugins.action_error = None;
            state.plugins.plugin_menu = None;
            clear_confirmations(state);
            icon_effect(state, &id)
        }
        Action::PluginNavigatorToggle => {
            state.plugins.navigator_collapsed = !state.plugins.navigator_collapsed;
            persist_ui(state)
        }
        Action::PluginNavigatorModeSelected(mode) => {
            if state.plugins.navigator_mode == mode {
                return Vec::new();
            }
            state.plugins.navigator_mode = mode;
            state.plugins.category_menu = None;
            state.plugins.plugin_menu = None;
            state.plugins.drag = None;
            persist_ui(state)
        }
        Action::PluginSetNavigatorWidth(width) => {
            let width = if width.is_finite() && width > 0.0 {
                width.clamp(PLUGINS_NAVIGATOR_WIDTH_MIN, PLUGINS_NAVIGATOR_WIDTH_MAX)
            } else {
                DEFAULT_PLUGINS_NAVIGATOR_WIDTH
            };
            if (state.plugins.navigator_width - width).abs() > f32::EPSILON {
                state.plugins.navigator_width = width;
            }
            Vec::new()
        }
        Action::PluginRefresh => begin_fetch(state),
        Action::PluginListLoaded {
            mut plugins,
            builtins,
            generation,
        } => {
            if generation != state.plugins.list_generation {
                return Vec::new();
            }
            plugins.sort_by(|left, right| left.id.cmp(&right.id));
            state.plugins.plugins = plugins;
            state.plugins.builtins = builtins;
            state.plugins.loaded = true;
            state.plugins.loading = false;
            state.plugins.error = None;
            state.plugins.unavailable = None;
            let ids: BTreeSet<String> = state
                .plugins
                .plugins
                .iter()
                .map(|plugin| plugin.id.clone())
                .collect();
            state.plugins.icons.retain(|id, _| ids.contains(id));
            state.plugins.icon_requested.retain(|id| ids.contains(id));
            state.plugins.icon_failed.retain(|id| ids.contains(id));
            let mut category_by_plugin = std::mem::take(&mut state.plugins.category_by_plugin);
            let mut category_order = std::mem::take(&mut state.plugins.category_order);
            let mut toolbar_visible = std::mem::take(&mut state.plugins.toolbar_visible);
            prune_preferences_against_plugins(
                &mut category_by_plugin,
                &mut category_order,
                &mut toolbar_visible,
                &ids,
            );
            state.plugins.category_by_plugin = category_by_plugin;
            state.plugins.category_order = category_order;
            state.plugins.toolbar_visible = toolbar_visible;
            let known_categories =
                crate::features::plugins::model::known_category_ids(&state.plugins.categories);
            if let Some(selected_category) = &state.plugins.selected_category
                && !known_categories.contains(selected_category)
            {
                state.plugins.selected_category = None;
            }
            let selection_valid = state.plugins.selected.as_deref().is_some_and(|id| {
                state.plugins.plugin(id).is_some()
                    || state
                        .plugins
                        .builtins
                        .iter()
                        .any(|entry| entry.id == id && entry.dismissed && !entry.installed)
            });
            if !selection_valid {
                state.plugins.selected = None;
                clear_confirmations(state);
            }
            if let Some(id) = state.plugins.selected.clone() {
                icon_effect(state, &id)
            } else {
                Vec::new()
            }
        }
        Action::PluginListFailed {
            message,
            generation,
        } => {
            if generation != state.plugins.list_generation {
                return Vec::new();
            }
            state.plugins.loading = false;
            state.plugins.loaded = true;
            let unavailable =
                message.contains("server is not configured") || message.starts_with("unavailable:");
            if unavailable {
                state.plugins.unavailable = Some(message);
                state.plugins.error = None;
            } else {
                state.plugins.error = Some(message);
                state.plugins.unavailable = None;
            }
            Vec::new()
        }
        Action::PluginImport(source_path) => {
            if state.base_url.is_none() {
                state.plugins.import_target = None;
                return reject_offline(state);
            }
            if state.plugins.import_pending {
                return Vec::new();
            }
            state.plugins.import_pending = true;
            state.plugins.action_error = None;
            vec![Effect::PluginImport { source_path }]
        }
        Action::PluginImportFailed(message) => {
            state.plugins.import_pending = false;
            state.plugins.import_target = None;
            state.plugins.action_error = Some(message.clone());
            toast(state, ToastKind::Error, message);
            Vec::new()
        }
        Action::PluginImported(plugin) => {
            state.plugins.import_pending = false;
            state.plugins.action_error = None;
            clear_confirmations(state);
            let id = plugin.id.clone();
            let name = plugin.name.clone();
            state.plugins.upsert(plugin);
            state.plugins.selected = Some(id.clone());
            let assigned = apply_import_target(state, &id);
            toast(
                state,
                ToastKind::Success,
                i18n::format_t(state.language, "plugins.imported", &[("name", &name)]),
            );
            let mut effects = if assigned {
                persist_ui(state)
            } else {
                Vec::new()
            };
            effects.extend(icon_effect(state, &id));
            effects
        }
        Action::PluginSetStatus { id, status } => {
            if state.base_url.is_none() {
                return reject_offline(state);
            }
            if state.plugins.detail_pending.is_some() || state.plugins.plugin(&id).is_none() {
                return Vec::new();
            }
            state.plugins.action_error = None;
            state.plugins.detail_pending = Some("status".to_string());
            vec![Effect::PluginSetStatus { id, status }]
        }
        Action::PluginStatusChanged(plugin) => {
            let id = plugin.id.clone();
            let name = plugin.name.clone();
            let status_label = i18n::t(
                state.language,
                crate::features::plugins::status_label_key(plugin.status),
            );
            state.plugins.detail_pending = None;
            state.plugins.action_error = None;
            state.plugins.upsert(plugin);
            toast(
                state,
                ToastKind::Success,
                i18n::format_t(
                    state.language,
                    "plugins.statusChanged",
                    &[("name", &name), ("status", status_label)],
                ),
            );
            icon_effect(state, &id)
        }
        Action::PluginSetGrants { id, grants } => {
            if state.base_url.is_none() {
                return reject_offline(state);
            }
            if state.plugins.detail_pending.is_some() || state.plugins.plugin(&id).is_none() {
                return Vec::new();
            }
            state.plugins.action_error = None;
            state.plugins.detail_pending = Some("grants".to_string());
            vec![Effect::PluginSetGrants { id, grants }]
        }
        Action::PluginGrantsChanged(plugin) => {
            let id = plugin.id.clone();
            state.plugins.detail_pending = None;
            state.plugins.action_error = None;
            state.plugins.upsert(plugin);
            toast(
                state,
                ToastKind::Success,
                i18n::t(state.language, "plugins.grantsUpdated"),
            );
            icon_effect(state, &id)
        }
        Action::PluginClearDataRequested(id) => {
            if state.base_url.is_none() {
                return reject_offline(state);
            }
            if state.plugins.plugin(&id).is_none() {
                return Vec::new();
            }
            state.plugins.confirm_clear = Some(id);
            state.plugins.confirm_uninstall = None;
            state.plugins.action_error = None;
            Vec::new()
        }
        Action::PluginClearDataCancelled => {
            state.plugins.confirm_clear = None;
            Vec::new()
        }
        Action::PluginClearDataConfirmed => {
            let Some(id) = state.plugins.confirm_clear.take() else {
                return Vec::new();
            };
            if state.base_url.is_none() {
                return reject_offline(state);
            }
            if state.plugins.detail_pending.is_some() {
                return Vec::new();
            }
            state.plugins.detail_pending = Some("storage-clear".to_string());
            state.plugins.action_error = None;
            vec![Effect::PluginStorageClear { id }]
        }
        Action::PluginStorageCleared { id, removed } => {
            if state.plugins.confirm_clear.as_deref() == Some(id.as_str()) {
                state.plugins.confirm_clear = None;
            }
            state.plugins.detail_pending = None;
            state.plugins.action_error = None;
            let count = removed.to_string();
            toast(
                state,
                ToastKind::Success,
                i18n::format_t(state.language, "plugins.dataCleared", &[("count", &count)]),
            );
            Vec::new()
        }
        Action::PluginUninstallRequested(id) => {
            if state.base_url.is_none() {
                return reject_offline(state);
            }
            if state.plugins.plugin(&id).is_none() {
                return Vec::new();
            }
            state.plugins.confirm_uninstall = Some(id);
            state.plugins.confirm_clear = None;
            state.plugins.action_error = None;
            Vec::new()
        }
        Action::PluginUninstallCancelled => {
            state.plugins.confirm_uninstall = None;
            Vec::new()
        }
        Action::PluginUninstallConfirmed => {
            let Some(id) = state.plugins.confirm_uninstall.take() else {
                return Vec::new();
            };
            if state.base_url.is_none() {
                return reject_offline(state);
            }
            if state.plugins.detail_pending.is_some() {
                return Vec::new();
            }
            state.plugins.detail_pending = Some("uninstall".to_string());
            state.plugins.action_error = None;
            vec![Effect::PluginUninstall { id }]
        }
        Action::PluginUninstalled(id) => {
            state.plugins.remove(&id);
            remove_plugin_from_preferences(state, &id);
            state.plugins.detail_pending = None;
            if state.plugins.confirm_uninstall.as_deref() == Some(id.as_str()) {
                state.plugins.confirm_uninstall = None;
            }
            if state.plugins.confirm_clear.as_deref() == Some(id.as_str()) {
                state.plugins.confirm_clear = None;
            }
            if state.plugins.selected.as_deref() == Some(id.as_str()) {
                state.plugins.selected = None;
            }
            state.plugins.action_error = None;
            toast(
                state,
                ToastKind::Success,
                i18n::t(state.language, "plugins.uninstalled"),
            );
            persist_ui(state)
        }
        Action::PluginRestore(id) => {
            if state.base_url.is_none() {
                return reject_offline(state);
            }
            if state.plugins.detail_pending.is_some() {
                return Vec::new();
            }
            state.plugins.action_error = None;
            state.plugins.detail_pending = Some("restore".to_string());
            vec![Effect::PluginRestore { id }]
        }
        Action::PluginRestoreRequested(id) => {
            if state
                .plugins
                .tombstones()
                .iter()
                .any(|entry| entry.id == id)
            {
                state.plugins.confirm_restore = Some(id);
                state.plugins.plugin_menu = None;
                state.plugins.category_menu = None;
            }
            Vec::new()
        }
        Action::PluginRestoreCancelled => {
            state.plugins.confirm_restore = None;
            Vec::new()
        }
        Action::PluginRestoreConfirmed => {
            let Some(id) = state.plugins.confirm_restore.take() else {
                return Vec::new();
            };
            if state.base_url.is_none() {
                return reject_offline(state);
            }
            if state.plugins.detail_pending.is_some() {
                return Vec::new();
            }
            state.plugins.action_error = None;
            state.plugins.detail_pending = Some("restore".to_string());
            vec![Effect::PluginRestore { id }]
        }
        Action::PluginRestored(plugin) => {
            let id = plugin.id.clone();
            let name = plugin.name.clone();
            state.plugins.detail_pending = None;
            state.plugins.action_error = None;
            state.plugins.confirm_restore = None;
            state.plugins.upsert(plugin);
            state.plugins.selected = Some(id.clone());
            for entry in &mut state.plugins.builtins {
                if entry.id == id {
                    entry.installed = true;
                    entry.dismissed = false;
                }
            }
            toast(
                state,
                ToastKind::Success,
                i18n::format_t(state.language, "plugins.restored", &[("name", &name)]),
            );
            icon_effect(state, &id)
        }
        Action::PluginActionFailed {
            id: _,
            operation: _,
            message,
        } => {
            state.plugins.detail_pending = None;
            state.plugins.import_pending = false;
            state.plugins.action_error = Some(message.clone());
            toast(state, ToastKind::Error, message);
            Vec::new()
        }
        Action::PluginIconLoaded { id, bytes } => {
            state.plugins.icon_requested.remove(&id);
            if let Some(pixels) = decode_pixels(&bytes) {
                state.plugins.icon_failed.remove(&id);
                state.plugins.icons.insert(id, pixels);
            } else {
                state.plugins.icon_failed.insert(id);
            }
            Vec::new()
        }
        Action::PluginIconFailed { id } => {
            state.plugins.icon_requested.remove(&id);
            state.plugins.icon_failed.insert(id);
            Vec::new()
        }
        Action::PluginStatusFilterToggle(filter) => {
            if !state.plugins.status_filter.remove(&filter) {
                state.plugins.status_filter.insert(filter);
            }
            persist_ui(state)
        }
        Action::PluginSearchQueryChanged => Vec::new(),
        Action::PluginCategorySelect(category_id) => {
            state.plugins.selected_category = category_id.filter(|id| {
                id == DEFAULT_PLUGIN_CATEGORY
                    || state
                        .plugins
                        .categories
                        .iter()
                        .any(|category| &category.id == id)
            });
            Vec::new()
        }
        Action::PluginCategoryToggleExpanded(category_id) => {
            if category_id != DEFAULT_PLUGIN_CATEGORY
                && !state
                    .plugins
                    .categories
                    .iter()
                    .any(|category| category.id == category_id)
            {
                return Vec::new();
            }
            let current = state.plugins.is_expanded(&category_id);
            state
                .plugins
                .category_expanded
                .insert(category_id, !current);
            persist_ui(state)
        }
        Action::PluginToggleExpandAll => {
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
            let next = !all_expanded;
            for category_id in category_ids {
                state.plugins.category_expanded.insert(category_id, next);
            }
            persist_ui(state)
        }
        Action::PluginOpenCategoryMenu(category_id) => {
            let known = category_id == DEFAULT_PLUGIN_CATEGORY
                || state
                    .plugins
                    .categories
                    .iter()
                    .any(|category| category.id == category_id);
            if known {
                state.plugins.category_menu = Some(category_id);
                state.plugins.plugin_menu = None;
            }
            Vec::new()
        }
        Action::PluginCloseCategoryMenu => {
            state.plugins.category_menu = None;
            Vec::new()
        }
        Action::PluginOpenPluginMenu(plugin_id) => {
            if state.plugins.plugin(&plugin_id).is_some() {
                state.plugins.plugin_menu = Some(plugin_id);
                state.plugins.category_menu = None;
            }
            Vec::new()
        }
        Action::PluginClosePluginMenu => {
            state.plugins.plugin_menu = None;
            Vec::new()
        }
        Action::PluginCategoryDialogOpen(dialog) => {
            match &dialog.mode {
                CategoryDialogMode::Create { .. } => {
                    state.plugins.category_dialog_input = rune::TextEdit::new("");
                }
                CategoryDialogMode::Rename { category_id } => {
                    if category_id == DEFAULT_PLUGIN_CATEGORY {
                        return Vec::new();
                    }
                    let Some(category) = state
                        .plugins
                        .categories
                        .iter()
                        .find(|category| &category.id == category_id)
                    else {
                        return Vec::new();
                    };
                    state.plugins.category_dialog_input =
                        rune::TextEdit::new(category.name.clone());
                }
            }
            state.plugins.category_menu = None;
            state.plugins.plugin_menu = None;
            state.plugins.category_dialog = Some(dialog);
            Vec::new()
        }
        Action::PluginCategoryDialogCancel => {
            state.plugins.category_dialog = None;
            state.plugins.category_dialog_input = rune::TextEdit::default();
            Vec::new()
        }
        Action::PluginCategoryDialogSubmit => {
            let Some(dialog) = state.plugins.category_dialog.take() else {
                return Vec::new();
            };
            let name = state.plugins.category_dialog_input.text.trim().to_string();
            state.plugins.category_dialog_input = rune::TextEdit::default();
            if name.is_empty() {
                return Vec::new();
            }
            match dialog.mode {
                CategoryDialogMode::Create { parent } => {
                    let parent = resolve_new_category_parent(
                        &state.plugins.categories,
                        state.plugins.selected_category.as_deref(),
                        parent,
                    );
                    if let Some(category) =
                        create_category(&mut state.plugins.categories, &name, parent)
                    {
                        state
                            .plugins
                            .category_expanded
                            .insert(category.id.clone(), true);
                        if let Some(parent) = &category.parent {
                            state.plugins.category_expanded.insert(parent.clone(), true);
                        }
                        state.plugins.selected_category = Some(category.id);
                        state.plugins.action_error = None;
                        return persist_ui(state);
                    }
                }
                CategoryDialogMode::Rename { category_id } => {
                    if rename_category(&mut state.plugins.categories, &category_id, &name) {
                        state.plugins.action_error = None;
                        return persist_ui(state);
                    }
                }
            }
            Vec::new()
        }
        Action::PluginCategoryDeleteRequested(category_id) => {
            if category_id == DEFAULT_PLUGIN_CATEGORY
                || !state
                    .plugins
                    .categories
                    .iter()
                    .any(|category| category.id == category_id)
            {
                return Vec::new();
            }
            state.plugins.pending_delete_category = Some(category_id);
            state.plugins.category_menu = None;
            Vec::new()
        }
        Action::PluginCategoryDeleteCancelled => {
            state.plugins.pending_delete_category = None;
            Vec::new()
        }
        Action::PluginCategoryDeleteConfirmed => {
            let Some(category_id) = state.plugins.pending_delete_category.take() else {
                return Vec::new();
            };
            if category_id == DEFAULT_PLUGIN_CATEGORY {
                state.plugins.action_error = Some(
                    i18n::t(state.language, "plugins.category.deleteDefaultDenied").to_string(),
                );
                return Vec::new();
            }
            let delete_state = PluginCategoryDeleteState {
                plugin_categories: state.plugins.categories.clone(),
                plugin_category_by_plugin: state.plugins.category_by_plugin.clone(),
                plugin_category_order: state.plugins.category_order.clone(),
            };
            match delete_plugin_category(&delete_state, &category_id) {
                Ok(outcome) => {
                    state.plugins.categories = outcome.state.plugin_categories;
                    state.plugins.category_by_plugin = outcome.state.plugin_category_by_plugin;
                    state.plugins.category_order = outcome.state.plugin_category_order;
                    for removed_id in &outcome.removed_category_ids {
                        state.plugins.category_expanded.remove(removed_id);
                        state
                            .plugins
                            .row_rects
                            .remove(&format!("category:{removed_id}"));
                        if state.plugins.selected_category.as_deref() == Some(removed_id.as_str()) {
                            state.plugins.selected_category = None;
                        }
                    }
                    state.plugins.action_error = None;
                    persist_ui(state)
                }
                Err(_) => {
                    state.plugins.action_error = Some(
                        i18n::t(state.language, "plugins.category.deleteDefaultDenied").to_string(),
                    );
                    Vec::new()
                }
            }
        }
        Action::PluginCategoryMove(movement) => {
            let move_state = state.plugins.move_state();
            match crate::features::plugins::model::apply_plugin_category_move(
                &move_state,
                &movement,
            ) {
                Ok(next) => {
                    state.plugins.apply_move_state(next);
                    state.plugins.action_error = None;
                    persist_ui(state)
                }
                Err(_) => Vec::new(),
            }
        }
        Action::PluginDragStart { payload, x, y } => {
            if state.plugins.navigator_mode != PluginNavigatorMode::Tree {
                return Vec::new();
            }
            state.plugins.category_menu = None;
            state.plugins.plugin_menu = None;
            state.plugins.drag = Some(PluginDragSession::new(payload, x, y));
            Vec::new()
        }
        Action::PluginDragMove { x, y } => {
            let active = match state.plugins.drag.as_mut() {
                Some(drag) => drag.update_pointer(x, y),
                None => return Vec::new(),
            };
            if active {
                recompute_drag(state);
            }
            Vec::new()
        }
        Action::PluginDragEnd { x, y, cancelled } => {
            let Some(drag) = state.plugins.drag.take() else {
                return Vec::new();
            };
            if !drag.active || cancelled {
                return Vec::new();
            }
            let pointer = [x, y];
            if pointer[0].is_finite() && pointer[1].is_finite() {
                let default_name = i18n::t(state.language, "plugins.category.default").to_string();
                let move_state = state.plugins.move_state();
                let rows = visible_drag_rows(&state.plugins, &default_name);
                let tree_rect = state.plugins.tree_rect;
                let computation = compute_plugin_drop_at_pointer(
                    &move_state,
                    &drag.payload,
                    &rows,
                    tree_rect,
                    pointer,
                );
                if let Some(computation) = computation
                    && let Some(movement) = computation.target_move
                    && let Ok(next) = crate::features::plugins::model::apply_plugin_category_move(
                        &move_state,
                        &movement,
                    )
                {
                    state.plugins.apply_move_state(next);
                    state.plugins.action_error = None;
                    return persist_ui(state);
                }
            }
            Vec::new()
        }
        Action::PluginRowMeasured { node_key, rect } => {
            let rect = PluginDropRect::from_window(rect);
            let changed = state
                .plugins
                .row_rects
                .get(&node_key)
                .is_none_or(|current| *current != rect);
            if changed {
                state.plugins.row_rects.insert(node_key, rect);
            }
            Vec::new()
        }
        Action::PluginTreeMeasured { rect } => {
            let rect = PluginDropRect::from_window(rect);
            if state.plugins.tree_rect != Some(rect) {
                state.plugins.tree_rect = Some(rect);
            }
            Vec::new()
        }
        Action::PluginToolbarVisibilityToggle { plugin_id, surface } => {
            if state.plugins.plugin(&plugin_id).is_none() {
                return Vec::new();
            }
            let mut flags = state
                .plugins
                .toolbar_visible
                .get(&plugin_id)
                .cloned()
                .unwrap_or_default();
            match surface {
                PluginToolbarSurface::Center => flags.center = !flags.center,
                PluginToolbarSurface::Panel => flags.panel = !flags.panel,
            }
            state.plugins.toolbar_visible.insert(plugin_id, flags);
            persist_ui(state)
        }
        _ => unreachable!("plugins received an action outside its domain"),
    }
}
