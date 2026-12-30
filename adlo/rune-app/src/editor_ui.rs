//! Editor tabs, Markdown preview and diff view for the Rune shell (Slice 3).
#![cfg_attr(target_arch = "wasm32", allow(dead_code))]

use rune::tok::type_;
use rune::{Color, El, SurfaceFit, Tx, col, el, icon, row, text_input};

use crate::State;
use crate::components::{ICON_CLOSE, ICON_FILE, ICON_REFRESH, icon_button};
use crate::editor::{
    DiffTag, MarkdownKind, SyntaxKind, diff_lines, fold_regions, highlight_line, markdown_lines,
    visible_folded_lines,
};
use crate::i18n::{Lang, t_lang};
use crate::shell::{CenterTabKind, ToastKind};
use crate::theme::Theme;
use crate::transport::WorkspaceOp;

fn raw_text(value: impl Into<String>) -> El {
    rune::text(crate::i18n::tr_live(&value.into()))
}

fn label(lang: Lang, key: &str) -> String {
    t_lang(lang, key)
}

pub(crate) fn save_active_editor(state: &mut State) {
    let Some((workspace_path, relative_path, content, _id)) = state.editor.save_payload() else {
        return;
    };
    crate::request_workspace_op(
        state,
        WorkspaceOp::SaveFile { workspace_path, relative_path, content },
    );
}

pub(crate) fn open_diff(state: &mut State, workspace_path: String, relative_path: String) {
    state.workspace.selected_workspace = Some(workspace_path.clone());
    state.editor.open_diff(&workspace_path, &relative_path);
    state.shell.open_center(CenterTabKind::Diff);
    state.shell.open_tool(crate::shell::ToolId::Changes);
    crate::request_workspace_op(
        state,
        WorkspaceOp::ChangePreview { workspace_path, relative_path },
    );
}

fn refresh_diff(state: &mut State) {
    let workspace_path = state.editor.diff.workspace_path.clone();
    let relative_path = state.editor.diff.relative_path.clone();
    if workspace_path.is_empty() || relative_path.is_empty() {
        return;
    }
    state.editor.diff.loading = true;
    state.editor.diff.error = None;
    crate::request_workspace_op(
        state,
        WorkspaceOp::ChangePreview { workspace_path, relative_path },
    );
}

fn text_button(
    key: String,
    text: String,
    accent: bool,
    t: &Theme,
    on_press: fn(&mut State, &mut Tx),
) -> El {
    raw_text(text)
        .key(key)
        .role("button")
        .focusable(true)
        .h(26.0)
        .px(8.0)
        .center_y()
        .radius(6.0)
        .fill(Color::TRANSPARENT)
        .hover(t.bg_hover)
        .press(t.bg_active)
        .on_press(on_press)
        .font(type_::LABEL)
        .color(if accent { t.accent } else { t.text_secondary })
}

pub fn editor_view(state: &State, t: &Theme, lang: Lang) -> El {
    let Some(tab) = state.editor.active_tab() else {
        let message = if let Some(error) = &state.workspace.file_error {
            error.clone()
        } else if state.workspace.selected_file.is_some() {
            label(lang, "loading")
        } else {
            label(lang, "fileSelectFileHint")
        };
        let key = if state.workspace.file_error.is_some() {
            "file-open-error"
        } else if state.workspace.selected_file.is_some() {
            "editor-loading"
        } else {
            "editor-empty"
        };
        return col().key("editor-panel").w_full().h_full().center().child(
            crate::dynamic_text(message).key(key).font(type_::LABEL).color(t.text_secondary),
        );
    };
    let active_id = tab.id;
    let workspace_path = tab.workspace_path.clone();
    let relative_path = tab.relative_path.clone();
    let language = tab.language().to_string();
    let dirty = tab.dirty;
    let markdown = tab.is_markdown();
    let markdown_preview = tab.markdown_preview;
    let is_media = tab.media_kind().is_some();
    let outline = tab.outline.clone();

    let mut tabs_bar = row().key("editor-tabs").w_full().center_y().gap(2.0);
    for item in &state.editor.tabs {
        let id = item.id;
        let active = id == active_id;
        let name = item.relative_path.rsplit('/').next().unwrap_or(&item.relative_path).to_string();
        let tab_label = if item.dirty { format!("{name} *") } else { name };
        let tab_workspace = item.workspace_path.clone();
        let tab_path = item.relative_path.clone();
        tabs_bar = tabs_bar.child(
            row()
                .key(format!("editor-tab-{id}"))
                .role("tab")
                .label(tab_label.clone())
                .checked(active)
                .focusable(true)
                .h(26.0)
                .px(8.0)
                .center_y()
                .gap(4.0)
                .radius(6.0)
                .fill(if active { t.bg_active } else { Color::TRANSPARENT })
                .hover(t.bg_hover)
                .press(t.bg_active)
                .on_press(move |state: &mut State| {
                    state.editor.active = Some(id);
                    if crate::editor::is_media_path(&tab_path) {
                        state.editor.begin_media(&tab_workspace, &tab_path);
                        crate::request_workspace_op(
                            state,
                            crate::transport::WorkspaceOp::LoadMedia {
                                workspace_path: tab_workspace.clone(),
                                relative_path: tab_path.clone(),
                            },
                        );
                    }
                })
                .child(crate::dynamic_text(tab_label).font(type_::LABEL).color(if active {
                    t.text
                } else {
                    t.text_secondary
                }))
                .child(icon_button(
                    format!("editor-tab-close-{id}"),
                    &ICON_CLOSE,
                    label(lang, "close"),
                    false,
                    t,
                    move |state: &mut State, _tx: &mut Tx| state.editor.close_tab(id),
                )),
        );
    }

    let save_label = label(lang, "fileSave");
    let mut toolbar = row()
        .key("editor-toolbar")
        .w_full()
        .center_y()
        .gap(6.0)
        .child(icon(&ICON_FILE, 14.0).color(t.text_secondary))
        .child(
            crate::dynamic_text(relative_path.clone())
                .key("editor-path")
                .font(type_::LABEL)
                .color(t.text)
                .truncate(),
        )
        .child(
            crate::dynamic_text(language.clone())
                .key("editor-language")
                .font(type_::LABEL)
                .color(t.text_muted),
        )
        .child(el().grow(1.0));
    if dirty {
        toolbar =
            toolbar.child(raw_text("*").key("editor-dirty").font(type_::LABEL).color(t.accent));
    }
    if !is_media {
        toolbar = toolbar.child(text_button(
            "editor-save".to_string(),
            save_label,
            true,
            t,
            |state, _tx| save_active_editor(state),
        ));
    }
    toolbar = toolbar
        .child(text_button(
            "editor-word-wrap".to_string(),
            label(lang, "fileWordWrap"),
            state.editor.word_wrap,
            t,
            |state, _tx| state.editor.word_wrap = !state.editor.word_wrap,
        ))
        .child(text_button(
            "editor-line-numbers".to_string(),
            label(lang, "fileLineNumbers"),
            state.editor.line_numbers,
            t,
            |state, _tx| state.editor.line_numbers = !state.editor.line_numbers,
        ));
    if !is_media && !markdown {
        toolbar = toolbar.child(text_button(
            "editor-toggle-highlight".to_string(),
            if state.editor.highlight { "源码" } else { "高亮" }.to_string(),
            state.editor.highlight,
            t,
            |state, _tx| state.editor.highlight = !state.editor.highlight,
        ));
    }
    if markdown {
        toolbar = toolbar.child(text_button(
            "editor-toggle-preview".to_string(),
            if markdown_preview { label(lang, "fileEdit") } else { label(lang, "filePreview") },
            markdown_preview,
            t,
            |state, _tx| {
                if let Some(tab) = state.editor.active_tab_mut() {
                    tab.markdown_preview = !tab.markdown_preview;
                }
            },
        ));
    }

    let find_count = if state.editor.find_query.is_empty() {
        0
    } else {
        state
            .editor
            .active_tab()
            .map(|tab| tab.edit.text.matches(&state.editor.find_query).count())
            .unwrap_or(0)
    };
    let find_bar = row()
        .key("editor-find-bar")
        .w_full()
        .center_y()
        .gap(6.0)
        .child(
            text_input(&state.editor.find_input, type_::BODY)
                .key("editor-find-input")
                .label(label(lang, "searchPanelSearch"))
                .placeholder(label(lang, "searchPlaceholder"), t.text_secondary)
                .color(t.text)
                .grow(1.0)
                .h(28.0)
                .padding(6.0)
                .radius(6.0)
                .fill(t.bg_input)
                .on_edit(|state: &mut State| &mut state.editor.find_input)
                .on_submit(|state: &mut State, _| {
                    state.editor.find_query = state.editor.find_input.text.trim().to_string();
                }),
        )
        .child(
            raw_text(format!("{}: {find_count}", label(lang, "searchPanelSearch")))
                .key("editor-find-count")
                .font(type_::LABEL)
                .color(t.text_secondary),
        );

    let body = if is_media {
        media_view(state, t, &workspace_path, &relative_path)
    } else if markdown && markdown_preview {
        markdown_view(
            &state.editor.active_tab().map(|tab| tab.edit.text.clone()).unwrap_or_default(),
            t,
        )
    } else if state.editor.highlight {
        highlighted_view(state, t, &language)
    } else {
        let edit = match state.editor.active_tab() {
            Some(tab) => &tab.edit,
            None => return el().key("editor-panel"),
        };
        let line_count = edit.text.lines().count().max(1);
        let mut gutter = col().key("editor-gutter").w(48.0).shrink().gap(1.0).padding(10.0);
        for line in 1..=line_count.min(500) {
            gutter = gutter.child(
                raw_text(format!("{line:>4}"))
                    .key(format!("editor-gutter-{line}"))
                    .font(type_::BODY.mono())
                    .color(t.text_muted),
            );
        }
        let mut input = text_input(edit, type_::BODY.mono())
            .key("editor-input")
            .label(label(lang, "fileEdit"))
            .grow(1.0)
            .w_full()
            .h_full()
            .padding(10.0)
            .radius(8.0)
            .fill(t.bg_input)
            .color(t.text)
            .caret(t.accent, t.accent_soft)
            .return_inserts_newline(true)
            .on_edit(move |state: &mut State| state.editor.edit_for(active_id))
            .on_input_change(move |state: &mut State, _tx: &mut Tx| {
                state.editor.recompute_dirty(active_id);
            });
        if state.editor.word_wrap {
            input = input.wrap();
        }
        let mut surface = row().key("editor-text-surface").w_full().h_full().min_h(0.0);
        if state.editor.line_numbers {
            surface = surface.child(gutter);
        }
        surface.child(input)
    };

    let mut outline_col = col().key("outline-panel").w(220.0).shrink().gap(4.0).child(
        raw_text(label(lang, "outline"))
            .key("outline-title")
            .font(type_::LABEL)
            .color(t.text_secondary),
    );
    for (idx, item) in outline.iter().enumerate() {
        outline_col = outline_col.child(
            crate::dynamic_text(format!("{} : {}", item.label, item.line))
                .key(format!("outline-item-{idx}"))
                .font(type_::LABEL)
                .color(t.text),
        );
    }

    let line_count =
        state.editor.active_tab().map(|tab| tab.edit.text.lines().count().max(1)).unwrap_or(1);
    let status = row()
        .key("editor-status")
        .w_full()
        .center_y()
        .justify_between()
        .child(
            crate::dynamic_text(workspace_path)
                .key("editor-workspace")
                .font(type_::LABEL)
                .color(t.text_muted)
                .truncate(),
        )
        .child(
            raw_text(format!("{line_count} lines"))
                .key("editor-line-count")
                .font(type_::LABEL)
                .color(t.text_muted),
        );

    col()
        .key("editor-panel")
        .w_full()
        .h_full()
        .min_h(0.0)
        .padding(16.0)
        .gap(8.0)
        .child(tabs_bar)
        .child(toolbar)
        .child(find_bar)
        .child(
            row()
                .key("editor-body")
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .gap(12.0)
                .child(col().key("editor-area").grow(1.0).min_w(0.0).min_h(0.0).child(body))
                .child(outline_col.scroll(rune::ScrollSpec { stick_bottom: false })),
        )
        .child(status)
}

fn highlighted_view(state: &State, t: &Theme, language: &str) -> El {
    let content = state.editor.active_tab().map(|tab| tab.edit.text.clone()).unwrap_or_default();
    let regions = fold_regions(&content);
    let visible = visible_folded_lines(&content, &regions, &state.editor.collapsed_folds);
    let mut view = col()
        .key("editor-highlighted")
        .w_full()
        .h_full()
        .min_h(0.0)
        .padding(8.0)
        .gap(2.0)
        .fill(t.bg_input)
        .scroll(rune::ScrollSpec { stick_bottom: false });
    for (idx, line) in visible {
        let fold = regions.iter().filter(|region| region.start == idx).max_by_key(|r| r.end);
        let mut row_el = row().key(format!("highlight-line-{idx}")).w_full().gap(6.0).center_y();
        if let Some(region) = fold {
            let collapsed = state.editor.collapsed_folds.contains(&idx);
            let toggle_idx = idx;
            row_el = row_el.child(
                raw_text(if collapsed { "▸" } else { "▾" })
                    .key(format!("editor-fold-{idx}"))
                    .role("button")
                    .focusable(true)
                    .font(type_::LABEL)
                    .color(t.accent)
                    .on_press(move |state: &mut State, _tx: &mut Tx| {
                        if !state.editor.collapsed_folds.remove(&toggle_idx) {
                            state.editor.collapsed_folds.insert(toggle_idx);
                        }
                    }),
            );
            if collapsed {
                row_el = row_el.child(
                    raw_text(format!("… {} 行", region.end.saturating_sub(region.start)))
                        .key(format!("editor-fold-summary-{idx}"))
                        .font(type_::LABEL)
                        .color(t.text_muted),
                );
            }
        } else {
            row_el = row_el.child(el().w(10.0));
        }
        row_el = row_el.child(
            raw_text(format!("{:>4}", idx + 1))
                .key(format!("highlight-gutter-{idx}"))
                .font(type_::BODY.mono())
                .color(t.text_muted),
        );
        let tokens = highlight_line(line, language);
        let line_el = if tokens.is_empty() {
            crate::dynamic_text(line.to_string()).font(type_::BODY.mono()).color(t.text)
        } else {
            let spans: Vec<rune::Span> = tokens
                .into_iter()
                .map(|(start, end, kind)| {
                    let color = match kind {
                        SyntaxKind::Keyword => t.accent,
                        SyntaxKind::String => t.success,
                        SyntaxKind::Comment => t.text_muted,
                        SyntaxKind::Number => t.warning,
                    };
                    rune::Span::new(start, end).color(color)
                })
                .collect();
            rune::rich(line.to_string(), spans).font(type_::BODY.mono()).color(t.text)
        };
        row_el = row_el.child(line_el);
        view = view.child(row_el);
    }
    view
}

fn media_view(state: &State, t: &Theme, workspace_path: &str, relative_path: &str) -> El {
    let media = &state.editor.media;
    if !media.matches(workspace_path, relative_path) {
        return col().key("media-preview").w_full().h_full().center().child(
            raw_text("媒体尚未加载").key("media-idle").font(type_::LABEL).color(t.text_secondary),
        );
    }
    if media.loading {
        return col().key("media-preview").w_full().h_full().center().child(
            raw_text("媒体加载中…").key("media-loading").font(type_::LABEL).color(t.text_secondary),
        );
    }
    if let Some(error) = &media.error {
        return col().key("media-preview").w_full().h_full().center().child(
            crate::dynamic_text(error.clone())
                .key("media-error")
                .font(type_::LABEL)
                .color(t.danger),
        );
    }
    let meta = if media.width > 0 && media.height > 0 {
        format!(
            "{} · {} · {}×{} · {} 字节",
            media.kind, media.content_type, media.width, media.height, media.bytes_len
        )
    } else {
        format!("{} · {} · {} 字节", media.kind, media.content_type, media.bytes_len)
    };
    let mut view = col()
        .key("media-preview")
        .w_full()
        .h_full()
        .min_h(0.0)
        .gap(8.0)
        .padding(8.0)
        .child(raw_text(meta).key("media-meta").font(type_::LABEL).color(t.text_secondary));
    if media.kind == "pdf" && media.pdf_page_count > 0 {
        let page = media.pdf_page;
        let count = media.pdf_page_count;
        view = view.child(
            row()
                .key("media-pdf-controls")
                .w_full()
                .center_y()
                .gap(8.0)
                .child(
                    raw_text("上一页")
                        .key("media-pdf-prev")
                        .role("button")
                        .focusable(page > 0)
                        .font(type_::LABEL)
                        .color(if page > 0 { t.accent } else { t.text_muted })
                        .on_press(|state: &mut State, _tx: &mut rune::Tx| {
                            let media = &mut state.editor.media;
                            if media.pdf_page > 0 {
                                media.pdf_page -= 1;
                                media.pixels = None;
                                media.pdf_error = None;
                                media.pdf_loading = false;
                            }
                        }),
                )
                .child(
                    raw_text(format!(
                        "第 {} / {} 页",
                        page.min(count.saturating_sub(1)) + 1,
                        count
                    ))
                    .key("media-pdf-page")
                    .font(type_::LABEL)
                    .color(t.text_secondary),
                )
                .child(
                    raw_text("下一页")
                        .key("media-pdf-next")
                        .role("button")
                        .focusable(page + 1 < count)
                        .font(type_::LABEL)
                        .color(if page + 1 < count { t.accent } else { t.text_muted })
                        .on_press(|state: &mut State, _tx: &mut rune::Tx| {
                            let media = &mut state.editor.media;
                            if media.pdf_page + 1 < media.pdf_page_count {
                                media.pdf_page += 1;
                                media.pixels = None;
                                media.pdf_error = None;
                                media.pdf_loading = false;
                            }
                        }),
                ),
        );
    }
    if media.pdf_loading {
        view = view.child(
            raw_text("PDF 渲染中…")
                .key("media-pdf-loading")
                .font(type_::LABEL)
                .color(t.text_secondary),
        );
    }
    if let Some(error) = &media.pdf_error {
        view = view.child(
            crate::dynamic_text(error.clone())
                .key("media-pdf-error")
                .font(type_::LABEL)
                .color(t.danger)
                .wrap(),
        );
    }
    if let Some(pixels) = &media.pixels {
        view = view.child(
            el().key("media-image")
                .w_full()
                .grow(1.0)
                .radius(8.0)
                .clip_rounded(8.0)
                .pixels_fit(pixels, SurfaceFit::Fit),
        );
    }
    if let Some(player) = &media.player {
        if media.kind == "video" {
            view = view.child(
                el().key("media-video")
                    .w_full()
                    .grow(1.0)
                    .radius(8.0)
                    .clip_rounded(8.0)
                    .video(player, SurfaceFit::Fit),
            );
        }
        let playing = player.is_playing();
        view = view.child(
            row()
                .key("media-controls")
                .w_full()
                .center_y()
                .gap(8.0)
                .child(
                    raw_text(if playing { "暂停" } else { "播放" })
                        .key("media-play-toggle")
                        .role("button")
                        .focusable(true)
                        .font(type_::LABEL)
                        .color(t.accent)
                        .on_press(|state: &mut State, _tx: &mut rune::Tx| {
                            if let Some(player) = state.editor.media.player.clone() {
                                if player.is_playing() {
                                    player.pause();
                                } else {
                                    player.play();
                                }
                            }
                        }),
                )
                .child(
                    crate::dynamic_text(crate::editor::media_time_label(player))
                        .key("media-time")
                        .font(type_::LABEL)
                        .color(t.text_secondary),
                ),
        );
    }
    if let Some(note) = &media.note {
        view = view.child(
            crate::dynamic_text(note.clone())
                .key("media-note")
                .font(type_::LABEL)
                .color(t.text_secondary),
        );
    }
    view
}

fn markdown_view(content: &str, t: &Theme) -> El {
    let mut col_el =
        col().key("markdown-preview").w_full().h_full().min_h(0.0).gap(4.0).padding(8.0);
    for (idx, line) in markdown_lines(content).into_iter().enumerate() {
        let el = match line.kind {
            MarkdownKind::Heading => crate::dynamic_text(line.text)
                .font(if line.level <= 1 { type_::TITLE } else { type_::BODY })
                .color(t.text),
            MarkdownKind::Code => crate::dynamic_text(format!("  {}", line.text))
                .font(type_::BODY.mono())
                .color(t.text_secondary),
            MarkdownKind::List => {
                crate::dynamic_text(format!("• {}", line.text)).font(type_::BODY).color(t.text)
            },
            MarkdownKind::Paragraph => {
                crate::dynamic_text(line.text).font(type_::BODY).color(t.text)
            },
            MarkdownKind::Blank => el().h(6.0),
        };
        col_el = col_el.child(el.key(format!("markdown-line-{idx}")));
    }
    col_el.scroll(rune::ScrollSpec { stick_bottom: false })
}

pub fn diff_view(state: &State, t: &Theme, lang: Lang) -> El {
    let diff = &state.editor.diff;
    let header = row()
        .key("diff-header")
        .w_full()
        .center_y()
        .gap(6.0)
        .child(
            crate::dynamic_text(if diff.relative_path.is_empty() {
                label(lang, "diffLayoutLabel")
            } else {
                diff.relative_path.clone()
            })
            .key("diff-path")
            .font(type_::BODY)
            .color(t.text)
            .truncate(),
        )
        .child(el().grow(1.0))
        .child(icon_button(
            "diff-refresh",
            &ICON_REFRESH,
            label(lang, "refresh"),
            false,
            t,
            |state, _tx| refresh_diff(state),
        ))
        .child(text_button(
            "diff-layout-toggle".to_string(),
            if diff.side_by_side {
                label(lang, "diffLayoutSideBySide")
            } else {
                label(lang, "diffLayoutInline")
            },
            true,
            t,
            |state, _tx| state.editor.diff.side_by_side = !state.editor.diff.side_by_side,
        ));
    let content = if diff.loading {
        raw_text(label(lang, "loading"))
            .key("diff-loading")
            .font(type_::LABEL)
            .color(t.text_secondary)
    } else if let Some(error) = &diff.error {
        crate::dynamic_text(error.clone()).key("diff-error").font(type_::LABEL).color(t.danger)
    } else if let Some(preview) = &diff.preview {
        let base = preview.base_content.clone();
        let current = preview.current_content.clone();
        col()
            .key("diff-content")
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .gap(6.0)
            .child(
                crate::dynamic_text(format!("{} · {}", preview.change_kind, preview.status))
                    .key("diff-status")
                    .font(type_::LABEL)
                    .color(t.text_secondary),
            )
            .child(if diff.side_by_side {
                let mut left = col().key("diff-base").w_full().gap(1.0).min_w(0.0).child(
                    raw_text(label(lang, "diffLayoutSideBySide"))
                        .key("diff-base-title")
                        .font(type_::LABEL)
                        .color(t.text_muted),
                );
                for (idx, line) in base.lines().enumerate() {
                    left = left.child(
                        crate::dynamic_text(format!("{:>4}  {}", idx + 1, line))
                            .key(format!("diff-base-line-{idx}"))
                            .font(type_::BODY.mono())
                            .color(t.text),
                    );
                }
                let mut right = col().key("diff-current").w_full().gap(1.0).min_w(0.0).child(
                    raw_text(label(lang, "diffLayoutSideBySide"))
                        .key("diff-current-title")
                        .font(type_::LABEL)
                        .color(t.text_muted),
                );
                for (idx, line) in current.lines().enumerate() {
                    right = right.child(
                        crate::dynamic_text(format!("{:>4}  {}", idx + 1, line))
                            .key(format!("diff-current-line-{idx}"))
                            .font(type_::BODY.mono())
                            .color(t.text),
                    );
                }
                row()
                    .key("diff-side-by-side")
                    .w_full()
                    .grow(1.0)
                    .min_h(0.0)
                    .gap(10.0)
                    .child(left.scroll(rune::ScrollSpec { stick_bottom: false }))
                    .child(right.scroll(rune::ScrollSpec { stick_bottom: false }))
            } else {
                let mut lines_col = col().key("diff-inline").w_full().gap(1.0);
                for (idx, line) in diff_lines(&base, &current).into_iter().enumerate() {
                    let (prefix, color) = match line.tag {
                        DiffTag::Same => ("  ", t.text_secondary),
                        DiffTag::Removed => ("- ", t.danger),
                        DiffTag::Added => ("+ ", t.success),
                    };
                    lines_col = lines_col.child(
                        crate::dynamic_text(format!("{prefix}{}", line.text))
                            .key(format!("diff-line-{idx}"))
                            .font(type_::BODY.mono())
                            .color(color),
                    );
                }
                lines_col.scroll(rune::ScrollSpec { stick_bottom: false })
            })
    } else {
        raw_text(label(lang, "fileSelectFileHint"))
            .key("diff-empty")
            .font(type_::LABEL)
            .color(t.text_secondary)
    };
    col()
        .key("diff-view")
        .w_full()
        .h_full()
        .min_h(0.0)
        .padding(16.0)
        .gap(8.0)
        .child(header)
        .child(content)
}

pub(crate) fn apply_file_update(
    state: &mut State,
    workspace_path: &str,
    relative_path: &str,
    result: Result<crate::workspace::FileDocument, String>,
    outline: Result<Vec<crate::workspace::OutlineItem>, String>,
) {
    let still_selected = state.workspace.selected_file.as_ref().is_some_and(|sel| {
        sel.workspace_path == workspace_path && sel.relative_path == relative_path
    });
    if !still_selected {
        return;
    }
    match result {
        Ok(doc) => {
            let items = match outline {
                Ok(items) => items,
                Err(error) => {
                    state.workspace.outline_error = Some(error);
                    Vec::new()
                },
            };
            state.editor.open_document(workspace_path, relative_path, doc.clone(), items.clone());
            state.workspace.outline = items;
            state.workspace.file_doc = Some(doc);
            state.workspace.file_error = None;
        },
        Err(error) => {
            state.workspace.file_doc = None;
            state.workspace.file_error = Some(error);
        },
    }
}

pub(crate) fn dismiss_save_error(state: &mut State, error: String) {
    state.workspace.banner_error = Some(error.clone());
    state.shell.push_toast(error, ToastKind::Error);
}
