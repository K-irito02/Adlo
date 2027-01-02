use super::*;

/// Render a real decoded favicon. Callers keep their existing static fallback
/// icon when no valid favicon pixels are cached for the URL's origin.
pub(super) fn favicon_image(key: String, pixels: &rune::Pixels, size: f32) -> El {
    el().key(key)
        .size(size, size)
        .radius(2.0)
        .pixels_fit(pixels, SurfaceFit::Fit)
}

pub(super) fn browser_pointer_button(button: PointerButton) -> BrowserPointerButton {
    match button {
        PointerButton::Secondary => BrowserPointerButton::Right,
        PointerButton::Middle => BrowserPointerButton::Middle,
        _ => BrowserPointerButton::Left,
    }
}

pub(super) fn clamp_point(x: f32, y: f32, w: f32, h: f32) -> (f32, f32) {
    let max_x = if w.is_finite() { w.max(0.0) } else { 0.0 };
    let max_y = if h.is_finite() { h.max(0.0) } else { 0.0 };
    let x = if x.is_finite() {
        x.clamp(0.0, max_x)
    } else {
        0.0
    };
    let y = if y.is_finite() {
        y.clamp(0.0, max_y)
    } else {
        0.0
    };
    (x, y)
}

pub(super) fn track_layout(element: El, host: &str) -> El {
    let host = host.to_string();
    element.on_layout_tx(move |s: &mut AppState, rect, tx: &mut rune::Tx| {
        let scale = tx.scale();
        dispatch(
            s,
            Action::BrowserLayoutMeasured {
                host: host.clone(),
                rect,
                scale,
            },
        );
    })
}

pub(super) fn nav_button(
    tokens: AdloTokens,
    key: &str,
    glyph: &'static Icon,
    label: &str,
    enabled: bool,
    size: f32,
    handler: impl Fn(&mut AppState) + 'static,
) -> El {
    let button = row()
        .key(key)
        .role("button")
        .label(label.to_string())
        .help(label.to_string())
        .focusable(enabled)
        .disabled(!enabled)
        .size(size, size)
        .items_center()
        .justify_center()
        .radius(3.0)
        .hover_fill(tokens.hover)
        .press_fill(tokens.pressed)
        .layer_opacity(if enabled { 1.0 } else { 0.45 })
        .child(icon(glyph, 14.0).color(if enabled {
            tokens.text_secondary
        } else {
            tokens.text_muted
        }));
    if enabled {
        button.on_press(handler)
    } else {
        button
    }
}

pub(super) fn attach_nav_drag(element: El, kind: &str, id: String) -> El {
    let measure_kind = kind.to_string();
    let measure_id = id.clone();
    let drag_kind = kind.to_string();
    let drag_id = id;
    element
        .on_layout(move |s: &mut AppState, rect: [f32; 4]| {
            dispatch(
                s,
                Action::Extra(Box::new(
                    crate::app::update::ExtraAction::BrowserNavDropTarget {
                        kind: measure_kind.clone(),
                        id: measure_id.clone(),
                        rect,
                    },
                )),
            );
        })
        .on_drag(
            move |s: &mut AppState, drag: &mut rune::Drag, _tx: &mut rune::Tx| match drag.phase {
                rune::Phase::Down => {
                    let [x, y] = drag.window_point();
                    dispatch(
                        s,
                        Action::Extra(Box::new(
                            crate::app::update::ExtraAction::BrowserNavDragStart {
                                kind: drag_kind.clone(),
                                id: drag_id.clone(),
                                x,
                                y,
                            },
                        )),
                    );
                }
                rune::Phase::Move => {
                    let [x, y] = drag.window_point();
                    dispatch(
                        s,
                        Action::Extra(Box::new(
                            crate::app::update::ExtraAction::BrowserNavDragMove { x, y },
                        )),
                    );
                }
                rune::Phase::Up => {
                    let [x, y] = drag.window_point();
                    dispatch(
                        s,
                        Action::Extra(Box::new(
                            crate::app::update::ExtraAction::BrowserNavDragEnd {
                                x,
                                y,
                                cancelled: drag.cancelled(),
                            },
                        )),
                    );
                }
            },
        )
}

pub(super) fn small_icon_button(
    tokens: AdloTokens,
    key: String,
    glyph: &'static Icon,
    label: String,
    active: bool,
    size: f32,
    handler: impl Fn(&mut AppState) + 'static,
) -> El {
    row()
        .key(key)
        .role("button")
        .label(label)
        .focusable(true)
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
        .child(icon(glyph, 12.0).color(if active {
            tokens.text
        } else {
            tokens.text_secondary
        }))
        .on_press(handler)
}

pub(super) fn link_button_tx(
    tokens: AdloTokens,
    key: String,
    label: String,
    enabled: bool,
    handler: impl Fn(&mut AppState, &mut rune::Tx) + 'static,
) -> El {
    let button = row()
        .key(key)
        .role("button")
        .label(label.clone())
        .focusable(enabled)
        .disabled(!enabled)
        .h(26.0)
        .px(8.0)
        .items_center()
        .justify_center()
        .radius(3.0)
        .fill(tokens.surface)
        .border(1.0, tokens.border)
        .hover_fill(tokens.hover)
        .child(txt(
            label,
            if enabled {
                tokens.text
            } else {
                tokens.text_muted
            },
            11.0,
            500.0,
        ));
    if enabled {
        button.on_press(handler)
    } else {
        button
    }
}

pub(super) fn link_button(
    tokens: AdloTokens,
    key: String,
    label: String,
    enabled: bool,
    primary: bool,
    handler: impl Fn(&mut AppState) + 'static,
) -> El {
    let button = row()
        .key(key)
        .role("button")
        .label(label.clone())
        .focusable(enabled)
        .disabled(!enabled)
        .h(26.0)
        .px(8.0)
        .items_center()
        .justify_center()
        .radius(3.0)
        .fill(if primary {
            tokens.accent
        } else {
            tokens.surface
        })
        .border(
            1.0,
            if primary {
                tokens.accent
            } else {
                tokens.border
            },
        )
        .hover_fill(if primary {
            tokens.accent_hover
        } else {
            tokens.hover
        })
        .child(txt(
            label,
            if !enabled {
                tokens.text_muted
            } else if primary {
                tokens.on_accent
            } else {
                tokens.text
            },
            11.0,
            500.0,
        ));
    if enabled {
        button.on_press(handler)
    } else {
        button
    }
}
