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
