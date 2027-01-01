//! Legacy right panel: ToolSwitcher (six tools, old display order) plus one
//! active tool host. The panel has no permanently split five-zone body; each
//! tool owns its toolbar and navigator.

use rune::{Drag, El, Icon, Phase, col, el, icon, row};

use crate::app::state::{AppState, ToolId};
use crate::app::update::{Action, dispatch};
use crate::design::theme::{AdloTokens, NAV_BUTTON, NAV_HEIGHT};
use crate::i18n::t;
use crate::icons;
use crate::kit::widgets::{hint, section_title, txt};

fn tool_icon(tool: ToolId) -> &'static Icon {
    match tool {
        ToolId::Files => &icons::FILES,
        ToolId::Changes => &icons::GIT_FORK,
        ToolId::Browser => &icons::GLOBE,
        ToolId::Terminal => &icons::TERMINAL,
        ToolId::Plugins => &icons::PLUG,
        ToolId::Settings => &icons::SETTINGS,
    }
}

fn tool_shortcut(tool: ToolId) -> &'static str {
    match tool {
        ToolId::Files => "Ctrl+Shift+E",
        ToolId::Changes => "Ctrl+Shift+G",
        ToolId::Browser => "Ctrl+Shift+B",
        ToolId::Terminal => "Ctrl+Shift+`",
        ToolId::Plugins => "Ctrl+Shift+X",
        ToolId::Settings => "Ctrl+Shift+,",
    }
}

fn tool_tab(state: &AppState, tokens: AdloTokens, tool: ToolId, active: bool) -> El {
    let label = t(state.language, tool.label_key());
    let badge = state.shell.tool_badges.get(&tool).copied().unwrap_or(0);
    let mut tab = row()
        .key(format!("tool-tab-{}", tool.key()))
        .role("tab")
        .label(label.to_string())
        .help(format!("{label} · {}", tool_shortcut(tool)))
        .a11y_selected(active)
        .focusable(true)
        .focus_group_item(true)
        .size(NAV_BUTTON, NAV_HEIGHT)
        .items_center()
        .justify_center()
        .radius(0.0)
        .fill(if active {
            tokens.hover
        } else {
            rune::Color::TRANSPARENT
        })
        .hover_fill(tokens.hover)
        .press_fill(tokens.pressed)
        .on_press(move |s: &mut AppState| dispatch(s, Action::SelectTool(tool)))
        .child(icon(tool_icon(tool), 16.0).color(if active {
            tokens.text
        } else {
            tokens.text_secondary
        }));
    if badge > 0 {
        tab = tab.child(
            row()
                .key(format!("tool-badge-{}", tool.key()))
                .role("status")
                .label(badge.to_string())
                .absolute(14.0, 1.0)
                .min_w(14.0)
                .h(14.0)
                .padding(2.0)
                .items_center()
                .justify_center()
                .radius(7.0)
                .fill(tokens.pressed)
                .child(txt(badge.to_string(), tokens.text, 9.0, 600.0)),
        );
    }
    tab
}

fn switcher_button(
    tokens: AdloTokens,
    key: &str,
    glyph: &'static Icon,
    label: &str,
    active: bool,
    handler: impl Fn(&mut AppState) + 'static,
) -> El {
    row()
        .key(key)
        .role("button")
        .label(label.to_string())
        .help(label.to_string())
        .focusable(true)
        .size(NAV_BUTTON, NAV_HEIGHT)
        .items_center()
        .justify_center()
        .radius(0.0)
        .fill(if active {
            tokens.hover
        } else {
            rune::Color::TRANSPARENT
        })
        .hover_fill(tokens.hover)
        .press_fill(tokens.pressed)
        .child(icon(glyph, 16.0).color(tokens.text_secondary))
        .on_press(handler)
}

fn tool_switcher(state: &AppState, tokens: AdloTokens) -> El {
    let language = state.language;
    let active = state.shell.active_tool;
    let mut tabs = row()
        .key("tool-switcher-tabs")
        .role("tablist")
        .label(t(language, "tool.switcher").to_string())
        .items_center()
        .focus_group()
        .focus_group_axis(rune::FocusGroupAxis::Horizontal)
        .focus_follows()
        .focus_group_active(format!("tool-tab-{}", active.key()));
    for tool in ToolId::all() {
        tabs = tabs.child(tool_tab(state, tokens, tool, active == tool));
    }
    let toolbar_collapsed = state.shell.toolbar_is_collapsed(active);
    let toolbar_label = t(
        language,
        if toolbar_collapsed {
            "rightpanel.toolbarExpand"
        } else {
            "rightpanel.toolbarCollapse"
        },
    );
    let expand_label = t(
        language,
        if state.shell.right_maximized {
            "rightpanel.restore"
        } else {
            "rightpanel.expand"
        },
    );
    row()
        .key("rightpanel-nav")
        .role("toolbar")
        .label(t(language, "tool.switcher").to_string())
        .w_full()
        .h(NAV_HEIGHT + 1.0)
        .fill(tokens.bg)
        .border_sides([0.0, 0.0, 1.0, 0.0], tokens.border_subtle)
        .items_center()
        .child(tabs)
        .child(el().grow(1.0))
        .child(switcher_button(
            tokens,
            "rightpanel-toolbar-toggle",
            if toolbar_collapsed {
                &icons::CHEVRON_DOWN
            } else {
                &icons::CHEVRON_UP
            },
            toolbar_label,
            false,
            move |s| dispatch(s, Action::ToolbarCollapsedToggle(s.shell.active_tool)),
        ))
        .child(
            el().w(1.0)
                .h(NAV_HEIGHT - 14.0)
                .my(7.0)
                .mx(2.0)
                .fill(tokens.border_strong),
        )
        .child(switcher_button(
            tokens,
            "rightpanel-expand",
            if state.shell.right_maximized {
                &icons::PANEL_RIGHT_CLOSE
            } else {
                &icons::PANEL_RIGHT
            },
            expand_label,
            state.shell.right_maximized,
            |s| dispatch(s, Action::RightMaximizeToggle),
        ))
}

fn legacy_tool_panel(state: &AppState, tokens: AdloTokens, toolbar_collapsed: bool) -> El {
    let language = state.language;
    let tool = state.shell.active_tool;
    let label = t(language, tool.label_key());
    let mut panel = col()
        .key(format!("tool-placeholder-{}", tool.key()))
        .w_full()
        .h_full()
        .min_h(0.0)
        .fill(tokens.bg);
    if !toolbar_collapsed {
        panel = panel.child(
            row()
                .key("rightpanel-toolbar")
                .role("toolbar")
                .label(label.to_string())
                .w_full()
                .h(40.0)
                .min_h(40.0)
                .padding(8.0)
                .gap(8.0)
                .items_center()
                .border_sides([0.0, 0.0, 1.0, 0.0], tokens.border_subtle)
                .child(icon(tool_icon(tool), 16.0).color(tokens.text_secondary))
                .child(txt(label, tokens.text_secondary, 12.0, 500.0)),
        );
    }
    panel.child(
        col()
            .key(format!("tool-empty-{}", tool.key()))
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .gap(8.0)
            .padding(16.0)
            .items_center()
            .justify_center()
            .child(section_title(tokens, label))
            .child(hint(tokens, t(language, "shell.placeholder"))),
    )
}

fn active_tool_content(state: &AppState, tokens: AdloTokens, toolbar_collapsed: bool) -> El {
    if state.shell.active_tool == ToolId::Settings {
        crate::features::settings::view::view(state, tokens)
    } else if state.shell.active_tool == ToolId::Files {
        crate::features::files::view::view(state, tokens)
    } else if state.shell.active_tool == ToolId::Changes {
        crate::features::changes::view::view(state, tokens)
    } else if state.shell.active_tool == ToolId::Terminal {
        crate::features::terminal::view::view(state, tokens)
    } else if state.shell.active_tool == ToolId::Browser {
        crate::features::browser::view::panel(state, tokens, toolbar_collapsed)
    } else if state.shell.active_tool == ToolId::Plugins {
        crate::features::plugins::view::view(state, tokens)
    } else {
        legacy_tool_panel(state, tokens, toolbar_collapsed)
    }
}

/// Right panel. `overlay_left = Some(x)` places it in the legacy partial/full
/// overlay over the center; `None` keeps it docked in the shell grid.
pub fn view(
    state: &AppState,
    tokens: AdloTokens,
    panel_width: f32,
    overlay_left: Option<f32>,
) -> El {
    let language = state.language;
    let toolbar_collapsed = state.shell.toolbar_is_collapsed(state.shell.active_tool);
    let seam = el()
        .key("rightpanel-resize")
        .role("separator")
        .label("Resize right panel".to_string())
        .w(3.0)
        .h_full()
        .fill(rune::Color::TRANSPARENT)
        .linear_gradient(
            std::f32::consts::FRAC_PI_2,
            [
                (0.0, tokens.accent.alpha(0.38)),
                (0.52, tokens.accent_violet.alpha(0.30)),
                (1.0, tokens.accent_orange.alpha(0.34)),
            ],
        )
        .on_drag(
            |s: &mut AppState, drag: &mut Drag, _tx: &mut rune::Tx| match drag.phase {
                Phase::Down => {
                    drag.data = s.shell.right_width;
                    if s.shell.right_maximized {
                        dispatch(s, Action::RightMaximizeToggle);
                    }
                }
                Phase::Move => {
                    dispatch(s, Action::SetRightWidth(drag.data - drag.dx));
                }
                Phase::Up => {
                    dispatch(s, Action::PersistShell);
                }
            },
        );
    let tool_content = active_tool_content(state, tokens, toolbar_collapsed);
    let tool_content = if state.shell.active_tool == ToolId::Terminal {
        tool_content
    } else {
        tool_content.on_press_within(|s: &mut AppState| {
            dispatch(s, Action::TerminalClearNavigatorActiveWorkspace);
        })
    };
    let content = col()
        .key("rightpanel-content")
        .grow(1.0)
        .min_w(0.0)
        .h_full()
        .fill(tokens.bg)
        .child(
            tool_switcher(state, tokens).on_press_within(|s: &mut AppState| {
                dispatch(s, Action::TerminalClearNavigatorActiveWorkspace);
            }),
        )
        .child(
            col()
                .key("rightpanel-main")
                .role("region")
                .label(t(language, "rightpanel.toolPanel").to_string())
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .child(tool_content),
        );
    let mut root = row()
        .key("rightpanel")
        .role("region")
        .label(t(language, "rightpanel.toolPanel").to_string())
        .w(panel_width)
        .min_w(0.0)
        .h_full()
        .min_h(0.0)
        .fill(tokens.bg)
        .child(seam)
        .child(content);
    if let Some(left) = overlay_left {
        root = root
            .absolute(left, 0.0)
            .shadow(4.0, 16.0, rune::Color::BLACK.alpha(0.25));
    }
    root
}
