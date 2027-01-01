//! Settings shell, cross-group search, group resets and the General,
//! Workspace, Shortcuts and About pages.

use adlo_protocol::{Language, LanguagePreference, LogLevel, LogMode, ThemeMode};
use rune::{El, ScrollSpec, TextStyle, col, el, icon, row, text, text_input};

use crate::app::state::{AppState, SettingsGroup, ToolId};
use crate::app::update::{Action, dispatch};
use crate::design::theme::AdloTokens;
use crate::features::notifications::{UpdatePhase, format_relative_time};
use crate::features::settings::about::{self, NoticeEntry};
use crate::features::settings::model::{
    self, AboutDialogKind, LogModeKind, RESETTABLE_GROUPS, ResetAllPhase, ShortcutCaptureTarget,
    WorkspaceListKind,
};
use crate::features::settings::search::{self, SearchEntry};
use crate::features::settings::shortcuts::{self, CommandDef, CommandGroup};
use crate::i18n::{format_t, t};
use crate::icons;
use crate::kit::widgets::{Tone, badge, button_sm, card, hint, txt};

/// Main settings page for the selected group.
mod helpers;
use helpers::*;
mod search_view;
use search_view::*;
mod general;
use general::*;
mod workspace;
use workspace::*;
mod shortcuts_view;
use shortcuts_view::*;
mod about_view;
use about_view::*;

pub fn view(state: &AppState, tokens: AdloTokens) -> El {
    let language = state.language;
    let query = state.settings_search.text.trim().to_lowercase();
    let groups: Vec<SettingsGroup> = SettingsGroup::ALL
        .iter()
        .copied()
        .filter(|group| {
            query.is_empty()
                || t(language, group.label_key())
                    .to_lowercase()
                    .contains(&query)
        })
        .collect();
    let active = state.shell.settings_group;
    let toolbar_collapsed = state.shell.toolbar_is_collapsed(ToolId::Settings);
    let mut panel = col()
        .key("settings-panel")
        .role("region")
        .label(t(language, "settings.title").to_string())
        .w_full()
        .h_full()
        .min_h(0.0)
        .gap(0.0)
        .fill(tokens.bg);
    if !toolbar_collapsed {
        let input = text_input(&state.settings_search, TextStyle::new(12.0, 400.0))
            .key("settings-search-input")
            .label(t(language, "settings.searchLabel").to_string())
            .w(120.0)
            .h(18.0)
            .padding(0.0)
            .radius(0.0)
            .fill(rune::Color::TRANSPARENT)
            .border(0.0, rune::Color::TRANSPARENT)
            .color(tokens.text)
            .placeholder(t(language, "settings.search"), tokens.text_muted)
            .on_edit(|s: &mut AppState| &mut s.settings_search)
            .on_mount(|_s: &mut AppState, tx: &mut rune::Tx| {
                tx.focus("settings-search-input", true);
            });
        let nav_label = t(
            language,
            if state.shell.settings_nav_collapsed {
                "settings.navExpand"
            } else {
                "settings.navCollapse"
            },
        );
        let mut context = row()
            .key("settings-context")
            .grow(1.0)
            .min_w(0.0)
            .gap(12.0)
            .items_center()
            .child(
                row()
                    .key("settings-nav-toggle")
                    .role("button")
                    .label(nav_label.to_string())
                    .help(nav_label.to_string())
                    .focusable(true)
                    .size(28.0, 28.0)
                    .items_center()
                    .justify_center()
                    .radius(2.0)
                    .hover_fill(tokens.hover)
                    .press_fill(tokens.pressed)
                    .child(
                        icon(
                            if state.shell.settings_nav_collapsed {
                                &icons::PANEL_LEFT_CLOSE
                            } else {
                                &icons::PANEL_LEFT
                            },
                            14.0,
                        )
                        .color(tokens.text_secondary),
                    )
                    .on_press(|s: &mut AppState| dispatch(s, Action::SettingsNavCollapsedToggle)),
            )
            .child(el().w(1.0).h(16.0).fill(tokens.border_strong));
        if state.settings_search_open {
            context = context.child(
                row()
                    .key("settings-search")
                    .role("search")
                    .label(t(language, "settings.searchLabel").to_string())
                    .w(154.0)
                    .h(28.0)
                    .pl(9.0)
                    .pr(8.0)
                    .py(4.0)
                    .gap(4.0)
                    .items_center()
                    .radius(2.0)
                    .hover_fill(tokens.hover)
                    .child(
                        row()
                            .key("settings-search-toggle")
                            .role("button")
                            .label(t(language, "settings.searchLabel").to_string())
                            .help(t(language, "settings.searchClose").to_string())
                            .focusable(true)
                            .size(12.0, 20.0)
                            .items_center()
                            .justify_center()
                            .child(icon(&icons::SEARCH, 12.0).color(tokens.text_muted))
                            .on_press(|s: &mut AppState| dispatch(s, Action::SettingsSearchToggle)),
                    )
                    .child(input.autofocus()),
            );
        } else {
            context = context.child(
                row()
                    .key("settings-search-toggle")
                    .role("button")
                    .label(t(language, "settings.searchLabel").to_string())
                    .help(t(language, "settings.searchLabel").to_string())
                    .focusable(true)
                    .size(28.0, 28.0)
                    .items_center()
                    .justify_center()
                    .radius(2.0)
                    .hover_fill(tokens.hover)
                    .press_fill(tokens.pressed)
                    .child(icon(&icons::SEARCH, 14.0).color(tokens.text_secondary))
                    .on_press(|s: &mut AppState| dispatch(s, Action::SettingsSearchToggle)),
            );
        }
        let reset_enabled = reset_all_enabled(state);
        let reset_label = t(language, "settingsResetAll");
        let reset = row()
            .key("settings-reset")
            .role("button")
            .label(reset_label.to_string())
            .help(reset_label.to_string())
            .focusable(reset_enabled)
            .disabled(!reset_enabled)
            .h(28.0)
            .px(13.0)
            .items_center()
            .justify_center()
            .radius(2.0)
            .fill(rune::Color::TRANSPARENT)
            .hover_fill(tokens.hover)
            .press_fill(tokens.pressed)
            .child(txt(
                reset_label,
                if reset_enabled {
                    tokens.text_secondary
                } else {
                    tokens.text_muted
                },
                12.0,
                400.0,
            ));
        let reset = if reset_enabled {
            reset.on_press(|s: &mut AppState| dispatch(s, Action::SettingsResetAllOpen))
        } else {
            reset.layer_opacity(0.5)
        };
        panel = panel.child(
            col()
                .key("settings-header")
                .role("toolbar")
                .label(t(language, "settings.title").to_string())
                .w_full()
                .h(41.0)
                .min_h(41.0)
                .child(
                    row()
                        .w_full()
                        .h(40.0)
                        .px(8.0)
                        .gap(4.0)
                        .items_center()
                        .child(context)
                        .child(reset),
                )
                .child(el().w_full().h(1.0).fill(tokens.border_subtle)),
        );
    }

    let mut nav = col()
        .key("settings-nav")
        .role("navigation")
        .label(t(language, "settings.title").to_string())
        .w(160.0)
        .gap(1.0)
        .h_full()
        .min_h(0.0)
        .pt(4.0)
        .pb(8.0)
        .border_sides([0.0, 1.0, 0.0, 0.0], tokens.border_subtle)
        .scroll(ScrollSpec::default())
        .focus_group()
        .focus_group_axis(rune::FocusGroupAxis::Vertical)
        .focus_follows()
        .focus_group_active(format!("settings-nav-{}", active.key()));
    for group in groups.iter().copied() {
        let selected = group == active;
        let label = t(language, group.label_key());
        let mut item = row()
            .key(format!("settings-nav-{}", group.key()))
            .role("button")
            .label(label.to_string())
            .a11y_selected(selected)
            .focusable(true)
            .focus_group_item(true)
            .w_full()
            .h(37.0)
            .padding(0.0)
            .pl(12.0)
            .pr(6.0)
            .gap(4.0)
            .items_center()
            .radius(0.0)
            .fill(if selected {
                tokens.pressed
            } else {
                rune::Color::TRANSPARENT
            })
            .hover_fill(tokens.hover)
            .press_fill(tokens.pressed)
            .child(
                txt(
                    label,
                    if selected {
                        tokens.text
                    } else {
                        tokens.text_secondary
                    },
                    14.0,
                    if selected { 600.0 } else { 400.0 },
                )
                .grow(1.0),
            )
            .on_press(move |s: &mut AppState| dispatch(s, Action::SelectGroup(group)));
        if RESETTABLE_GROUPS.contains(&group) {
            let available = model::group_reset_available(group);
            let at_default = group_at_default(state, group);
            let enabled = available && !at_default;
            let reset_label = format_t(
                language,
                "settingsResetGroupToDefault",
                &[("group", t(language, group.label_key()))],
            );
            let help = if available {
                reset_label
            } else {
                format!(
                    "{} · {}",
                    reset_label,
                    t(language, "settingsResetGroupUnavailable")
                )
            };
            item = item.child(reset_icon_button(
                tokens,
                format!("settings-reset-group-{}", group.key()),
                help,
                enabled,
                22.0,
                move |s| dispatch(s, Action::SettingsResetGroupRequested(group)),
            ));
        }
        nav = nav.child(item);
    }

    let mut content_col = col().gap(0.0).w_full();
    if query.is_empty() && state.settings_search_open && !state.settings_ui.history.is_empty() {
        content_col = content_col.child(search_history_card(state, tokens));
    }
    let page = if !query.is_empty() {
        search_results(state, tokens)
    } else {
        match active {
            SettingsGroup::General => general(state, tokens),
            SettingsGroup::Workspace => workspace(state, tokens),
            SettingsGroup::Shortcuts => shortcuts_page(state, tokens),
            SettingsGroup::About => about_page(state, tokens),
            SettingsGroup::Environment => col()
                .key("settings-anchor-environment-deps")
                .w_full()
                .child(crate::features::environment::view::view(state, tokens)),
            SettingsGroup::Terminal => col()
                .key("settings-anchor-terminal-wsl")
                .w_full()
                .child(crate::features::settings::wsl::view(state, tokens)),
            SettingsGroup::Storage => crate::features::settings::storage::view(state, tokens),
            SettingsGroup::Browser => crate::features::settings::browser::view(state, tokens),
            SettingsGroup::OpenMethod => {
                crate::features::settings::browser::open_method_view(state, tokens)
            }
            SettingsGroup::Network => crate::features::network::view::view(state, tokens),
            SettingsGroup::Dsh => crate::features::harness::view::view(
                state,
                tokens,
                crate::features::harness::HarnessKind::Dsh,
            ),
            SettingsGroup::Opencode => crate::features::harness::view::view(
                state,
                tokens,
                crate::features::harness::HarnessKind::Opencode,
            ),
        }
    };
    content_col = content_col.child(page);

    let mut body = row()
        .key("settings-body")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .min_w(0.0)
        .fill(tokens.bg);
    if !state.shell.settings_nav_collapsed {
        body = body.child(nav);
    }
    let mut host = col()
        .key("settings-content-host")
        .role("group")
        .label(t(language, "settings.title").to_string())
        .grow(1.0)
        .min_w(0.0)
        .min_h(0.0)
        .h_full()
        .scroll_x();
    if let Some(dialog) = reset_dialog(state, tokens) {
        host = host.child(dialog);
    } else if let Some(kind) = state.settings_ui.about_dialog {
        host = host.child(about_dialog(state, tokens, kind));
    }
    host = host.child(
        col()
            .key("settings-content")
            .role("main")
            .label(t(language, "settings.title").to_string())
            .w(280.0)
            .min_w(280.0)
            .grow(1.0)
            .shrink()
            .scroll(ScrollSpec::default())
            .child(content_col),
    );
    body = body.child(host);
    panel.child(body)
}
