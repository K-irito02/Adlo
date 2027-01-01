//! Adlo colour, radius and layout tokens, plus the pinned rune-kit `Kit`.

use rune::Color;
use rune_kit::{Kit, KitExt, Radius};

/// Title bar height in points.
pub const TITLEBAR_HEIGHT: f32 = 36.0;
/// Left sidebar default width.
pub const LEFT_WIDTH: f32 = 180.0;
/// Left sidebar minimum width.
pub const LEFT_MIN: f32 = 180.0;
/// Left sidebar maximum width.
pub const LEFT_MAX: f32 = 260.0;
/// Right panel default width.
pub const RIGHT_WIDTH: f32 = 380.0;
/// Right panel minimum width in the legacy slot-2 layout.
pub const RIGHT_MIN: f32 = 320.0;
/// Right panel hard maximum width.
pub const RIGHT_MAX: f32 = 4096.0;
/// Minimum center width used by the legacy overlay threshold calculation.
pub const CENTER_MIN: f32 = 360.0;
/// Right panel navigation strip height.
pub const NAV_HEIGHT: f32 = 30.0;
/// Right panel navigation button edge.
pub const NAV_BUTTON: f32 = 30.0;
/// Right panel toolbar height.
pub const TOOLBAR_HEIGHT: f32 = 40.0;
/// Right panel toolbar minimum height.
pub const TOOLBAR_MIN: f32 = 30.0;
/// Dense button height.
pub const BUTTON_HEIGHT_SM: f32 = 30.0;
/// Regular button height.
pub const BUTTON_HEIGHT_LG: f32 = 36.0;
/// Base spacing grid.
pub const SPACING: f32 = 4.0;
/// Radius ladder in points.
pub const RADIUS_STEPS: [f32; 6] = [2.0, 4.0, 6.0, 8.0, 12.0, 16.0];

/// Resolved Adlo semantic colours for one appearance.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AdloTokens {
    pub dark: bool,
    pub bg: Color,
    /// Popover/card surface (`--bg-card` in the legacy theme).
    pub card: Color,
    pub surface: Color,
    pub surface_raised: Color,
    pub text: Color,
    pub text_secondary: Color,
    pub text_muted: Color,
    pub border_subtle: Color,
    pub border: Color,
    pub border_strong: Color,
    pub accent: Color,
    pub accent_hover: Color,
    pub accent_violet: Color,
    pub accent_orange: Color,
    pub on_accent: Color,
    pub accent_soft: Color,
    pub success: Color,
    pub success_soft: Color,
    pub warning: Color,
    pub warning_soft: Color,
    pub danger: Color,
    pub danger_soft: Color,
    pub hover: Color,
    pub pressed: Color,
    pub focus: Color,
    pub input_bg: Color,
    /// Legacy `--bg-terminal` canvas background (dark #0c0c0c / light #f8f8f8).
    pub terminal_bg: Color,
    pub scrim: Color,
}

impl AdloTokens {
    /// Build the light or dark palette. Values follow the design-system
    /// baseline: neutral grey surfaces with a blue accent.
    pub fn new(dark: bool) -> Self {
        if dark {
            Self {
                dark: true,
                bg: Color::srgb(0x141414),
                card: Color::srgb(0x1a1a1a),
                surface: Color::srgb(0x1c1c1c),
                surface_raised: Color::srgb(0x202020),
                text: Color::srgb(0xd8d8d8),
                text_secondary: Color::srgb(0x9a9a9a),
                text_muted: Color::srgb(0x707070),
                border_subtle: Color::srgb(0xffffff).alpha(0.08),
                border: Color::srgb(0xffffff).alpha(0.14),
                border_strong: Color::srgb(0xffffff).alpha(0.24),
                accent: Color::srgb(0x60a5fa),
                accent_hover: Color::srgb(0x93bbfd),
                accent_violet: Color::srgb(0xb49cff),
                accent_orange: Color::srgb(0xfbbf24),
                on_accent: Color::srgb(0x141414),
                accent_soft: Color::srgb(0x60a5fa).alpha(0.15),
                success: Color::srgb(0x4ade80),
                success_soft: Color::srgb(0x4ade80).alpha(0.15),
                warning: Color::srgb(0xfbbf24),
                warning_soft: Color::srgb(0xfbbf24).alpha(0.15),
                danger: Color::srgb(0xe9967a),
                danger_soft: Color::srgb(0xe9967a).alpha(0.15),
                hover: Color::srgb(0xffffff).alpha(0.08),
                pressed: Color::srgb(0xffffff).alpha(0.12),
                focus: Color::srgb(0x60a5fa).alpha(0.35),
                input_bg: Color::srgb(0x181818),
                terminal_bg: Color::srgb(0x0c0c0c),
                scrim: Color::BLACK.alpha(0.65),
            }
        } else {
            Self {
                dark: false,
                bg: Color::srgb(0xf8f8f8),
                card: Color::srgb(0xfbfbfb),
                surface: Color::srgb(0xffffff),
                surface_raised: Color::srgb(0xffffff),
                text: Color::srgb(0x222222),
                text_secondary: Color::srgb(0x767676),
                text_muted: Color::srgb(0xa0a0a0),
                border_subtle: Color::srgb(0x222222).alpha(0.08),
                border: Color::srgb(0x222222).alpha(0.14),
                border_strong: Color::srgb(0x222222).alpha(0.22),
                accent: Color::srgb(0x2563eb),
                accent_hover: Color::srgb(0x1d4ed8),
                accent_violet: Color::srgb(0x7c4dff),
                accent_orange: Color::srgb(0xd97706),
                on_accent: Color::srgb(0xffffff),
                accent_soft: Color::srgb(0x2563eb).alpha(0.10),
                success: Color::srgb(0x15803d),
                success_soft: Color::srgb(0x16a34a).alpha(0.12),
                warning: Color::srgb(0xb45309),
                warning_soft: Color::srgb(0xb45309).alpha(0.12),
                danger: Color::srgb(0xe9967a),
                danger_soft: Color::srgb(0xe9967a).alpha(0.12),
                hover: Color::srgb(0x222222).alpha(0.06),
                pressed: Color::srgb(0x222222).alpha(0.10),
                focus: Color::srgb(0x2563eb).alpha(0.28),
                input_bg: Color::srgb(0xffffff),
                terminal_bg: Color::srgb(0xf8f8f8),
                scrim: Color::BLACK.alpha(0.35),
            }
        }
    }
}

/// Resolve tokens for the effective dark-mode flag.
pub fn tokens(dark: bool) -> AdloTokens {
    AdloTokens::new(dark)
}

/// Layout constants exposed as extension tokens for components that accept a
/// `Kit`. Copyable and hash-free: values are locked by unit tests.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LayoutTokens {
    pub titlebar_height: f32,
    pub left_width: f32,
    pub left_min: f32,
    pub left_max: f32,
    pub right_width: f32,
    pub right_min: f32,
    pub nav_height: f32,
    pub nav_button: f32,
    pub toolbar_height: f32,
    pub toolbar_min: f32,
    pub button_sm: f32,
    pub button_lg: f32,
    pub spacing: f32,
}

/// Layout extension tokens populated from the constants above.
pub fn layout() -> LayoutTokens {
    LayoutTokens {
        titlebar_height: TITLEBAR_HEIGHT,
        left_width: LEFT_WIDTH,
        left_min: LEFT_MIN,
        left_max: LEFT_MAX,
        right_width: RIGHT_WIDTH,
        right_min: RIGHT_MIN,
        nav_height: NAV_HEIGHT,
        nav_button: NAV_BUTTON,
        toolbar_height: TOOLBAR_HEIGHT,
        toolbar_min: TOOLBAR_MIN,
        button_sm: BUTTON_HEIGHT_SM,
        button_lg: BUTTON_HEIGHT_LG,
        spacing: SPACING,
    }
}

impl KitExt for AdloTokens {
    fn derive(kit: &Kit) -> Self {
        Self::new(kit.dark)
    }
}

impl KitExt for LayoutTokens {
    fn derive(_kit: &Kit) -> Self {
        layout()
    }
}

/// Build the Adlo `Kit` for rune-kit components: the neutral upstream palette
/// with Adlo semantic colours, radii and extension tokens applied.
pub fn kit(dark: bool) -> Kit {
    let t = tokens(dark);
    let mut k = Kit::neutral(dark);
    k.c.page = t.bg;
    k.c.bg_base = t.bg;
    k.c.bg_deep = t.bg;
    k.c.layer_01 = t.bg;
    k.c.layer_02 = t.surface;
    k.c.layer_03 = t.surface_raised;
    k.c.layer_04 = t.text_muted;
    k.c.bg_button_neutral = t.surface;
    k.c.bg_accent = t.accent;
    k.c.submit_fg = t.on_accent;
    k.c.submit_icon = t.on_accent;
    k.c.text_base = t.text;
    k.c.text_muted = t.text_secondary;
    k.c.text_faint = t.text_muted;
    k.c.text_accent = t.accent;
    k.c.icon_base = t.text;
    k.c.icon_muted = t.text_secondary;
    k.c.icon_accent = t.accent;
    k.c.border_muted = t.border;
    k.c.border_base = t.border;
    k.c.border_strong = t.border_strong;
    k.c.border_focus = t.accent;
    k.c.hover = t.hover;
    k.c.pressed = t.pressed;
    k.c.knob = t.surface;
    k.c.knob_on = t.on_accent;
    k.c.surface_base = t.bg;
    k.c.surface_raised = t.surface;
    k.c.surface_raised_base = t.surface_raised;
    k.c.surface_raised_hover = t.surface_raised;
    k.c.surface_float = t.surface_raised;
    k.c.surface_disabled = t.bg;
    k.c.border_weak = t.border;
    k.c.border_hover = t.border_strong;
    k.c.border_active = t.accent;
    k.c.border_disabled = t.border;
    k.c.text_strong = t.text;
    k.c.text_weak = t.text_muted;
    k.radius = Radius {
        xs: RADIUS_STEPS[0],
        sm: RADIUS_STEPS[1],
        md: RADIUS_STEPS[2],
        lg: RADIUS_STEPS[3],
        xl: RADIUS_STEPS[5],
    };
    k.with_ext(t).with_ext(layout())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layout_constants_match_the_locked_baseline() {
        assert_eq!(TITLEBAR_HEIGHT, 36.0);
        assert_eq!((LEFT_WIDTH, LEFT_MIN, LEFT_MAX), (180.0, 180.0, 260.0));
        assert_eq!((RIGHT_WIDTH, RIGHT_MIN), (380.0, 320.0));
        assert_eq!((RIGHT_MAX, CENTER_MIN), (4096.0, 360.0));
        assert_eq!((NAV_HEIGHT, NAV_BUTTON), (30.0, 30.0));
        assert_eq!((TOOLBAR_HEIGHT, TOOLBAR_MIN), (40.0, 30.0));
        assert_eq!((BUTTON_HEIGHT_SM, BUTTON_HEIGHT_LG), (30.0, 36.0));
        assert_eq!(SPACING, 4.0);
        assert_eq!(RADIUS_STEPS, [2.0, 4.0, 6.0, 8.0, 12.0, 16.0]);
        assert_eq!(layout().left_min, LEFT_MIN);
    }

    #[test]
    fn light_and_dark_tokens_follow_the_design_baseline() {
        let light = tokens(false);
        let dark = tokens(true);
        assert_eq!(light.bg, Color::srgb(0xf8f8f8));
        assert_eq!(light.text, Color::srgb(0x222222));
        assert_eq!(light.accent, Color::srgb(0x2563eb));
        assert_eq!(light.terminal_bg, Color::srgb(0xf8f8f8));
        assert_eq!(dark.terminal_bg, Color::srgb(0x0c0c0c));
        assert_eq!(dark.bg, Color::srgb(0x141414));
        assert_eq!(dark.text, Color::srgb(0xd8d8d8));
        assert_eq!(dark.accent, Color::srgb(0x60a5fa));
        assert!(light.border != dark.border);
        assert!(!light.dark && dark.dark);
    }

    #[test]
    fn kit_carries_adlo_tokens_and_extension_tokens() {
        let k = kit(true);
        let t = tokens(true);
        assert_eq!(k.c.bg_base, t.bg);
        assert_eq!(k.c.text_base, t.text);
        assert_eq!(k.c.border_base, t.border);
        assert_eq!(k.ext::<AdloTokens>().bg, t.bg);
        assert_eq!(k.ext::<LayoutTokens>().titlebar_height, TITLEBAR_HEIGHT);
        assert_eq!(k.radius.xs, 2.0);
        assert_eq!(k.radius.sm, 4.0);
        assert_eq!(k.radius.md, 6.0);
        assert_eq!(k.radius.lg, 8.0);
        assert_eq!(k.radius.xl, 16.0);
    }
}
