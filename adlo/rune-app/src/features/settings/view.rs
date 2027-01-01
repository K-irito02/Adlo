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
use crate::kit::widgets::{Tone, badge, button_sm, card, hint, section_title, txt};

fn reset_icon_button(
    tokens: AdloTokens,
    key: impl Into<String>,
    label: String,
    enabled: bool,
    size: f32,
    handler: impl Fn(&mut AppState) + 'static,
) -> El {
    let key = key.into();
    let button = row()
        .key(key)
        .role("button")
        .label(label.clone())
        .help(label)
        .focusable(enabled)
        .disabled(!enabled)
        .size(size, size)
        .items_center()
        .justify_center()
        .radius(2.0)
        .fill(rune::Color::TRANSPARENT)
        .hover_fill(tokens.hover)
        .press_fill(tokens.pressed)
        .layer_opacity(if enabled { 1.0 } else { 0.45 })
        .child(
            icon(&icons::REFRESH, (size * 0.55).max(12.0)).color(if enabled {
                tokens.text_secondary
            } else {
                tokens.text_muted
            }),
        );
    if enabled {
        button.on_press(handler)
    } else {
        button
    }
}

fn option_row(
    tokens: AdloTokens,
    key: &str,
    label: String,
    selected: bool,
    handler: impl Fn(&mut AppState) + 'static,
) -> El {
    let foreground = if selected {
        tokens.accent
    } else {
        tokens.text_secondary
    };
    row()
        .key(key)
        .role("button")
        .label(label.clone())
        .a11y_selected(selected)
        .focusable(true)
        .w_full()
        .h(26.0)
        .min_h(26.0)
        .padding(6.0)
        .items_center()
        .radius(3.0)
        .fill(if selected {
            tokens.accent_soft
        } else {
            tokens.surface
        })
        .border(
            1.0,
            if selected {
                tokens.accent
            } else {
                tokens.border_subtle
            },
        )
        .hover_fill(tokens.hover)
        .press_fill(tokens.pressed)
        .on_press(handler)
        .child(txt(
            label,
            foreground,
            12.0,
            if selected { 600.0 } else { 400.0 },
        ))
}

fn anchor_row(
    tokens: AdloTokens,
    group: SettingsGroup,
    anchor: &str,
    reset_key: Option<(&'static str, String, bool, Action)>,
    body: El,
) -> El {
    let mut row_el = row()
        .key(format!("settings-anchor-{}-{}", group.key(), anchor))
        .role("group")
        .label(anchor.to_string())
        .w_full()
        .gap(6.0)
        .items_start();
    if let Some((key, label, enabled, action)) = reset_key {
        row_el = row_el.child(reset_icon_button(
            tokens,
            key,
            label,
            enabled,
            22.0,
            move |s| dispatch(s, action.clone()),
        ));
    }
    row_el.child(col().grow(1.0).min_w(0.0).gap(4.0).child(body))
}

fn status_cards(state: &AppState, tokens: AdloTokens, language: Language) -> Option<El> {
    if let Some(error) = &state.preferences_error {
        Some(
            card(tokens, "settings-preferences-error-card")
                .child(txt(
                    t(language, "common.unavailable"),
                    tokens.danger,
                    12.0,
                    600.0,
                ))
                .child(hint(tokens, error.clone()))
                .child(button_sm::<AppState>(
                    tokens,
                    "settings-preferences-retry",
                    t(language, "common.retry"),
                    false,
                    true,
                    |s| dispatch(s, Action::RetryBootstrap),
                )),
        )
    } else if !state.preferences_loaded {
        Some(
            col()
                .key("settings-general-loading")
                .child(hint(tokens, t(language, "common.loading"))),
        )
    } else {
        None
    }
}

fn terminal_at_default(state: &AppState) -> bool {
    state.terminal.wsl_detection_result.is_none()
        && !state.terminal.wsl_detection_failed
        && state.terminal.wsl_injected_profiles.is_empty()
}

fn group_at_default(state: &AppState, group: SettingsGroup) -> bool {
    model::settings_group_at_default(&state.preferences, group, terminal_at_default(state))
}

fn reset_all_enabled(state: &AppState) -> bool {
    state.preferences_loaded
        && [
            SettingsGroup::General,
            SettingsGroup::Workspace,
            SettingsGroup::Shortcuts,
            SettingsGroup::OpenMethod,
        ]
        .iter()
        .any(|group| !group_at_default(state, *group))
}

/// Main settings page for the selected group.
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
            other => placeholder(state, tokens, other),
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

fn search_history_card(state: &AppState, tokens: AdloTokens) -> El {
    let language = state.language;
    let mut card_el = col()
        .key("settings-search-history")
        .role("group")
        .label(t(language, "settingsSearchHistory").to_string())
        .w(210.0)
        .gap(4.0)
        .padding(8.0)
        .radius(6.0)
        .fill(tokens.surface)
        .border(1.0, tokens.border)
        .child(
            row()
                .w_full()
                .items_center()
                .justify_between()
                .child(txt(
                    t(language, "settingsSearchHistory"),
                    tokens.text_secondary,
                    11.0,
                    500.0,
                ))
                .child(
                    row()
                        .key("settings-search-history-clear")
                        .role("button")
                        .label(t(language, "settingsSearchHistoryClear").to_string())
                        .focusable(true)
                        .h(20.0)
                        .px(6.0)
                        .items_center()
                        .radius(2.0)
                        .hover_fill(tokens.hover)
                        .child(txt(
                            t(language, "settingsSearchHistoryClear"),
                            tokens.text_secondary,
                            11.0,
                            400.0,
                        ))
                        .on_press(|s: &mut AppState| {
                            dispatch(s, Action::SettingsSearchHistoryClear)
                        }),
                ),
        );
    for (index, item) in state.settings_ui.history.iter().enumerate() {
        let value = item.clone();
        let remove_value = value.clone();
        let remove_label = format_t(
            language,
            "settingsSearchHistoryRemoveLabel",
            &[("name", &value)],
        );
        card_el = card_el.child(
            row()
                .key(format!("settings-search-history-item-{index}"))
                .role("button")
                .label(value.clone())
                .focusable(true)
                .w(190.0)
                .h(24.0)
                .items_center()
                .gap(4.0)
                .px(4.0)
                .radius(2.0)
                .hover_fill(tokens.hover)
                .child(
                    txt(value.clone(), tokens.text, 12.0, 400.0)
                        .grow(1.0)
                        .truncate(),
                )
                .on_press(move |s: &mut AppState| {
                    dispatch(s, Action::SettingsSearchHistoryPick(value.clone()))
                })
                .child(
                    row()
                        .key(format!("settings-search-history-remove-{index}"))
                        .role("button")
                        .label(remove_label)
                        .help(t(language, "settingsSearchHistoryRemoveTitle").to_string())
                        .focusable(true)
                        .size(18.0, 18.0)
                        .items_center()
                        .justify_center()
                        .radius(2.0)
                        .hover_fill(tokens.hover)
                        .child(icon(&icons::TRASH, 11.0).color(tokens.text_muted))
                        .on_press(move |s: &mut AppState| {
                            dispatch(s, Action::SettingsSearchHistoryRemove(remove_value.clone()))
                        }),
                ),
        );
    }
    card_el
}

fn search_results(state: &AppState, tokens: AdloTokens) -> El {
    let language = state.language;
    let index = search::build_index(language, &state.preferences);
    let entries = search::filter_index(&index, &state.settings_search.text);
    let mut results = col()
        .key("settings-search-results")
        .w_full()
        .gap(2.0)
        .padding(12.0);
    if entries.is_empty() {
        return results
            .child(hint(tokens, t(language, "settings.searchEmpty")).key("settings-search-empty"));
    }
    let selected = state
        .settings_ui
        .search_index
        .min(entries.len().saturating_sub(1));
    for (position, entry) in entries.iter().enumerate() {
        results = results.child(search_result_row(
            state,
            tokens,
            entry,
            position == selected,
        ));
    }
    results
}

fn search_result_row(
    state: &AppState,
    tokens: AdloTokens,
    entry: &SearchEntry,
    selected: bool,
) -> El {
    let language = state.language;
    let query = state.settings_search.text.clone();
    let group = entry.group;
    let anchor = entry.anchor.clone();
    let is_group = entry.is_group;
    let detail = search::matched_detail(entry, &query);
    let mut row_el = row()
        .key(entry.result_key())
        .role("button")
        .label(entry.label.clone())
        .a11y_selected(selected)
        .focusable(true)
        .w_full()
        .gap(8.0)
        .padding(6.0)
        .items_center()
        .radius(4.0)
        .fill(if selected {
            tokens.pressed
        } else {
            rune::Color::TRANSPARENT
        })
        .hover_fill(tokens.hover)
        .press_fill(tokens.pressed)
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(2.0)
                .child(txt(entry.label.clone(), tokens.text, 12.0, 500.0))
                .child(txt(
                    t(language, group.label_key()),
                    tokens.text_muted,
                    10.0,
                    400.0,
                )),
        );
    if let Some(detail) = detail {
        row_el = row_el.child(txt(detail, tokens.text_secondary, 11.0, 400.0).truncate());
    }
    row_el.on_press(move |s: &mut AppState| {
        dispatch(
            s,
            Action::SettingsSearchActivate {
                group,
                anchor: anchor.clone(),
                is_group,
            },
        )
    })
}

fn placeholder(state: &AppState, tokens: AdloTokens, group: SettingsGroup) -> El {
    col()
        .key(format!("settings-page-{}", group.key()))
        .role("region")
        .label(group.label_key().to_string())
        .w_full()
        .gap(8.0)
        .padding(12.0)
        .child(section_title(tokens, t(state.language, group.label_key())))
        .child(hint(tokens, t(state.language, "settings.placeholder")))
        .child(badge(
            tokens,
            "settings-placeholder-badge",
            t(state.language, "shell.placeholder"),
            Tone::Neutral,
        ))
}

fn reset_dialog(state: &AppState, tokens: AdloTokens) -> Option<El> {
    let language = state.language;
    if let Some(group) = state.settings_ui.reset_group_pending {
        let group_label = t(language, group.label_key());
        let title = format_t(
            language,
            "settingsResetGroupConfirmTitle",
            &[("group", group_label)],
        );
        let message = format_t(
            language,
            "settingsResetGroupConfirmMessage",
            &[("group", group_label)],
        );
        return Some(
            col()
                .key("settings-reset-group-dialog")
                .role("dialog")
                .label(title.clone())
                .w(210.0)
                .gap(8.0)
                .padding(10.0)
                .fill(tokens.surface_raised)
                .border(1.0, tokens.border_strong)
                .child(txt(title, tokens.text, 13.0, 600.0))
                .child(hint(tokens, message))
                .child(
                    row()
                        .gap(6.0)
                        .items_center()
                        .child(button_sm::<AppState>(
                            tokens,
                            "settings-reset-group-cancel",
                            t(language, "common.cancel"),
                            false,
                            true,
                            |s| dispatch(s, Action::SettingsResetGroupCancelled),
                        ))
                        .child(button_sm::<AppState>(
                            tokens,
                            "settings-reset-group-confirm",
                            t(language, "settingsResetAllConfirmAction"),
                            true,
                            true,
                            |s| dispatch(s, Action::SettingsResetGroupConfirmed),
                        )),
                ),
        );
    }
    if state.settings_ui.reset_all_open {
        let running = matches!(
            state.settings_ui.reset_all_phase,
            ResetAllPhase::Running { .. }
        );
        let title = t(language, "settingsResetConfirmTitle");
        let mut dialog = col()
            .key("settings-reset-all-dialog")
            .role("dialog")
            .label(title.to_string())
            .w(210.0)
            .gap(6.0)
            .padding(10.0)
            .fill(tokens.surface_raised)
            .border(1.0, tokens.border_strong)
            .child(txt(title, tokens.text, 13.0, 600.0))
            .child(hint(tokens, t(language, "settingsResetAllConfirmMessage")))
            .child(txt(
                t(language, "settingsResetAllPlanTitle"),
                tokens.text_secondary,
                11.0,
                500.0,
            ));
        for step in model::RESET_ALL_ORDER {
            let label = t(language, step.target.label_key());
            let status = if step.available {
                t(language, "settingsResetAllStepReady")
            } else {
                t(language, "settingsResetAllStepUnavailable")
            };
            dialog = dialog.child(
                row()
                    .key(format!("settings-reset-all-step-{}", step.target.key()))
                    .w_full()
                    .h(22.0)
                    .gap(6.0)
                    .items_center()
                    .child(txt(label, tokens.text, 11.0, 500.0).grow(1.0))
                    .child(txt(status, tokens.text_muted, 10.0, 400.0)),
            );
        }
        match &state.settings_ui.reset_all_phase {
            ResetAllPhase::Idle => {}
            ResetAllPhase::Running { target } => {
                dialog = dialog.child(row().key("settings-reset-all-progress").child(txt(
                    format_t(
                        language,
                        "settingsResetAllProgress",
                        &[("group", t(language, target.label_key()))],
                    ),
                    tokens.text_secondary,
                    11.0,
                    400.0,
                )));
            }
            ResetAllPhase::Finished(summary) => {
                let done = summary
                    .done
                    .iter()
                    .map(|target| t(language, target.label_key()))
                    .collect::<Vec<_>>()
                    .join("、");
                let skipped = summary
                    .skipped
                    .iter()
                    .map(|target| t(language, target.label_key()))
                    .collect::<Vec<_>>()
                    .join("、");
                if !done.is_empty() {
                    dialog = dialog.child(row().key("settings-reset-all-summary").child(txt(
                        format_t(language, "settingsResetAllDoneList", &[("groups", &done)]),
                        tokens.success,
                        11.0,
                        500.0,
                    )));
                }
                if let Some(failed) = summary.failed {
                    let reason = summary.error.clone().unwrap_or_default();
                    dialog = dialog.child(row().key("settings-reset-all-failed").child(txt(
                        format_t(
                            language,
                            "settingsResetAllFailedSummaryNoDone",
                            &[
                                ("group", t(language, failed.label_key())),
                                ("reason", &reason),
                            ],
                        ),
                        tokens.danger,
                        11.0,
                        500.0,
                    )));
                }
                if !skipped.is_empty() {
                    dialog = dialog.child(row().key("settings-reset-all-skipped").child(txt(
                        format_t(
                            language,
                            "settingsResetAllSkippedNote",
                            &[("groups", &skipped)],
                        ),
                        tokens.text_secondary,
                        11.0,
                        400.0,
                    )));
                }
            }
        }
        let finished = matches!(
            state.settings_ui.reset_all_phase,
            ResetAllPhase::Finished(_)
        );
        let cancel_label = if finished {
            t(language, "aboutClose")
        } else {
            t(language, "common.cancel")
        };
        let cancel = row()
            .key("settings-reset-all-cancel")
            .role("button")
            .label(cancel_label.to_string())
            .focusable(!running)
            .disabled(running)
            .h(26.0)
            .px(8.0)
            .items_center()
            .justify_center()
            .radius(2.0)
            .hover_fill(tokens.hover)
            .layer_opacity(if running { 0.5 } else { 1.0 })
            .child(txt(cancel_label, tokens.text_secondary, 11.0, 500.0));
        let cancel = if running {
            cancel
        } else {
            cancel.on_press(|s: &mut AppState| dispatch(s, Action::SettingsResetAllClose))
        };
        let mut actions = row().gap(6.0).items_center().child(cancel);
        if !running && !finished {
            actions = actions.child(button_sm::<AppState>(
                tokens,
                "settings-reset-all-confirm",
                t(language, "settingsResetAllConfirmAction"),
                true,
                true,
                |s| dispatch(s, Action::SettingsResetAllConfirm),
            ));
        }
        return Some(dialog.child(actions));
    }
    None
}

fn general(state: &AppState, tokens: AdloTokens) -> El {
    let language = state.language;
    let prefs = &state.preferences;
    let mut page = col()
        .key("settings-general")
        .role("region")
        .label(t(language, "settings.group.general").to_string())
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
                    "settings-general-reset-group",
                    format_t(
                        language,
                        "settingsResetGroupToDefault",
                        &[("group", t(language, "settings.group.general"))],
                    ),
                    !group_at_default(state, SettingsGroup::General),
                    22.0,
                    |s| {
                        dispatch(
                            s,
                            Action::SettingsResetGroupRequested(SettingsGroup::General),
                        )
                    },
                ))
                .child(txt(
                    t(language, "settings.group.general").to_string(),
                    tokens.text,
                    13.0,
                    600.0,
                )),
        );
    if let Some(status) = status_cards(state, tokens, language) {
        page = page.child(status);
    }

    // Theme.
    let mut theme_options = col().w_full().gap(4.0);
    for mode in [ThemeMode::System, ThemeMode::Light, ThemeMode::Dark] {
        let selected = state.theme_mode == mode;
        let key = match mode {
            ThemeMode::System => "theme-system",
            ThemeMode::Light => "theme-light",
            ThemeMode::Dark => "theme-dark",
        };
        let label = match mode {
            ThemeMode::System => t(language, "theme.system"),
            ThemeMode::Light => t(language, "theme.light"),
            ThemeMode::Dark => t(language, "theme.dark"),
        };
        theme_options = theme_options.child(option_row(
            tokens,
            key,
            label.to_string(),
            selected,
            move |s| {
                dispatch(s, Action::ThemeSelected(mode));
            },
        ));
    }
    page = page.child(
        card(tokens, "settings-theme-card").child(anchor_row(
            tokens,
            SettingsGroup::General,
            "theme",
            Some((
                "settings-general-reset-theme",
                format_t(
                    language,
                    "settingsResetGroupToDefault",
                    &[("group", t(language, "settingsTheme"))],
                ),
                prefs.theme_mode != ThemeMode::System,
                Action::SettingsResetRow(model::SettingsRow::Theme),
            )),
            col()
                .w_full()
                .gap(4.0)
                .child(txt(
                    t(language, "settingsTheme"),
                    tokens.text_secondary,
                    12.0,
                    500.0,
                ))
                .child(hint(tokens, t(language, "settingsThemeDesc")))
                .child(theme_options),
        )),
    );

    // Language (system / zh-CN / en-US).
    let mut language_options = col().w_full().gap(4.0);
    for choice in [
        LanguagePreference::System,
        LanguagePreference::ZhCn,
        LanguagePreference::EnUs,
    ] {
        let selected = prefs.language == choice;
        let key = match choice {
            LanguagePreference::System => "language-system",
            LanguagePreference::ZhCn => "language-zh-CN",
            LanguagePreference::EnUs => "language-en-US",
        };
        let label = match choice {
            LanguagePreference::System => t(language, "languageSystem").to_string(),
            LanguagePreference::ZhCn => "简体中文".to_string(),
            LanguagePreference::EnUs => "English".to_string(),
        };
        language_options =
            language_options.child(option_row(tokens, key, label, selected, move |s| {
                dispatch(s, Action::LanguagePreferenceSelected(choice))
            }));
    }
    page = page.child(
        card(tokens, "settings-language-card").child(anchor_row(
            tokens,
            SettingsGroup::General,
            "language",
            Some((
                "settings-general-reset-language",
                format_t(
                    language,
                    "settingsResetGroupToDefault",
                    &[("group", t(language, "settingsLanguage"))],
                ),
                prefs.language != LanguagePreference::System,
                Action::SettingsResetRow(model::SettingsRow::Language),
            )),
            col()
                .w_full()
                .gap(4.0)
                .child(txt(
                    t(language, "settingsLanguage"),
                    tokens.text_secondary,
                    12.0,
                    500.0,
                ))
                .child(hint(tokens, t(language, "settingsLanguageDesc")))
                .child(language_options),
        )),
    );

    // Log level.
    let mut log_options = col().w_full().gap(3.0);
    for level in [
        LogLevel::Error,
        LogLevel::Warn,
        LogLevel::Info,
        LogLevel::Debug,
        LogLevel::Trace,
    ] {
        let selected = prefs.log_level == level;
        let key = format!("settings-log-level-{}", level.as_str());
        log_options = log_options.child(option_row(
            tokens,
            &key,
            level.as_str().to_string(),
            selected,
            move |s| dispatch(s, Action::SettingsLogLevelSelected(level)),
        ));
    }
    page = page.child(
        card(tokens, "settings-log-level-card").child(anchor_row(
            tokens,
            SettingsGroup::General,
            "logLevel",
            Some((
                "settings-general-reset-log-level",
                format_t(
                    language,
                    "settingsResetGroupToDefault",
                    &[("group", t(language, "settingsLogLevel"))],
                ),
                prefs.log_level != LogLevel::Info,
                Action::SettingsResetRow(model::SettingsRow::LogLevel),
            )),
            col()
                .w_full()
                .gap(4.0)
                .child(txt(
                    t(language, "settingsLogLevel"),
                    tokens.text_secondary,
                    12.0,
                    500.0,
                ))
                .child(hint(tokens, t(language, "settingsLogLevelDesc")))
                .child(log_options),
        )),
    );

    // Terminal / debug log modes.
    for (kind, title_key, desc_key, anchor, value, reset_key, reset_enabled, prefix, row_enum) in [
        (
            LogModeKind::Terminal,
            "settingsTerminalLogMode",
            "settingsTerminalLogModeDesc",
            "terminalLogMode",
            prefs.terminal_log_mode,
            "settings-general-reset-terminal-log-mode",
            prefs.terminal_log_mode != LogMode::Overwrite,
            "settings-terminal-log-mode",
            model::SettingsRow::TerminalLogMode,
        ),
        (
            LogModeKind::Debug,
            "settingsDebugLogMode",
            "settingsDebugLogModeDesc",
            "debugLogMode",
            prefs.debug_log_mode,
            "settings-general-reset-debug-log-mode",
            prefs.debug_log_mode != LogMode::Overwrite,
            "settings-debug-log-mode",
            model::SettingsRow::DebugLogMode,
        ),
    ] {
        let mut options = col().w_full().gap(3.0);
        for mode in [LogMode::Overwrite, LogMode::Append, LogMode::Multi] {
            let selected = value == mode;
            let key = format!("{prefix}-{}", mode.as_str());
            let label = match mode {
                LogMode::Overwrite => t(language, "settingsLogModeOverwrite"),
                LogMode::Append => t(language, "settingsLogModeAppend"),
                LogMode::Multi => t(language, "settingsLogModeMulti"),
            };
            options = options.child(option_row(
                tokens,
                &key,
                label.to_string(),
                selected,
                move |s| dispatch(s, Action::SettingsLogModeSelected { kind, mode }),
            ));
        }
        page = page.child(
            card(
                tokens,
                if kind == LogModeKind::Terminal {
                    "settings-terminal-log-mode-card"
                } else {
                    "settings-debug-log-mode-card"
                },
            )
            .child(anchor_row(
                tokens,
                SettingsGroup::General,
                anchor,
                Some((
                    reset_key,
                    format_t(
                        language,
                        "settingsResetGroupToDefault",
                        &[("group", t(language, title_key))],
                    ),
                    reset_enabled,
                    Action::SettingsResetRow(row_enum),
                )),
                col()
                    .w_full()
                    .gap(4.0)
                    .child(txt(
                        t(language, title_key),
                        tokens.text_secondary,
                        12.0,
                        500.0,
                    ))
                    .child(hint(tokens, t(language, desc_key)))
                    .child(options),
            )),
        );
    }
    page = page.child(
        row()
            .key("settings-log-apply-note")
            .child(hint(tokens, t(language, "settingsLogApplyNote"))),
    );

    // Fonts (saved placeholders; truthful disabled styling/note since Rune
    // cannot apply custom fonts yet).
    let mut fonts_card = card(tokens, "settings-fonts-card").child(
        row()
            .key("settings-fonts-note")
            .gap(6.0)
            .items_center()
            .child(badge(
                tokens,
                "settings-fonts-inactive-badge",
                t(language, "settingsFontsInactive"),
                Tone::Warning,
            ))
            .child(
                hint(tokens, t(language, "settingsFontNote"))
                    .grow(1.0)
                    .min_w(0.0),
            ),
    );
    let font_rows = [
        (
            "ui",
            "settingsFontUi",
            "settingsFontUiDesc",
            "fontUi",
            "settings-general-reset-font-ui",
            model::SettingsRow::FontUi,
            prefs.fonts.ui_font.clone(),
        ),
        (
            "code",
            "settingsFontCode",
            "settingsFontCodeDesc",
            "fontCode",
            "settings-general-reset-font-code",
            model::SettingsRow::FontCode,
            prefs.fonts.code_font.clone(),
        ),
        (
            "terminal",
            "settingsFontTerminal",
            "settingsFontTerminalDesc",
            "fontTerminal",
            "settings-general-reset-font-terminal",
            model::SettingsRow::FontTerminal,
            prefs.fonts.terminal_font.clone(),
        ),
    ];
    for (index, (slug, title_key, desc_key, anchor, reset_key, row_enum, value)) in
        font_rows.into_iter().enumerate()
    {
        let input = text_input(
            &state.settings_ui.font_drafts[index],
            TextStyle::new(12.0, 400.0),
        )
        .key(format!("settings-general-font-{slug}"))
        .label(t(language, title_key).to_string())
        .w_full()
        .h(24.0)
        .padding(4.0)
        .radius(2.0)
        .fill(tokens.input_bg)
        .border(1.0, tokens.border)
        .color(tokens.text)
        .placeholder(t(language, "settingsFontDefault"), tokens.text_muted)
        .on_edit(move |s: &mut AppState| &mut s.settings_ui.font_drafts[index])
        .on_submit(move |s: &mut AppState, _tx: &mut rune::Tx| {
            dispatch(s, Action::SettingsFontCommit(index));
        });
        fonts_card = fonts_card.child(anchor_row(
            tokens,
            SettingsGroup::General,
            anchor,
            Some((
                reset_key,
                format_t(
                    language,
                    "settingsResetGroupToDefault",
                    &[("group", t(language, title_key))],
                ),
                !value.is_empty(),
                Action::SettingsResetRow(row_enum),
            )),
            col()
                .w_full()
                .gap(4.0)
                .child(txt(
                    t(language, title_key),
                    tokens.text_secondary,
                    12.0,
                    500.0,
                ))
                .child(hint(tokens, t(language, desc_key)))
                .child(input),
        ));
    }
    page = page.child(fonts_card);
    page
}

fn workspace(state: &AppState, tokens: AdloTokens) -> El {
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
fn workspace_list_card(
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

fn small_action(
    tokens: AdloTokens,
    key: String,
    glyph: String,
    label: String,
    enabled: bool,
    handler: impl Fn(&mut AppState) + 'static,
) -> El {
    let button = row()
        .key(key)
        .role("button")
        .label(label.clone())
        .help(label)
        .focusable(enabled)
        .disabled(!enabled)
        .size(22.0, 22.0)
        .items_center()
        .justify_center()
        .radius(2.0)
        .hover_fill(tokens.hover)
        .press_fill(tokens.pressed)
        .layer_opacity(if enabled { 1.0 } else { 0.4 })
        .child(txt(
            glyph,
            if enabled {
                tokens.text_secondary
            } else {
                tokens.text_muted
            },
            11.0,
            600.0,
        ));
    if enabled {
        button.on_press(handler)
    } else {
        button
    }
}

fn shortcuts_page(state: &AppState, tokens: AdloTokens) -> El {
    let language = state.language;
    let prefs = &state.preferences;
    let query = state.settings_ui.shortcut_search.text.clone();
    let capturing_search = matches!(
        state
            .settings_ui
            .shortcut_capture
            .as_ref()
            .map(|capture| &capture.target),
        Some(ShortcutCaptureTarget::Search)
    );
    let mut page = col()
        .key("settings-shortcuts")
        .role("region")
        .label(t(language, "settings.group.shortcuts").to_string())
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
                    "settings-shortcuts-reset-all",
                    format_t(
                        language,
                        "settingsResetGroupToDefault",
                        &[("group", t(language, "settings.group.shortcuts"))],
                    ),
                    !shortcuts::keybinds_at_default(prefs),
                    22.0,
                    |s| {
                        dispatch(
                            s,
                            Action::SettingsResetGroupRequested(SettingsGroup::Shortcuts),
                        )
                    },
                ))
                .child(txt(
                    t(language, "settings.group.shortcuts").to_string(),
                    tokens.text,
                    13.0,
                    600.0,
                )),
        );
    if let Some(status) = status_cards(state, tokens, language) {
        page = page.child(status);
    }

    // Search toolbar + keypress capture button.
    let search_input = text_input(
        &state.settings_ui.shortcut_search,
        TextStyle::new(12.0, 400.0),
    )
    .key("settings-shortcuts-search")
    .label(t(language, "settingsShortcutsSearchLabel").to_string())
    .grow(1.0)
    .min_w(0.0)
    .h(24.0)
    .padding(4.0)
    .radius(2.0)
    .fill(tokens.input_bg)
    .border(1.0, tokens.border)
    .color(tokens.text)
    .placeholder(
        if capturing_search {
            t(language, "settingsShortcutsSearchCapturing")
        } else {
            t(language, "settingsShortcutsSearchLabel")
        },
        tokens.text_muted,
    )
    .on_edit(|s: &mut AppState| &mut s.settings_ui.shortcut_search);
    let toolbar = row()
        .key("settings-shortcuts-toolbar")
        .w(190.0)
        .gap(4.0)
        .items_center()
        .child(search_input)
        .child(
            row()
                .key("settings-shortcuts-search-capture")
                .role("button")
                .label(t(language, "settingsShortcutsSearchByKeypress").to_string())
                .help(t(language, "settingsShortcutsSearchByKeypress").to_string())
                .a11y_selected(capturing_search)
                .focusable(true)
                .size(24.0, 24.0)
                .items_center()
                .justify_center()
                .radius(2.0)
                .fill(if capturing_search {
                    tokens.accent_soft
                } else {
                    rune::Color::TRANSPARENT
                })
                .hover_fill(tokens.hover)
                .child(icon(&icons::SEARCH, 12.0).color(tokens.text_secondary))
                .on_press(|s: &mut AppState| {
                    dispatch(s, Action::SettingsShortcutCaptureStart("__search__".into()));
                }),
        );
    page = page.child(toolbar);
    if let Some(capture) = &state.settings_ui.shortcut_capture {
        let target_label = match &capture.target {
            ShortcutCaptureTarget::Search => {
                t(language, "settingsShortcutsSearchLabel").to_string()
            }
            ShortcutCaptureTarget::Command(id) => shortcuts::command(id)
                .map(|command| t(language, command.title_key).to_string())
                .unwrap_or_else(|| id.clone()),
        };
        let preview = if capture.preview.is_empty() {
            t(language, "settingsShortcutsPressKeys").to_string()
        } else {
            capture.preview.clone()
        };
        page = page.child(
            row()
                .key("settings-shortcuts-capturing")
                .w_full()
                .gap(6.0)
                .items_center()
                .padding(6.0)
                .radius(3.0)
                .fill(tokens.accent_soft)
                .child(
                    txt(
                        format!("{target_label}: {preview}"),
                        tokens.accent,
                        11.0,
                        500.0,
                    )
                    .key("settings-shortcuts-capture-preview")
                    .grow(1.0),
                )
                .child(
                    row()
                        .key("settings-shortcuts-capture-cancel")
                        .role("button")
                        .label(t(language, "common.cancel").to_string())
                        .focusable(true)
                        .h(20.0)
                        .px(6.0)
                        .items_center()
                        .radius(2.0)
                        .hover_fill(tokens.hover)
                        .child(txt(
                            t(language, "common.cancel"),
                            tokens.text_secondary,
                            11.0,
                            400.0,
                        ))
                        .on_press(|s: &mut AppState| {
                            dispatch(s, Action::SettingsShortcutCaptureCancel)
                        }),
                ),
        );
    }
    if let Some(warning) = &state.settings_ui.shortcut_warning {
        page = page.child(
            row()
                .key("settings-shortcuts-warning")
                .role("status")
                .label(warning.clone())
                .w_full()
                .padding(6.0)
                .radius(3.0)
                .fill(tokens.warning_soft)
                .child(txt(warning.clone(), tokens.warning, 11.0, 500.0).wrap()),
        );
    }

    let active_id = match state
        .settings_ui
        .shortcut_capture
        .as_ref()
        .map(|c| &c.target)
    {
        Some(ShortcutCaptureTarget::Command(id)) => Some(id.clone()),
        _ => None,
    };
    let mut rendered = 0usize;
    for group in CommandGroup::ALL {
        let commands: Vec<&CommandDef> = shortcuts::DEFAULT_COMMANDS
            .iter()
            .filter(|command| command.group == group)
            .filter(|command| {
                shortcuts::matches_shortcut_query(
                    command,
                    prefs,
                    t(language, command.title_key),
                    &query,
                )
            })
            .collect();
        if commands.is_empty() {
            continue;
        }
        rendered += commands.len();
        let group_default = shortcuts::is_group_at_default(prefs, group);
        let mut section = col()
            .key(format!("settings-shortcuts-group-{}", group.key()))
            .w_full()
            .gap(4.0);
        section = section.child(
            row()
                .w_full()
                .gap(6.0)
                .items_center()
                .child(reset_icon_button(
                    tokens,
                    format!("settings-shortcuts-reset-group-{}", group.key()),
                    format_t(
                        language,
                        "settingsResetGroupToDefault",
                        &[("group", t(language, group.label_key()))],
                    ),
                    !group_default,
                    22.0,
                    move |s| {
                        dispatch(s, Action::SettingsShortcutResetGroup(group));
                    },
                ))
                .child(txt(
                    t(language, group.label_key()).to_string(),
                    tokens.text_secondary,
                    12.0,
                    500.0,
                )),
        );
        let mut card = card(tokens, &format!("settings-shortcuts-card-{}", group.key()))
            .gap(2.0)
            .padding(8.0);
        for command in commands {
            let id = command.id.to_string();
            let current = shortcuts::effective_binding(prefs, command.id);
            let default_binding = command.default_keybind.unwrap_or("none").to_string();
            let is_default = current == default_binding;
            let title = t(language, command.title_key).to_string();
            let recording = active_id.as_deref() == Some(command.id);
            let control_label = if recording {
                t(language, "settingsShortcutsPressKeys").to_string()
            } else if current == "none" {
                t(language, "settingsShortcutsUnassigned").to_string()
            } else {
                shortcuts::format_keybind(&current)
            };
            let reset_label = format_t(
                language,
                "settingsShortcutsResetOneFor",
                &[("name", &title)],
            );
            let press_id = id.clone();
            let reset_id = id.clone();
            let command_row = row()
                .key(format!("settings-shortcuts-row-{}", command.id))
                .w(190.0)
                .h(28.0)
                .gap(4.0)
                .items_center()
                .child(
                    txt(title.clone(), tokens.text, 12.0, 400.0)
                        .grow(1.0)
                        .min_w(0.0)
                        .truncate(),
                )
                .child(
                    row()
                        .key(format!("settings-shortcuts-reset-{}", command.id))
                        .role("button")
                        .label(reset_label.clone())
                        .help(reset_label)
                        .focusable(!is_default)
                        .disabled(is_default)
                        .size(20.0, 20.0)
                        .items_center()
                        .justify_center()
                        .radius(2.0)
                        .hover_fill(tokens.hover)
                        .layer_opacity(if is_default { 0.35 } else { 1.0 })
                        .child(icon(&icons::REFRESH, 11.0).color(tokens.text_secondary))
                        .on_press(move |s: &mut AppState| {
                            dispatch(s, Action::SettingsShortcutResetOne(reset_id.clone()));
                        }),
                )
                .child(
                    row()
                        .key(format!("settings-shortcuts-keybind-{}", command.id))
                        .role("button")
                        .label(control_label.clone())
                        .a11y_selected(recording)
                        .focusable(true)
                        .min_w(62.0)
                        .h(22.0)
                        .px(6.0)
                        .items_center()
                        .justify_center()
                        .radius(3.0)
                        .fill(if recording {
                            tokens.accent_soft
                        } else {
                            tokens.surface_raised
                        })
                        .border(
                            1.0,
                            if recording {
                                tokens.accent
                            } else {
                                tokens.border
                            },
                        )
                        .hover_fill(tokens.hover)
                        .child(txt(
                            control_label,
                            if recording {
                                tokens.accent
                            } else if current == "none" {
                                tokens.text_muted
                            } else {
                                tokens.text
                            },
                            11.0,
                            500.0,
                        ))
                        .on_press(move |s: &mut AppState| {
                            dispatch(s, Action::SettingsShortcutCaptureStart(press_id.clone()));
                        }),
                );
            card = card.child(
                col()
                    .key(format!("settings-anchor-shortcuts-{}", command.id))
                    .w_full()
                    .child(command_row),
            );
        }
        section = section.child(card);
        page = page.child(section);
    }
    if rendered == 0 {
        page = page
            .child(hint(tokens, t(language, "settingsNoResults")).key("settings-shortcuts-empty"));
    }
    page
}

fn about_page(state: &AppState, tokens: AdloTokens) -> El {
    let language = state.language;
    let mut page = col()
        .key("settings-about")
        .role("region")
        .label(t(language, "settings.group.about").to_string())
        .w_full()
        .gap(10.0)
        .padding(12.0)
        .items_center()
        .child(txt("Adlo · 阿洛", tokens.text, 20.0, 700.0).key("settings-about-title"));
    if let Some(error) = &state.app_info_error {
        page = page.child(
            card(tokens, "settings-about-info-error")
                .child(hint(tokens, error.clone()))
                .child(button_sm::<AppState>(
                    tokens,
                    "settings-about-info-retry",
                    t(language, "common.retry"),
                    false,
                    true,
                    |s| dispatch(s, Action::FetchAppInfoRequested),
                )),
        );
    } else if let Some(info) = &state.app_info {
        let version_text = format_t(language, "aboutVersion", &[("version", &info.version)]);
        page = page.child(
            col()
                .key("settings-anchor-about-version")
                .items_center()
                .child(
                    txt(version_text, tokens.text_secondary, 12.0, 400.0)
                        .key("settings-about-version"),
                )
                .child(txt(
                    t(language, "aboutTagline"),
                    tokens.text_secondary,
                    12.0,
                    400.0,
                ))
                .child(txt(
                    t(language, "aboutLicenseLine"),
                    tokens.text_muted,
                    11.0,
                    400.0,
                )),
        );
        let system_line = format!("{} {}", info.runtime.os, info.runtime.arch);
        let runtime_line = format!(
            "{} · {} {} · {} {}",
            t(language, "aboutRuntimeNative"),
            t(language, "aboutSystem"),
            system_line,
            t(language, "aboutEngine"),
            info.runtime.shell
        );
        page = page.child(
            txt(runtime_line, tokens.text_secondary, 11.0, 400.0).key("settings-about-runtime"),
        );
        if let Some(workspace) = &info.current_workspace {
            page = page.child(
                txt(
                    format!(
                        "{}: {}",
                        t(language, "aboutCurrentWorkspace"),
                        workspace.name
                    ),
                    tokens.text_secondary,
                    11.0,
                    400.0,
                )
                .key("settings-about-workspace"),
            );
        } else {
            page = page.child(
                txt(
                    format!(
                        "{}: {}",
                        t(language, "aboutCurrentWorkspace"),
                        t(language, "aboutNoWorkspace")
                    ),
                    tokens.text_muted,
                    11.0,
                    400.0,
                )
                .key("settings-about-workspace"),
            );
        }
        page = page.child(
            col()
                .w_full()
                .gap(2.0)
                .child(
                    row()
                        .key("settings-about-log-dir")
                        .w_full()
                        .gap(4.0)
                        .items_center()
                        .child(txt(
                            t(language, "aboutLogDir"),
                            tokens.text_secondary,
                            11.0,
                            500.0,
                        ))
                        .child(
                            txt(info.runtime.log_dir.clone(), tokens.text, 10.0, 400.0).truncate(),
                        ),
                )
                .child(
                    row()
                        .key("settings-about-data-dir")
                        .w_full()
                        .gap(4.0)
                        .items_center()
                        .child(txt(
                            t(language, "aboutDataDir"),
                            tokens.text_secondary,
                            11.0,
                            500.0,
                        ))
                        .child(txt(info.data_dir.clone(), tokens.text, 10.0, 400.0).truncate()),
                ),
        );
    } else if state.app_info_loading {
        page =
            page.child(hint(tokens, t(language, "common.loading")).key("settings-about-loading"));
    } else {
        page = page.child(
            card(tokens, "settings-about-info-empty")
                .child(hint(tokens, t(language, "aboutUnknown")))
                .child(button_sm::<AppState>(
                    tokens,
                    "settings-about-info-fetch",
                    t(language, "common.retry"),
                    false,
                    true,
                    |s| dispatch(s, Action::FetchAppInfoRequested),
                )),
        );
    }

    // Links
    page = page.child(
        col().key("settings-anchor-about-links").w_full().child(
            row()
                .key("settings-about-links")
                .w_full()
                .gap(6.0)
                .items_center()
                .flex_wrap()
                .child(link_button(
                    tokens,
                    "settings-about-link-github",
                    t(language, "aboutRepository"),
                    about::ABOUT_REPOSITORY_URL,
                ))
                .child(link_button(
                    tokens,
                    "settings-about-link-gitee",
                    t(language, "aboutGiteeRepository"),
                    about::ABOUT_GITEE_URL,
                ))
                .child(link_button(
                    tokens,
                    "settings-about-link-issues",
                    t(language, "aboutIssues"),
                    about::ABOUT_ISSUES_URL,
                )),
        ),
    );
    // Dialog triggers.
    page = page.child(
        row()
            .key("settings-about-actions")
            .w_full()
            .gap(6.0)
            .items_center()
            .flex_wrap()
            .child(
                col()
                    .key("settings-anchor-about-license")
                    .child(button_sm::<AppState>(
                        tokens,
                        "settings-about-license",
                        t(language, "aboutLicense"),
                        false,
                        true,
                        |s| dispatch(s, Action::SettingsAboutDialogOpen(AboutDialogKind::License)),
                    )),
            )
            .child(
                col()
                    .key("settings-anchor-about-credits")
                    .child(button_sm::<AppState>(
                        tokens,
                        "settings-about-credits",
                        t(language, "aboutCredits"),
                        false,
                        true,
                        |s| dispatch(s, Action::SettingsAboutDialogOpen(AboutDialogKind::Credits)),
                    )),
            )
            .child(
                col()
                    .key("settings-anchor-about-notices")
                    .child(button_sm::<AppState>(
                        tokens,
                        "settings-about-notices",
                        t(language, "aboutThirdPartyNotices"),
                        false,
                        true,
                        |s| dispatch(s, Action::SettingsAboutDialogOpen(AboutDialogKind::Notices)),
                    )),
            ),
    );
    // Logs folder: copy path is real; opening a folder has no platform effect
    // in this slice and is exposed as disabled with a truthful note.
    let log_dir = state
        .app_info
        .as_ref()
        .map(|info| info.runtime.log_dir.clone())
        .unwrap_or_default();
    page = page.child(
        col()
            .key("settings-anchor-about-logs")
            .w_full()
            .gap(3.0)
            .child(
                row()
                    .w_full()
                    .gap(6.0)
                    .items_center()
                    .child(
                        row()
                            .key("settings-about-copy-logs")
                            .role("button")
                            .label(t(language, "aboutCopyLogs").to_string())
                            .focusable(!log_dir.is_empty())
                            .disabled(log_dir.is_empty())
                            .h(24.0)
                            .px(8.0)
                            .items_center()
                            .radius(2.0)
                            .hover_fill(tokens.hover)
                            .layer_opacity(if log_dir.is_empty() { 0.5 } else { 1.0 })
                            .child(txt(
                                t(language, "aboutCopyLogs"),
                                tokens.text_secondary,
                                11.0,
                                500.0,
                            ))
                            .on_press(move |s: &mut AppState, tx: &mut rune::Tx| {
                                let path = s
                                    .app_info
                                    .as_ref()
                                    .map(|info| info.runtime.log_dir.clone())
                                    .unwrap_or_default();
                                if !path.is_empty() {
                                    tx.copy(path);
                                    s.push_toast(
                                        crate::app::state::ToastKind::Info,
                                        t(s.language, "aboutLogsCopied").to_string(),
                                    );
                                }
                            }),
                    )
                    .child(
                        row()
                            .key("settings-about-open-logs")
                            .role("button")
                            .label(t(language, "aboutOpenLogsDir").to_string())
                            .focusable(false)
                            .disabled(true)
                            .h(24.0)
                            .px(8.0)
                            .items_center()
                            .radius(2.0)
                            .layer_opacity(0.5)
                            .child(txt(
                                t(language, "aboutOpenLogsDir"),
                                tokens.text_muted,
                                11.0,
                                500.0,
                            )),
                    ),
            )
            .child(
                hint(tokens, t(language, "aboutOpenLogsUnavailable"))
                    .key("settings-about-open-logs-note"),
            ),
    );
    page = page.child(about_update_section(state, tokens));
    page = page.child(txt(
        t(language, "aboutCopyright"),
        tokens.text_muted,
        11.0,
        400.0,
    ));

    page
}

fn about_update_section(state: &AppState, tokens: AdloTokens) -> El {
    let language = state.language;
    let update = &state.update_check;
    let phase = update.phase();
    let now_ms = state.notifications.now_ms;
    let last_checked = state
        .preferences
        .update_last_checked_at
        .or_else(|| update.result.as_ref().map(|result| result.checked_at));
    let last_checked_text = last_checked
        .map(|timestamp| {
            format_t(
                language,
                "aboutUpdateLastChecked",
                &[("time", &format_relative_time(timestamp, now_ms, language))],
            )
        })
        .unwrap_or_else(|| t(language, "aboutUpdateNeverChecked").to_string());
    let status = match phase {
        UpdatePhase::Checking => t(language, "aboutUpdateChecking").to_string(),
        UpdatePhase::Error => match &update.error {
            Some(_) => t(language, "aboutUpdateError").to_string(),
            None => t(language, "updateCheckFailed").to_string(),
        },
        UpdatePhase::Available => match update.available_version() {
            Some(version) => format_t(language, "aboutUpdateAvailable", &[("version", version)]),
            None => t(language, "aboutUpdateUpToDate").to_string(),
        },
        UpdatePhase::UpToDate => {
            if last_checked.is_some() {
                format!(
                    "{} · {}",
                    t(language, "aboutUpdateUpToDate"),
                    last_checked_text
                )
            } else {
                t(language, "aboutUpdateUpToDate").to_string()
            }
        }
        UpdatePhase::Unavailable => t(language, "aboutUpdateUnavailable").to_string(),
        UpdatePhase::Idle => last_checked_text,
    };
    let check_label = if phase == UpdatePhase::Error {
        t(language, "aboutUpdateRetry")
    } else if phase == UpdatePhase::Checking {
        t(language, "aboutUpdateChecking")
    } else {
        t(language, "aboutUpdateCheck")
    };
    let mut row_view = row()
        .key("settings-about-update")
        .w_full()
        .gap(6.0)
        .items_center()
        .flex_wrap()
        .padding(6.0)
        .radius(3.0)
        .fill(tokens.surface)
        .child(
            hint(tokens, status.clone())
                .key("settings-about-update-note")
                .role("status")
                .label(status),
        )
        .child(button_sm::<AppState>(
            tokens,
            "settings-about-update-check",
            check_label,
            false,
            phase != UpdatePhase::Checking,
            |s| {
                dispatch(s, Action::UpdateCheckRequested { manual: true });
            },
        ))
        .child(button_sm::<AppState>(
            tokens,
            "settings-about-update-download",
            t(language, "updateDownload"),
            false,
            false,
            |_| {},
        ))
        .child(button_sm::<AppState>(
            tokens,
            "settings-about-update-install",
            t(language, "updateInstallNow"),
            false,
            false,
            |_| {},
        ));
    if let Some(error) = &update.error {
        row_view = row_view.child(
            hint(tokens, error.clone())
                .key("settings-about-update-error")
                .role("alert")
                .label(error.clone()),
        );
    }
    if phase == UpdatePhase::Unavailable
        && let Some(error) = update
            .result
            .as_ref()
            .and_then(|result| result.error.as_ref())
    {
        row_view = row_view.child(
            hint(tokens, error.clone())
                .key("settings-about-update-error")
                .role("alert")
                .label(error.clone()),
        );
    }
    let mut section = col()
        .key("settings-anchor-about-update")
        .w_full()
        .gap(4.0)
        .child(row_view);
    if phase == UpdatePhase::Available
        && let Some(version) = update.available_version().map(str::to_string)
    {
        let notes = update
            .available_notes()
            .filter(|notes| !notes.trim().is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| t(language, "updateNoNotes").to_string());
        let skipped = state.preferences.skipped_update_version.as_deref() == Some(version.as_str());
        let mut actions = row()
            .key("settings-about-update-actions")
            .w_full()
            .gap(6.0)
            .items_center()
            .flex_wrap();
        if skipped {
            actions = actions.child(
                hint(tokens, t(language, "aboutUpdateSkipped"))
                    .key("settings-about-update-skipped"),
            );
        } else {
            actions = actions.child(button_sm::<AppState>(
                tokens,
                "settings-about-update-skip",
                t(language, "updateSkipVersion"),
                false,
                true,
                |s| dispatch(s, Action::NotificationSkipVersion),
            ));
        }
        section = section.child(actions).child(
            col()
                .key("settings-about-update-release-notes")
                .w_full()
                .gap(2.0)
                .padding(6.0)
                .radius(2.0)
                .fill(tokens.bg)
                .child(txt(
                    t(language, "aboutUpdateReleaseNotes"),
                    tokens.text_secondary,
                    11.0,
                    600.0,
                ))
                .child(
                    txt(notes.clone(), tokens.text_secondary, 11.0, 400.0)
                        .key("settings-about-update-notes")
                        .role("note")
                        .label(notes)
                        .wrap(),
                ),
        );
    }
    section = section.child(
        hint(tokens, t(language, "updateInstallUnavailable"))
            .key("settings-about-update-install-note"),
    );
    section
}

fn link_button(tokens: AdloTokens, key: &str, label: &str, url: &'static str) -> El {
    row()
        .key(key)
        .role("link")
        .label(label.to_string())
        .focusable(true)
        .h(24.0)
        .px(6.0)
        .items_center()
        .radius(2.0)
        .hover_fill(tokens.hover)
        .child(txt(label.to_string(), tokens.accent, 11.0, 500.0))
        .on_press(move |s: &mut AppState, tx: &mut rune::Tx| {
            s.settings_ui.last_opened_url = Some(url.to_string());
            let _ = tx.open_url(url);
        })
}

fn about_dialog(state: &AppState, tokens: AdloTokens, dialog: AboutDialogKind) -> El {
    let language = state.language;
    let (key, title_key) = match dialog {
        AboutDialogKind::License => ("settings-about-dialog-license", "aboutLicenseTitle"),
        AboutDialogKind::Credits => ("settings-about-dialog-credits", "aboutCreditsTitle"),
        AboutDialogKind::Notices => (
            "settings-about-dialog-notices",
            "aboutThirdPartyNoticesTitle",
        ),
    };
    let mut panel = col()
        .key(key)
        .role("dialog")
        .label(t(language, title_key).to_string())
        .w(210.0)
        .gap(6.0)
        .padding(8.0)
        .radius(4.0)
        .fill(tokens.surface_raised)
        .border(1.0, tokens.border_strong)
        .child(
            row()
                .w_full()
                .items_center()
                .justify_between()
                .child(txt(t(language, title_key), tokens.text, 12.0, 600.0))
                .child(
                    row()
                        .key("settings-about-dialog-close")
                        .role("button")
                        .label(t(language, "aboutClose").to_string())
                        .focusable(true)
                        .h(20.0)
                        .px(6.0)
                        .items_center()
                        .radius(2.0)
                        .hover_fill(tokens.hover)
                        .child(icon(&icons::CLOSE, 11.0).color(tokens.text_secondary))
                        .on_press(|s: &mut AppState| dispatch(s, Action::SettingsAboutDialogClose)),
                ),
        );
    match dialog {
        AboutDialogKind::License => {
            panel = panel
                .child(hint(tokens, t(language, "aboutLicenseSubtitle")))
                .child(
                    text(about::MIT_LICENSE_TEXT.to_string())
                        .key("settings-about-license-text")
                        .font(TextStyle::new(10.0, 400.0).lh(14.0))
                        .color(tokens.text_secondary)
                        .max_w(188.0)
                        .wrap(),
                );
        }
        AboutDialogKind::Credits => {
            panel = panel.child(
                col()
                    .w_full()
                    .gap(4.0)
                    .child(txt(
                        t(language, "aboutCreditsEyebrow"),
                        tokens.text_muted,
                        10.0,
                        500.0,
                    ))
                    .child(txt(
                        t(language, "aboutCreditsSalutation"),
                        tokens.text,
                        12.0,
                        600.0,
                    ))
                    .child(hint(tokens, t(language, "aboutCreditsLetterBody")))
                    .child(hint(tokens, t(language, "aboutCreditsLetterThanks")))
                    .child(txt(
                        t(language, "aboutCreditsSignature"),
                        tokens.text_secondary,
                        11.0,
                        500.0,
                    ))
                    .child(txt(
                        t(language, "aboutCreditsThirdPartyNames"),
                        tokens.text_secondary,
                        11.0,
                        600.0,
                    ))
                    .child(hint(tokens, t(language, "aboutCreditsTrademarkNote"))),
            );
        }
        AboutDialogKind::Notices => {
            let count = about::THIRD_PARTY_NOTICES.len();
            panel = panel
                .child(hint(tokens, t(language, "aboutThirdPartyNoticesSubtitle")))
                .child(
                    txt(
                        format_t(
                            language,
                            "aboutNoticesTotals",
                            &[("total", &count.to_string())],
                        ),
                        tokens.text_secondary,
                        11.0,
                        500.0,
                    )
                    .key("settings-about-notices-total"),
                );
            for (
                index,
                NoticeEntry {
                    name,
                    version,
                    license,
                    note,
                },
            ) in about::THIRD_PARTY_NOTICES.iter().enumerate()
            {
                panel = panel.child(
                    col()
                        .key(format!("settings-about-notice-{index}"))
                        .w_full()
                        .gap(1.0)
                        .child(txt(
                            format!("{name} {version} · {license}"),
                            tokens.text,
                            11.0,
                            500.0,
                        ))
                        .child(txt(*note, tokens.text_secondary, 10.0, 400.0).wrap()),
                );
            }
            panel = panel.child(
                hint(tokens, t(language, "aboutThirdPartyNoticesScope"))
                    .key("settings-about-notices-scope"),
            );
        }
    }
    panel
}

#[allow(dead_code)]
fn _row_helper(tokens: AdloTokens) -> El {
    row().child(txt("", tokens.text, 12.0, 400.0))
}
