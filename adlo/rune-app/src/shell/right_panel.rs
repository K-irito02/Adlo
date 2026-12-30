//! Right panel: navigation strip, toolbar, internal sidebar upper/lower and
//! main content. All five zones remain present for every tool; Settings hosts
//! its twelve-group navigation in the internal upper sidebar.

use adlo_protocol::TaskStatus;
use rune::{El, ScrollSpec, col, row};

use crate::app::state::{AppState, SettingsGroup, ToolId};
use crate::app::update::{Action, dispatch};
use crate::design::theme::{AdloTokens, NAV_BUTTON, NAV_HEIGHT, TOOLBAR_HEIGHT, TOOLBAR_MIN};
use crate::i18n::t;
use crate::kit::widgets::{Tone, badge, divider, hint, icon_button, section_title, txt};

const SIDEBAR_WIDTH: f32 = 132.0;
const SIDEBAR_WIDTH_NARROW: f32 = 116.0;

pub fn view(state: &AppState, tokens: AdloTokens, panel_width: f32) -> El {
    let language = state.language;
    if state.shell.right_collapsed {
        return col()
            .key("rightpanel")
            .role("region")
            .label(t(language, "tool.settings").to_string())
            .w(40.0)
            .h_full()
            .fill(tokens.surface)
            .border(1.0, tokens.border)
            .items_center()
            .padding(5.0)
            .child(icon_button::<AppState>(
                tokens,
                "rightpanel-expand",
                "R",
                t(language, "tool.expandRight"),
                false,
                true,
                NAV_BUTTON,
                true,
                |s| dispatch(s, Action::ToggleRight),
            ));
    }
    let sidebar_width = if panel_width < 340.0 {
        SIDEBAR_WIDTH_NARROW
    } else {
        SIDEBAR_WIDTH
    };
    let mut nav = row()
        .key("rightpanel-nav")
        .role("tablist")
        .label(t(language, "tool.settings").to_string())
        .w_full()
        .h(NAV_HEIGHT)
        .fill(tokens.surface)
        .border(1.0, tokens.border)
        .items_center();
    for tool in ToolId::all() {
        let selected = state.shell.active_tool == tool;
        let label = t(language, tool.label_key());
        nav = nav.child(icon_button::<AppState>(
            tokens,
            &format!("nav-{}", tool.key()),
            tool.glyph(),
            label,
            selected,
            true,
            NAV_BUTTON,
            true,
            move |s| dispatch(s, Action::SelectTool(tool)),
        ));
    }
    nav = nav.child(divider_spacer()).child(icon_button::<AppState>(
        tokens,
        "rightpanel-collapse",
        ">",
        t(language, "tool.collapseRight"),
        false,
        true,
        NAV_BUTTON,
        true,
        |s| dispatch(s, Action::ToggleRight),
    ));

    let toolbar_label = if state.shell.active_tool == ToolId::Settings {
        format!(
            "{} / {}",
            t(language, "tool.settings"),
            t(language, state.shell.settings_group.label_key())
        )
    } else {
        t(language, state.shell.active_tool.label_key()).to_string()
    };
    let toolbar = row()
        .key("rightpanel-toolbar")
        .role("toolbar")
        .label(toolbar_label.clone())
        .w_full()
        .h(TOOLBAR_HEIGHT)
        .min_h(TOOLBAR_MIN)
        .padding(8.0)
        .gap(6.0)
        .items_center()
        .fill(tokens.bg)
        .border(1.0, tokens.border)
        .child(
            txt(toolbar_label.clone(), tokens.text_secondary, 12.0, 500.0)
                .key("rightpanel-toolbar-label")
                .truncate(),
        );

    let upper = if state.shell.active_tool == ToolId::Settings {
        settings_nav(state, tokens)
    } else {
        col()
            .key("rightpanel-sidebar-upper")
            .role("group")
            .label(t(language, "shell.placeholder").to_string())
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .padding(8.0)
            .gap(6.0)
            .fill(tokens.surface)
            .scroll(ScrollSpec::default())
            .child(txt(
                t(language, "shell.placeholder"),
                tokens.text_muted,
                12.0,
                500.0,
            ))
            .child(hint(
                tokens,
                t(language, state.shell.active_tool.label_key()),
            ))
    };

    let lower = col()
        .key("rightpanel-sidebar-lower")
        .role("group")
        .label("Adlo version".to_string())
        .w_full()
        .h(96.0)
        .padding(8.0)
        .gap(4.0)
        .fill(tokens.surface)
        .border(1.0, tokens.border)
        .child(txt("Adlo 0.1.0", tokens.text_secondary, 12.0, 600.0))
        .child(hint(
            tokens,
            format!("Protocol v{}", adlo_protocol::PROTOCOL_VERSION),
        ))
        .child(badge(
            tokens,
            "rightpanel-sidebar-lower-badge",
            t(language, "shell.placeholder"),
            Tone::Neutral,
        ));

    let main_content = if state.shell.active_tool == ToolId::Settings {
        crate::features::settings::view::view(state, tokens)
    } else {
        tool_placeholder(state, tokens)
    };
    let main = col()
        .key("rightpanel-main")
        .role("region")
        .label(toolbar_label)
        .grow(1.0)
        .min_w(0.0)
        .min_h(0.0)
        .h_full()
        .fill(tokens.bg)
        .scroll(ScrollSpec::default())
        .child(main_content);

    let body = row()
        .key("rightpanel-body")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .shrink()
        .child(
            col()
                .key("rightpanel-sidebar")
                .w(sidebar_width)
                .h_full()
                .min_h(0.0)
                .border(1.0, tokens.border)
                .child(upper)
                .child(divider(tokens, "rightpanel-sidebar-divider"))
                .child(lower),
        )
        .child(main);

    col()
        .key("rightpanel")
        .role("region")
        .label(t(language, "tool.settings").to_string())
        .w(panel_width)
        .min_w(crate::design::theme::RIGHT_MIN)
        .h_full()
        .fill(tokens.bg)
        .border(1.0, tokens.border)
        .child(nav)
        .child(toolbar)
        .child(body)
}

fn divider_spacer() -> El {
    rune::el().grow(1.0)
}

fn settings_nav(state: &AppState, tokens: AdloTokens) -> El {
    let language = state.language;
    let mut list = col()
        .key("rightpanel-sidebar-upper")
        .role("navigation")
        .label(t(language, "settings.title").to_string())
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .padding(4.0)
        .gap(2.0)
        .fill(tokens.surface)
        .scroll(ScrollSpec::default());
    for group in SettingsGroup::ALL {
        let selected = state.shell.settings_group == group;
        let label = t(language, group.label_key());
        list = list.child(
            row()
                .key(format!("settings-nav-{}", group.key()))
                .role("tab")
                .label(label.to_string())
                .checked(selected)
                .focusable(true)
                .w_full()
                .h(26.0)
                .padding(6.0)
                .items_center()
                .radius(2.0)
                .fill(if selected {
                    tokens.accent_soft
                } else {
                    tokens.surface
                })
                .hover_fill(tokens.hover)
                .press_fill(tokens.pressed)
                .child(txt(
                    label,
                    if selected { tokens.accent } else { tokens.text },
                    12.0,
                    if selected { 600.0 } else { 400.0 },
                ))
                .on_press(move |s: &mut AppState| dispatch(s, Action::SelectGroup(group))),
        );
    }
    list
}

fn tool_placeholder(state: &AppState, tokens: AdloTokens) -> El {
    let language = state.language;
    let tool = state.shell.active_tool;
    col()
        .key(format!("tool-placeholder-{}", tool.key()))
        .w_full()
        .gap(8.0)
        .padding(12.0)
        .child(section_title(tokens, t(language, tool.label_key())))
        .child(hint(tokens, t(language, "shell.center.hint")))
        .child(badge(
            tokens,
            format!("tool-placeholder-badge-{}", tool.key()),
            t(language, "shell.placeholder"),
            Tone::Neutral,
        ))
}

#[allow(dead_code)]
fn _unused_task_status(_: TaskStatus) {}
