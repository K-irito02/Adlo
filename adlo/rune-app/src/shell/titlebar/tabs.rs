use super::*;

pub(super) fn bar_icon_button<S: 'static>(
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

pub(super) fn disabled_bar_button(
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

pub(super) fn notification_button(state: &AppState, tokens: AdloTokens) -> El {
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

pub(super) fn window_button(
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

pub(super) fn tab_title(state: &AppState, tab: &CenterTab) -> String {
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

pub(super) fn tab_icon(tab: &CenterTab) -> &'static Icon {
    match tab.kind {
        CenterTabKind::Launcher => &icons::NEW_TAB_PAGE,
        CenterTabKind::Browser => &icons::GLOBE,
        CenterTabKind::Terminal => &icons::TERMINAL,
    }
}

pub(super) fn center_tab(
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
