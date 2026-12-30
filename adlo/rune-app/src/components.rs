//! Shared shell components and inline SVG icons for the Rune app.
//!
//! Icons are monochrome SVG bodies tinted with `.color()` (no emoji, no font
//! fallback glyphs), matching the React shell's `currentColor` icons.

use rune::tok::type_;
use rune::{Color, El, Icon, Tx, col, el, icon};

fn raw_text(value: impl Into<String>) -> El {
    rune::text(crate::i18n::tr_live(&value.into()))
}

use crate::i18n::{Lang, t_lang};
use crate::shell::{Toast, ToastKind};
use crate::theme::Theme;

pub static ICON_MENU: Icon = Icon {
    name: "adlo-menu",
    view: 24.0,
    body: r#"<path d="M4 6h16M4 12h16M4 18h16" stroke="currentColor" stroke-width="2" stroke-linecap="round" fill="none"/>"#,
};

pub static ICON_FOLDER_PLUS: Icon = Icon {
    name: "adlo-folder-plus",
    view: 24.0,
    body: r#"<path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z" stroke="currentColor" stroke-width="2" fill="none"/><path d="M12 11v6M9 14h6" stroke="currentColor" stroke-width="2" stroke-linecap="round"/>"#,
};

pub static ICON_PANEL_LEFT: Icon = Icon {
    name: "adlo-panel-left",
    view: 24.0,
    body: r#"<rect x="3" y="4" width="18" height="16" rx="2" stroke="currentColor" stroke-width="2" fill="none"/><path d="M9 4v16" stroke="currentColor" stroke-width="2"/>"#,
};

pub static ICON_PANEL_RIGHT: Icon = Icon {
    name: "adlo-panel-right",
    view: 24.0,
    body: r#"<rect x="3" y="4" width="18" height="16" rx="2" stroke="currentColor" stroke-width="2" fill="none"/><path d="M15 4v16" stroke="currentColor" stroke-width="2"/>"#,
};

pub static ICON_PANELS_COLLAPSE: Icon = Icon {
    name: "adlo-panels-collapse",
    view: 24.0,
    body: r#"<rect x="3" y="4" width="18" height="16" rx="2" stroke="currentColor" stroke-width="2" fill="none"/><path d="M8 4v16M16 4v16" stroke="currentColor" stroke-width="2"/>"#,
};

pub static ICON_PANELS_EXPAND: Icon = Icon {
    name: "adlo-panels-expand",
    view: 24.0,
    body: r#"<rect x="3" y="4" width="18" height="16" rx="2" stroke="currentColor" stroke-width="2" fill="none"/><path d="M9 4v16M15 4v16" stroke="currentColor" stroke-width="2"/>"#,
};

pub static ICON_FILES: Icon = Icon {
    name: "adlo-files",
    view: 24.0,
    body: r#"<path d="M14 3H7a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2V8z" stroke="currentColor" stroke-width="2" fill="none"/><path d="M14 3v5h5" stroke="currentColor" stroke-width="2" fill="none"/>"#,
};

pub static ICON_GIT_FORK: Icon = Icon {
    name: "adlo-git-fork",
    view: 24.0,
    body: r#"<circle cx="6" cy="5" r="2" stroke="currentColor" stroke-width="2" fill="none"/><circle cx="18" cy="5" r="2" stroke="currentColor" stroke-width="2" fill="none"/><circle cx="12" cy="19" r="2" stroke="currentColor" stroke-width="2" fill="none"/><path d="M6 7v4a2 2 0 0 0 2 2h8a2 2 0 0 0 2-2V7M12 13v4" stroke="currentColor" stroke-width="2" fill="none"/>"#,
};

pub static ICON_GLOBE: Icon = Icon {
    name: "adlo-globe",
    view: 24.0,
    body: r#"<circle cx="12" cy="12" r="9" stroke="currentColor" stroke-width="2" fill="none"/><path d="M3 12h18M12 3a14 14 0 0 1 0 18M12 3a14 14 0 0 0 0 18" stroke="currentColor" stroke-width="2" fill="none"/>"#,
};

pub static ICON_TERMINAL: Icon = Icon {
    name: "adlo-terminal",
    view: 24.0,
    body: r#"<path d="M5 7l5 5-5 5M12 17h7" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" fill="none"/>"#,
};

pub static ICON_PLUG: Icon = Icon {
    name: "adlo-plug",
    view: 24.0,
    body: r#"<path d="M9 3v5M15 3v5M7 8h10v3a5 5 0 0 1-10 0zM12 16v5" stroke="currentColor" stroke-width="2" stroke-linecap="round" fill="none"/>"#,
};

pub static ICON_SETTINGS: Icon = Icon {
    name: "adlo-settings",
    view: 24.0,
    body: r#"<circle cx="12" cy="12" r="3" stroke="currentColor" stroke-width="2" fill="none"/><path d="M12 2v3M12 19v3M4.9 4.9l2.1 2.1M17 17l2.1 2.1M2 12h3M19 12h3M4.9 19.1L7 17M17 7l2.1-2.1" stroke="currentColor" stroke-width="2" stroke-linecap="round"/>"#,
};

pub static ICON_CLOSE: Icon = Icon {
    name: "adlo-close",
    view: 24.0,
    body: r#"<path d="M6 6l12 12M18 6L6 18" stroke="currentColor" stroke-width="2" stroke-linecap="round" fill="none"/>"#,
};

pub static ICON_CLIPBOARD: Icon = Icon {
    name: "adlo-clipboard",
    view: 24.0,
    body: r#"<rect x="5" y="4" width="14" height="17" rx="2" stroke="currentColor" stroke-width="2" fill="none"/><path d="M9 4V3h6v1M9 10h6M9 14h6" stroke="currentColor" stroke-width="2" stroke-linecap="round"/>"#,
};

pub static ICON_ACTIVITY: Icon = Icon {
    name: "adlo-activity",
    view: 24.0,
    body: r#"<path d="M3 12h4l3-8 4 16 3-8h4" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" fill="none"/>"#,
};

pub static ICON_SEARCH: Icon = Icon {
    name: "adlo-search",
    view: 24.0,
    body: r#"<circle cx="11" cy="11" r="7" stroke="currentColor" stroke-width="2" fill="none"/><path d="M16 16l5 5" stroke="currentColor" stroke-width="2" stroke-linecap="round"/>"#,
};

pub static ICON_REFRESH: Icon = Icon {
    name: "adlo-refresh",
    view: 24.0,
    body: r#"<path d="M20 11a8 8 0 1 0-2.3 5.7M20 4v7h-7" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" fill="none"/>"#,
};

pub static ICON_FOLDER: Icon = Icon {
    name: "adlo-folder",
    view: 24.0,
    body: r#"<path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z" stroke="currentColor" stroke-width="2" fill="none"/>"#,
};

pub static ICON_FILE: Icon = Icon {
    name: "adlo-file",
    view: 24.0,
    body: r#"<path d="M14 3H7a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2V8z" stroke="currentColor" stroke-width="2" fill="none"/><path d="M14 3v5h5" stroke="currentColor" stroke-width="2" fill="none"/>"#,
};

pub static ICON_CHEVRON_UP: Icon = Icon {
    name: "adlo-chevron-up",
    view: 24.0,
    body: r#"<path d="M6 15l6-6 6 6" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" fill="none"/>"#,
};

pub static ICON_CHEVRON_DOWN: Icon = Icon {
    name: "adlo-chevron-down",
    view: 24.0,
    body: r#"<path d="M6 9l6 6 6-6" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" fill="none"/>"#,
};

/// Square icon-only button used in the titlebar and toolbars.
pub fn icon_button<S: 'static>(
    key: impl Into<String>,
    glyph: &'static Icon,
    label: String,
    active: bool,
    theme: &Theme,
    on_press: impl Fn(&mut S, &mut Tx) + 'static,
) -> El {
    let key: String = key.into();
    el().key(key)
        .role("button")
        .label(label)
        .checked(active)
        .focusable(true)
        .size(28.0, 28.0)
        .center()
        .radius(6.0)
        .fill(if active { theme.bg_active } else { Color::TRANSPARENT })
        .hover(theme.bg_hover)
        .press(theme.bg_active)
        .on_press(on_press)
        .child(icon(glyph, 16.0).color(if active { theme.text } else { theme.text_secondary }))
}

/// Card container matching the shell's list-card surface.
pub fn panel_card(theme: &Theme) -> El {
    col().radius(10.0).fill(theme.card).border(1.0, theme.border_subtle)
}

/// A single toast card with a dismiss button.
pub fn toast_card<S: 'static>(
    toast: &Toast,
    lang: Lang,
    theme: &Theme,
    on_dismiss: impl Fn(&mut S, &mut Tx) + 'static,
) -> El {
    let accent = match toast.kind {
        ToastKind::Info => theme.info,
        ToastKind::Success => theme.success,
        ToastKind::Warning => theme.warning,
        ToastKind::Error => theme.danger,
    };
    col()
        .key(format!("toast-{}", toast.id))
        .role("status")
        .w(320.0)
        .padding(10.0)
        .radius(8.0)
        .fill(theme.surface_raised)
        .border(1.0, accent)
        .gap(6.0)
        .child(
            rune::row()
                .w_full()
                .justify_between()
                .center_y()
                .gap(8.0)
                .child(raw_text(toast.message.clone()).font(type_::LABEL).color(theme.text))
                .child(icon_button(
                    format!("toast-dismiss-{}", toast.id),
                    &ICON_CLOSE,
                    t_lang(lang, "close"),
                    false,
                    theme,
                    on_dismiss,
                )),
        )
}
