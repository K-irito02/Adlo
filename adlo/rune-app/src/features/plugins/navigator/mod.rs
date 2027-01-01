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

mod toolbar;
use toolbar::*;
mod rows;
use rows::*;
mod modes;
use modes::*;
mod overlays;
use overlays::*;

type MenuHandler = Box<dyn Fn(&mut AppState, &mut rune::Tx) + 'static>;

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
