//! Settings placeholder pages and the real General page.

use adlo_protocol::{Language, Preferences, ThemeMode};
use rune::{El, ScrollSpec, TextStyle, col, el, icon, row, text_input};

use crate::app::state::{AppState, SettingsGroup, ToolId};
use crate::app::update::{Action, dispatch};
use crate::design::theme::AdloTokens;
use crate::i18n::t;
use crate::icons;
use crate::kit::widgets::{Tone, badge, button_sm, card, hint, section_title, txt};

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
        let reset_enabled = state.preferences_loaded
            && (state.preferences != Preferences::default()
                || state.theme_mode != ThemeMode::System
                || state.language != Language::ZhCn);
        let reset_label = t(language, "settings.resetAll");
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
            reset.on_press(|s: &mut AppState| dispatch(s, Action::ResetPreferences))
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
        nav = nav.child(
            row()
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
                .pr(12.0)
                .items_center()
                .radius(0.0)
                .fill(if selected {
                    tokens.pressed
                } else {
                    rune::Color::TRANSPARENT
                })
                .hover_fill(tokens.hover)
                .press_fill(tokens.pressed)
                .child(txt(
                    label,
                    if selected {
                        tokens.text
                    } else {
                        tokens.text_secondary
                    },
                    14.0,
                    if selected { 600.0 } else { 400.0 },
                ))
                .on_press(move |s: &mut AppState| dispatch(s, Action::SelectGroup(group))),
        );
    }

    let content = if !query.is_empty() {
        search_results(state, tokens, &groups)
    } else {
        match active {
            SettingsGroup::General => general(state, tokens),
            SettingsGroup::Environment => crate::features::environment::view::view(state, tokens),
            SettingsGroup::Terminal => crate::features::settings::wsl::view(state, tokens),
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
    body = body.child(
        col()
            .key("settings-content-host")
            .role("group")
            .label(t(language, "settings.title").to_string())
            .grow(1.0)
            .min_w(0.0)
            .min_h(0.0)
            .h_full()
            .scroll_x()
            .child(
                col()
                    .key("settings-content")
                    .role("main")
                    .label(t(language, "settings.title").to_string())
                    .w(280.0)
                    .min_w(280.0)
                    .h_full()
                    .shrink()
                    .scroll(ScrollSpec::default())
                    .child(content),
            ),
    );
    panel.child(body)
}

fn search_results(state: &AppState, tokens: AdloTokens, groups: &[SettingsGroup]) -> El {
    let language = state.language;
    let mut results = col()
        .key("settings-search-results")
        .w_full()
        .gap(4.0)
        .padding(16.0);
    if groups.is_empty() {
        results = results.child(hint(tokens, t(language, "settings.searchEmpty")));
        return results;
    }
    for group in groups {
        let group = *group;
        let label = t(language, group.label_key());
        results = results.child(
            row()
                .key(format!("settings-search-result-{}", group.key()))
                .role("button")
                .label(label.to_string())
                .focusable(true)
                .w_full()
                .h(32.0)
                .padding(6.0)
                .items_center()
                .radius(4.0)
                .hover_fill(tokens.hover)
                .child(txt(label, tokens.text, 13.0, 500.0))
                .on_press(move |s: &mut AppState| {
                    s.settings_search.text.clear();
                    dispatch(s, Action::SelectGroup(group));
                }),
        );
    }
    results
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

fn general(state: &AppState, tokens: AdloTokens) -> El {
    let language = state.language;
    let mut page = col()
        .key("settings-general")
        .role("region")
        .label(t(language, "settings.group.general").to_string())
        .w_full()
        .gap(10.0)
        .padding(12.0)
        .child(section_title(
            tokens,
            t(language, "settings.general.appearance"),
        ));

    if let Some(error) = &state.preferences_error {
        page = page.child(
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
        );
    } else if !state.preferences_loaded {
        page = page.child(
            col()
                .key("settings-general-loading")
                .child(hint(tokens, t(language, "common.loading"))),
        );
    }

    // Theme: System / Light / Dark.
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
        theme_options = theme_options.child(
            button_sm::<AppState>(tokens, key, label, selected, true, move |s| {
                dispatch(s, Action::ThemeSelected(mode));
            })
            .w_full(),
        );
    }
    page = page.child(
        card(tokens, "settings-theme-card")
            .child(txt(
                t(language, "settings.general.theme"),
                tokens.text_secondary,
                12.0,
                500.0,
            ))
            .child(theme_options),
    );

    // Language: zh-CN / en-US.
    let mut language_options = col().w_full().gap(4.0);
    for language_choice in [Language::ZhCn, Language::EnUs] {
        let selected = state.language == language_choice;
        let key = match language_choice {
            Language::ZhCn => "language-zh-CN",
            Language::EnUs => "language-en-US",
        };
        let label = i18n_language_label(language_choice);
        language_options = language_options.child(
            button_sm::<AppState>(tokens, key, label, selected, true, move |s| {
                dispatch(s, Action::LanguageSelected(language_choice));
            })
            .w_full(),
        );
    }
    page = page.child(
        card(tokens, "settings-language-card")
            .child(txt(
                t(language, "settings.general.language"),
                tokens.text_secondary,
                12.0,
                500.0,
            ))
            .child(language_options),
    );

    page
}

fn i18n_language_label(language: Language) -> &'static str {
    match language {
        Language::ZhCn => "简体中文",
        Language::EnUs => "English",
    }
}

#[allow(dead_code)]
fn _row_helper(tokens: AdloTokens) -> El {
    row().child(txt("", tokens.text, 12.0, 400.0))
}
