//! Terminal toolbar/body buttons, toggles, input row, shell pill, pane colors and region actions.

use rune::{El, TextStyle, el, icon, row, text_input};

use crate::app::state::AppState;
use crate::app::update::{Action, dispatch};
use crate::design::theme::AdloTokens;
use crate::i18n::t;
use crate::icons;
use crate::kit::widgets::txt;

use super::super::PaneLayoutMode;
use super::geometry::{host_input, host_input_mut, host_running, host_session, host_tab_id};

pub(super) fn terminal_button(
    tokens: AdloTokens,
    key: &str,
    label: &str,
    primary: bool,
    enabled: bool,
    handler: impl Fn(&mut AppState) + 'static,
) -> El {
    let fill = if primary {
        tokens.accent
    } else {
        tokens.surface
    };
    let hover = if primary {
        tokens.accent_hover
    } else {
        tokens.hover
    };
    let press = if primary {
        tokens.accent_hover
    } else {
        tokens.pressed
    };
    let border = if primary {
        tokens.accent
    } else {
        tokens.border
    };
    let color = if !enabled {
        tokens.text_muted
    } else if primary {
        tokens.on_accent
    } else {
        tokens.text
    };
    let button = row()
        .key(key)
        .role("button")
        .label(label.to_string())
        .help(label.to_string())
        .focusable(enabled)
        .disabled(!enabled)
        .h(26.0)
        .min_h(26.0)
        .px(8.0)
        .items_center()
        .justify_center()
        .radius(3.0)
        .fill(fill)
        .border(1.0, border)
        .hover_fill(hover)
        .press_fill(press)
        .layer_opacity(if enabled { 1.0 } else { 0.45 })
        .child(txt(label.to_string(), color, 11.0, 500.0).truncate());
    if enabled {
        button.on_press(handler)
    } else {
        button
    }
}

pub(super) struct IconButton<'a> {
    pub(super) key: &'a str,
    pub(super) glyph: &'static rune::Icon,
    pub(super) label: &'a str,
    pub(super) help: &'a str,
    pub(super) enabled: bool,
    pub(super) active: bool,
    pub(super) size: f32,
}

pub(super) fn icon_button(
    tokens: AdloTokens,
    spec: IconButton<'_>,
    handler: impl Fn(&mut AppState) + 'static,
) -> El {
    let IconButton {
        key,
        glyph,
        label,
        help,
        enabled,
        active,
        size,
    } = spec;
    let button = row()
        .key(key)
        .role("button")
        .label(label.to_string())
        .help(help.to_string())
        .focusable(enabled)
        .disabled(!enabled)
        .size(size, size)
        .items_center()
        .justify_center()
        .radius(3.0)
        .fill(if active {
            tokens.pressed
        } else {
            rune::Color::TRANSPARENT
        })
        .hover_fill(tokens.hover)
        .press_fill(tokens.pressed)
        .layer_opacity(if enabled || active { 1.0 } else { 0.45 })
        .child(
            icon(glyph, if size < 26.0 { 12.0 } else { 14.0 }).color(if active {
                tokens.text
            } else {
                tokens.text_secondary
            }),
        );
    if enabled {
        button.on_press(handler)
    } else {
        button
    }
}

pub(super) fn terminal_profile_icon(shell: &str) -> &'static rune::Icon {
    match shell.to_ascii_lowercase().as_str() {
        "powershell" | "powershell.exe" => &icons::PROFILE_POWERSHELL,
        "bash" => &icons::PROFILE_BASH,
        "cmd" | "cmd.exe" => &icons::PROFILE_CMD,
        _ => &icons::TERMINAL,
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn navigator_icon_button(
    tokens: AdloTokens,
    key: String,
    glyph: &'static rune::Icon,
    label: &str,
    size: f32,
    icon_size: f32,
    rest_color: rune::Color,
    active: bool,
) -> El {
    row()
        .key(key)
        .role("button")
        .label(label.to_string())
        .help(label.to_string())
        .focusable(true)
        .size(size, size)
        .items_center()
        .justify_center()
        .radius(2.0)
        .fill(if active {
            tokens.pressed
        } else {
            rune::Color::TRANSPARENT
        })
        .hover_fill(tokens.hover)
        .press_fill(tokens.pressed)
        .hover_group_pointer()
        .child(
            icon(glyph, icon_size)
                .color(rest_color)
                .group_color(tokens.text),
        )
}

pub(super) fn text_toggle(
    tokens: AdloTokens,
    key: &str,
    label: &str,
    active: bool,
    enabled: bool,
    height: f32,
    handler: impl Fn(&mut AppState) + 'static,
) -> El {
    let mut toggle = row()
        .key(key)
        .role("button")
        .label(label.to_string())
        .help(label.to_string())
        .focusable(enabled)
        .disabled(!enabled)
        .h(height)
        .min_h(height)
        .px(8.0)
        .items_center()
        .justify_center()
        .radius(999.0)
        .fill(if active {
            tokens.bg
        } else {
            rune::Color::TRANSPARENT
        })
        .layer_opacity(if enabled { 1.0 } else { 0.55 })
        .child(txt(label, tokens.text, 11.0, 500.0));
    if enabled {
        toggle = toggle.on_press(move |s: &mut AppState| handler(s));
    }
    toggle
}

pub(super) fn normalized_path(path: &str) -> String {
    path.replace('\\', "/")
        .trim_end_matches('/')
        .to_ascii_lowercase()
}

pub(super) fn selected_workspace_name(state: &AppState) -> Option<String> {
    state
        .terminal
        .preferred_workspace
        .as_deref()
        .and_then(|id| {
            state
                .files
                .workspaces
                .iter()
                .find(|workspace| workspace.id == id)
        })
        .or(state.files.current.as_ref())
        .map(|workspace| workspace.name.clone())
}

pub(crate) fn workspace_by_id<'a>(
    state: &'a AppState,
    id: &str,
) -> Option<&'a adlo_protocol::WorkspaceMeta> {
    state
        .files
        .workspaces
        .iter()
        .find(|workspace| workspace.id == id)
        .or_else(|| {
            state
                .files
                .current
                .as_ref()
                .filter(|workspace| workspace.id == id)
        })
}

pub(crate) fn workspace_id_by_name(state: &AppState, name: &str) -> Option<String> {
    state
        .files
        .workspaces
        .iter()
        .find(|workspace| workspace.name == name)
        .or_else(|| {
            state
                .files
                .current
                .as_ref()
                .filter(|workspace| workspace.name == name)
        })
        .map(|workspace| workspace.id.clone())
}

pub(crate) fn workspace_name_for_cwd(state: &AppState, cwd: &str) -> Option<String> {
    let target = normalized_path(cwd);
    if target.is_empty() {
        return None;
    }
    state
        .files
        .workspaces
        .iter()
        .find(|workspace| normalized_path(&workspace.root_path) == target)
        .or_else(|| {
            state
                .files
                .current
                .as_ref()
                .filter(|workspace| normalized_path(&workspace.root_path) == target)
        })
        .map(|workspace| workspace.name.clone())
}

pub(super) fn input_row(state: &AppState, tokens: AdloTokens, prefix: &str) -> El {
    let language = state.language;
    let terminal = &state.terminal;
    let edit_prefix = prefix.to_string();
    let submit_prefix = prefix.to_string();
    let send_prefix = prefix.to_string();
    let input = text_input(
        host_input(state, prefix),
        TextStyle::new(12.0, 400.0).mono(),
    )
    .key(format!("{prefix}-input"))
    .label(t(language, "terminal.inputPlaceholder").to_string())
    .w_full()
    .grow(1.0)
    .min_w(0.0)
    .h(30.0)
    .min_h(30.0)
    .padding(6.0)
    .radius(2.0)
    .fill(tokens.surface)
    .border(1.0, tokens.border)
    .color(tokens.text)
    .placeholder(t(language, "terminal.inputCompact"), tokens.text_muted)
    .on_edit(move |s: &mut AppState| host_input_mut(s, &edit_prefix))
    .on_submit(move |s: &mut AppState, _tx: &mut rune::Tx| {
        dispatch(
            s,
            if submit_prefix == "center-terminal" {
                Action::TerminalCenterInputSubmit
            } else {
                Action::TerminalInputSubmit
            },
        );
    });
    let can_send = host_running(state, prefix) && !terminal.sending;
    row()
        .key(format!("{prefix}-input-row"))
        .w_full()
        .px(8.0)
        .py(5.0)
        .gap(6.0)
        .items_center()
        .border_sides([1.0, 0.0, 0.0, 0.0], tokens.border_subtle)
        .fill(tokens.bg)
        .child(input)
        .child(terminal_button(
            tokens,
            &format!("{prefix}-send"),
            t(
                language,
                if terminal.sending {
                    "terminal.sending"
                } else {
                    "terminal.send"
                },
            ),
            true,
            can_send,
            move |s: &mut AppState| {
                dispatch(
                    s,
                    if send_prefix == "center-terminal" {
                        Action::TerminalCenterInputSubmit
                    } else {
                        Action::TerminalInputSubmit
                    },
                );
            },
        ))
}

pub(super) fn layout_toggle(state: &AppState, tokens: AdloTokens, prefix: &str, height: f32) -> El {
    let language = state.language;
    let tab_id = host_tab_id(state, prefix);
    let mode = tab_id
        .as_deref()
        .map(|tab| state.terminal.layout_mode(tab))
        .unwrap_or(PaneLayoutMode::Equal);
    let enabled = host_session(state, prefix).is_some();
    let equal_handler = {
        let tab_id = tab_id.clone();
        move |s: &mut AppState| {
            if let Some(tab_id) = tab_id.clone() {
                dispatch(
                    s,
                    Action::TerminalSetLayoutMode {
                        tab_id,
                        mode: PaneLayoutMode::Equal,
                    },
                );
            }
        }
    };
    let free_handler = {
        let tab_id = tab_id.clone();
        move |s: &mut AppState| {
            if let Some(tab_id) = tab_id.clone() {
                dispatch(
                    s,
                    Action::TerminalSetLayoutMode {
                        tab_id,
                        mode: PaneLayoutMode::Free,
                    },
                );
            }
        }
    };
    row()
        .key(format!("{prefix}-layout-toggle"))
        .role("group")
        .label(t(language, "terminal.layoutModeLabel").to_string())
        .h(height)
        .min_h(height)
        .px(1.0)
        .gap(1.0)
        .items_center()
        .radius(999.0)
        .fill(tokens.pressed)
        .child(text_toggle(
            tokens,
            &format!("{prefix}-layout-equal"),
            t(language, "terminal.layoutEqual"),
            mode == PaneLayoutMode::Equal,
            enabled,
            height - 2.0,
            equal_handler,
        ))
        .child(text_toggle(
            tokens,
            &format!("{prefix}-layout-free"),
            t(language, "terminal.layoutFree"),
            mode == PaneLayoutMode::Free,
            enabled,
            height - 2.0,
            free_handler,
        ))
}

pub(super) fn shell_pill(state: &AppState, tokens: AdloTokens, prefix: &str) -> El {
    let language = state.language;
    let can_new = !state.terminal.creating && state.base_url.is_some();
    let shell_label = state.terminal.preferred_shell_label();
    let workspace_label = selected_workspace_name(state)
        .unwrap_or_else(|| t(language, "terminal.defaultDirectory").to_string());
    let mut main = row()
        .key(format!("{prefix}-new"))
        .role("button")
        .label(t(language, "terminal.new").to_string())
        .help(format!("{} · {}", t(language, "terminal.new"), shell_label))
        .focusable(can_new)
        .disabled(!can_new)
        .h(26.0)
        .min_h(26.0)
        .w(38.0)
        .min_w(38.0)
        .px(5.0)
        .gap(2.0)
        .items_center()
        .fill(rune::Color::TRANSPARENT)
        .hover_fill(tokens.hover)
        .press_fill(tokens.pressed)
        .layer_opacity(if can_new { 1.0 } else { 0.45 })
        .child(icon(&icons::PLUS, 12.0).color(tokens.text_secondary))
        .child(txt(shell_label, tokens.text_secondary, 11.0, 500.0).truncate());
    if can_new {
        main = main.on_press(|s: &mut AppState| dispatch(s, Action::TerminalNewSession));
    }
    let can_select = state.base_url.is_some();
    let mut toggle = row()
        .key(format!("{prefix}-shell-toggle"))
        .role("button")
        .label(format!(
            "{} · {}",
            t(language, "terminal.shellType"),
            workspace_label
        ))
        .help(format!(
            "{} · {}",
            t(language, "terminal.shellType"),
            workspace_label
        ))
        .focusable(can_select)
        .disabled(!can_select)
        .grow(1.0)
        .min_w(0.0)
        .h(26.0)
        .min_h(26.0)
        .px(5.0)
        .gap(2.0)
        .items_center()
        .fill(rune::Color::TRANSPARENT)
        .hover_fill(tokens.hover)
        .press_fill(tokens.pressed)
        .layer_opacity(if can_select { 1.0 } else { 0.45 })
        .child(txt(workspace_label, tokens.text_secondary, 11.0, 500.0).truncate())
        .child(icon(&icons::CHEVRON_DOWN, 12.0).color(tokens.text_secondary));
    if can_select {
        toggle =
            toggle.on_press(|s: &mut AppState| dispatch(s, Action::TerminalToggleSelectorMenu));
    }
    row()
        .key(format!("{prefix}-shell-pill"))
        .role("group")
        .label(t(language, "terminal.new").to_string())
        .w(89.0)
        .min_w(89.0)
        .h(26.0)
        .min_h(26.0)
        .gap(0.0)
        .items_center()
        .radius(4.0)
        .border(1.0, tokens.border)
        .fill(tokens.surface)
        .child(main)
        .child(toggle)
}

pub(super) fn custom_layout_button(state: &AppState, tokens: AdloTokens, prefix: &str) -> El {
    let Some(tab_id) = host_tab_id(state, prefix) else {
        return el().key(format!("{prefix}-custom-layout-placeholder"));
    };
    if state.terminal.layout_mode(&tab_id) != PaneLayoutMode::Equal {
        return el().key(format!("{prefix}-custom-layout-placeholder"));
    }
    let label = t(state.language, "terminal.customLayout");
    let open = state.terminal.layout_card.is_open(prefix);
    let host = prefix.to_string();
    icon_button(
        tokens,
        IconButton {
            key: &format!("{prefix}-custom-layout"),
            glyph: &icons::CUSTOM_LAYOUT,
            label,
            help: label,
            enabled: true,
            active: open,
            size: 28.0,
        },
        move |s: &mut AppState| {
            dispatch(
                s,
                Action::TerminalToggleLayoutCard {
                    prefix: host.clone(),
                },
            );
        },
    )
}

pub(super) fn pane_base_color(index: usize) -> rune::Color {
    const PALETTE: [u32; 8] = [
        0xe5484d, 0xf76b15, 0xf5b700, 0x30a46c, 0x12a594, 0x0091ff, 0x6e56cf, 0xd6409f,
    ];
    if let Some(packed) = PALETTE.get(index) {
        return rune::Color::srgb(*packed);
    }
    // Legacy panes beyond the eight identity colors use the golden angle in HSL.
    let hue = ((index as f32 * 137.508).round() as i32).rem_euclid(360) as f32;
    let chroma = (1.0 - (2.0_f32 * 0.45 - 1.0).abs()) * 0.60;
    let sector = hue / 60.0;
    let x = chroma * (1.0 - (sector % 2.0 - 1.0).abs());
    let (r, g, b) = match sector as u32 {
        0 => (chroma, x, 0.0),
        1 => (x, chroma, 0.0),
        2 => (0.0, chroma, x),
        3 => (0.0, x, chroma),
        4 => (x, 0.0, chroma),
        _ => (chroma, 0.0, x),
    };
    let m = 0.45 - chroma / 2.0;
    let channel = |v: f32| ((v + m).clamp(0.0, 1.0) * 255.0).round() as u8;
    rune::Color::srgb_u8(channel(r), channel(g), channel(b))
}

pub(super) fn pane_tile_color(index: usize, dark: bool) -> rune::Color {
    let base = pane_base_color(index).to_oklab();
    let tint = if dark {
        rune::Color::BLACK.to_oklab()
    } else {
        rune::Color::WHITE.to_oklab()
    };
    let weight = if dark { 0.68 } else { 0.52 };
    rune::Color::from_oklab_mapped([
        base[0] * weight + tint[0] * (1.0 - weight),
        base[1] * weight + tint[1] * (1.0 - weight),
        base[2] * weight + tint[2] * (1.0 - weight),
        1.0,
    ])
}

pub(super) fn region_actions(state: &AppState, tokens: AdloTokens, prefix: &str) -> El {
    let language = state.language;
    let maximize_label = t(language, "terminal.maximize");
    let maximize_pending = t(language, "terminal.maximizePending");
    let kill_label = t(language, "terminal.kill");
    let kill_prefix = prefix.to_string();
    row()
        .key(format!("{prefix}-region-actions"))
        .absolute(0.0, 8.0)
        .w_full()
        .px(8.0)
        .gap(4.0)
        .items_center()
        .justify_end()
        .child(icon_button(
            tokens,
            IconButton {
                key: &format!("{prefix}-maximize"),
                glyph: &icons::PANELS_EXPAND,
                label: maximize_label,
                help: maximize_pending,
                enabled: false,
                active: false,
                size: 22.0,
            },
            |_s: &mut AppState| {},
        ))
        .child(icon_button(
            tokens,
            IconButton {
                key: &format!("{prefix}-kill"),
                glyph: &icons::CLOSE,
                label: kill_label,
                help: kill_label,
                enabled: host_running(state, prefix) && host_session(state, prefix).is_some(),
                active: false,
                size: 22.0,
            },
            move |s: &mut AppState| dispatch(s, Action::TerminalKillAt(kill_prefix.clone())),
        ))
}
