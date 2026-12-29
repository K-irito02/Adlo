//! Adlo design tokens for the Rune shell.
//!
//! Values mirror `adlo/frontend/src/styles/tokens.css` and `themes.css`
//! (light and dark) so the Rune shell keeps the existing React UI's 1:1 look.

use rune::Color;

/// Title bar height in view points (`--titlebar-height`).
pub const TITLEBAR_HEIGHT: f32 = 36.0;
/// Left sidebar width (`--sidebar-width`).
pub const SIDEBAR_WIDTH: f32 = 260.0;
/// Collapsed left sidebar width (`--sidebar-width-collapsed`).
pub const SIDEBAR_COLLAPSED_WIDTH: f32 = 48.0;
/// Minimum right panel width (`--right-panel-width-min`).
pub const RIGHT_PANEL_MIN: f32 = 280.0;

/// User preference for the color scheme.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ThemeMode {
    #[default]
    System,
    Light,
    Dark,
}

impl ThemeMode {
    /// Read `ADLO_THEME` (`system|light|dark`), defaulting to `System`.
    pub fn from_env() -> Self {
        match std::env::var("ADLO_THEME").ok().as_deref().map(str::trim) {
            Some("light") => Self::Light,
            Some("dark") => Self::Dark,
            _ => Self::System,
        }
    }

    /// Resolve to the effective dark-mode flag.
    pub fn resolve(self, system_dark: bool) -> bool {
        match self {
            Self::System => system_dark,
            Self::Light => false,
            Self::Dark => true,
        }
    }

    pub fn label_key(self) -> &'static str {
        match self {
            Self::System => "themeSystem",
            Self::Light => "themeLight",
            Self::Dark => "themeDark",
        }
    }

    /// Config file spelling (`system|light|dark`).
    pub fn as_config_str(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::Light => "light",
            Self::Dark => "dark",
        }
    }

    pub fn from_config_str(value: &str) -> Option<Self> {
        match value.trim() {
            "system" => Some(Self::System),
            "light" => Some(Self::Light),
            "dark" => Some(Self::Dark),
            _ => None,
        }
    }
}

/// Resolved Adlo theme tokens.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Theme {
    pub dark: bool,
    pub bg: Color,
    pub bg_secondary: Color,
    pub bg_strong: Color,
    pub bg_elevated: Color,
    pub bg_muted: Color,
    pub bg_overlay: Color,
    pub bg_card: Color,
    pub bg_input: Color,
    pub bg_hover: Color,
    pub bg_active: Color,
    pub surface: Color,
    pub surface_elevated: Color,
    pub surface_sunken: Color,
    pub surface_subtle: Color,
    pub surface_hover: Color,
    pub surface_active: Color,
    pub surface_raised: Color,
    pub card: Color,
    pub text: Color,
    pub text_primary: Color,
    pub text_secondary: Color,
    pub text_muted: Color,
    pub text_disabled: Color,
    pub text_inverse: Color,
    pub text_on_accent: Color,
    pub border: Color,
    pub border_subtle: Color,
    pub border_default: Color,
    pub border_strong: Color,
    pub accent: Color,
    pub accent_hover: Color,
    pub accent_active: Color,
    pub accent_soft: Color,
    pub accent_contrast: Color,
    pub accent_orange: Color,
    pub accent_violet: Color,
    pub danger: Color,
    pub success: Color,
    pub warning: Color,
    pub info: Color,
    pub focus_ring: Color,
    pub focus_border: Color,
}

impl Theme {
    pub fn for_mode(mode: ThemeMode, system_dark: bool) -> Self {
        Self::new(mode.resolve(system_dark))
    }

    pub fn new(dark: bool) -> Self {
        if dark { Self::dark() } else { Self::light() }
    }

    fn light() -> Self {
        let text = Color::srgb(0x222222);
        let text_secondary = Color::srgb(0x767676);
        let border_default = Color::srgb(0x222222).alpha(0.14);
        Self {
            dark: false,
            bg: Color::srgb(0xf8f8f8),
            bg_secondary: Color::srgb(0xf8f8f8),
            bg_strong: Color::srgb(0xffffff),
            bg_elevated: Color::srgb(0xf8f8f8),
            bg_muted: Color::srgb(0x222222).alpha(0.06),
            bg_overlay: Color::srgb(0x222222).alpha(0.35),
            bg_card: Color::srgb(0xfbfbfb),
            bg_input: Color::srgb(0xffffff),
            bg_hover: Color::srgb(0x222222).alpha(0.06),
            bg_active: Color::srgb(0x222222).alpha(0.1),
            surface: Color::srgb(0xf8f8f8),
            surface_elevated: Color::srgb(0xfafafa),
            surface_sunken: Color::srgb(0xf8f8f8),
            surface_subtle: Color::srgb(0x222222).alpha(0.04),
            surface_hover: Color::srgb(0x222222).alpha(0.06),
            surface_active: Color::srgb(0x222222).alpha(0.08),
            surface_raised: Color::srgb(0xffffff),
            card: Color::srgb(0xffffff),
            text,
            text_primary: text,
            text_secondary,
            text_muted: Color::srgb(0xa0a0a0),
            text_disabled: Color::srgb(0xc0c0c0),
            text_inverse: Color::srgb(0xffffff),
            text_on_accent: Color::srgb(0xffffff),
            border: border_default,
            border_subtle: Color::srgb(0x222222).alpha(0.08),
            border_default,
            border_strong: Color::srgb(0x222222).alpha(0.22),
            accent: Color::srgb(0x2563eb),
            accent_hover: Color::srgb(0x1d4ed8),
            accent_active: Color::srgb(0x1e40af),
            accent_soft: Color::srgb(0x2563eb).alpha(0.1),
            accent_contrast: Color::srgb(0xffffff),
            accent_orange: Color::srgb(0xd97706),
            accent_violet: Color::srgb(0x7c4dff),
            danger: Color::srgb(0xe9967a),
            success: Color::srgb(0x15803d),
            warning: Color::srgb(0xb45309),
            info: Color::srgb(0x0b6bcb),
            focus_ring: Color::srgb(0x2563eb).alpha(0.28),
            focus_border: Color::BLACK,
        }
    }

    fn dark() -> Self {
        let text = Color::srgb(0xd8d8d8);
        let text_secondary = Color::srgb(0x9a9a9a);
        let border_default = Color::srgb(0xffffff).alpha(0.14);
        Self {
            dark: true,
            bg: Color::srgb(0x141414),
            bg_secondary: Color::srgb(0x141414),
            bg_strong: Color::srgb(0x1c1c1c),
            bg_elevated: Color::srgb(0x141414),
            bg_muted: Color::srgb(0xffffff).alpha(0.06),
            bg_overlay: Color::BLACK.alpha(0.65),
            bg_card: Color::srgb(0x1a1a1a),
            bg_input: Color::srgb(0x1c1c1c),
            bg_hover: Color::srgb(0xffffff).alpha(0.08),
            bg_active: Color::srgb(0xffffff).alpha(0.12),
            surface: Color::srgb(0x141414),
            surface_elevated: Color::srgb(0x171717),
            surface_sunken: Color::srgb(0x141414),
            surface_subtle: Color::srgb(0xffffff).alpha(0.04),
            surface_hover: Color::srgb(0xffffff).alpha(0.08),
            surface_active: Color::srgb(0xffffff).alpha(0.12),
            surface_raised: Color::srgb(0x1c1c1c),
            card: Color::srgb(0x1c1c1c),
            text,
            text_primary: text,
            text_secondary,
            text_muted: Color::srgb(0x707070),
            text_disabled: Color::srgb(0x505050),
            text_inverse: Color::srgb(0x141414),
            text_on_accent: Color::srgb(0x141414),
            border: border_default,
            border_subtle: Color::srgb(0xffffff).alpha(0.08),
            border_default,
            border_strong: Color::srgb(0xffffff).alpha(0.24),
            accent: Color::srgb(0x60a5fa),
            accent_hover: Color::srgb(0x93bbfd),
            accent_active: Color::srgb(0x3b82f6),
            accent_soft: Color::srgb(0x60a5fa).alpha(0.15),
            accent_contrast: Color::srgb(0x141414),
            accent_orange: Color::srgb(0xfbbf24),
            accent_violet: Color::srgb(0xb49cff),
            danger: Color::srgb(0xe9967a),
            success: Color::srgb(0x4ade80),
            warning: Color::srgb(0xfbbf24),
            info: Color::srgb(0x60a5fa),
            focus_ring: Color::srgb(0x60a5fa).alpha(0.28),
            focus_border: Color::WHITE,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn light_and_dark_tokens_match_css() {
        let light = Theme::new(false);
        let dark = Theme::new(true);
        assert_eq!(light.bg, Color::srgb(0xf8f8f8));
        assert_eq!(dark.bg, Color::srgb(0x141414));
        assert_eq!(light.text, Color::srgb(0x222222));
        assert_eq!(dark.text, Color::srgb(0xd8d8d8));
        assert_eq!(light.text_secondary, Color::srgb(0x767676));
        assert_eq!(dark.text_secondary, Color::srgb(0x9a9a9a));
        assert_eq!(light.accent, Color::srgb(0x2563eb));
        assert_eq!(dark.accent, Color::srgb(0x60a5fa));
        assert_eq!(light.surface_raised, Color::srgb(0xffffff));
        assert_eq!(dark.surface_raised, Color::srgb(0x1c1c1c));
        assert_eq!(light.accent_violet, Color::srgb(0x7c4dff));
        assert_eq!(dark.accent_violet, Color::srgb(0xb49cff));
        assert_eq!(light.bg_hover, Color::srgb(0x222222).alpha(0.06));
        assert_eq!(dark.bg_hover, Color::srgb(0xffffff).alpha(0.08));
    }

    #[test]
    fn theme_mode_resolves_system_and_explicit_modes() {
        assert!(ThemeMode::System.resolve(true));
        assert!(!ThemeMode::System.resolve(false));
        assert!(ThemeMode::Dark.resolve(false));
        assert!(!ThemeMode::Light.resolve(true));
        assert_eq!(ThemeMode::Dark.label_key(), "themeDark");
    }

    #[test]
    fn layout_dimensions_match_tokens_css() {
        assert_eq!(TITLEBAR_HEIGHT, 36.0);
        assert_eq!(SIDEBAR_WIDTH, 260.0);
        assert_eq!(SIDEBAR_COLLAPSED_WIDTH, 48.0);
        assert_eq!(RIGHT_PANEL_MIN, 280.0);
    }
}
