//! Settings placeholder pages and the real General page.

use adlo_protocol::{Language, ThemeMode};
use rune::{El, col, row};

use crate::app::state::{AppState, SettingsGroup};
use crate::app::update::{Action, dispatch};
use crate::design::theme::AdloTokens;
use crate::i18n::t;
use crate::kit::widgets::{Tone, badge, button_lg, button_sm, card, hint, section_title, txt};

/// Main settings page for the selected group.
pub fn view(state: &AppState, tokens: AdloTokens) -> El {
    match state.shell.settings_group {
        SettingsGroup::General => general(state, tokens),
        SettingsGroup::Environment => crate::features::environment::view::view(state, tokens),
        other => placeholder(state, tokens, other),
    }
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

    page = page.child(
        button_lg::<AppState>(
            tokens,
            "settings-reset",
            t(language, "settings.general.reset"),
            false,
            true,
            |s| {
                dispatch(s, Action::ResetPreferences);
            },
        )
        .w_full(),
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
