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

fn bar_icon_button<S: 'static>(
    tokens: AdloTokens,
    key: &str,
    glyph: &'static Icon,
    label: impl Into<String>,
    active: bool,
    size: f32,
    handler: impl Fn(&mut S) + 'static,
) -> El {
    let label = label.into();
    row()
        .key(key)
        .role("button")
        .label(label.clone())
        .help(label)
        .focusable(true)
        .size(size, size)
        .items_center()
        .justify_center()
        .radius(2.0)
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

fn disabled_bar_button(
    tokens: AdloTokens,
    key: &str,
    glyph: &'static Icon,
    label: impl Into<String>,
) -> El {
    let label = label.into();
    row()
        .key(key)
        .role("button")
        .label(label.clone())
        .help(label)
        .disabled(true)
        .focusable(false)
        .size(36.0, 36.0)
        .items_center()
        .justify_center()
        .layer_opacity(0.4)
        .child(icon(glyph, 16.0).color(tokens.text_muted))
}

fn notification_button(state: &AppState, tokens: AdloTokens) -> El {
    let language = state.language;
    let open = state.notifications.panel_open;
    let label = t(language, "notifTitle").to_string();
    let mut button = row()
        .key("titlebar-notifications")
        .role("button")
        .label(label.clone())
        .help(t(language, "notifButtonTooltip"))
        .focusable(true)
        .focus_group_item(false)
        .size(36.0, 36.0)
        .items_center()
        .justify_center()
        .radius(2.0)
        .fill(if open {
            tokens.hover
        } else {
            rune::Color::TRANSPARENT
        })
        .hover_fill(tokens.hover)
        .press_fill(tokens.pressed)
        .child(icon(&icons::BELL, 16.0).color(if open {
            tokens.text
        } else {
            tokens.text_secondary
        }))
        .on_press(|s: &mut AppState| dispatch(s, Action::NotificationsTogglePanel));
    if let Some(badge) = state.notifications.badge_text() {
        button = button.child(
            row()
                .key("titlebar-notifications-count")
                .role("status")
                .label(badge.clone())
                .absolute(18.0, 2.0)
                .min_w(14.0)
                .h(14.0)
                .padding(2.0)
                .items_center()
                .justify_center()
                .radius(7.0)
                .fill(tokens.accent)
                .child(txt(badge, tokens.on_accent, 9.0, 600.0)),
        );
    }
    button
}

fn window_button(
    tokens: AdloTokens,
    key: &str,
    glyph: &'static Icon,
    label: &str,
    danger_hover: bool,
    handler: impl Fn(&mut AppState, &mut rune::Tx) + 'static,
) -> El {
    let close_hover = rune::Color::srgb(0xe81123);
    row()
        .key(key)
        .role("button")
        .label(label.to_string())
        .help(label)
        .focusable(true)
        .size(36.0, TITLEBAR_HEIGHT)
        .items_center()
        .justify_center()
        .radius(0.0)
        .hover_fill(if danger_hover {
            close_hover
        } else {
            tokens.hover
        })
        .press_fill(if danger_hover {
            close_hover
        } else {
            tokens.pressed
        })
        .child(icon(glyph, 14.0).color(tokens.text_secondary))
        .on_press(handler)
}

fn tab_title(state: &AppState, tab: &CenterTab) -> String {
    match tab.kind {
        CenterTabKind::Launcher => t(state.language, "center.newTab").to_string(),
        CenterTabKind::Browser => {
            let fallback = t(state.language, "browser.newTab").to_string();
            tab.ref_id
                .as_deref()
                .and_then(|id| state.browser.tab(id))
                .map(|browser_tab| browser_tab.title.trim().to_string())
                .filter(|title| !title.is_empty())
                .unwrap_or(fallback)
        }
        CenterTabKind::Terminal => {
            let chooser_active = state.terminal.center_chooser_open
                && tab.ref_id.is_none()
                && state.shell.center_active_tab_id.as_deref() == Some(tab.id.as_str());
            if chooser_active {
                t(state.language, "terminal.new").to_string()
            } else {
                tab.ref_id
                    .as_deref()
                    .and_then(|id| state.terminal.session_label(id))
                    .unwrap_or_else(|| t(state.language, "center.tab.terminal").to_string())
            }
        }
    }
}

fn tab_icon(tab: &CenterTab) -> &'static Icon {
    match tab.kind {
        CenterTabKind::Launcher => &icons::NEW_TAB_PAGE,
        CenterTabKind::Browser => &icons::GLOBE,
        CenterTabKind::Terminal => &icons::TERMINAL,
    }
}

fn center_tab(
    state: &AppState,
    tokens: AdloTokens,
    tab: &CenterTab,
    index: usize,
    active: bool,
) -> El {
    let id = tab.id.clone();
    let close_id = tab.id.clone();
    let drag_id = tab.id.clone();
    let return_id = tab.id.clone();
    let show_return = tab.kind == CenterTabKind::Terminal && tab.ref_id.is_some();
    let title = tab_title(state, tab);
    let tab_row = row()
        .key(format!("center-tab-{}", tab.id))
        .role("tab")
        .label(title.clone())
        .a11y_selected(active)
        .focusable(true)
        .focus_group_item(true)
        .grow(1.0)
        .shrink()
        .min_w(100.0)
        .max_w(180.0)
        .h(26.0)
        .padding(8.0)
        .gap(6.0)
        .items_center()
        .radius(6.0)
        .fill(if active {
            tokens.pressed
        } else {
            rune::Color::TRANSPARENT
        })
        .hover_fill(if active { tokens.pressed } else { tokens.hover })
        .child(icon(tab_icon(tab), 14.0).color(tokens.text_secondary))
        .child(
            crate::kit::widgets::txt(
                title,
                if active {
                    tokens.text
                } else {
                    tokens.text_secondary
                },
                12.0,
                400.0,
            )
            .grow(1.0)
            .shrink()
            .truncate(),
        );
    // The legacy strip overlays its 46px action cluster on the tab's right
    // edge (22px buttons with a 2px gap, extending 2px past the 8px padding).
    let mut actions = row().gap(2.0).items_center().mr(-2.0);
    if show_return {
        actions = actions.child(
            row()
                .key(format!("center-tab-return-{}", tab.id))
                .role("button")
                .label(t(state.language, "center.tab.showInRightPanel").to_string())
                .help(t(state.language, "center.tab.showInRightPanel"))
                .focusable(true)
                .focus_group_item(false)
                .size(22.0, 22.0)
                .items_center()
                .justify_center()
                .radius(2.0)
                .hover_fill(tokens.hover)
                .group_opacity(0.0, 1.0)
                .child(icon(&icons::ARROW_DOWN_RIGHT, 12.0).color(tokens.text_secondary))
                .on_press(move |s: &mut AppState| {
                    dispatch(s, Action::TerminalCenterReturnToPanel(return_id.clone()));
                }),
        );
    }
    actions = actions.child(
        row()
            .key(format!("center-tab-close-{}", tab.id))
            .role("button")
            .label(t(state.language, "common.close").to_string())
            .focusable(true)
            .focus_group_item(false)
            .size(22.0, 22.0)
            .items_center()
            .justify_center()
            .radius(2.0)
            .hover_fill(tokens.hover)
            .group_opacity(0.0, 1.0)
            .child(icon(&icons::CLOSE, 12.0).color(tokens.text_secondary))
            .on_press(move |s: &mut AppState| {
                dispatch(s, Action::CenterTabClose(close_id.clone()));
            }),
    );
    tab_row
        .child(actions)
        .hover_group()
        .on_press(move |s: &mut AppState| {
            dispatch(s, Action::CenterTabSelect(id.clone()));
        })
        .on_drag(
            move |s: &mut AppState, drag: &mut Drag, _tx: &mut rune::Tx| {
                if matches!(drag.phase, Phase::Up) {
                    let step = drag.w + 4.0;
                    let to = (index as f32 + (drag.dx / step).round())
                        .round()
                        .clamp(0.0, s.shell.center_tabs.len().saturating_sub(1) as f32)
                        as usize;
                    dispatch(
                        s,
                        Action::CenterTabReorder {
                            id: drag_id.clone(),
                            to_index: to,
                        },
                    );
                }
            },
        )
}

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

fn menu_category(state: &AppState, tokens: AdloTokens, menu: TitleMenu, label: &str) -> El {
    let active = state.shell.title_menu == Some(menu);
    row()
        .key(format!("title-menu-category-{}", menu_key(menu)))
        .role("menuitem")
        .label(label.to_string())
        .focusable(true)
        .w_full()
        .h(30.0)
        .pl(12.0)
        .pr(12.0)
        .gap(8.0)
        .items_center()
        .justify_between()
        .fill(if active {
            tokens.hover
        } else {
            rune::Color::TRANSPARENT
        })
        .hover_fill(tokens.hover)
        .on_hover(move |s: &mut AppState| dispatch(s, Action::TitleMenuHover(menu)))
        .on_press(move |s: &mut AppState| dispatch(s, Action::TitleMenuOpen(menu)))
        .child(crate::kit::widgets::txt(label, tokens.text, 12.0, 400.0))
        .child(icon(&icons::CHEVRON_RIGHT, 12.0).color(tokens.text_secondary))
}

fn menu_key(menu: TitleMenu) -> &'static str {
    match menu {
        TitleMenu::Root => "root",
        TitleMenu::File => "file",
        TitleMenu::View => "view",
        TitleMenu::Help => "help",
    }
}

fn menu_action_row(
    tokens: AdloTokens,
    key: &str,
    label: &str,
    shortcut: Option<&str>,
    action: Action,
) -> El {
    let mut row = row()
        .key(key)
        .role("menuitem")
        .label(label.to_string())
        .focusable(true)
        .w_full()
        .h(30.0)
        .pl(12.0)
        .pr(12.0)
        .gap(12.0)
        .items_center()
        .justify_between()
        .hover_fill(tokens.hover)
        .press_fill(tokens.pressed)
        .on_press(move |s: &mut AppState| dispatch(s, action.clone()))
        .child(crate::kit::widgets::txt(label, tokens.text, 12.0, 400.0));
    if let Some(shortcut) = shortcut {
        row = row.child(crate::kit::widgets::txt(
            shortcut,
            tokens.text_secondary,
            12.0,
            400.0,
        ));
    }
    row
}

fn menu_action_row_tx(
    tokens: AdloTokens,
    key: &str,
    label: &str,
    shortcut: Option<&str>,
    handler: impl Fn(&mut AppState, &mut rune::Tx) + 'static,
) -> El {
    let mut row = row()
        .key(key)
        .role("menuitem")
        .label(label.to_string())
        .focusable(true)
        .w_full()
        .h(30.0)
        .pl(12.0)
        .pr(12.0)
        .gap(12.0)
        .items_center()
        .justify_between()
        .hover_fill(tokens.hover)
        .press_fill(tokens.pressed)
        .on_press(handler)
        .child(crate::kit::widgets::txt(label, tokens.text, 12.0, 400.0));
    if let Some(shortcut) = shortcut {
        row = row.child(crate::kit::widgets::txt(
            shortcut,
            tokens.text_secondary,
            12.0,
            400.0,
        ));
    }
    row
}

fn menu_disabled_row(tokens: AdloTokens, key: &str, label: &str, shortcut: Option<&str>) -> El {
    let mut row = row()
        .key(key)
        .role("menuitem")
        .label(label.to_string())
        .disabled(true)
        .focusable(false)
        .w_full()
        .h(30.0)
        .pl(12.0)
        .pr(12.0)
        .gap(12.0)
        .items_center()
        .justify_between()
        .layer_opacity(0.5)
        .child(crate::kit::widgets::txt(label, tokens.text, 12.0, 400.0));
    if let Some(shortcut) = shortcut {
        row = row.child(crate::kit::widgets::txt(
            shortcut,
            tokens.text_secondary,
            12.0,
            400.0,
        ));
    }
    row
}

fn menu_separator(tokens: AdloTokens, key: &str) -> El {
    el().key(key)
        .w_full()
        .h(1.0)
        .fill(tokens.border_subtle)
        .my(4.0)
}

fn menu_items(state: &AppState, tokens: AdloTokens, menu: TitleMenu) -> El {
    let language = state.language;
    let mut items = col()
        .key("title-menu-items")
        .gap(0.0)
        .pt(5.0)
        .pb(5.0)
        .pl(5.0)
        .pr(5.0);
    match menu {
        TitleMenu::Root => {}
        TitleMenu::File => {
            items = items
                .child(menu_action_row_tx(
                    tokens,
                    "menu-new-workspace",
                    t(language, "menu.newWorkspace"),
                    Some("Ctrl+N"),
                    |s, tx| {
                        crate::features::settings::shortcuts::open_workspace_folder(s, tx, false);
                    },
                ))
                .child(menu_action_row_tx(
                    tokens,
                    "menu-add-workspace",
                    t(language, "menu.addWorkspace"),
                    Some("Ctrl+O"),
                    |s, tx| {
                        crate::features::settings::shortcuts::open_workspace_folder(s, tx, true);
                    },
                ))
                .child(menu_separator(tokens, "menu-file-sep"))
                .child(
                    row()
                        .key("menu-exit")
                        .role("menuitem")
                        .label(t(language, "menu.exit").to_string())
                        .focusable(true)
                        .w_full()
                        .h(30.0)
                        .pl(12.0)
                        .pr(12.0)
                        .gap(12.0)
                        .items_center()
                        .justify_between()
                        .hover_fill(tokens.hover)
                        .on_press(|_s: &mut AppState, tx: &mut rune::Tx| tx.quit())
                        .child(crate::kit::widgets::txt(
                            t(language, "menu.exit"),
                            tokens.text,
                            12.0,
                            400.0,
                        ))
                        .child(crate::kit::widgets::txt(
                            "Alt+F4",
                            tokens.text_secondary,
                            12.0,
                            400.0,
                        )),
                );
        }
        TitleMenu::View => {
            for (tool, key, label_key, shortcut) in [
                (
                    ToolId::Files,
                    "menu-open-files",
                    "menu.openFiles",
                    "Ctrl+Shift+E",
                ),
                (
                    ToolId::Changes,
                    "menu-open-changes",
                    "menu.openChanges",
                    "Ctrl+Shift+G",
                ),
                (
                    ToolId::Browser,
                    "menu-open-browser",
                    "menu.openBrowser",
                    "Ctrl+Shift+B",
                ),
                (
                    ToolId::Plugins,
                    "menu-open-plugins",
                    "menu.openPlugins",
                    "Ctrl+Shift+X",
                ),
                (
                    ToolId::Terminal,
                    "menu-open-terminal",
                    "menu.openTerminal",
                    "Ctrl+Shift+`",
                ),
            ] {
                items = items.child(menu_action_row(
                    tokens,
                    key,
                    t(language, label_key),
                    Some(shortcut),
                    Action::SelectTool(tool),
                ));
            }
            items = items
                .child(menu_separator(tokens, "menu-view-sep-1"))
                .child(menu_disabled_row(
                    tokens,
                    "menu-zoom-in",
                    t(language, "menu.zoomIn"),
                    Some("Ctrl+Shift+Plus"),
                ))
                .child(menu_disabled_row(
                    tokens,
                    "menu-zoom-out",
                    t(language, "menu.zoomOut"),
                    Some("Ctrl+-"),
                ))
                .child(menu_disabled_row(
                    tokens,
                    "menu-zoom-reset",
                    t(language, "menu.resetZoom"),
                    Some("Ctrl+0"),
                ))
                .child(menu_separator(tokens, "menu-view-sep-2"))
                .child(menu_action_row(
                    tokens,
                    "menu-settings",
                    t(language, "menu.settings"),
                    Some("Ctrl+Shift+Comma"),
                    Action::SelectTool(ToolId::Settings),
                ));
        }
        TitleMenu::Help => {
            items = items
                .child(menu_action_row(
                    tokens,
                    "menu-shortcuts",
                    t(language, "menu.shortcuts"),
                    None,
                    Action::OpenSettingsGroup(crate::app::state::SettingsGroup::Shortcuts),
                ))
                .child(menu_action_row(
                    tokens,
                    "menu-license",
                    t(language, "menu.license"),
                    None,
                    Action::SettingsAboutDialogOpen(
                        crate::features::settings::model::AboutDialogKind::License,
                    ),
                ));
        }
    }
    items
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

fn panel_text_button(
    tokens: AdloTokens,
    key: impl Into<String>,
    label: impl Into<String>,
    handler: impl Fn(&mut AppState) + 'static,
) -> El {
    let key = key.into();
    let label = label.into();
    row()
        .key(key)
        .role("button")
        .label(label.clone())
        .help(label.clone())
        .focusable(true)
        .h(22.0)
        .px(5.0)
        .items_center()
        .justify_center()
        .radius(2.0)
        .hover_fill(tokens.hover)
        .press_fill(tokens.pressed)
        .child(txt(label, tokens.text_secondary, 10.5, 500.0))
        .on_press(handler)
}

fn card_icon_button(
    tokens: AdloTokens,
    key: impl Into<String>,
    glyph: &'static Icon,
    label: impl Into<String>,
    handler: impl Fn(&mut AppState) + 'static,
) -> El {
    let key = key.into();
    let label = label.into();
    row()
        .key(key)
        .role("button")
        .label(label.clone())
        .help(label)
        .focusable(true)
        .size(20.0, 20.0)
        .items_center()
        .justify_center()
        .radius(2.0)
        .hover_fill(tokens.hover)
        .press_fill(tokens.pressed)
        .child(icon(glyph, 12.0).color(tokens.text_secondary))
        .on_press(handler)
}

fn disabled_unsupported_button(tokens: AdloTokens, key: &str, label: &str) -> El {
    row()
        .key(key)
        .role("button")
        .label(label.to_string())
        .help(label.to_string())
        .disabled(true)
        .focusable(false)
        .h(24.0)
        .px(8.0)
        .items_center()
        .justify_center()
        .radius(2.0)
        .fill(tokens.hover)
        .layer_opacity(0.5)
        .child(txt(label, tokens.text_muted, 10.5, 600.0))
}

fn notification_header(
    item: &NotificationItem,
    state: &AppState,
    tokens: AdloTokens,
    title: String,
) -> El {
    let language = state.language;
    let id = item.id.clone();
    let time = format_relative_time(item.timestamp, state.notifications.now_ms, language);
    row()
        .w_full()
        .gap(6.0)
        .items_center()
        .child(txt(title, tokens.text, 12.0, 600.0).grow(1.0).truncate())
        .child(txt(time, tokens.text_muted, 10.0, 400.0))
        .child(card_icon_button(
            tokens,
            format!("notification-close-{}", item.id),
            &icons::CLOSE,
            t(language, "notifClose"),
            move |s: &mut AppState| dispatch(s, Action::NotificationClose(id.clone())),
        ))
}

fn notification_body(
    item: &NotificationItem,
    state: &AppState,
    tokens: AdloTokens,
    summary: &str,
    expanded_kind: &'static str,
) -> El {
    let language = state.language;
    let expand_id = item.id.clone();
    let copy_id = item.id.clone();
    let mut card = col().w_full().gap(5.0);
    card = card.child(
        txt(summary.to_string(), tokens.text_secondary, 11.0, 400.0)
            .key(format!("notification-summary-{}", item.id))
            .wrap(),
    );
    if item.expanded {
        let details = if item.full_info.trim().is_empty() {
            summary.to_string()
        } else {
            item.full_info.clone()
        };
        card = card.child(
            col()
                .w_full()
                .padding(6.0)
                .radius(2.0)
                .fill(tokens.bg)
                .border(1.0, tokens.border_subtle)
                .child(
                    txt(details, tokens.text_secondary, 10.0, 400.0)
                        .key(format!("notification-details-{}", item.id))
                        .wrap(),
                ),
        );
    }
    let expand_label = match (expanded_kind, item.expanded) {
        ("update", false) => t(language, "updateExpandNotes"),
        ("update", true) => t(language, "updateCollapseNotes"),
        (_, false) => t(language, "notifExpandDetails"),
        (_, true) => t(language, "notifCollapseDetails"),
    };
    let expand_glyph = if item.expanded {
        &icons::CHEVRON_UP
    } else {
        &icons::CHEVRON_DOWN
    };
    let footer = row()
        .key(format!("notification-footer-{}", item.id))
        .w_full()
        .gap(4.0)
        .items_center()
        .child(card_icon_button(
            tokens,
            format!("notification-copy-{}", item.id),
            &icons::CLIPBOARD,
            t(language, "notifCopyFullInfo"),
            move |s: &mut AppState| dispatch(s, Action::NotificationCopy(copy_id.clone())),
        ))
        .child(
            txt(t(language, "notifCopyHint"), tokens.text_muted, 9.5, 400.0)
                .grow(1.0)
                .truncate(),
        )
        .child(
            row()
                .key(format!("notification-expand-{}", item.id))
                .role("button")
                .label(expand_label.to_string())
                .help(expand_label.to_string())
                .focusable(true)
                .size(22.0, 22.0)
                .items_center()
                .justify_center()
                .radius(2.0)
                .hover_fill(tokens.hover)
                .press_fill(tokens.pressed)
                .child(icon(expand_glyph, 12.0).color(tokens.text_secondary))
                .on_press(move |s: &mut AppState| {
                    dispatch(s, Action::NotificationToggleExpand(expand_id.clone()));
                }),
        );
    card.child(footer)
}

fn conflict_card(state: &AppState, tokens: AdloTokens, item: &NotificationItem) -> El {
    let language = state.language;
    let mark_id = item.id.clone();
    let header = notification_header(
        item,
        state,
        tokens,
        t(language, "notifConflictTitle").to_string(),
    );
    let mut card = col()
        .key(format!("notification-{}", item.id))
        .role("article")
        .label(t(language, "notifConflictTitle").to_string())
        .w_full()
        .gap(4.0)
        .padding(8.0)
        .radius(4.0)
        .fill(tokens.surface_raised)
        .border(
            1.0,
            if item.read {
                tokens.border
            } else {
                tokens.border_strong
            },
        )
        .hover_fill(tokens.hover)
        .on_press(move |s: &mut AppState| {
            dispatch(s, Action::NotificationMarkRead(mark_id.clone()));
        })
        .child(header);
    card = card.child(notification_body(
        item,
        state,
        tokens,
        &item.summary,
        "conflict",
    ));
    card
}

fn update_card(state: &AppState, tokens: AdloTokens, item: &NotificationItem) -> El {
    let language = state.language;
    let mark_id = item.id.clone();
    let close_id = item.id.clone();
    let version = item.version.as_deref().unwrap_or("—").to_string();
    let time = format_relative_time(item.timestamp, state.notifications.now_ms, language);
    let header = row()
        .w_full()
        .gap(6.0)
        .items_center()
        .child(
            txt(
                t(language, "updateAvailableShort"),
                tokens.text,
                12.0,
                600.0,
            )
            .grow(1.0),
        )
        .child(
            row()
                .key(format!("notification-version-{}", item.id))
                .padding(4.0)
                .radius(3.0)
                .fill(tokens.accent_soft)
                .child(txt(format!("v{version}"), tokens.accent, 10.0, 600.0)),
        )
        .child(txt(time, tokens.text_muted, 10.0, 400.0))
        .child(card_icon_button(
            tokens,
            format!("notification-close-{}", item.id),
            &icons::CLOSE,
            t(language, "notifClose"),
            move |s: &mut AppState| dispatch(s, Action::NotificationClose(close_id.clone())),
        ));
    let summary = if item.summary.trim().is_empty() {
        t(language, "updateNoNotes").to_string()
    } else {
        item.summary.clone()
    };
    col()
        .key(format!("notification-{}", item.id))
        .role("article")
        .label(t(language, "updateAvailableShort").to_string())
        .w_full()
        .gap(5.0)
        .padding(8.0)
        .radius(4.0)
        .fill(tokens.surface_raised)
        .border(
            1.0,
            if item.read {
                tokens.border
            } else {
                tokens.border_strong
            },
        )
        .hover_fill(tokens.hover)
        .on_press(move |s: &mut AppState| {
            dispatch(s, Action::NotificationMarkRead(mark_id.clone()));
        })
        .child(header)
        .child(notification_body(item, state, tokens, &summary, "update"))
        .child(
            row()
                .w_full()
                .gap(6.0)
                .items_center()
                .justify_end()
                .child(panel_text_button(
                    tokens,
                    "notification-skip-version",
                    t(language, "updateSkipVersion"),
                    |s: &mut AppState| dispatch(s, Action::NotificationSkipVersion),
                ))
                .child(disabled_unsupported_button(
                    tokens,
                    "notification-download",
                    t(language, "updateDownload"),
                ))
                .child(disabled_unsupported_button(
                    tokens,
                    "notification-install",
                    t(language, "updateInstallNow"),
                )),
        )
        .child(
            txt(
                t(language, "updateInstallUnavailable"),
                tokens.text_muted,
                9.5,
                400.0,
            )
            .key("notification-install-note")
            .wrap(),
        )
}

fn notification_card(state: &AppState, tokens: AdloTokens, item: &NotificationItem) -> El {
    match item.kind {
        NotificationKind::Conflict => conflict_card(state, tokens, item),
        NotificationKind::Update => update_card(state, tokens, item),
    }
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
