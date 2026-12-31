//! Legacy-styled clipboard history header, search/filter chrome, list and the
//! inline viewer/editor surface used in the left bar.

use std::time::{SystemTime, UNIX_EPOCH};

use adlo_protocol::{ClipboardItem, ClipboardKind};
use rune::{El, ScrollSpec, TextStyle, col, el, icon, row, text_input};

use crate::app::state::AppState;
use crate::app::update::{Action, dispatch};
use crate::design::theme::{AdloTokens, LEFT_MAX, LEFT_MIN};
use crate::i18n::t;
use crate::icons;
use crate::kit::widgets::{button_sm, hint, txt};

fn close_viewer(state: &mut AppState, tx: &mut rune::Tx) {
    let return_key = state
        .clipboard
        .viewer_id
        .as_ref()
        .map(|id| format!("clipboard-item-{id}"));
    dispatch(state, Action::ClipboardViewerClose);
    if let Some(key) = return_key {
        tx.focus(key, true);
    }
}

fn kind_label(language: adlo_protocol::Language, kind: ClipboardKind) -> String {
    t(language, kind_label_key(kind)).to_string()
}

fn kind_label_key(kind: ClipboardKind) -> &'static str {
    match kind {
        ClipboardKind::Text => "clipboard.kind.text",
        ClipboardKind::Image => "clipboard.kind.image",
        ClipboardKind::Html => "clipboard.kind.html",
        ClipboardKind::Rtf => "clipboard.kind.rtf",
    }
}

fn relative_time(language: adlo_protocol::Language, created_at: i64) -> String {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis() as i64)
        .unwrap_or(created_at);
    let delta = now.saturating_sub(created_at);
    if delta < 60_000 {
        t(language, "clipboard.justNow").to_string()
    } else if delta < 3_600_000 {
        t(language, "clipboard.minutesAgo").replace("{n}", &(delta / 60_000).to_string())
    } else if delta < 86_400_000 {
        t(language, "clipboard.hoursAgo").replace("{n}", &(delta / 3_600_000).to_string())
    } else {
        t(language, "clipboard.daysAgo").replace("{n}", &(delta / 86_400_000).to_string())
    }
}

fn preview(item: &ClipboardItem) -> String {
    match item.kind {
        ClipboardKind::Text | ClipboardKind::Html => item
            .content
            .clone()
            .unwrap_or_default()
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" "),
        ClipboardKind::Image => match (item.image_width, item.image_height) {
            (Some(width), Some(height)) => format!("{width}×{height}"),
            _ => String::new(),
        },
        ClipboardKind::Rtf => item.content.clone().unwrap_or_default(),
    }
}

fn icon_button(
    tokens: AdloTokens,
    key: &str,
    glyph: &'static rune::Icon,
    label: &str,
    active: bool,
    size: f32,
    handler: impl Fn(&mut AppState) + 'static,
) -> El {
    row()
        .key(key)
        .role("button")
        .label(label.to_string())
        .help(label.to_string())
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
        .child(icon(glyph, 14.0).color(tokens.text_secondary))
        .on_press(handler)
}

fn header(state: &AppState, tokens: AdloTokens) -> El {
    let language = state.language;
    let visible_count = state.clipboard.filtered_items().len();
    let filtered = state.clipboard.has_active_filter();
    let clear_label = t(
        language,
        if filtered {
            "clipboard.clearFiltered"
        } else {
            "clipboard.clearAll"
        },
    );
    let clear_enabled = visible_count > 0;
    let mut clear = icon_button(
        tokens,
        "leftbar-clipboard-clear",
        &icons::TRASH,
        clear_label,
        false,
        22.0,
        |s| dispatch(s, Action::ClipboardClearRequested),
    );
    if !clear_enabled {
        clear = clear.disabled(true).layer_opacity(0.45);
    }
    row()
        .key("leftbar-clipboard-header")
        .role("group")
        .label(t(language, "shell.left.clipboard").to_string())
        .w_full()
        .h(32.0)
        .padding(8.0)
        .gap(4.0)
        .items_center()
        .child(icon(&icons::CLIPBOARD, 14.0).color(tokens.text_secondary))
        .child(txt(
            t(language, "shell.left.clipboard"),
            tokens.text,
            12.0,
            600.0,
        ))
        .child(el().grow(1.0))
        .child(
            txt(visible_count.to_string(), tokens.text_muted, 11.0, 400.0)
                .key("leftbar-clipboard-count"),
        )
        .child(clear)
}

fn actions(state: &AppState, tokens: AdloTokens) -> El {
    let language = state.language;
    let filter_label = match state.clipboard.kind_filter {
        Some(kind) => kind_label(language, kind),
        None => t(language, "clipboard.filterAll").to_string(),
    };
    let filter_aria = format!("{}: {}", t(language, "clipboard.filter"), filter_label);
    row()
        .key("leftbar-clipboard-actions")
        .w_full()
        .h(36.0)
        .px(4.0)
        .gap(4.0)
        .items_center()
        .child(icon_button(
            tokens,
            "leftbar-clipboard-search-toggle",
            &icons::SEARCH,
            t(language, "clipboard.search"),
            state.clipboard.search_open,
            28.0,
            |s| dispatch(s, Action::ClipboardSearchToggle),
        ))
        .child(el().grow(1.0))
        .child(
            row()
                .key("leftbar-clipboard-filter")
                .role("button")
                .label(filter_aria.clone())
                .help(filter_aria)
                .focusable(true)
                .h(28.0)
                .px(4.0)
                .gap(4.0)
                .items_center()
                .radius(2.0)
                .hover_fill(tokens.hover)
                .press_fill(tokens.pressed)
                .child(txt(filter_label, tokens.text_secondary, 12.0, 400.0))
                .child(icon(&icons::CHEVRON_DOWN, 12.0).color(tokens.text_muted))
                .on_press(|s: &mut AppState| dispatch(s, Action::ClipboardKindMenuToggle)),
        )
}

fn search_panel(state: &AppState, tokens: AdloTokens) -> El {
    let language = state.language;
    let input = text_input(&state.clipboard.search, TextStyle::new(12.0, 400.0))
        .key("leftbar-clipboard-search-input")
        .label(t(language, "clipboard.search").to_string())
        .grow(1.0)
        .min_w(0.0)
        .h(26.0)
        .padding(4.0)
        .radius(2.0)
        .fill(tokens.input_bg)
        .border(1.0, tokens.border)
        .color(tokens.text)
        .placeholder(t(language, "clipboard.search"), tokens.text_muted)
        .on_edit(|s: &mut AppState| &mut s.clipboard.search)
        .on_mount(|_s: &mut AppState, tx: &mut rune::Tx| {
            tx.focus("leftbar-clipboard-search-input", true);
        });
    let mut panel = row()
        .key("leftbar-clipboard-search-panel")
        .w_full()
        .px(4.0)
        .pb(4.0)
        .gap(4.0)
        .items_center()
        .child(input);
    for (key, label_key, active, action) in [
        (
            "leftbar-clipboard-match-case",
            "clipboard.matchCase",
            state.clipboard.match_case,
            Action::ClipboardMatchCaseToggle,
        ),
        (
            "leftbar-clipboard-whole-word",
            "clipboard.wholeWord",
            state.clipboard.whole_word,
            Action::ClipboardWholeWordToggle,
        ),
        (
            "leftbar-clipboard-use-regex",
            "clipboard.useRegex",
            state.clipboard.use_regex,
            Action::ClipboardUseRegexToggle,
        ),
    ] {
        let caption = match label_key {
            "clipboard.matchCase" => "Aa",
            "clipboard.wholeWord" => "ab",
            _ => ".*",
        };
        panel = panel.child(
            row()
                .key(key)
                .role("button")
                .label(t(language, label_key).to_string())
                .help(t(language, label_key).to_string())
                .focusable(true)
                .size(24.0, 24.0)
                .items_center()
                .justify_center()
                .radius(2.0)
                .fill(if active {
                    tokens.pressed
                } else {
                    rune::Color::TRANSPARENT
                })
                .hover_fill(tokens.hover)
                .child(txt(caption, tokens.text_secondary, 11.0, 500.0))
                .on_press(move |s: &mut AppState| dispatch(s, action.clone())),
        );
    }
    panel
}

fn filter_menu(state: &AppState, tokens: AdloTokens) -> Option<El> {
    if !state.clipboard.kind_menu_open {
        return None;
    }
    let language = state.language;
    let mut menu = col()
        .key("leftbar-clipboard-filter-menu")
        .role("menu")
        .label(t(language, "clipboard.filter").to_string())
        .absolute(
            (state.shell.left_width.clamp(LEFT_MIN, LEFT_MAX) - 104.0).max(0.0),
            68.0,
        )
        .w(104.0)
        .padding(4.0)
        .gap(0.0)
        .radius(2.0)
        .fill(tokens.surface)
        .border(1.0, tokens.border)
        .shadow(6.0, 10.0, rune::Color::BLACK.alpha(0.3));
    let counts = state.clipboard.kind_counts();
    let choices = [
        (None, t(language, "clipboard.filterAll").to_string()),
        (
            Some(ClipboardKind::Text),
            kind_label(language, ClipboardKind::Text),
        ),
        (
            Some(ClipboardKind::Image),
            kind_label(language, ClipboardKind::Image),
        ),
        (
            Some(ClipboardKind::Html),
            kind_label(language, ClipboardKind::Html),
        ),
        (
            Some(ClipboardKind::Rtf),
            kind_label(language, ClipboardKind::Rtf),
        ),
    ];
    for (kind, label) in choices {
        let count = kind
            .map(|kind| counts.get(kind.as_str()).copied().unwrap_or(0))
            .unwrap_or_else(|| state.clipboard.items.len());
        let selected = state.clipboard.kind_filter == kind;
        if kind.is_some() && count == 0 {
            continue;
        }
        menu = menu.child(
            row()
                .key(format!(
                    "clipboard-filter-{}",
                    kind.map(ClipboardKind::as_str).unwrap_or("all")
                ))
                .role("menuitemradio")
                .label(label.clone())
                .a11y_selected(selected)
                .focusable(true)
                .w_full()
                .h(28.0)
                .px(6.0)
                .gap(4.0)
                .items_center()
                .fill(if selected {
                    tokens.hover
                } else {
                    rune::Color::TRANSPARENT
                })
                .hover_fill(tokens.hover)
                .child(txt(label, tokens.text, 12.0, 400.0).grow(1.0))
                .child(txt(count.to_string(), tokens.text_muted, 11.0, 400.0))
                .on_press(move |s: &mut AppState| dispatch(s, Action::ClipboardKindSelected(kind))),
        );
    }
    Some(menu)
}

fn item_row(state: &AppState, tokens: AdloTokens, item: &ClipboardItem) -> El {
    let language = state.language;
    let preview_text = preview(item);
    let time = relative_time(language, item.created_at);
    let open_id = item.id.clone();
    let mut root = row()
        .key(format!("clipboard-item-{}", item.id))
        .role("button")
        .label(preview_text.clone())
        .focusable(true)
        .w_full()
        .h(72.0)
        .px(6.0)
        .py(6.0)
        .gap(4.0)
        .items_center()
        .hover_fill(tokens.hover)
        .press_fill(tokens.pressed);
    if item.kind == ClipboardKind::Image
        && let Some(pixels) = state.clipboard.thumbnails.get(&item.id)
    {
        root = root.child(
            el().w(36.0)
                .h(36.0)
                .radius(2.0)
                .pixels_fit(pixels, rune::SurfaceFit::Fill),
        );
    }
    root.child(
        col()
            .grow(1.0)
            .min_w(0.0)
            .gap(4.0)
            .child(
                txt(
                    if preview_text.is_empty() {
                        kind_label(language, item.kind)
                    } else {
                        preview_text
                    },
                    tokens.text,
                    12.0,
                    400.0,
                )
                .grow(1.0)
                .shrink()
                .truncate(),
            )
            .child(
                row()
                    .w_full()
                    .gap(6.0)
                    .items_center()
                    .child(txt(
                        kind_label(language, item.kind),
                        tokens.text_muted,
                        11.0,
                        400.0,
                    ))
                    .child(el().grow(1.0))
                    .child(txt(time, tokens.text_muted, 11.0, 400.0)),
            ),
    )
    .on_press(move |s: &mut AppState| dispatch(s, Action::ClipboardViewerOpen(open_id.clone())))
}

fn viewer_content(state: &AppState, tokens: AdloTokens, item: &ClipboardItem) -> El {
    let language = state.language;
    let editing = state.clipboard.edit_id.as_deref() == Some(item.id.as_str());
    let copy_id = item.id.clone();
    let edit_id = item.id.clone();
    let mut content = col()
        .key("clipboard-viewer-content-root")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .padding(8.0)
        .gap(6.0);
    content = content.child(
        row()
            .w_full()
            .items_center()
            .gap(4.0)
            .child(txt(
                kind_label(language, item.kind),
                tokens.text,
                12.0,
                600.0,
            ))
            .child(el().grow(1.0))
            .child(
                row()
                    .key("clipboard-viewer-close")
                    .role("button")
                    .label(t(language, "clipboard.close").to_string())
                    .help(t(language, "clipboard.close").to_string())
                    .focusable(true)
                    .size(22.0, 22.0)
                    .items_center()
                    .justify_center()
                    .radius(2.0)
                    .hover_fill(tokens.hover)
                    .press_fill(tokens.pressed)
                    .child(icon(&icons::CLOSE, 14.0).color(tokens.text_secondary))
                    .on_press(close_viewer),
            ),
    );
    if editing {
        content = content.child(
            text_input(&state.clipboard.edit_draft, TextStyle::new(12.0, 400.0))
                .key("clipboard-viewer-edit-input")
                .label(t(language, "clipboard.edit").to_string())
                .w_full()
                .h(80.0)
                .padding(6.0)
                .radius(2.0)
                .fill(tokens.input_bg)
                .border(1.0, tokens.border)
                .color(tokens.text)
                .on_edit(|s: &mut AppState| &mut s.clipboard.edit_draft)
                .on_mount(|_s: &mut AppState, tx: &mut rune::Tx| {
                    tx.focus("clipboard-viewer-edit-input", true);
                }),
        );
    } else if item.kind == ClipboardKind::Image {
        if let Some(pixels) = state.clipboard.full_images.get(&item.id) {
            let (width, height) = pixels.size();
            let zoom = state.clipboard.image_zoom;
            content = content.child(
                col()
                    .key("clipboard-image-viewport")
                    .w_full()
                    .grow(1.0)
                    .min_h(0.0)
                    .scroll_xy()
                    .child(
                        el().key("clipboard-image-canvas")
                            .w((width as f32 * zoom).max(1.0))
                            .h((height as f32 * zoom).max(1.0))
                            .pixels_fit(pixels, rune::SurfaceFit::Fit),
                    ),
            );
        } else {
            content = content.child(
                col()
                    .key("clipboard-image-loading")
                    .w_full()
                    .grow(1.0)
                    .items_center()
                    .justify_center()
                    .child(hint(tokens, t(language, "clipboard.loading"))),
            );
        }
    } else {
        let body = item.content.clone().unwrap_or_default();
        content = content.child(
            col()
                .key("clipboard-viewer-scroll")
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .scroll(ScrollSpec::default())
                .child(
                    txt(body, tokens.text, 12.0, 400.0)
                        .key("clipboard-viewer-content")
                        .w_full()
                        .wrap(),
                ),
        );
    }
    let mut actions = row()
        .w_full()
        .gap(4.0)
        .items_center()
        .child(button_sm::<AppState>(
            tokens,
            "clipboard-viewer-copy",
            t(language, "clipboard.copy"),
            false,
            true,
            move |s| dispatch(s, Action::ClipboardWrite(copy_id.clone())),
        ));
    if item.kind == ClipboardKind::Image {
        actions = actions
            .child(button_sm::<AppState>(
                tokens,
                "clipboard-image-zoom-out",
                "-",
                false,
                true,
                |s| dispatch(s, Action::ClipboardImageZoomOut),
            ))
            .child(button_sm::<AppState>(
                tokens,
                "clipboard-image-zoom-in",
                "+",
                false,
                true,
                |s| dispatch(s, Action::ClipboardImageZoomIn),
            ))
            .child(button_sm::<AppState>(
                tokens,
                "clipboard-image-fit",
                t(language, "clipboard.imageFit"),
                false,
                true,
                |s| dispatch(s, Action::ClipboardImageZoomReset),
            ))
            .child(txt(
                format!("{:.0}%", state.clipboard.image_zoom * 100.0),
                tokens.text_muted,
                10.0,
                400.0,
            ));
    }
    actions = actions.child(el().grow(1.0));
    if editing {
        actions = actions
            .child(button_sm::<AppState>(
                tokens,
                "clipboard-viewer-undo",
                t(language, "clipboard.undo"),
                false,
                true,
                |s| dispatch(s, Action::ClipboardEditUndo),
            ))
            .child(button_sm::<AppState>(
                tokens,
                "clipboard-viewer-save",
                t(language, "clipboard.save"),
                false,
                true,
                |s| dispatch(s, Action::ClipboardEditSave),
            ))
            .child(button_sm::<AppState>(
                tokens,
                "clipboard-viewer-discard",
                t(language, "clipboard.discard"),
                false,
                true,
                |s| dispatch(s, Action::ClipboardEditCancel),
            ));
    } else if matches!(item.kind, ClipboardKind::Text | ClipboardKind::Html) {
        actions = actions.child(button_sm::<AppState>(
            tokens,
            "clipboard-viewer-edit",
            t(language, "clipboard.edit"),
            false,
            true,
            move |s| dispatch(s, Action::ClipboardEditStart(edit_id.clone())),
        ));
    }
    content = content.child(actions);
    if let Some(error) = &state.clipboard.action_error {
        content = content.child(txt(error.clone(), tokens.danger, 11.0, 400.0).wrap());
    }
    content
}

fn body(state: &AppState, tokens: AdloTokens) -> El {
    let language = state.language;
    let clipboard = &state.clipboard;
    if clipboard.confirm_clear {
        let message = if clipboard.has_active_filter() {
            "clipboard.clearConfirmScoped"
        } else {
            "clipboard.clearConfirmAll"
        };
        return col()
            .key("clipboard-clear-confirm")
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .padding(10.0)
            .gap(8.0)
            .items_center()
            .justify_center()
            .child(txt(t(language, message), tokens.text, 12.0, 400.0).wrap())
            .child(
                row()
                    .gap(6.0)
                    .child(button_sm::<AppState>(
                        tokens,
                        "clipboard-clear-cancel",
                        t(language, "clipboard.cancel"),
                        false,
                        true,
                        |s| dispatch(s, Action::ClipboardClearDismissed),
                    ))
                    .child(button_sm::<AppState>(
                        tokens,
                        "clipboard-clear-confirm-button",
                        t(language, "clipboard.clear"),
                        true,
                        true,
                        |s| dispatch(s, Action::ClipboardClearConfirmed),
                    )),
            );
    }
    if clipboard.loading && !clipboard.loaded {
        return col()
            .key("leftbar-clipboard-body")
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .items_center()
            .justify_center()
            .child(hint(tokens, t(language, "clipboard.loading")));
    }
    if let Some(error) = &clipboard.error {
        return col()
            .key("leftbar-clipboard-body")
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .padding(8.0)
            .gap(8.0)
            .items_center()
            .justify_center()
            .child(txt(error.clone(), tokens.danger, 12.0, 400.0).wrap())
            .child(button_sm::<AppState>(
                tokens,
                "clipboard-retry",
                t(language, "clipboard.retry"),
                false,
                true,
                |s| dispatch(s, Action::ClipboardFetch { silent: false }),
            ));
    }
    let filtered = clipboard.filtered_items();
    if filtered.is_empty() {
        let (key, label) = if clipboard.items.is_empty() {
            ("leftbar-clipboard-empty", t(language, "clipboard.empty"))
        } else {
            ("clipboard-no-match", t(language, "clipboard.noMatch"))
        };
        return col()
            .key("leftbar-clipboard-body")
            .role("group")
            .label(label.to_string())
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .padding(10.0)
            .items_center()
            .justify_center()
            .child(hint(tokens, label).key(key));
    }
    let visible = clipboard.visible_count.min(filtered.len());
    let mut list = col().key("clipboard-list").w_full().padding(0.0).gap(0.0);
    for item in filtered.iter().take(visible) {
        list = list.child(item_row(state, tokens, item));
    }
    let mut shell = col()
        .key("leftbar-clipboard-body")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .on_scroll_offset_state(
            |s: &mut AppState, pos: rune::ScrollPos, _tx: &mut rune::Tx| {
                if s.clipboard.scroll_restored {
                    s.clipboard.scroll_y = pos.offset[1];
                }
            },
        )
        .on_scroll_end_state(
            |s: &mut AppState, pos: rune::ScrollPos, _tx: &mut rune::Tx| {
                if s.clipboard.scroll_restored {
                    s.clipboard.scroll_y = pos.offset[1];
                    dispatch(s, Action::PersistShell);
                }
            },
        )
        .on_mount(|s: &mut AppState, tx: &mut rune::Tx| {
            if !s.clipboard.scroll_restored {
                s.clipboard.scroll_restored = true;
                if s.clipboard.scroll_y > 0.0 {
                    tx.scroll_to("leftbar-clipboard-body", 0.0, s.clipboard.scroll_y);
                }
            }
        })
        .child(list);
    if visible < filtered.len() {
        shell = shell.child(
            row()
                .key("clipboard-load-more")
                .role("button")
                .label(t(language, "clipboard.loadMore").to_string())
                .focusable(true)
                .w_full()
                .h(30.0)
                .items_center()
                .justify_center()
                .hover_fill(tokens.hover)
                .child(txt(
                    t(language, "clipboard.loadMore"),
                    tokens.text_muted,
                    12.0,
                    400.0,
                ))
                .on_press(|s: &mut AppState| dispatch(s, Action::ClipboardShowMore)),
        );
    }
    shell
}

pub fn view(state: &AppState, tokens: AdloTokens) -> El {
    let language = state.language;
    let mut root = col()
        .key("leftbar-clipboard")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(0.0)
        .child(header(state, tokens))
        .child(actions(state, tokens));
    if state.clipboard.search_open {
        root = root.child(search_panel(state, tokens));
    }
    root = root.child(body(state, tokens));
    if let Some(menu) = filter_menu(state, tokens) {
        root = root.child(menu);
    }
    let _ = language;
    root
}

/// Full-window modal layer for the clipboard viewer. Scrim click and Escape
/// close the viewer; opening focuses its close button so focus can return to
/// the list when it unmounts.
pub fn viewer_overlay(state: &AppState, tokens: AdloTokens, width: f32, height: f32) -> Option<El> {
    let item = state.clipboard.viewer_item()?;
    let panel_width = (width - 160.0).clamp(320.0, 720.0).min(width - 32.0);
    let panel_height = (height - 120.0).clamp(280.0, 620.0).min(height - 32.0);
    let panel_x = ((width - panel_width) / 2.0).max(0.0);
    let panel_y = ((height - panel_height) / 2.0).max(0.0);
    let scrim = el()
        .key("clipboard-viewer-scrim")
        .absolute(0.0, 0.0)
        .w(width)
        .h(height)
        .fill(tokens.scrim)
        .on_press(close_viewer);
    let panel = col()
        .key("clipboard-viewer-root")
        .role("dialog")
        .label(t(state.language, kind_label_key(item.kind)).to_string())
        .absolute(panel_x, panel_y)
        .w(panel_width)
        .h(panel_height)
        .radius(8.0)
        .fill(tokens.surface)
        .border(1.0, tokens.border)
        .shadow(10.0, 24.0, rune::Color::BLACK.alpha(0.35))
        .child(viewer_content(state, tokens, item))
        .on_mount(|_s: &mut AppState, tx: &mut rune::Tx| {
            tx.focus("clipboard-viewer-close", true);
        });
    Some(
        el().key("clipboard-viewer-layer")
            .absolute(0.0, 0.0)
            .w(width)
            .h(height)
            .child(scrim)
            .child(panel),
    )
}
