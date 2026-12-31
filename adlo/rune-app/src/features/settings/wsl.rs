//! Terminal settings for WSL distribution detection and menu injection.
//!
//! Detection is manual only. Entries stay in the three terminal menus until the
//! guard observes a stale distribution or the user explicitly removes it here.

use adlo_protocol::Language;
use rune::{El, Family, TextStyle, col, el, icon, row, text};

use crate::app::state::AppState;
use crate::app::update::{Action, dispatch};
use crate::design::theme::AdloTokens;
use crate::i18n::{format_t, t};
use crate::icons;

use super::super::terminal::{WslProfileStatus, WslSettingsRow};

fn label_text(value: impl Into<String>, tokens: AdloTokens, size: f32, weight: f32) -> El {
    text(value.into())
        .font(TextStyle::new(size, weight).lh(size * 1.5))
        .color(tokens.text)
}

fn wsl_badge(key: String, label: String, background: rune::Color, foreground: rune::Color) -> El {
    row()
        .key(key)
        .h(15.0)
        .min_h(15.0)
        .px(6.0)
        .items_center()
        .justify_center()
        .radius(7.5)
        .fill(background)
        .border(1.0, foreground.alpha(0.18))
        .child(
            text(label)
                .font(TextStyle::new(10.0, 400.0).lh(15.0))
                .color(foreground),
        )
}

fn empty_block(tokens: AdloTokens, key: &str, title: String, desc: String) -> El {
    col()
        .key(key)
        .role("status")
        .label(format!("{title}: {desc}"))
        .w_full()
        .gap(4.0)
        .pt(14.0)
        .items_center()
        .child(label_text(title, tokens, 14.0, 500.0))
        .child(
            text(desc)
                .font(TextStyle::new(12.0, 400.0).lh(18.0))
                .color(tokens.text_secondary)
                .wrap()
                .max_w(360.0)
                .align(rune::Align::Center),
        )
}

fn wsl_row(tokens: AdloTokens, language: Language, row_data: WslSettingsRow) -> El {
    let name = row_data.name.clone();
    let stale = row_data.stale_status.is_some();
    let mut badges = row().gap(4.0).items_center().shrink();
    if let Some(version) = row_data.version {
        badges = badges.child(wsl_badge(
            format!("terminal-wsl-badge-version-{name}"),
            format_t(
                language,
                "terminal.wsl.version",
                &[("version", &version.to_string())],
            ),
            tokens.border_subtle,
            tokens.text_secondary,
        ));
    }
    if !stale && row_data.is_default {
        badges = badges.child(wsl_badge(
            format!("terminal-wsl-badge-default-{name}"),
            t(language, "terminal.wsl.default").to_string(),
            tokens.accent_soft,
            tokens.accent,
        ));
    }
    if !stale && row_data.duplicate_count > 1 {
        badges = badges.child(wsl_badge(
            format!("terminal-wsl-badge-duplicate-{name}"),
            format_t(
                language,
                "terminal.wsl.duplicateBadge",
                &[("count", &row_data.duplicate_count.to_string())],
            ),
            tokens.accent_violet.alpha(0.15),
            tokens.accent_violet,
        ));
    }
    match row_data.stale_status {
        Some(WslProfileStatus::Deleted) => {
            badges = badges.child(wsl_badge(
                format!("terminal-wsl-badge-deleted-{name}"),
                t(language, "terminal.wsl.deleted").to_string(),
                tokens.danger_soft,
                tokens.danger,
            ));
        }
        Some(WslProfileStatus::Invalid) => {
            badges = badges.child(wsl_badge(
                format!("terminal-wsl-badge-invalid-{name}"),
                t(language, "terminal.wsl.invalid").to_string(),
                tokens.warning_soft,
                tokens.warning,
            ));
        }
        Some(WslProfileStatus::Active) | None => {}
    }

    let control = if stale {
        let label = format_t(language, "terminal.wsl.removeLabel", &[("name", &name)]);
        let name_for_press = name.clone();
        row()
            .key(format!("terminal-wsl-remove-{name}"))
            .role("button")
            .label(label.clone())
            .help(label.clone())
            .focusable(true)
            .h(26.5)
            .px(8.0)
            .gap(4.0)
            .items_center()
            .justify_center()
            .radius(2.0)
            .fill(rune::Color::TRANSPARENT)
            .border(0.0, rune::Color::TRANSPARENT)
            .hover_fill(tokens.hover)
            .press_fill(tokens.pressed)
            .child(icon(&icons::TRASH, 12.0).color(tokens.text_secondary))
            .child(txt_11(
                t(language, "terminal.wsl.remove").to_string(),
                tokens.text_secondary,
            ))
            .on_press(move |s: &mut AppState| {
                dispatch(s, Action::TerminalWslRemoveInjected(name_for_press.clone()));
            })
    } else {
        let injected = row_data.injected;
        let label = format_t(language, "terminal.wsl.injectToggle", &[("name", &name)]);
        let name_for_press = name.clone();
        let version = row_data.version;
        let thumb_color = if injected { tokens.bg } else { tokens.surface };
        let track_color = if injected { tokens.text } else { tokens.border };
        let mut track = row()
            .w(36.0)
            .h(20.0)
            .padding(2.0)
            .items_center()
            .radius(10.0)
            .fill(track_color)
            .child(el().size(16.0, 16.0).radius(8.0).fill(thumb_color));
        track = if injected {
            track.justify_end()
        } else {
            track.justify_start()
        };
        row()
            .key(format!("terminal-wsl-toggle-{name}"))
            .role("switch")
            .label(label.clone())
            .help(label)
            .checked(injected)
            .focusable(true)
            .size(36.0, 20.0)
            .radius(10.0)
            .hover_fill(tokens.hover)
            .child(track)
            .on_press(move |s: &mut AppState| {
                dispatch(
                    s,
                    Action::TerminalWslToggleInjected {
                        name: name_for_press.clone(),
                        version,
                    },
                );
            })
    };

    row()
        .key(format!("terminal-wsl-row-{name}"))
        .role("listitem")
        .label(name.to_string())
        .w_full()
        .min_h(37.0)
        .px(12.0)
        .mx(-12.0)
        .py(8.0)
        .gap(12.0)
        .items_center()
        .radius(2.0)
        .hover_fill(tokens.hover)
        .child(
            label_text(name.clone(), tokens, 14.0, 500.0)
                .key(format!("terminal-wsl-name-{name}"))
                .grow(1.0)
                .min_w(0.0)
                .truncate()
                .color(if stale {
                    tokens.text_muted
                } else {
                    tokens.text
                }),
        )
        .child(badges)
        .child(row().justify_end().items_center().shrink().child(control))
}

fn txt_11(value: String, color: rune::Color) -> El {
    text(value).font(TextStyle::new(11.0, 500.0)).color(color)
}

fn primary_button(
    tokens: AdloTokens,
    key: &'static str,
    label: String,
    enabled: bool,
    on_press: impl Fn(&mut AppState) + 'static,
) -> El {
    let fill = if enabled {
        tokens.text
    } else {
        tokens.border_subtle
    };
    let foreground = if enabled {
        tokens.bg
    } else {
        tokens.text_muted
    };
    let button = row()
        .key(key)
        .role("button")
        .label(label.clone())
        .focusable(enabled)
        .disabled(!enabled)
        .h(26.5)
        .min_h(26.5)
        .px(8.0)
        .py(4.0)
        .items_center()
        .justify_center()
        .radius(2.0)
        .fill(fill)
        .border(1.0, fill)
        .child(txt_11(label, foreground));
    if enabled {
        button
            .hover_fill(tokens.text_secondary)
            .press_fill(tokens.text_secondary)
            .on_press(move |s: &mut AppState| on_press(s))
    } else {
        button
    }
}

/// Terminal settings group. WSL detection runs only when the user presses the
/// primary action; the last result and injected entries come from persisted UI
/// state and are never replaced by placeholder distributions.
pub fn view(state: &AppState, tokens: AdloTokens) -> El {
    let language = state.language;
    let terminal = &state.terminal;
    let rows = terminal.wsl_settings_rows();
    let result = terminal.wsl_detection_result.as_ref();
    let supported = result.map(|result| result.supported);
    let failed = terminal.wsl_detection_failed;
    let reset_disabled = result.is_none() && !failed && terminal.wsl_injected_profiles.is_empty();
    let reset_label = format_t(
        language,
        "terminal.wsl.resetGroupToDefault",
        &[("group", t(language, "terminal.wsl.title"))],
    );
    let reset_key = "terminal-wsl-reset";

    let reset = {
        let button = row()
            .key(reset_key)
            .role("button")
            .label(reset_label.clone())
            .help(reset_label.clone())
            .focusable(!reset_disabled)
            .disabled(reset_disabled)
            .size(22.0, 22.0)
            .items_center()
            .justify_center()
            .radius(2.0)
            .fill(rune::Color::TRANSPARENT)
            .hover_fill(tokens.hover)
            .press_fill(tokens.pressed)
            .child(icon(&icons::REFRESH, 14.0).color(if reset_disabled {
                tokens.text_muted
            } else {
                tokens.text_secondary
            }));
        if reset_disabled {
            button
        } else {
            button.on_press(|s: &mut AppState| dispatch(s, Action::TerminalWslReset))
        }
    };

    let title = text(t(language, "terminal.wsl.title").to_string())
        .font(
            TextStyle::new(18.0, 600.0)
                .family(Family::Named("Georgia"))
                .lh(22.5),
        )
        .color(tokens.text);

    let mut page = col()
        .key("settings-terminal-wsl")
        .role("region")
        .label(t(language, "terminal.wsl.title").to_string())
        .w_full()
        .gap(12.0)
        .padding(8.0)
        .child(
            row()
                .key("terminal-wsl-header")
                .w_full()
                .gap(8.0)
                .items_center()
                .child(reset)
                .child(
                    row()
                        .grow(1.0)
                        .min_w(0.0)
                        .items_center()
                        .child(title.key("terminal-wsl-title")),
                ),
        );

    let detect_label = t(language, "terminal.wsl.detect").to_string();
    let mut card = col()
        .key("terminal-wsl-card")
        .role("group")
        .label(t(language, "terminal.wsl.title").to_string())
        .w_full()
        .gap(0.0)
        .padding(12.0)
        .radius(8.0)
        .fill(tokens.surface)
        .border(1.0, tokens.border_subtle)
        .child(
            col()
                .key("terminal-wsl-detect-row")
                .w_full()
                .gap(8.0)
                .items_start()
                .pb(14.0)
                .child(
                    col()
                        .key("terminal-wsl-detect-label")
                        .w_full()
                        .min_w(0.0)
                        .gap(2.0)
                        .items_start()
                        .child(
                            label_text(
                                t(language, "terminal.wsl.detectTitle").to_string(),
                                tokens,
                                14.0,
                                500.0,
                            )
                            .key("terminal-wsl-detect-title")
                            .truncate(),
                        )
                        .child(
                            text(t(language, "terminal.wsl.detectDesc").to_string())
                                .key("terminal-wsl-detect-desc")
                                .font(TextStyle::new(12.0, 400.0).lh(18.0))
                                .color(tokens.text_secondary)
                                .wrap(),
                        ),
                )
                .child(primary_button(
                    tokens,
                    "terminal-wsl-detect",
                    detect_label,
                    !terminal.wsl_detecting,
                    |s| dispatch(s, Action::TerminalWslDetectRequested),
                )),
        );

    if failed {
        card = card.child(empty_block(
            tokens,
            "terminal-wsl-error",
            t(language, "terminal.wsl.errorTitle").to_string(),
            t(language, "terminal.wsl.errorDesc").to_string(),
        ));
    } else if supported == Some(false) {
        card = card.child(empty_block(
            tokens,
            "terminal-wsl-unsupported",
            t(language, "terminal.wsl.unsupportedTitle").to_string(),
            t(language, "terminal.wsl.unsupportedDesc").to_string(),
        ));
    } else if rows.is_empty() {
        let (key, title_key, desc_key) = if supported == Some(true) {
            (
                "terminal-wsl-empty",
                "terminal.wsl.emptyTitle",
                "terminal.wsl.emptyDesc",
            )
        } else {
            (
                "terminal-wsl-not-detected",
                "terminal.wsl.notDetectedTitle",
                "terminal.wsl.notDetectedDesc",
            )
        };
        card = card.child(empty_block(
            tokens,
            key,
            t(language, title_key).to_string(),
            t(language, desc_key).to_string(),
        ));
    }

    if !failed && !rows.is_empty() {
        card = card
            .child(
                col()
                    .key("terminal-wsl-results-header")
                    .w_full()
                    .gap(8.0)
                    .pt(14.0)
                    .pb(4.0)
                    .items_start()
                    .child(
                        label_text(
                            t(language, "terminal.wsl.resultsTitle").to_string(),
                            tokens,
                            14.0,
                            500.0,
                        )
                        .key("terminal-wsl-results-title"),
                    )
                    .child(
                        text(t(language, "terminal.wsl.resultsDesc").to_string())
                            .key("terminal-wsl-results-desc")
                            .font(TextStyle::new(12.0, 400.0).lh(18.0))
                            .color(tokens.text_secondary)
                            .wrap(),
                    ),
            )
            .child(
                col()
                    .key("terminal-wsl-table")
                    .role("list")
                    .label(t(language, "terminal.wsl.resultsTitle").to_string())
                    .w_full()
                    .gap(0.0)
                    .children(
                        rows.into_iter()
                            .map(|row_data| wsl_row(tokens, language, row_data)),
                    ),
            );
    }

    page = page.child(card);
    page
}
