//! SVG icon baselines ported from the legacy `slot-2` icon assets (ADR 0011).
//! Stroke icons retain the legacy 24x24, 2px, round-cap geometry.

use rune::Icon;

macro_rules! stroke_icon {
    ($name:ident, $id:literal, $body:literal) => {
        pub static $name: Icon = Icon::svg(
            $id,
            concat!(
                r#"<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">"#,
                $body,
                "</svg>"
            ),
        );
    };
}

stroke_icon!(
    MENU,
    "adlo-menu",
    r#"<path d="M3 6h18"/><path d="M3 12h18"/><path d="M3 18h18"/>"#
);
stroke_icon!(
    CLOSE,
    "adlo-close",
    r#"<path d="M18 6 6 18"/><path d="M6 6l12 12"/>"#
);
stroke_icon!(
    EDIT,
    "adlo-edit",
    r#"<path d="M12 20h9"/><path d="M16.5 3.5a2.1 2.1 0 0 1 3 3L7 19l-4 1 1-4Z"/>"#
);
stroke_icon!(
    PLUS,
    "adlo-plus",
    r#"<path d="M12 5v14"/><path d="M5 12h14"/>"#
);
/// Legacy "add terminal" icon: a small center pane with four inward arrows.
pub static ADD_TERMINAL: Icon = Icon::svg(
    "adlo-add-terminal",
    r#"<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"><rect x="8.4" y="8.4" width="7.2" height="7.2" rx="1.6"/><path d="M12 2.4v3.2M10.4 4 12 5.6l1.6-1.6M12 21.6v-3.2M10.4 20 12 18.4l1.6 1.6M2.4 12h3.2M4 10.4 5.6 12 4 13.6M21.6 12h-3.2M20 10.4 18.4 12l1.6 1.6"/></svg>"#,
);
/// Legacy "restore automatic layout" icon: framing corners around a 2x2 grid.
pub static AUTO_LAYOUT: Icon = Icon::svg(
    "adlo-auto-layout",
    r#"<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"><path d="M3 8V5a2 2 0 0 1 2-2h3"/><path d="M16 3h3a2 2 0 0 1 2 2v3"/><path d="M21 16v3a2 2 0 0 1-2 2h-3"/><path d="M8 21H5a2 2 0 0 1-2-2v-3"/><rect x="7.2" y="7.2" width="4.2" height="4.2" rx="0.9"/><rect x="12.6" y="7.2" width="4.2" height="4.2" rx="0.9"/><rect x="7.2" y="12.6" width="4.2" height="4.2" rx="0.9"/><rect x="12.6" y="12.6" width="4.2" height="4.2" rx="0.9"/></svg>"#,
);
/// Legacy custom-layout wand (256 viewBox, filled plus 4px stroke).
pub static CUSTOM_LAYOUT: Icon = Icon::svg(
    "adlo-custom-layout",
    r#"<svg viewBox="0 0 256 256" fill="currentColor" stroke="currentColor" stroke-width="4" stroke-linejoin="round"><path d="M92,24V16a4,4,0,0,1,8,0v8a4,4,0,0,1-8,0ZM16,100h8a4,4,0,0,0,0-8H16a4,4,0,0,0,0,8ZM126.21,35.58a4,4,0,0,0,5.37-1.79l8-16a4,4,0,0,0-7.16-3.58l-8,16A4,4,0,0,0,126.21,35.58Zm-96,88.84-16,8a4,4,0,0,0,3.58,7.16l16-8a4,4,0,1,0-3.58-7.16Zm186.28,62.41a12,12,0,0,1,0,17L203.8,216.49a12,12,0,0,1-17,0l-51.31-51.31a3.93,3.93,0,0,0-3.58-1.11,4,4,0,0,0-2.89,2.27l-17.78,46.31a.77.77,0,0,1-.07.16A11.85,11.85,0,0,1,100.26,220h-.59a11.88,11.88,0,0,1-10.8-8.23L36.6,51.68A12,12,0,0,1,51.68,36.6L211.76,88.87a12,12,0,0,1,1.05,22.33l-.16.07-46.31,17.78a4,4,0,0,0-1.17,6.47Zm-5.66,5.66-51.31-51.32a12,12,0,0,1,3.7-19.49l.16-.06,46.31-17.79a3.95,3.95,0,0,0-.42-7.35L49.2,44.21a4,4,0,0,0-5,5L96.48,209.27a4,4,0,0,0,7.36.42l17.78-46.31a1.11,1.11,0,0,1,.07-.16,12,12,0,0,1,8.76-7,12.21,12.21,0,0,1,2.24-.21,12,12,0,0,1,8.49,3.52l51.31,51.31a4,4,0,0,0,5.65,0l12.69-12.69A4,4,0,0,0,210.83,192.49Z"/></svg>"#,
);
/// Legacy bidirectional swap-positions icon (24 viewBox, two filled paths).
pub static SWAP_POSITIONS: Icon = Icon::svg(
    "adlo-swap-positions",
    r#"<svg viewBox="0 0 24 24" fill="none"><path fill="currentColor" fill-rule="evenodd" clip-rule="evenodd" d="M10.0068 3.44714C10.3121 3.72703 10.3328 4.20146 10.0529 4.5068L5.70494 9.25H20C20.4142 9.25 20.75 9.58579 20.75 10C20.75 10.4142 20.4142 10.75 20 10.75H4.00002C3.70259 10.75 3.43327 10.5742 3.3135 10.302C3.19374 10.0298 3.24617 9.71246 3.44715 9.49321L8.94715 3.49321C9.22704 3.18787 9.70147 3.16724 10.0068 3.44714Z"/><path fill="currentColor" fill-rule="evenodd" clip-rule="evenodd" d="M20.6865 13.698C20.5668 13.4258 20.2974 13.25 20 13.25L4.00001 13.25C3.5858 13.25 3.25001 13.5858 3.25001 14C3.25001 14.4142 3.5858 14.75 4.00001 14.75L18.2951 14.75L13.9472 19.4932C13.6673 19.7985 13.6879 20.273 13.9932 20.5529C14.2986 20.8328 14.773 20.8121 15.0529 20.5068L20.5529 14.5068C20.7539 14.2876 20.8063 13.9703 20.6865 13.698Z"/></svg>"#,
);
stroke_icon!(
    BOOKMARK,
    "adlo-bookmark",
    r#"<path d="M6 3h12a1 1 0 0 1 1 1v17l-7-4-7 4V4a1 1 0 0 1 1-1Z"/>"#
);
stroke_icon!(
    FOLDER_PLUS,
    "adlo-folder-plus",
    r#"<path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2Z"/><path d="M12 11v6"/><path d="M9 14h6"/>"#
);
stroke_icon!(
    FILES,
    "adlo-files",
    r#"<path d="M14 3H6a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V9l-6-6z"/><path d="M14 3v6h6"/>"#
);
stroke_icon!(
    GIT_FORK,
    "adlo-git-fork",
    r#"<circle cx="12" cy="18" r="3"/><circle cx="6" cy="6" r="3"/><circle cx="18" cy="6" r="3"/><path d="M18 9v1a2 2 0 0 1-2 2H8a2 2 0 0 1-2-2V9"/><path d="M12 12v3"/>"#
);
stroke_icon!(
    GLOBE,
    "adlo-globe",
    r#"<circle cx="12" cy="12" r="9"/><path d="M3 12h18"/><path d="M12 3a14 14 0 0 1 0 18"/><path d="M12 3a14 14 0 0 0 0 18"/>"#
);
stroke_icon!(
    TERMINAL,
    "adlo-terminal",
    r#"<rect x="2" y="4" width="20" height="16" rx="2"/><path d="m6 8 4 4-4 4"/><path d="M12 16h6"/>"#
);
stroke_icon!(
    PLUG,
    "adlo-plug",
    r#"<path d="M12 3 20 7.5v9L12 21 4 16.5V7.5z"/><path d="M4 7.5 12 12l8-4.5"/><path d="M12 12v9"/>"#
);
stroke_icon!(
    SETTINGS,
    "adlo-settings",
    r#"<circle cx="12" cy="12" r="3"/><path d="M19.4 15a1.7 1.7 0 0 0 .3 1.8l.1.1a2 2 0 1 1-2.8 2.8l-.1-.1a1.7 1.7 0 0 0-1.8-.3 1.7 1.7 0 0 0-1 1.5V21a2 2 0 1 1-4 0v-.1a1.7 1.7 0 0 0-1.1-1.5 1.7 1.7 0 0 0-1.8.3l-.1.1a2 2 0 1 1-2.8-2.8l.1-.1a1.7 1.7 0 0 0 .3-1.8 1.7 1.7 0 0 0-1.5-1H3a2 2 0 1 1 0-4h.1a1.7 1.7 0 0 0 1.5-1 1.7 1.7 0 0 0-.3-1.8l-.1-.1a2 2 0 1 1 2.8-2.8l.1.1a1.7 1.7 0 0 0 1.8.3h.1a1.7 1.7 0 0 0 1-1.5V3a2 2 0 1 1 4 0v.1a1.7 1.7 0 0 0 1 1.5 1.7 1.7 0 0 0 1.8-.3l.1-.1a2 2 0 1 1 2.8 2.8l-.1.1a1.7 1.7 0 0 0-.3 1.8v.1a1.7 1.7 0 0 0 1.5 1H21a2 2 0 1 1 0 4h-.1a1.7 1.7 0 0 0-1.5 1Z"/>"#
);
stroke_icon!(
    BELL,
    "adlo-bell",
    r#"<path d="M18 8a6 6 0 0 0-12 0c0 7-3 9-3 9h18s-3-2-3-9"/><path d="M13.73 21a2 2 0 0 1-3.46 0"/>"#
);
stroke_icon!(
    PANEL_LEFT,
    "adlo-panel-left",
    r#"<rect x="3" y="3" width="18" height="18" rx="2"/><path d="M9 3v18"/>"#
);
stroke_icon!(
    PANEL_RIGHT,
    "adlo-panel-right",
    r#"<rect x="3" y="3" width="18" height="18" rx="2"/><path d="M15 3v18"/>"#
);
stroke_icon!(
    PANEL_LEFT_CLOSE,
    "adlo-panel-left-close",
    r#"<rect x="3" y="3" width="18" height="18" rx="2"/><path d="M9 3v18"/><path d="m16 15-3-3 3-3"/>"#
);
stroke_icon!(
    PANEL_RIGHT_CLOSE,
    "adlo-panel-right-close",
    r#"<rect x="3" y="3" width="18" height="18" rx="2"/><path d="M15 3v18"/><path d="m8 9 3 3-3 3"/>"#
);
stroke_icon!(
    PANELS_COLLAPSE,
    "adlo-panels-collapse",
    r#"<path d="M4 4v16"/><path d="M20 4v16"/><path d="m9.5 9-3 3 3 3"/><path d="m14.5 9 3 3-3 3"/>"#
);
stroke_icon!(
    PANELS_EXPAND,
    "adlo-panels-expand",
    r#"<path d="M4 4v16"/><path d="M20 4v16"/><path d="m7 9 3 3-3 3"/><path d="m17 9-3 3 3 3"/>"#
);
stroke_icon!(
    WINDOW_MINIMIZE,
    "adlo-window-minimize",
    r#"<rect x="6" y="11" width="12" height="2"/>"#
);
stroke_icon!(
    WINDOW_MAXIMIZE,
    "adlo-window-maximize",
    r#"<rect x="6" y="6" width="12" height="12"/>"#
);
stroke_icon!(
    WINDOW_RESTORE,
    "adlo-window-restore",
    r#"<rect x="4" y="8" width="10" height="10"/><path d="M6 4h10a2 2 0 0 1 2 2v10" fill="none"/>"#
);
stroke_icon!(
    WINDOW_CLOSE,
    "adlo-window-close",
    r#"<path d="M7 7l10 10M17 7L7 17"/>"#
);
stroke_icon!(
    CHEVRON_DOWN,
    "adlo-chevron-down",
    r#"<path d="M7 10L12 15L17 10"/>"#
);
stroke_icon!(
    CHEVRON_UP,
    "adlo-chevron-up",
    r#"<path d="M17 14L12 9L7 14"/>"#
);
stroke_icon!(
    CHEVRON_RIGHT,
    "adlo-chevron-right",
    r#"<path d="M10 17L15 12L10 7"/>"#
);
stroke_icon!(
    SEARCH,
    "adlo-search",
    r#"<path d="M10 10m-7 0a7 7 0 1 0 14 0a7 7 0 1 0-14 0"/><path d="M21 21l-6-6"/>"#
);
stroke_icon!(
    TRASH,
    "adlo-trash",
    r#"<path d="M3 6h18"/><path d="M8 6V4h8v2"/><path d="M6 6l1 14h10l1-14"/><path d="M10 11v6"/><path d="M14 11v6"/>"#
);
stroke_icon!(
    CLIPBOARD,
    "adlo-clipboard",
    r#"<rect x="8" y="2" width="8" height="4" rx="1"/><path d="M8 4H6a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V6a2 2 0 0 0-2-2h-2"/>"#
);
stroke_icon!(
    MONITOR,
    "adlo-monitor",
    r#"<rect x="2" y="3" width="20" height="14" rx="2"/><path d="M8 21h8"/><path d="M12 17v4"/>"#
);
stroke_icon!(
    FOLDER,
    "adlo-folder",
    r#"<path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2Z"/>"#
);
stroke_icon!(
    FOLDER_OPEN,
    "adlo-folder-open",
    r#"<path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v2H3V7zm0 4h18l-2 7a2 2 0 0 1-2 1.5H5A2 2 0 0 1 3 17.5V11z"/>"#
);
/// Legacy terminal-profile glyph for PowerShell (skewed terminal mark).
pub static PROFILE_POWERSHELL: Icon = Icon::svg(
    "adlo-profile-powershell",
    r#"<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M4.887 20h11.868c.893 0 1.664 -.665 1.847 -1.592l2.358 -12c.212 -1.081 -.442 -2.14 -1.462 -2.366a1.784 1.784 0 0 0 -.385 -.042h-11.868c-.893 0 -1.664 .665 -1.847 1.592l-2.358 12c-.212 1.081 .442 2.14 1.462 2.366c.127 .028 .256 .042 .385 .042z"/><path d="M9 8l4 4l-6 4"/><path d="M12 16h3"/></svg>"#,
);
/// Legacy terminal-profile glyph for Bash (filled shell badge).
pub static PROFILE_BASH: Icon = Icon::svg(
    "adlo-profile-bash",
    r#"<svg viewBox="0 0 24 24" fill="currentColor"><path d="M21.038,4.9l-7.577-4.498C13.009,0.134,12.505,0,12,0c-0.505,0-1.009,0.134-1.462,0.403L2.961,4.9 C2.057,5.437,1.5,6.429,1.5,7.503v8.995c0,1.073,0.557,2.066,1.462,2.603l7.577,4.497C10.991,23.866,11.495,24,12,24 c0.505,0,1.009-0.134,1.461-0.402l7.577-4.497c0.904-0.537,1.462-1.529,1.462-2.603V7.503C22.5,6.429,21.943,5.437,21.038,4.9z M15.17,18.946l0.013,0.646c0.001,0.078-0.05,0.167-0.111,0.198l-0.383,0.22c-0.061,0.031-0.111-0.007-0.112-0.085L14.57,19.29 c-0.328,0.136-0.66,0.169-0.872,0.084c-0.04-0.016-0.057-0.075-0.041-0.142l0.139-0.584c0.011-0.046,0.036-0.092,0.069-0.121 c0.012-0.011,0.024-0.02,0.036-0.026c0.022-0.011,0.043-0.014,0.062-0.006c0.229,0.077,0.521,0.041,0.802-0.101 c0.357-0.181,0.596-0.545,0.592-0.907c-0.003-0.328-0.181-0.465-0.613-0.468c-0.55,0.001-1.064-0.107-1.072-0.917 c-0.007-0.667,0.34-1.361,0.889-1.8l-0.007-0.652c-0.001-0.08,0.048-0.168,0.111-0.2l0.37-0.236 c0.061-0.031,0.111,0.007,0.112,0.087l0.006,0.653c0.273-0.109,0.511-0.138,0.726-0.088c0.047,0.012,0.067,0.076,0.048,0.151 l-0.144,0.578c-0.011,0.044-0.036,0.088-0.065,0.116c-0.012,0.012-0.025,0.021-0.038,0.028c-0.019,0.01-0.038,0.013-0.057,0.009 c-0.098-0.022-0.332-0.073-0.699,0.113c-0.385,0.195-0.52,0.53-0.517,0.778c0.003,0.297,0.155,0.387,0.681,0.396 c0.7,0.012,1.003,0.318,1.01,1.023C16.105,17.747,15.736,18.491,15.17,18.946z M19.143,17.859c0,0.06-0.008,0.116-0.058,0.145 l-1.916,1.164c-0.05,0.029-0.09,0.004-0.09-0.056v-0.494c0-0.06,0.037-0.093,0.087-0.122l1.887-1.129 c0.05-0.029,0.09-0.004,0.09,0.056V17.859z M20.459,6.797l-7.168,4.427c-0.894,0.523-1.553,1.109-1.553,2.187v8.833 c0,0.645,0.26,1.063,0.66,1.184c-0.131,0.023-0.264,0.039-0.398,0.039c-0.42,0-0.833-0.114-1.197-0.33L3.226,18.64 c-0.741-0.44-1.201-1.261-1.201-2.142V7.503c0-0.881,0.46-1.702,1.201-2.142l7.577-4.498c0.363-0.216,0.777-0.33,1.197-0.33 c0.419,0,0.833,0.114,1.197,0.33l7.577,4.498c0.624,0.371,1.046,1.013,1.164,1.732C21.686,6.557,21.12,6.411,20.459,6.797z"/></svg>"#,
);
/// Legacy terminal-profile glyph for cmd.exe (filled prompt mark).
pub static PROFILE_CMD: Icon = Icon::svg(
    "adlo-profile-cmd",
    r#"<svg viewBox="0 0 256 256" fill="currentColor"><path d="M216,80V192H40V64H200A16,16,0,0,1,216,80Z" opacity="0.2"/><path d="M117.31,134l-72,64a8,8,0,1,1-10.63-12L100,128,34.69,70A8,8,0,1,1,45.32,58l72,64a8,8,0,0,1,0,12ZM216,184H120a8,8,0,0,0,0,16h96a8,8,0,0,0,0-16Z"/></svg>"#,
);
stroke_icon!(
    FILE,
    "adlo-file",
    r#"<path d="M14 3H6a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V9l-6-6z"/><path d="M14 3v6h6"/>"#
);
stroke_icon!(
    POWER,
    "adlo-power",
    r#"<path d="M12 2v10"/><path d="M18.4 6.6a9 9 0 1 1-12.77.04"/>"#
);
stroke_icon!(
    NEW_TAB_PAGE,
    "adlo-new-tab-page",
    r#"<rect x="3" y="5" width="18" height="14" rx="2"/><path d="M6 8h.01"/><path d="M9 8h.01"/>"#
);
stroke_icon!(
    ARROW_DOWN_RIGHT,
    "adlo-arrow-down-right",
    r#"<path d="m7 7 10 10"/><path d="M17 7v10H7"/>"#
);
stroke_icon!(
    ARROW_LEFT,
    "adlo-arrow-left",
    r#"<path d="M19 12H5"/><path d="m12 19-7-7 7-7"/>"#
);
stroke_icon!(
    ARROW_UP_LEFT,
    "adlo-arrow-up-left",
    r#"<path d="m17 17-10-10"/><path d="M7 17V7h10"/>"#
);
stroke_icon!(
    ARROW_RIGHT,
    "adlo-arrow-right",
    r#"<path d="M5 12h14"/><path d="m12 5 7 7-7 7"/>"#
);
stroke_icon!(
    EYE,
    "adlo-eye",
    r#"<path d="M2 12s3.5-7 10-7 10 7 10 7-3.5 7-10 7S2 12 2 12Z"/><circle cx="12" cy="12" r="3"/>"#
);
stroke_icon!(
    EYE_OFF,
    "adlo-eye-off",
    r#"<path d="M2 12s3.5-7 10-7 10 7 10 7-3.5 7-10 7S2 12 2 12Z"/><circle cx="12" cy="12" r="3"/><path d="m3 3 18 18"/>"#
);
stroke_icon!(
    MORE_VERTICAL,
    "adlo-more-vertical",
    r#"<circle cx="12" cy="5" r="1"/><circle cx="12" cy="12" r="1"/><circle cx="12" cy="19" r="1"/>"#
);
stroke_icon!(
    REFRESH,
    "adlo-refresh",
    r#"<path d="M21 12a9 9 0 1 1-3-6.7"/><path d="M21 4v5h-5"/>"#
);
stroke_icon!(
    FILE_TEXT,
    "adlo-file-text",
    r#"<path d="M14 3H6a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V9l-6-6z"/><path d="M14 3v6h6"/><path d="M8 13h8"/><path d="M8 17h6"/>"#
);
stroke_icon!(
    LIST,
    "adlo-list",
    r#"<path d="M8 6h13"/><path d="M8 12h13"/><path d="M8 18h13"/><path d="M3 6h.01"/><path d="M3 12h.01"/><path d="M3 18h.01"/>"#
);
stroke_icon!(
    DOWNLOAD,
    "adlo-download",
    r#"<path d="M12 3v12"/><path d="m7 10 5 5 5-5"/><path d="M5 21h14"/>"#
);
stroke_icon!(
    PAUSE,
    "adlo-pause",
    r#"<rect x="6" y="5" width="4" height="14" rx="1"/><rect x="14" y="5" width="4" height="14" rx="1"/>"#
);
stroke_icon!(PLAY, "adlo-play", r#"<path d="m7 4 13 8-13 8Z"/>"#);
stroke_icon!(
    COPY,
    "adlo-copy",
    r#"<rect x="9" y="9" width="11" height="11" rx="2"/><path d="M5 15V6a2 2 0 0 1 2-2h9"/>"#
);
stroke_icon!(
    DELETE,
    "adlo-delete",
    r#"<path d="M3 6h18"/><path d="M8 6V4h8v2"/><path d="M6 6l1 14h10l1-14"/><path d="m10 11 4 4"/><path d="m14 11-4 4"/>"#
);
stroke_icon!(
    FOLD_VERTICAL,
    "adlo-fold-vertical",
    r#"<path d="M4 5h6"/><path d="M14 5h6"/><path d="M4 12h4"/><path d="M16 12h4"/><path d="M4 19h6"/><path d="M14 19h6"/><path d="m10 9 2 3 2-3"/><path d="m10 15 2-3 2 3"/>"#
);
stroke_icon!(
    UNFOLD_VERTICAL,
    "adlo-unfold-vertical",
    r#"<path d="M4 5h6"/><path d="M14 5h6"/><path d="M4 12h4"/><path d="M16 12h4"/><path d="M4 19h6"/><path d="M14 19h6"/><path d="m10 10 2-3 2 3"/><path d="m10 14 2 3 2-3"/>"#
);

/// DeepSeek brand mark (Devicons, MIT) with the legacy 600x600 viewBox.
pub static DEEPSEEK: Icon = Icon::svg(
    "adlo-deepseek",
    r#"<svg viewBox="0 0 600 600" fill="currentColor"><path d="M593.7 112c-6.3-3-9.1 2.9-12.8 5.9q-1.9 1.6-3.4 3.4c-9.3 10-20.2 16.4-34.3 15.6a67 67 0 0 0-54.1 21.3 49 49 0 0 0-31.2-38.7c-8.8-4-17.7-7.8-23.9-16.3-4.3-6-5.4-12.8-7.6-19.4-1.4-4-2.7-8-7.3-8.7-5-.8-7 3.4-9 6.9a91 91 0 0 0-10.5 46 99 99 0 0 0 46 84.8c3.4 2.3 4.3 4.7 3.2 8.1-2 7-4.5 13.8-6.6 20.8-1.4 4.5-3.5 5.5-8.3 3.5-16.2-7-31-17-43.4-29.5-21.4-20.7-40.7-43.5-64.9-61.4q-8.4-6.2-17.2-11.8c-24.6-24 3.2-43.6 9.7-45.9 6.7-2.5 2.3-10.8-19.5-10.7s-41.7 7.4-67.2 17.1a76 76 0 0 1-11.6 3.4q-35.8-6.7-72-2.5a155 155 0 0 0-112.5 65.5c-33.2 45.8-41 97.7-31.5 151.9a232 232 0 0 0 84 141.3 224 224 0 0 0 161 53.5c37-2.1 78.3-7.1 124.8-46.5 11.8 5.8 24 8.1 44.5 9.9 15.8 1.5 30.9-.7 42.6-3.2 18.4-3.9 17.1-21 10.5-24-53.9-25.1-42-14.9-52.8-23.2 27.4-32.4 68.6-66 84.8-175 1.2-8.7.2-14.2 0-21.2-.1-4.2.9-5.9 5.7-6.4q20.6-2.2 38.7-11.8c34.9-19.1 49-50.4 52.3-88 .5-5.7-.1-11.6-6.2-14.7M289.5 450c-52.2-41-77.5-54.6-88-54-9.8.6-8 11.8-5.8 19a70 70 0 0 0 9.2 18.6c2.9 4.1 4.8 10.3-2.8 15-16.8 10.4-46-3.5-47.4-4.2-34-20-62.5-46.4-82.5-82.6a253 253 0 0 1-32.5-112c-.5-9.7 2.3-13.1 12-14.9q18.9-3.6 38.2-1a240 240 0 0 1 136.7 69.4c21.7 21.5 38 47.2 55 72.3 18 26.6 37.4 52 62 72.8a195 195 0 0 0 22.3 17c-20 2.2-53.5 2.7-76.4-15.4m25-161a7.6 7.6 0 0 1 10.4-7.2 7.5 7.5 0 0 1 5 7.2 7.7 7.7 0 0 1-10.7 7.1 8 8 0 0 1-4.7-7.1m77.8 39.9c-5 2-10 3.8-14.8 4-7.2.3-14.2-2-20-6.3-6.8-5.8-11.7-9-13.7-19q-1-7.4.4-14.7c1.7-8.2-.2-13.4-6-18.2-4.7-3.9-10.6-5-17.2-5a14 14 0 0 1-6.3-1.9 6.3 6.3 0 0 1-2.9-9c.7-1.3 4-4.6 4.8-5.2 8.9-5 19.2-3.4 28.7.4 8.8 3.6 15.4 10.2 25 19.6 9.8 11.2 11.5 14.3 17.1 22.8a95 95 0 0 1 11.1 21.2q2.5 7.4-6.2 11.3"/></svg>"#,
);
