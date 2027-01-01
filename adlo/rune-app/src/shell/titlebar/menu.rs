use super::*;

pub(super) fn menu_category(
    state: &AppState,
    tokens: AdloTokens,
    menu: TitleMenu,
    label: &str,
) -> El {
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

pub(super) fn menu_key(menu: TitleMenu) -> &'static str {
    match menu {
        TitleMenu::Root => "root",
        TitleMenu::File => "file",
        TitleMenu::View => "view",
        TitleMenu::Help => "help",
    }
}

pub(super) fn menu_action_row(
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

pub(super) fn menu_action_row_tx(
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

pub(super) fn menu_disabled_row(
    tokens: AdloTokens,
    key: &str,
    label: &str,
    shortcut: Option<&str>,
) -> El {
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

pub(super) fn menu_separator(tokens: AdloTokens, key: &str) -> El {
    el().key(key)
        .w_full()
        .h(1.0)
        .fill(tokens.border_subtle)
        .my(4.0)
}

pub(super) fn menu_items(state: &AppState, tokens: AdloTokens, menu: TitleMenu) -> El {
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
