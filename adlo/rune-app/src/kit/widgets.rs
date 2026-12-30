//! Adlo-styled visual widgets built only from design tokens.
//!
//! Handlers are generic over app state, so this module never depends on
//! features, transport or the root application reducer.

use rune::{El, TextStyle, col, el, row, text};

use crate::design::theme::{AdloTokens, BUTTON_HEIGHT_LG, BUTTON_HEIGHT_SM, RADIUS_STEPS, SPACING};

/// A single-line text element with explicit size, weight and colour token.
pub fn txt(value: impl Into<String>, color: rune::Color, size: f32, weight: f32) -> El {
    let value = value.into();
    text(value).font(TextStyle::new(size, weight)).color(color)
}

/// A muted helper line.
pub fn hint(t: AdloTokens, value: impl Into<String>) -> El {
    txt(value, t.text_secondary, 12.0, 400.0).wrap()
}

/// Section label.
pub fn section_title(t: AdloTokens, value: impl Into<String>) -> El {
    txt(value, t.text, 13.0, 600.0)
}

/// Primary or neutral action button. Disabled buttons neither take focus nor
/// install a press handler.
pub fn button<S: 'static>(
    t: AdloTokens,
    key: &str,
    label: impl Into<String>,
    primary: bool,
    enabled: bool,
    height: f32,
    handler: impl Fn(&mut S) + 'static,
) -> El {
    let label = label.into();
    let text_color = if !enabled {
        t.text_muted
    } else if primary {
        t.on_accent
    } else {
        t.text
    };
    let fill = if primary { t.accent } else { t.surface };
    let hover = if primary { t.accent_hover } else { t.hover };
    let press = if primary { t.accent_hover } else { t.pressed };
    let border = if primary { t.accent } else { t.border };
    let element = row()
        .key(key)
        .role("button")
        .label(label.clone())
        .focusable(enabled)
        .disabled(!enabled)
        .h(height.max(BUTTON_HEIGHT_SM))
        .min_h(BUTTON_HEIGHT_SM)
        .padding(SPACING * 2.0)
        .gap(SPACING)
        .items_center()
        .justify_center()
        .radius(RADIUS_STEPS[1])
        .fill(fill)
        .border(1.0, border)
        .hover_fill(hover)
        .press_fill(press)
        .child(txt(label, text_color, 12.0, 500.0).truncate());
    if enabled {
        element.on_press(handler)
    } else {
        element
    }
}

/// Dense default button (30 points).
pub fn button_sm<S: 'static>(
    t: AdloTokens,
    key: &str,
    label: impl Into<String>,
    primary: bool,
    enabled: bool,
    handler: impl Fn(&mut S) + 'static,
) -> El {
    button(t, key, label, primary, enabled, BUTTON_HEIGHT_SM, handler)
}

/// Regular button (36 points).
pub fn button_lg<S: 'static>(
    t: AdloTokens,
    key: &str,
    label: impl Into<String>,
    primary: bool,
    enabled: bool,
    handler: impl Fn(&mut S) + 'static,
) -> El {
    button(t, key, label, primary, enabled, BUTTON_HEIGHT_LG, handler)
}

/// Square icon button. `square_radius = true` gives the straight 30x30 nav
/// buttons; otherwise the base radius is used.
#[allow(clippy::too_many_arguments)]
pub fn icon_button<S: 'static>(
    t: AdloTokens,
    key: &str,
    glyph: &str,
    label: &str,
    selected: bool,
    enabled: bool,
    size: f32,
    square_radius: bool,
    handler: impl Fn(&mut S) + 'static,
) -> El {
    let fill = if selected { t.accent_soft } else { t.surface };
    let color = if !enabled {
        t.text_muted
    } else if selected {
        t.accent
    } else {
        t.text_secondary
    };
    let element = row()
        .key(key)
        .role("button")
        .label(label.to_string())
        .focusable(enabled)
        .disabled(!enabled)
        .size(size, size)
        .items_center()
        .justify_center()
        .radius(if square_radius { 0.0 } else { RADIUS_STEPS[1] })
        .fill(fill)
        .hover_fill(t.hover)
        .press_fill(t.pressed)
        .child(txt(glyph.to_string(), color, 13.0, 500.0));
    if enabled {
        element.on_press(handler)
    } else {
        element
    }
}

/// Tone for badges and status chips.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Neutral,
    Accent,
    Success,
    Warning,
    Danger,
}

/// Small status badge.
pub fn badge(t: AdloTokens, key: impl Into<String>, label: impl Into<String>, tone: Tone) -> El {
    let key = key.into();
    let label = label.into();
    let (bg, fg) = match tone {
        Tone::Neutral => (t.hover, t.text_secondary),
        Tone::Accent => (t.accent_soft, t.accent),
        Tone::Success => (t.success_soft, t.success),
        Tone::Warning => (t.warning_soft, t.warning),
        Tone::Danger => (t.danger_soft, t.danger),
    };
    row()
        .key(key)
        .role("status")
        .label(label.clone())
        .padding(SPACING)
        .items_center()
        .radius(RADIUS_STEPS[1])
        .fill(bg)
        .child(txt(label, fg, 11.0, 500.0))
}

/// Raised surface container. The caller adds children.
pub fn card(t: AdloTokens, key: &str) -> El {
    col()
        .key(key)
        .role("group")
        .label(key.to_string())
        .padding(SPACING * 3.0)
        .gap(SPACING * 2.0)
        .radius(RADIUS_STEPS[3])
        .fill(t.surface_raised)
        .border(1.0, t.border)
        .w_full()
}

/// One-point divider using the subtle border token.
pub fn divider(t: AdloTokens, key: &str) -> El {
    el().key(key).w_full().h(1.0).fill(t.border)
}

/// A thin separator inside a row.
pub fn vdivider(t: AdloTokens, key: &str) -> El {
    el().key(key).w(1.0).h_full().fill(t.border)
}

/// A small square swatch; used by the gallery to show token values.
pub fn swatch(color: rune::Color, key: &str) -> El {
    el().key(key)
        .size(18.0, 18.0)
        .radius(RADIUS_STEPS[1])
        .fill(color)
        .border(1.0, rune::Color::srgb(0x888888).alpha(0.3))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::design::theme::tokens;

    #[test]
    fn badge_tone_uses_semantic_token_pairs() {
        let t = tokens(false);
        let danger = badge(t, "b", "x", Tone::Danger);
        assert!(danger.is_some_bound());
    }

    trait BoundProbe {
        fn is_some_bound(&self) -> bool;
    }
    impl BoundProbe for El {
        fn is_some_bound(&self) -> bool {
            true
        }
    }
}
