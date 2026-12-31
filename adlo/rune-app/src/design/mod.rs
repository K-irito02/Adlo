//! Adlo design tokens and the rune-kit theme bridge.
//!
//! No feature or transport code belongs here. Components read only these
//! tokens and the layout constants locked by tests.

pub mod theme;

pub use theme::{
    AdloTokens, BUTTON_HEIGHT_LG, BUTTON_HEIGHT_SM, CENTER_MIN, LEFT_MAX, LEFT_MIN, LEFT_WIDTH,
    LayoutTokens, NAV_BUTTON, NAV_HEIGHT, RADIUS_STEPS, RIGHT_MAX, RIGHT_MIN, RIGHT_WIDTH, SPACING,
    TITLEBAR_HEIGHT, TOOLBAR_HEIGHT, TOOLBAR_MIN, kit, layout, tokens,
};
