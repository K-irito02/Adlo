use super::*;

pub(super) fn unavailable_view(
    state: &AppState,
    tokens: AdloTokens,
    prefix: &str,
    message: String,
) -> El {
    let language = state.language;
    let mut viewport = col()
        .key(format!("{prefix}-viewport"))
        .w_full()
        .grow(1.0)
        .min_w(0.0)
        .min_h(0.0)
        .fill(tokens.bg)
        .items_center()
        .justify_center()
        .padding(16.0);
    let mut card = col()
        .key(format!("{prefix}-unavailable"))
        .role("region")
        .label(t(language, "browser.unavailable").to_string())
        .max_w(420.0)
        .padding(16.0)
        .gap(8.0)
        .items_center()
        .radius(6.0)
        .fill(tokens.surface)
        .border(1.0, tokens.border)
        .child(txt(
            t(language, "browser.unavailable"),
            tokens.text,
            14.0,
            600.0,
        ))
        .child(
            txt(message, tokens.danger, 12.0, 400.0)
                .key(format!("{prefix}-error"))
                .wrap(),
        );
    if state.base_url.is_some() {
        card = card.child(button_sm::<AppState>(
            tokens,
            &format!("{prefix}-retry"),
            t(language, "browser.retry"),
            false,
            true,
            |s: &mut AppState| dispatch(s, Action::BrowserFetchState { silent: false }),
        ));
    }
    viewport = viewport.child(card);
    track_layout(viewport, prefix)
}

pub(super) fn connecting_view(state: &AppState, tokens: AdloTokens, prefix: &str) -> El {
    let language = state.language;
    let mut viewport = col()
        .key(format!("{prefix}-viewport"))
        .w_full()
        .grow(1.0)
        .min_w(0.0)
        .min_h(0.0)
        .fill(tokens.bg)
        .items_center()
        .justify_center()
        .padding(16.0);
    let mut body = col()
        .key(format!("{prefix}-connecting"))
        .gap(6.0)
        .items_center()
        .child(txt(
            t(language, "browser.connecting"),
            tokens.text_secondary,
            12.0,
            400.0,
        ))
        .child(hint(tokens, t(language, "browser.newTabHint")));
    if state.base_url.is_some() && state.browser.error.is_some() {
        body = body.child(
            txt(
                state.browser.error.clone().unwrap_or_default(),
                tokens.danger,
                12.0,
                400.0,
            )
            .key(format!("{prefix}-error"))
            .wrap(),
        );
    }
    viewport = viewport.child(body);
    track_layout(viewport, prefix)
}

pub(super) fn frame_view(
    frame: El,
    state: &AppState,
    prefix: &str,
    tab_id: &str,
    label: String,
) -> El {
    let frame_key = format!("{prefix}-frame");
    let focused = state.browser.page_focused(tab_id);
    let mut frame = frame
        .role("document")
        .label(label)
        .focusable(true)
        .pointer_buttons([PointerButton::Secondary, PointerButton::Middle]);
    if focused {
        frame = frame.ime_cursor();
    }

    let focus_tab = tab_id.to_string();
    frame = frame.on_focus_change(move |s: &mut AppState, focused: bool, _tx: &mut rune::Tx| {
        dispatch(
            s,
            Action::BrowserPageFocus {
                tab_id: focus_tab.clone(),
                focused,
            },
        );
    });

    let drag_tab = tab_id.to_string();
    let drag_key = frame_key.clone();
    frame = frame.on_drag(
        move |s: &mut AppState, drag: &mut rune::Drag, tx: &mut rune::Tx| {
            let tab = drag_tab.clone();
            let (x, y) = clamp_point(drag.x, drag.y, drag.w, drag.h);
            let modifiers = browser_modifiers(tx.mods());
            let button = browser_pointer_button(tx.button());
            let clicks = drag.clicks.max(1);
            match drag.phase {
                rune::Phase::Down => {
                    tx.focus(drag_key.clone(), true);
                    dispatch(
                        s,
                        Action::BrowserPageFocus {
                            tab_id: tab.clone(),
                            focused: true,
                        },
                    );
                    dispatch(
                        s,
                        Action::BrowserPointerInput(BrowserPointerInput {
                            tab_id: tab,
                            action: BrowserPointerAction::Down,
                            x,
                            y,
                            button,
                            modifiers,
                            click_count: clicks,
                        }),
                    );
                }
                rune::Phase::Move => {
                    dispatch(
                        s,
                        Action::BrowserPointerInput(BrowserPointerInput {
                            tab_id: tab,
                            action: BrowserPointerAction::Move,
                            x,
                            y,
                            button,
                            modifiers,
                            click_count: clicks,
                        }),
                    );
                }
                rune::Phase::Up => {
                    dispatch(
                        s,
                        Action::BrowserPointerInput(BrowserPointerInput {
                            tab_id: tab,
                            action: BrowserPointerAction::Up,
                            x,
                            y,
                            button,
                            modifiers,
                            click_count: clicks,
                        }),
                    );
                }
            }
        },
    );

    let move_tab = tab_id.to_string();
    frame = frame.on_pointer_move_local(move |s: &mut AppState, event, tx: &mut rune::Tx| {
        if event.pressing {
            return;
        }
        let (x, y) = clamp_point(event.x, event.y, event.w, event.h);
        dispatch(
            s,
            Action::BrowserPointerInput(BrowserPointerInput {
                tab_id: move_tab.clone(),
                action: BrowserPointerAction::Move,
                x,
                y,
                button: BrowserPointerButton::Left,
                modifiers: browser_modifiers(tx.mods()),
                click_count: 1,
            }),
        );
    });

    let wheel_tab = tab_id.to_string();
    frame = frame.on_wheel(
        move |s: &mut AppState, event: rune::WheelEvent, _tx: &mut rune::Tx| {
            dispatch(
                s,
                Action::BrowserWheelInput(BrowserWheelInput {
                    tab_id: wheel_tab.clone(),
                    x: if event.x.is_finite() {
                        event.x.max(0.0)
                    } else {
                        0.0
                    },
                    y: if event.y.is_finite() {
                        event.y.max(0.0)
                    } else {
                        0.0
                    },
                    delta_x: event.dx,
                    delta_y: event.dy,
                    modifiers: browser_modifiers(event.mods),
                }),
            );
            true
        },
    );

    let hover_tab = tab_id.to_string();
    frame = frame.on_hover_change(move |s: &mut AppState, inside: bool, _tx: &mut rune::Tx| {
        if !inside {
            dispatch(
                s,
                Action::BrowserPointerLeave {
                    tab_id: hover_tab.clone(),
                },
            );
        }
    });

    let key_tab = tab_id.to_string();
    frame = frame.on_key(
        move |s: &mut AppState, event: &rune::KeyEvent, tx: &mut rune::Tx| {
            if s.browser.ime_composing(&key_tab) || !s.browser.page_focused(&key_tab) {
                return true;
            }
            let primary = event.mods.ctrl || event.mods.cmd || event.mods.logo;
            if primary && !event.mods.alt {
                let letter = match &event.key {
                    rune::Key::Command(ch) => Some(ch.to_ascii_lowercase()),
                    rune::Key::Text(text) if text.chars().count() == 1 => {
                        Some(text.chars().next().unwrap_or_default().to_ascii_lowercase())
                    }
                    _ => None,
                };
                match letter {
                    Some('c') => {
                        dispatch(
                            s,
                            Action::BrowserClipboardInput(BrowserClipboardInput {
                                tab_id: key_tab.clone(),
                                action: BrowserClipboardAction::Copy,
                                text: None,
                            }),
                        );
                        return true;
                    }
                    Some('v') => return false,
                    _ => {}
                }
            }
            let Some((key, text)) = browser_key_fields(event) else {
                return true;
            };
            dispatch(
                s,
                Action::BrowserKeyInput(BrowserKeyInput {
                    tab_id: key_tab.clone(),
                    action: BrowserKeyAction::Press,
                    key,
                    text,
                    modifiers: browser_modifiers(event.mods),
                    repeat: tx.key_repeat(),
                }),
            );
            true
        },
    );

    let key_up_tab = tab_id.to_string();
    frame = frame.on_key_up(
        move |s: &mut AppState, event: &rune::KeyEvent, _tx: &mut rune::Tx| {
            if s.browser.ime_composing(&key_up_tab) || !s.browser.page_focused(&key_up_tab) {
                return true;
            }
            let Some((key, _)) = browser_key_fields(event) else {
                return true;
            };
            dispatch(
                s,
                Action::BrowserKeyInput(BrowserKeyInput {
                    tab_id: key_up_tab.clone(),
                    action: BrowserKeyAction::Release,
                    key,
                    text: None,
                    modifiers: browser_modifiers(event.mods),
                    repeat: false,
                }),
            );
            true
        },
    );

    frame
}

pub(super) fn host_view(
    state: &AppState,
    tokens: AdloTokens,
    prefix: &str,
    center: bool,
    toolbar_collapsed: bool,
) -> El {
    let language = state.language;
    let root_key = format!("{prefix}-panel");
    let root = col()
        .key(root_key)
        .role("region")
        .label(t(language, "browser.title").to_string())
        .grow(1.0)
        .h_full()
        .min_w(0.0)
        .min_h(0.0)
        .gap(0.0)
        .fill(tokens.bg);

    let offline = state.base_url.is_none() && !state.browser.loaded && !state.browser.connected;
    let unavailable_error: Option<String> = if offline {
        Some(t(language, "browser.offline").to_string())
    } else if state.browser.connected {
        None
    } else if let Some(error) = state.browser.error.clone() {
        Some(error)
    } else if state.browser.loaded {
        Some(t(language, "browser.unavailable").to_string())
    } else {
        None
    };
    if let Some(error) = unavailable_error {
        return root.child(unavailable_view(state, tokens, prefix, error));
    }
    if !state.browser.connected {
        return root.child(connecting_view(state, tokens, prefix));
    }

    let tab_id: Option<String> = if center {
        state
            .shell
            .active_center_tab()
            .filter(|tab| tab.kind == CenterTabKind::Browser)
            .and_then(|tab| tab.ref_id.clone())
            .filter(|id| state.browser.tab(id).is_some())
    } else {
        state.browser.panel_tab_id()
    };
    let tab = tab_id
        .as_deref()
        .and_then(|id| state.browser.tab(id))
        .cloned();
    let tab_loading = tab.as_ref().is_some_and(|tab| tab.loading);

    let mut root = root;
    if !toolbar_collapsed {
        root = root.child(browser_toolbar(
            state,
            tokens,
            prefix,
            center,
            tab_id.clone(),
            tab.as_ref(),
        ));
        if !center && !state.browser.tabs.is_empty() {
            root = root.child(browser_tab_strip(state, tokens, prefix));
        }
    }
    if state.browser.search_engine_menu_open {
        root = root.child(engine_menu(state, tokens, prefix));
    }
    if let Some(error) = state.browser.error.clone()
        && state.browser.connected
    {
        root = root.child(
            row()
                .key(format!("{prefix}-error"))
                .w_full()
                .px(8.0)
                .py(6.0)
                .fill(tokens.danger_soft)
                .border_sides([0.0, 0.0, 1.0, 0.0], tokens.danger)
                .child(txt(error, tokens.danger, 12.0, 400.0).wrap()),
        );
    }
    if let Some(error) = state.browser.library_error.clone() {
        root = root.child(
            row()
                .key(format!("{prefix}-library-error"))
                .w_full()
                .px(8.0)
                .py(4.0)
                .fill(tokens.danger_soft)
                .border_sides([0.0, 0.0, 1.0, 0.0], tokens.danger)
                .child(txt(error, tokens.danger, 11.0, 400.0).wrap()),
        );
    }

    let mut viewport = col()
        .key(format!("{prefix}-viewport"))
        .w_full()
        .grow(1.0)
        .min_w(0.0)
        .min_h(0.0)
        .gap(0.0)
        .fill(tokens.bg);

    let frame_pixels = tab_id.as_deref().and_then(|id| state.browser.frame_for(id));
    let new_tab = tab.as_ref().is_none_or(|tab| is_new_tab_url(&tab.url));
    let pending_for_tab = tab_id
        .as_deref()
        .is_some_and(|id| state.browser.frame_pending_for(id));
    let landing_host = if center {
        BROWSER_HOST_CENTER
    } else {
        BROWSER_HOST_PANEL
    };

    if let (Some(tab), Some(frame)) = (tab.as_ref(), frame_pixels)
        && !new_tab
    {
        let label = if !tab.title.trim().is_empty() {
            tab.title.clone()
        } else if !tab.url.trim().is_empty() {
            tab.url.clone()
        } else {
            t(language, "browser.pageContent").to_string()
        };
        let frame_el = el()
            .key(format!("{prefix}-frame"))
            .w_full()
            .h_full()
            .pixels_fit(&frame.pixels, rune::SurfaceFit::Fill);
        viewport = viewport.child(frame_view(frame_el, state, prefix, &tab.id, label));
        let stale_frame = !frame.url.is_empty() && frame.url != tab.url;
        if tab.loading || pending_for_tab || stale_frame {
            viewport = viewport.child(
                row()
                    .key(format!("{prefix}-loading"))
                    .absolute(8.0, 8.0)
                    .padding(6.0)
                    .radius(4.0)
                    .fill(tokens.surface)
                    .border(1.0, tokens.border)
                    .child(txt(
                        t(language, "browser.loading"),
                        tokens.text_secondary,
                        11.0,
                        400.0,
                    )),
            );
        }
    } else if tab.is_none() {
        if state.browser.creating {
            viewport = viewport.child(
                col()
                    .key(format!("{prefix}-loading"))
                    .w_full()
                    .grow(1.0)
                    .items_center()
                    .justify_center()
                    .child(hint(tokens, t(language, "browser.creating"))),
            );
        } else {
            viewport = viewport.child(super::super::landing_view::landing(
                state,
                tokens,
                prefix,
                landing_host,
                None,
            ));
        }
    } else if new_tab {
        viewport = viewport.child(super::super::landing_view::landing(
            state,
            tokens,
            prefix,
            landing_host,
            tab_id.clone(),
        ));
    } else if tab_loading || pending_for_tab {
        viewport = viewport.child(
            col()
                .key(format!("{prefix}-loading"))
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .items_center()
                .justify_center()
                .gap(6.0)
                .padding(16.0)
                .child(txt(
                    t(language, "browser.loading"),
                    tokens.text_secondary,
                    12.0,
                    400.0,
                )),
        );
    } else {
        viewport = viewport.child(
            col()
                .key(format!("{prefix}-waiting"))
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .items_center()
                .justify_center()
                .gap(6.0)
                .padding(16.0)
                .child(hint(tokens, t(language, "browser.waiting"))),
        );
    }
    if let Some(message) = state.browser.frame_error.clone() {
        viewport = viewport.child(
            row()
                .key(format!("{prefix}-frame-error"))
                .absolute(8.0, 36.0)
                .padding(6.0)
                .radius(4.0)
                .fill(tokens.danger_soft)
                .border(1.0, tokens.danger)
                .child(txt(message, tokens.danger, 11.0, 400.0)),
        );
    }
    root = root.child(track_layout(viewport, prefix));
    root
}
