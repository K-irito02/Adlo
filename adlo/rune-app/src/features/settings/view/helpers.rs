use super::*;

pub(super) fn reset_icon_button(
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

pub(super) fn option_row(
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

pub(super) fn anchor_row(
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

pub(super) fn terminal_at_default(state: &AppState) -> bool {
    state.terminal.wsl_detection_result.is_none()
        && !state.terminal.wsl_detection_failed
        && state.terminal.wsl_injected_profiles.is_empty()
}

pub(super) fn group_at_default(state: &AppState, group: SettingsGroup) -> bool {
    model::settings_group_at_default(&state.preferences, group, terminal_at_default(state))
}

pub(super) fn reset_all_enabled(state: &AppState) -> bool {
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

pub(super) fn small_action(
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

pub(super) fn link_button(tokens: AdloTokens, key: &str, label: &str, url: &'static str) -> El {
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
        .on_press(move |s: &mut AppState, _tx: &mut rune::Tx| {
            s.settings_ui.last_opened_url = Some(url.to_string());
            let mode = crate::app::update::link_open_mode(s.preferences.link_open_method);
            dispatch(
                s,
                Action::BrowserOpenUrl {
                    url: url.to_string(),
                    mode,
                },
            );
        })
}

#[allow(dead_code)]
pub(super) fn _row_helper(tokens: AdloTokens) -> El {
    row().child(txt("", tokens.text, 12.0, 400.0))
}
