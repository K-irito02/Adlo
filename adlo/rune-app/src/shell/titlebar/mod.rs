//! Legacy slot-2 titlebar: hamburger menus, center tab strip, protected drag
//! lane, add-workspace/notification entries, panel toggles and window controls.

use rune::{Drag, El, Icon, Phase, ScrollSpec, col, el, icon, row};

use crate::app::state::{AppState, CenterTab, CenterTabKind, TitleMenu, ToolId};
use crate::app::update::{Action, dispatch};
use crate::design::theme::{AdloTokens, TITLEBAR_HEIGHT};
use crate::features::notifications::{NotificationItem, NotificationKind, format_relative_time};
use crate::i18n::t;
use crate::icons;
use crate::kit::widgets::txt;

mod tabs;
use tabs::*;
mod menu;
use menu::*;
mod notifications;
use notifications::*;

pub fn view(state: &AppState, tokens: AdloTokens, _width: f32, maximized: bool) -> El {
    let language = state.language;
    let both_collapsed = state.shell.left_collapsed && state.shell.right_collapsed;
    let left_group = row().h_full().padding(0.0).pr(8.0).items_center().child(
        bar_icon_button::<AppState>(
            tokens,
            "titlebar-menu",
            &icons::MENU,
            t(language, "titlebar.appMenu"),
            state.shell.title_menu.is_some(),
            32.0,
            |s| {
                let next = s.shell.title_menu.map(|_| ()).is_some();
                if next {
                    dispatch(s, Action::CloseTitleMenu);
                } else {
                    dispatch(s, Action::TitleMenuToggle(TitleMenu::Root));
                }
            },
        )
        .h(35.0),
    );

    let mut strip_scroll = row()
        .key("center-tab-strip-scroll")
        .w_full()
        .h_full()
        .grow(1.0)
        .min_w(0.0)
        .gap(4.0)
        .items_center()
        .pl(4.0)
        .scroll_x();
    for (index, tab) in state.shell.center_tabs.iter().enumerate() {
        let active = state.shell.center_active_tab_id.as_deref() == Some(tab.id.as_str());
        strip_scroll = strip_scroll.child(center_tab(state, tokens, tab, index, active));
    }
    strip_scroll = strip_scroll.child(
        row()
            .key("center-tab-add")
            .role("button")
            .label(t(language, "center.newTab").to_string())
            .help(t(language, "center.newTab").to_string())
            .focusable(true)
            .focus_group_item(false)
            .size(22.0, 22.0)
            .items_center()
            .justify_center()
            .ml(8.0)
            .radius(2.0)
            .hover_fill(tokens.hover)
            .press_fill(tokens.pressed)
            .child(icon(&icons::PLUS, 14.0).color(tokens.text_secondary))
            .on_press(|s: &mut AppState| dispatch(s, Action::CenterTabAdd)),
    );
    let tab_strip = row()
        .key("center-tab-strip")
        .role("tablist")
        .label(t(language, "center.tabStrip").to_string())
        .h_full()
        .grow(1.0)
        .min_w(0.0)
        .items_center()
        .gap(4.0)
        .focus_group()
        .focus_group_axis(rune::FocusGroupAxis::Horizontal)
        .focus_follows()
        .focus_group_active(
            state
                .shell
                .center_active_tab_id
                .as_ref()
                .map(|id| format!("center-tab-{id}"))
                .unwrap_or_default(),
        )
        .child(strip_scroll);

    let drag_lane = el()
        .key("titlebar-drag-lane")
        .w(24.0)
        .h_full()
        .window_drag();

    let panel_group = row()
        .key("titlebar-panel-controls")
        .role("group")
        .label(t(language, "titlebar.windowControls").to_string())
        .h_full()
        .items_center()
        .child(bar_icon_button::<AppState>(
            tokens,
            "titlebar-toggle-both",
            if both_collapsed {
                &icons::PANELS_EXPAND
            } else {
                &icons::PANELS_COLLAPSE
            },
            t(language, "titlebar.panelToggleBoth"),
            false,
            36.0,
            |s| dispatch(s, Action::ToggleBoth),
        ))
        .child(bar_icon_button::<AppState>(
            tokens,
            "titlebar-toggle-left",
            if state.shell.left_collapsed {
                &icons::PANEL_LEFT_CLOSE
            } else {
                &icons::PANEL_LEFT
            },
            t(language, "titlebar.panelToggleLeft"),
            false,
            36.0,
            |s| dispatch(s, Action::ToggleLeft),
        ))
        .child(bar_icon_button::<AppState>(
            tokens,
            "titlebar-toggle-right",
            if state.shell.right_collapsed {
                &icons::PANEL_RIGHT_CLOSE
            } else {
                &icons::PANEL_RIGHT
            },
            t(language, "titlebar.panelToggleRight"),
            false,
            36.0,
            |s| dispatch(s, Action::ToggleRight),
        ));

    let action_group = row()
        .h_full()
        .items_center()
        .child(el().w(1.0).h_full().fill(tokens.border_subtle))
        .child(disabled_bar_button(
            tokens,
            "titlebar-add-workspace",
            &icons::FOLDER_PLUS,
            t(language, "titlebar.addWorkspace"),
        ))
        .child(el().w(1.0).h_full().fill(tokens.border_subtle))
        .child(notification_button(state, tokens))
        .child(el().w(1.0).h_full().fill(tokens.border_subtle));

    let window_group = row()
        .key("titlebar-window-controls")
        .role("group")
        .label(t(language, "titlebar.windowControls").to_string())
        .h_full()
        .items_center()
        .child(el().w(1.0).h_full().fill(tokens.border_subtle))
        .child(window_button(
            tokens,
            "window-minimize",
            &icons::WINDOW_MINIMIZE,
            t(language, "titlebar.windowMinimize"),
            false,
            |_s, tx| tx.minimize(),
        ))
        .child(window_button(
            tokens,
            "window-maximize",
            if maximized {
                &icons::WINDOW_RESTORE
            } else {
                &icons::WINDOW_MAXIMIZE
            },
            if maximized {
                t(language, "titlebar.windowRestore")
            } else {
                t(language, "titlebar.windowMaximize")
            },
            false,
            |_s, tx| tx.toggle_maximized(),
        ))
        .child(window_button(
            tokens,
            "window-close",
            &icons::WINDOW_CLOSE,
            t(language, "titlebar.windowClose"),
            true,
            |_s, tx| tx.close_window(),
        ));

    let content = row()
        .w_full()
        .h(35.0)
        .items_center()
        .child(left_group)
        .child(tab_strip)
        .child(drag_lane)
        .child(action_group)
        .child(panel_group)
        .child(window_group);

    col()
        .key("titlebar")
        .role("banner")
        .label("Titlebar")
        .w_full()
        .h(TITLEBAR_HEIGHT)
        .fill(tokens.bg)
        .border(0.0, rune::Color::TRANSPARENT)
        .child(content)
        .child(el().w_full().h(1.0).fill(tokens.border_subtle))
}

/// Root-level overlay for the open hamburger menu. Rendered after the shell
/// body so it paints above both the titlebar and the center/right content.
pub fn menu_overlay(state: &AppState, tokens: AdloTokens, width: f32, height: f32) -> Option<El> {
    let menu = state.shell.title_menu?;
    let language = state.language;
    let scrim = el()
        .key("title-menu-scrim")
        .absolute(0.0, 0.0)
        .w(width)
        .h(height)
        .on_press(|s: &mut AppState| dispatch(s, Action::CloseTitleMenu));
    let categories = col()
        .key("title-menu-categories")
        .w_full()
        .pt(5.0)
        .pb(5.0)
        .pl(5.0)
        .pr(5.0)
        .child(menu_category(
            state,
            tokens,
            TitleMenu::File,
            t(language, "menu.file"),
        ))
        .child(menu_category(
            state,
            tokens,
            TitleMenu::View,
            t(language, "menu.view"),
        ))
        .child(menu_category(
            state,
            tokens,
            TitleMenu::Help,
            t(language, "menu.help"),
        ));
    let panel = col()
        .key("title-menu-dropdown")
        .role("menu")
        .label(t(language, "titlebar.appMenu").to_string())
        .absolute(0.0, TITLEBAR_HEIGHT + 1.0)
        .w(140.0)
        .h(100.0)
        .radius(6.0)
        .fill(tokens.surface)
        .border(1.0, tokens.border)
        .shadow(10.0, 15.0, rune::Color::BLACK.alpha(0.35))
        .child(categories);
    let mut layer = el()
        .key("title-menu-layer")
        .absolute(0.0, 0.0)
        .w(width)
        .h(height)
        .child(scrim)
        .child(panel);
    if let Some((label_key, index)) = match menu {
        TitleMenu::Root => None,
        TitleMenu::File => Some(("menu.file", 0.0)),
        TitleMenu::View => Some(("menu.view", 1.0)),
        TitleMenu::Help => Some(("menu.help", 2.0)),
    } {
        layer = layer.child(
            col()
                .key("title-menu-submenu")
                .role("menu")
                .label(t(language, label_key).to_string())
                .absolute(143.0, 42.0 + index * 30.0)
                .w(220.0)
                .radius(6.0)
                .fill(tokens.surface)
                .border(1.0, tokens.border)
                .shadow(10.0, 15.0, rune::Color::BLACK.alpha(0.35))
                .child(menu_items(state, tokens, menu)),
        );
    }
    Some(layer)
}

/// Root-level overlay for the notification center dropdown, anchored below the
/// titlebar on the trailing edge.
pub fn notifications_overlay(
    state: &AppState,
    tokens: AdloTokens,
    width: f32,
    height: f32,
) -> Option<El> {
    if !state.notifications.panel_open {
        return None;
    }
    let language = state.language;
    let scrim = el()
        .key("notifications-scrim")
        .absolute(0.0, 0.0)
        .w(width)
        .h(height)
        .on_press(|s: &mut AppState| dispatch(s, Action::NotificationsClosePanel));
    let header = row()
        .key("notifications-header")
        .w_full()
        .h(36.0)
        .px(10.0)
        .items_center()
        .justify_between()
        .child(txt(
            t(language, "notifTitle").to_string(),
            tokens.text,
            12.0,
            600.0,
        ))
        .child(
            row()
                .gap(2.0)
                .items_center()
                .child(panel_text_button(
                    tokens,
                    "notifications-check-update",
                    t(language, "aboutUpdateCheck"),
                    |s: &mut AppState| {
                        dispatch(s, Action::UpdateCheckRequested { manual: true });
                    },
                ))
                .child(panel_text_button(
                    tokens,
                    "notifications-mark-all-read",
                    t(language, "notifMarkAllRead"),
                    |s: &mut AppState| dispatch(s, Action::NotificationsMarkAllRead),
                ))
                .child(panel_text_button(
                    tokens,
                    "notifications-clear-all",
                    t(language, "notifClearAll"),
                    |s: &mut AppState| dispatch(s, Action::NotificationsClearAll),
                )),
        );
    let mut body = col()
        .key("notifications-body")
        .w_full()
        .h(360.0)
        .gap(6.0)
        .padding(8.0)
        .scroll(ScrollSpec::default());
    if state.notifications.items.is_empty() {
        body = body.child(
            col()
                .key("notifications-empty")
                .w_full()
                .h(120.0)
                .items_center()
                .justify_center()
                .child(txt(
                    t(language, "notifEmpty"),
                    tokens.text_muted,
                    11.0,
                    400.0,
                )),
        );
    } else {
        for item in &state.notifications.items {
            body = body.child(notification_card(state, tokens, item));
        }
    }
    let panel_width = 300.0;
    let panel_x = (width - panel_width - 8.0).max(8.0);
    let panel = col()
        .key("notifications-panel")
        .role("dialog")
        .label(t(language, "notifTitle").to_string())
        .absolute(panel_x, TITLEBAR_HEIGHT + 2.0)
        .w(panel_width)
        .radius(6.0)
        .fill(tokens.surface)
        .border(1.0, tokens.border)
        .shadow(10.0, 15.0, rune::Color::BLACK.alpha(0.35))
        .child(header)
        .child(el().w_full().h(1.0).fill(tokens.border_subtle))
        .child(body);
    Some(
        el().key("notifications-layer")
            .absolute(0.0, 0.0)
            .w(width)
            .h(height)
            .child(scrim)
            .child(panel),
    )
}
