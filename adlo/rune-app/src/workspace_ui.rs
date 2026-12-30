//! Workspace / Files / Changes / file preview UI for the Rune shell (Slice 2).
#![cfg_attr(target_arch = "wasm32", allow(dead_code))]

use rune::tok::type_;
use rune::{Color, El, Tx, col, el, icon, row, text_input};

use crate::State;
use crate::components::{
    ICON_CHEVRON_DOWN, ICON_CHEVRON_UP, ICON_CLOSE, ICON_FILE, ICON_FOLDER, ICON_FOLDER_PLUS,
    ICON_REFRESH, ICON_SEARCH, icon_button, panel_card,
};
use crate::i18n::{Lang, t_lang};
use crate::shell::{CenterTabKind, ToastKind};
use crate::theme::Theme;
use crate::transport::{SearchPageResult, WorkspaceOp};
use crate::workspace::{SearchMode, SelectedFile, TreeNode, WorkspaceDialog, dir_key};

fn raw_text(value: impl Into<String>) -> El {
    rune::text(crate::i18n::tr_live(&value.into()))
}

fn label(lang: Lang, key: &str) -> String {
    t_lang(lang, key)
}

fn request_dir(state: &mut State, workspace_path: &str, relative_path: &str) {
    let key = dir_key(workspace_path, relative_path);
    if state.workspace.dir_loading.contains(&key) {
        return;
    }
    state.workspace.dir_loading.insert(key);
    crate::request_workspace_op(
        state,
        WorkspaceOp::LoadDir {
            workspace_path: workspace_path.to_string(),
            relative_path: relative_path.to_string(),
        },
    );
}

pub(crate) fn activate_node(
    state: &mut State,
    workspace_path: String,
    relative_path: String,
    is_dir: bool,
) {
    state.workspace.selected_workspace = Some(workspace_path.clone());
    if is_dir {
        let expanded = state.workspace.toggle_dir_expanded(&workspace_path, &relative_path);
        if expanded && !state.workspace.has_children(&workspace_path, &relative_path) {
            request_dir(state, &workspace_path, &relative_path);
        }
    } else {
        open_file(state, workspace_path, relative_path);
    }
}

pub(crate) fn open_file(state: &mut State, workspace_path: String, relative_path: String) {
    state.workspace.selected_workspace = Some(workspace_path.clone());
    state.workspace.selected_file = Some(SelectedFile {
        workspace_path: workspace_path.clone(),
        relative_path: relative_path.clone(),
    });
    state.workspace.file_error = None;
    state.workspace.outline_error = None;
    state.shell.open_center(CenterTabKind::File);
    state.shell.open_tool(crate::shell::ToolId::Files);
    if crate::editor::is_media_path(&relative_path) {
        state.editor.open_media_tab(&workspace_path, &relative_path);
        state.editor.begin_media(&workspace_path, &relative_path);
        crate::request_workspace_op(
            state,
            WorkspaceOp::LoadMedia { workspace_path, relative_path },
        );
        return;
    }
    if state.editor.activate_existing(&workspace_path, &relative_path) {
        return;
    }
    state.workspace.file_doc = None;
    state.workspace.outline.clear();
    crate::request_workspace_op(state, WorkspaceOp::OpenFile { workspace_path, relative_path });
}

pub(crate) fn submit_search(state: &mut State) {
    let query = state.workspace.search_input.text.trim().to_string();
    state.workspace.search_query = query.clone();
    state.workspace.search_hits.clear();
    state.workspace.search_file_hits.clear();
    state.workspace.search_has_more = false;
    state.workspace.search_offset = 0;
    state.workspace.search_error = None;
    if query.is_empty() {
        state.workspace.search_loading = false;
        return;
    }
    let Some(workspace_path) = state.workspace.workspace_root_for_selected() else {
        state.workspace.search_error = Some(label(state.lang, "searchNoWorkspace"));
        return;
    };
    state.workspace.search_loading = true;
    crate::request_workspace_op(
        state,
        WorkspaceOp::Search {
            mode: state.workspace.search_mode,
            query,
            offset: 0,
            limit: 100,
            workspace_path: Some(workspace_path),
            match_case: state.workspace.search_match_case,
        },
    );
}

pub(crate) fn load_more_search(state: &mut State) {
    if state.workspace.search_loading || !state.workspace.search_has_more {
        return;
    }
    let query = state.workspace.search_query.clone();
    if query.is_empty() {
        return;
    }
    let offset = match state.workspace.search_mode {
        SearchMode::Content => state.workspace.search_hits.len(),
        SearchMode::FileName => state.workspace.search_file_hits.len(),
    };
    let Some(workspace_path) = state.workspace.workspace_root_for_selected() else {
        return;
    };
    state.workspace.search_loading = true;
    crate::request_workspace_op(
        state,
        WorkspaceOp::Search {
            mode: state.workspace.search_mode,
            query,
            offset,
            limit: 100,
            workspace_path: Some(workspace_path),
            match_case: state.workspace.search_match_case,
        },
    );
}

pub(crate) fn confirm_dialog(state: &mut State) {
    let dialog = state.workspace.dialog.clone();
    if !dialog.is_open() {
        return;
    }
    let input = state.workspace.dialog_input.text.trim().to_string();
    if dialog.needs_input() && input.is_empty() {
        let message = label(state.lang, "fileNameEmpty");
        state.workspace.banner_error = Some(message.clone());
        state.shell.push_toast(message, ToastKind::Warning);
        return;
    }
    let op = match &dialog {
        WorkspaceDialog::AddWorkspace => WorkspaceOp::Add { workspace_path: input },
        WorkspaceDialog::OpenWorkspace => {
            WorkspaceOp::Open { workspace_path: input, create: false }
        },
        WorkspaceDialog::CreateWorkspace => {
            WorkspaceOp::Open { workspace_path: input, create: true }
        },
        WorkspaceDialog::CreateFile { workspace_path } => {
            WorkspaceOp::CreateFile { workspace_path: workspace_path.clone(), relative_path: input }
        },
        WorkspaceDialog::CreateFolder { workspace_path } => WorkspaceOp::CreateFolder {
            workspace_path: workspace_path.clone(),
            relative_path: input,
        },
        WorkspaceDialog::Rename { workspace_path, relative_path } => WorkspaceOp::Rename {
            workspace_path: workspace_path.clone(),
            relative_path: relative_path.clone(),
            new_name: input,
        },
        WorkspaceDialog::Delete { workspace_path, relative_path } => WorkspaceOp::Delete {
            workspace_path: workspace_path.clone(),
            relative_path: relative_path.clone(),
        },
        WorkspaceDialog::RemoveWorkspace { workspace_id, .. } => {
            WorkspaceOp::Remove { workspace_id: workspace_id.clone() }
        },
        WorkspaceDialog::None => return,
    };
    state.workspace.close_dialog();
    state.workspace.banner_error = None;
    crate::request_workspace_op(state, op);
}

fn reorder_workspace(state: &mut State, workspace_id: &str, direction: i32) {
    let visible_ids: Vec<String> =
        state.workspace.visible_workspaces().iter().map(|w| w.id.clone()).collect();
    let Some(pos) = visible_ids.iter().position(|id| id == workspace_id) else {
        return;
    };
    let target = (pos as i32 + direction).clamp(0, visible_ids.len().saturating_sub(1) as i32);
    let target = target as usize;
    if target == pos {
        return;
    }
    let mut ordered = visible_ids;
    let moved = ordered.remove(pos);
    ordered.insert(target, moved);
    crate::request_workspace_op(state, WorkspaceOp::Reorder { ordered_ids: ordered });
}

fn selected_root(state: &State) -> Option<String> {
    state.workspace.workspace_root_for_selected()
}

fn open_dialog(state: &mut State, dialog: WorkspaceDialog, initial: &str) {
    state.workspace.banner_error = None;
    state.workspace.start_dialog(dialog, initial);
}

fn toolbar_button(
    key: &'static str,
    glyph: &'static rune::Icon,
    label_text: String,
    t: &Theme,
    on_press: fn(&mut State, &mut Tx),
) -> El {
    icon_button(key, glyph, label_text, false, t, on_press)
}

pub fn files_view(state: &State, t: &Theme, lang: Lang) -> El {
    let ws = &state.workspace;
    let current_label = ws
        .current
        .as_ref()
        .map(|current| current.name.clone())
        .or_else(|| ws.selected_workspace.clone())
        .unwrap_or_else(|| label(lang, "workspaces"));
    let mut toolbar = row().key("files-toolbar").w_full().center_y().gap(4.0).child(
        crate::dynamic_text(current_label)
            .key("workspace-name")
            .font(type_::LABEL)
            .color(t.text)
            .truncate(),
    );
    toolbar = toolbar
        .child(el().grow(1.0))
        .child(toolbar_button(
            "workspace-refresh",
            &ICON_REFRESH,
            label(lang, "refresh"),
            t,
            |state, _tx| crate::request_workspace_op(state, WorkspaceOp::Refresh),
        ))
        .child(toolbar_button(
            "workspace-add",
            &ICON_FOLDER_PLUS,
            label(lang, "addWorkspace"),
            t,
            |state, _tx| open_dialog(state, WorkspaceDialog::AddWorkspace, ""),
        ))
        .child(toolbar_button(
            "workspace-create",
            &ICON_FOLDER,
            label(lang, "workspaceNewTitle"),
            t,
            |state, _tx| open_dialog(state, WorkspaceDialog::CreateWorkspace, ""),
        ))
        .child(toolbar_button(
            "file-new",
            &ICON_FILE,
            label(lang, "fileNewFile"),
            t,
            |state, _tx| {
                if let Some(root) = selected_root(state) {
                    open_dialog(state, WorkspaceDialog::CreateFile { workspace_path: root }, "");
                } else {
                    state.workspace.banner_error = Some(label(state.lang, "workspaceRecentEmpty"));
                }
            },
        ))
        .child(toolbar_button(
            "folder-new",
            &ICON_FOLDER,
            label(lang, "fileNewFolder"),
            t,
            |state, _tx| {
                if let Some(root) = selected_root(state) {
                    open_dialog(state, WorkspaceDialog::CreateFolder { workspace_path: root }, "");
                } else {
                    state.workspace.banner_error = Some(label(state.lang, "workspaceRecentEmpty"));
                }
            },
        ));

    let mut root = col()
        .key("workspace-files-view")
        .w_full()
        .h_full()
        .min_h(0.0)
        .gap(8.0)
        .child(toolbar)
        .child(search_bar(state, t, lang));
    if let Some(error) = &ws.banner_error {
        root = root.child(
            crate::dynamic_text(error.clone())
                .key("workspace-banner-error")
                .font(type_::LABEL)
                .color(t.danger),
        );
    }
    root = root.child(
        if !ws.search_query.is_empty() || ws.search_loading || ws.search_error.is_some() {
            search_results(state, t, lang)
        } else {
            tree_view(state, t, lang)
        },
    );
    if let Some(selected) = &ws.selected_file {
        root = root.child(selected_file_bar(state, selected, t, lang));
    }
    root
}

fn search_bar(state: &State, t: &Theme, lang: Lang) -> El {
    let input = text_input(&state.workspace.search_input, type_::BODY)
        .key("workspace-search-input")
        .label(label(lang, "search"))
        .placeholder(label(lang, "searchPlaceholder"), t.text_secondary)
        .color(t.text)
        .grow(1.0)
        .h(34.0)
        .padding(8.0)
        .radius(8.0)
        .fill(t.bg_input)
        .on_edit(|state: &mut State| &mut state.workspace.search_input)
        .on_submit(|state: &mut State, _| submit_search(state));
    let mut search_row = row()
        .key("workspace-search-bar")
        .w_full()
        .center_y()
        .gap(4.0)
        .child(input)
        .child(icon_button(
            "workspace-search-submit",
            &ICON_SEARCH,
            label(lang, "searchPanelSearch"),
            false,
            t,
            |state, _tx| submit_search(state),
        ))
        .child(icon_button(
            "workspace-search-clear",
            &ICON_CLOSE,
            label(lang, "cancel"),
            false,
            t,
            |state: &mut State, _tx: &mut Tx| {
                state.workspace.search_input = rune::TextEdit::new("");
                state.workspace.search_query.clear();
                state.workspace.search_hits.clear();
                state.workspace.search_file_hits.clear();
                state.workspace.search_error = None;
                state.workspace.search_loading = false;
            },
        ));
    for mode in [SearchMode::Content, SearchMode::FileName] {
        let active = state.workspace.search_mode == mode;
        search_row = search_row.child(
            raw_text(label(lang, mode.label_key()))
                .key(format!("search-mode-{}", mode.id()))
                .role("tab")
                .label(label(lang, mode.label_key()))
                .checked(active)
                .focusable(true)
                .h(28.0)
                .px(6.0)
                .center_y()
                .radius(6.0)
                .fill(if active { t.bg_active } else { Color::TRANSPARENT })
                .hover(t.bg_hover)
                .press(t.bg_active)
                .on_press(move |state: &mut State| {
                    state.workspace.search_mode = mode;
                    if !state.workspace.search_query.is_empty() {
                        submit_search(state);
                    }
                })
                .font(type_::LABEL)
                .color(if active { t.text } else { t.text_secondary }),
        );
    }
    if state.workspace.search_mode == SearchMode::FileName {
        search_row = search_row.child(
            raw_text(label(lang, "searchPanelMatchCase"))
                .key("search-match-case")
                .role("checkbox")
                .label(label(lang, "searchPanelMatchCase"))
                .checked(state.workspace.search_match_case)
                .focusable(true)
                .h(28.0)
                .px(6.0)
                .center_y()
                .radius(6.0)
                .fill(if state.workspace.search_match_case {
                    t.bg_active
                } else {
                    Color::TRANSPARENT
                })
                .hover(t.bg_hover)
                .press(t.bg_active)
                .on_press(|state: &mut State| {
                    state.workspace.search_match_case = !state.workspace.search_match_case;
                    if !state.workspace.search_query.is_empty() {
                        submit_search(state);
                    }
                })
                .font(type_::LABEL)
                .color(if state.workspace.search_match_case { t.text } else { t.text_secondary }),
        );
    }
    search_row
}

fn search_results(state: &State, t: &Theme, lang: Lang) -> El {
    let ws = &state.workspace;
    let mut col_el = col().key("workspace-search-results").w_full().gap(4.0);
    if ws.search_loading {
        col_el = col_el.child(
            raw_text(label(lang, "searchSearching"))
                .key("workspace-search-loading")
                .font(type_::LABEL)
                .color(t.text_secondary),
        );
    }
    if let Some(error) = &ws.search_error {
        col_el = col_el.child(
            crate::dynamic_text(error.clone())
                .key("workspace-search-error")
                .font(type_::LABEL)
                .color(t.danger),
        );
    }
    let workspace_path = ws.workspace_root_for_selected().unwrap_or_default();
    match ws.search_mode {
        SearchMode::Content => {
            if ws.search_hits.is_empty() && !ws.search_loading && ws.search_error.is_none() {
                col_el = col_el.child(
                    raw_text(label(lang, "searchNoResults"))
                        .key("workspace-search-empty")
                        .font(type_::LABEL)
                        .color(t.text_secondary),
                );
            }
            for (idx, hit) in ws.search_hits.iter().enumerate() {
                let ws_path = workspace_path.clone();
                let rel = hit.path.clone();
                let detail = format!("{}:{} — {}", hit.path, hit.line, hit.preview);
                col_el = col_el.child(
                    crate::dynamic_text(detail)
                        .key(format!("search-hit-{idx}"))
                        .font(type_::LABEL)
                        .color(t.text)
                        .w_full()
                        .padding(6.0)
                        .radius(6.0)
                        .hover(t.bg_hover)
                        .on_press(move |state: &mut State| {
                            open_file(state, ws_path.clone(), rel.clone())
                        }),
                );
            }
        },
        SearchMode::FileName => {
            if ws.search_file_hits.is_empty() && !ws.search_loading && ws.search_error.is_none() {
                col_el = col_el.child(
                    raw_text(label(lang, "searchNoResults"))
                        .key("workspace-search-empty")
                        .font(type_::LABEL)
                        .color(t.text_secondary),
                );
            }
            for (idx, hit) in ws.search_file_hits.iter().enumerate() {
                let ws_path = workspace_path.clone();
                let rel = hit.path.clone();
                col_el = col_el.child(
                    crate::dynamic_text(hit.path.clone())
                        .key(format!("file-search-hit-{idx}"))
                        .font(type_::LABEL)
                        .color(t.text)
                        .w_full()
                        .padding(6.0)
                        .radius(6.0)
                        .hover(t.bg_hover)
                        .on_press(move |state: &mut State| {
                            open_file(state, ws_path.clone(), rel.clone())
                        }),
                );
            }
        },
    }
    if ws.search_has_more {
        col_el = col_el.child(
            raw_text(label(lang, "showMoreSessions"))
                .key("workspace-search-more")
                .role("button")
                .focusable(true)
                .font(type_::LABEL)
                .color(t.accent)
                .padding(6.0)
                .on_press(|state: &mut State| load_more_search(state)),
        );
    }
    col_el.scroll(rune::ScrollSpec { stick_bottom: false })
}

fn tree_view(state: &State, t: &Theme, lang: Lang) -> El {
    let ws = &state.workspace;
    let visible = ws.visible_workspaces();
    let mut list = col().key("workspace-tree").w_full().gap(6.0);
    if visible.is_empty() {
        list = list.child(
            raw_text(format!(
                "{} {}",
                label(lang, "workspaceEmptyAddWorkspacePrefix"),
                label(lang, "workspaceEmptyAddWorkspaceSuffix")
            ))
            .key("workspace-empty")
            .font(type_::LABEL)
            .color(t.text_secondary)
            .wrap(),
        );
        return list;
    }
    for workspace in visible {
        let ws_path = workspace.path.clone();
        let expanded = state.workspace.dir_expanded(&ws_path, "");
        let is_selected = state.workspace.selected_workspace.as_deref() == Some(ws_path.as_str());
        let remove_id = workspace.id.clone();
        let remove_name = workspace.name.clone();
        let header_key = format!("workspace-root-{}", workspace.id);
        let remove_key = format!("workspace-remove-{}", workspace.id);
        let up_key = format!("workspace-move-up-{}", workspace.id);
        let down_key = format!("workspace-move-down-{}", workspace.id);
        let up_id = workspace.id.clone();
        let down_id = workspace.id.clone();
        let toggle_path = ws_path.clone();
        let root_row = row()
            .key(header_key)
            .role("button")
            .label(workspace.name.clone())
            .focusable(true)
            .w_full()
            .h(28.0)
            .px(6.0)
            .center_y()
            .gap(6.0)
            .radius(6.0)
            .fill(if is_selected { t.bg_active } else { Color::TRANSPARENT })
            .hover(t.bg_hover)
            .press(t.bg_active)
            .on_press(move |state: &mut State| {
                state.workspace.selected_workspace = Some(toggle_path.clone());
                let now = state.workspace.toggle_dir_expanded(&toggle_path, "");
                if now && !state.workspace.root_children(&toggle_path).is_some() {
                    request_dir(state, &toggle_path, "");
                }
            })
            .child(icon(&ICON_FOLDER, 14.0).color(if expanded {
                t.accent
            } else {
                t.text_secondary
            }))
            .child(
                crate::dynamic_text(workspace.name.clone())
                    .font(type_::LABEL)
                    .color(t.text)
                    .truncate(),
            )
            .child(el().grow(1.0))
            .child(icon_button(
                up_key,
                &ICON_CHEVRON_UP,
                label(lang, "moveUp"),
                false,
                t,
                move |state, _tx| reorder_workspace(state, &up_id, -1),
            ))
            .child(icon_button(
                down_key,
                &ICON_CHEVRON_DOWN,
                label(lang, "moveDown"),
                false,
                t,
                move |state, _tx| reorder_workspace(state, &down_id, 1),
            ))
            .child(icon_button(
                remove_key,
                &ICON_CLOSE,
                label(lang, "workspaceRemoveEntry"),
                false,
                t,
                move |state, _tx| {
                    open_dialog(
                        state,
                        WorkspaceDialog::RemoveWorkspace {
                            workspace_id: remove_id.clone(),
                            name: remove_name.clone(),
                        },
                        "",
                    )
                },
            ));
        list = list.child(root_row);
        if let Some(error) = state.workspace.dir_errors.get(&dir_key(&ws_path, "")) {
            list = list.child(
                crate::dynamic_text(error.clone())
                    .key(format!("workspace-error-{}", workspace.id))
                    .font(type_::LABEL)
                    .color(t.danger),
            );
        } else if expanded {
            if let Some(children) = state.workspace.root_children(&ws_path) {
                list = list.child(tree_nodes(state, &ws_path, children, 1, t, lang));
            } else if state.workspace.dir_loading.contains(&dir_key(&ws_path, "")) {
                list = list.child(
                    raw_text(label(lang, "loading"))
                        .key(format!("workspace-loading-{}", workspace.id))
                        .font(type_::LABEL)
                        .color(t.text_secondary),
                );
            } else {
                list = list.child(tree_nodes(state, &ws_path, &[], 1, t, lang));
            }
        }
    }
    list.scroll(rune::ScrollSpec { stick_bottom: false })
}

fn tree_nodes(
    state: &State,
    workspace_path: &str,
    nodes: &[TreeNode],
    depth: usize,
    t: &Theme,
    lang: Lang,
) -> El {
    let mut col_el = col().gap(2.0).w_full();
    for node in nodes {
        let is_dir = node.kind == "dir";
        let ws_path = workspace_path.to_string();
        let node_path = node.path.clone();
        let key = format!("file-node-{}-{}", workspace_path, node.path);
        let selected = state.workspace.selected_file.as_ref().is_some_and(|sel| {
            sel.workspace_path == workspace_path && sel.relative_path == node.path
        });
        let expanded = is_dir && state.workspace.dir_expanded(workspace_path, &node.path);
        let on_ws = ws_path.clone();
        let on_path = node_path.clone();
        let node_row = row()
            .key(key)
            .role("button")
            .label(node.name.clone())
            .focusable(true)
            .w_full()
            .h(24.0)
            .pl(6.0 + depth as f32 * 12.0)
            .pr(4.0)
            .center_y()
            .gap(4.0)
            .radius(4.0)
            .fill(if selected { t.bg_active } else { Color::TRANSPARENT })
            .hover(t.bg_hover)
            .press(t.bg_active)
            .on_press(move |state: &mut State| {
                activate_node(state, on_ws.clone(), on_path.clone(), is_dir)
            })
            .child(icon(if is_dir { &ICON_FOLDER } else { &ICON_FILE }, 13.0).color(if selected {
                t.accent
            } else {
                t.text_secondary
            }))
            .child(
                crate::dynamic_text(node.name.clone()).font(type_::LABEL).color(t.text).truncate(),
            );
        col_el = col_el.child(node_row);
        if expanded {
            let key = dir_key(workspace_path, &node.path);
            if let Some(error) = state.workspace.dir_errors.get(&key) {
                col_el = col_el.child(
                    crate::dynamic_text(error.clone())
                        .key(format!("file-node-error-{}", node.path))
                        .pl(18.0 + depth as f32 * 12.0)
                        .font(type_::LABEL)
                        .color(t.danger),
                );
            } else if let Some(children) = state.workspace.children_for(workspace_path, &node.path)
            {
                col_el =
                    col_el.child(tree_nodes(state, workspace_path, children, depth + 1, t, lang));
            } else if state.workspace.dir_loading.contains(&key) {
                col_el = col_el.child(
                    raw_text(label(lang, "loading"))
                        .key(format!("file-node-loading-{}", node.path))
                        .pl(18.0 + depth as f32 * 12.0)
                        .font(type_::LABEL)
                        .color(t.text_secondary),
                );
            }
        }
    }
    col_el
}

fn selected_file_bar(state: &State, selected: &SelectedFile, t: &Theme, lang: Lang) -> El {
    let _ = state;
    let ws_path = selected.workspace_path.clone();
    let rel = selected.relative_path.clone();
    let rename_ws = ws_path.clone();
    let rename_rel = rel.clone();
    let delete_ws = ws_path.clone();
    let delete_rel = rel.clone();
    panel_card(t)
        .key("file-selected")
        .w_full()
        .padding(8.0)
        .gap(4.0)
        .child(
            crate::dynamic_text(rel.clone())
                .key("file-selected-path")
                .font(type_::LABEL)
                .color(t.text)
                .truncate(),
        )
        .child(
            row()
                .key("file-selected-actions")
                .gap(8.0)
                .center_y()
                .child(
                    raw_text(label(lang, "fileContextRename"))
                        .key("file-rename")
                        .role("button")
                        .focusable(true)
                        .font(type_::LABEL)
                        .color(t.accent)
                        .on_press(move |state: &mut State| {
                            open_dialog(
                                state,
                                WorkspaceDialog::Rename {
                                    workspace_path: rename_ws.clone(),
                                    relative_path: rename_rel.clone(),
                                },
                                "",
                            )
                        }),
                )
                .child(
                    raw_text(label(lang, "fileContextDelete"))
                        .key("file-delete")
                        .role("button")
                        .focusable(true)
                        .font(type_::LABEL)
                        .color(t.danger)
                        .on_press(move |state: &mut State| {
                            open_dialog(
                                state,
                                WorkspaceDialog::Delete {
                                    workspace_path: delete_ws.clone(),
                                    relative_path: delete_rel.clone(),
                                },
                                "",
                            )
                        }),
                ),
        )
}

pub fn changes_view(state: &State, t: &Theme, lang: Lang) -> El {
    if state.git_vis.open {
        return crate::git_vis_ui::git_vis_view(state, t, lang);
    }
    let ws = &state.workspace;
    let total = ws.total_changes();
    let mut root = col().key("workspace-changes-view").w_full().h_full().min_h(0.0).gap(8.0).child(
        row()
            .key("changes-toolbar")
            .w_full()
            .center_y()
            .gap(6.0)
            .child(
                // i18n-allow: count-only template
                raw_text(format!("{} ({})", label(lang, "toolChanges"), total))
                    .key("changes-total")
                    .font(type_::LABEL)
                    .color(t.text)
                    .truncate(),
            )
            .child(el().grow(1.0))
            .child(
                raw_text("Git 可视化")
                    .key("changes-git-vis-toggle")
                    .role("button")
                    .focusable(true)
                    .font(type_::LABEL)
                    .color(t.accent)
                    .on_press(|state: &mut State| {
                        state.git_vis.open = true;
                        let root = crate::git_vis_ui::current_root(state);
                        crate::request_git_vis(state, root);
                    }),
            )
            .child(toolbar_button(
                "changes-refresh",
                &ICON_REFRESH,
                label(lang, "refresh"),
                t,
                |state, _tx| crate::request_workspace_op(state, WorkspaceOp::Refresh),
            )),
    );
    if let Some(error) = &ws.banner_error {
        root = root.child(
            crate::dynamic_text(error.clone())
                .key("changes-banner-error")
                .font(type_::LABEL)
                .color(t.danger),
        );
    }
    let visible = ws.visible_workspaces();
    if visible.is_empty() {
        root = root.child(
            raw_text(label(lang, "workspaceRecentEmpty"))
                .key("changes-empty")
                .font(type_::LABEL)
                .color(t.text_secondary),
        );
    }
    let mut list = col().key("workspace-changes").w_full().gap(8.0);
    for workspace in visible {
        let ws_path = workspace.path.clone();
        let git = ws.git.get(&workspace.path).cloned().unwrap_or_default();
        let git_error = ws.git_errors.get(&workspace.path).cloned();
        let mut block =
            col().key(format!("changes-root-{}", workspace.id)).w_full().gap(3.0).child(
                crate::dynamic_text(workspace.name.clone())
                    .key(format!("changes-workspace-{}", workspace.id))
                    .font(type_::BODY)
                    .color(t.text)
                    .truncate(),
            );
        if let Some(error) = git_error {
            block = block.child(
                crate::dynamic_text(error)
                    .key(format!("changes-git-error-{}", workspace.id))
                    .font(type_::LABEL)
                    .color(t.danger),
            );
        } else if !git.is_repo {
            block = block.child(
                raw_text(label(lang, "fileSelectFileHint"))
                    .key(format!("changes-not-repo-{}", workspace.id))
                    .font(type_::LABEL)
                    .color(t.text_secondary),
            );
        } else {
            block = block.child(
                raw_text(format!(
                    "{} {}",
                    label(lang, "gitBranch"),
                    git.branch.as_deref().unwrap_or("—")
                ))
                .key(format!("changes-branch-{}", workspace.id))
                .font(type_::LABEL)
                .color(t.text_secondary),
            );
            let groups: [(&str, &str, &[String]); 4] = [
                ("staged", "已暂存", &git.staged),
                ("unstaged", "未暂存", &git.unstaged),
                ("untracked", "未跟踪", &git.untracked),
                ("conflicts", "冲突", &git.conflicts),
            ];
            for (code, group_label, entries) in groups {
                if entries.is_empty() {
                    continue;
                }
                block = block.child(
                    // i18n-allow: static change-group label with count
                    raw_text(format!("{} ({})", crate::i18n::tr(group_label), entries.len()))
                        .key(format!("changes-group-{}-{code}", workspace.id))
                        .font(type_::LABEL)
                        .color(t.text_muted),
                );
                for (idx, path) in entries.iter().enumerate() {
                    let on_ws = ws_path.clone();
                    let on_path = path.clone();
                    block = block.child(
                        crate::dynamic_text(path.clone())
                            .key(format!("change-node-{}-{code}-{idx}", workspace.id))
                            .role("button")
                            .focusable(true)
                            .font(type_::LABEL)
                            .color(t.text)
                            .w_full()
                            .padding(4.0)
                            .radius(4.0)
                            .hover(t.bg_hover)
                            .on_press(move |state: &mut State| {
                                crate::editor_ui::open_diff(state, on_ws.clone(), on_path.clone())
                            }),
                    );
                }
            }
            if git.total_changes() == 0 {
                block = block.child(
                    raw_text(label(lang, "changesEmpty"))
                        .key(format!("changes-clean-{}", workspace.id))
                        .font(type_::LABEL)
                        .color(t.text_secondary),
                );
            }
        }
        list = list.child(panel_card(t).w_full().padding(8.0).child(block));
    }
    root = root
        .child(list.scroll(rune::ScrollSpec { stick_bottom: false }))
        .child(crate::patch_ui::patch_review_view(state, t, lang));
    root
}

pub fn dialog_overlay(state: &State, t: &Theme, lang: Lang) -> El {
    let dialog = &state.workspace.dialog;
    if !dialog.is_open() {
        return el().key("workspace-dialog-empty");
    }
    let mut card = col()
        .key("workspace-dialog")
        .role("dialog")
        .label(label(lang, dialog.title_key()))
        .modal(true, |state: &mut State| state.workspace.close_dialog())
        .w(420.0)
        .padding(18.0)
        .gap(10.0)
        .radius(10.0)
        .fill(t.surface_raised)
        .border(1.0, t.border)
        .child(
            raw_text(label(lang, dialog.title_key()))
                .key("workspace-dialog-title")
                .font(type_::BODY)
                .color(t.text),
        );
    if dialog.needs_input() {
        let placeholder = match dialog {
            WorkspaceDialog::CreateFile { .. } | WorkspaceDialog::CreateFolder { .. } => {
                label(lang, "fileNewNamePlaceholder")
            },
            WorkspaceDialog::Rename { .. } => label(lang, "fileNewNamePlaceholder"),
            _ => label(lang, "workspaceOpenInputPlaceholder"),
        };
        let input = text_input(&state.workspace.dialog_input, type_::BODY)
            .key("workspace-dialog-input")
            .label(label(lang, dialog.title_key()))
            .placeholder(placeholder, t.text_secondary)
            .color(t.text)
            .w_full()
            .h(38.0)
            .padding(8.0)
            .radius(8.0)
            .fill(t.bg_input)
            .on_edit(|state: &mut State| &mut state.workspace.dialog_input)
            .on_submit(|state: &mut State, _| confirm_dialog(state));
        card = card.child(input);
        if matches!(
            dialog,
            WorkspaceDialog::AddWorkspace
                | WorkspaceDialog::OpenWorkspace
                | WorkspaceDialog::CreateWorkspace
        ) {
            card = card.child(
                raw_text("选择文件夹…")
                    .key("workspace-dialog-browse")
                    .role("button")
                    .focusable(true)
                    .font(type_::LABEL)
                    .color(t.accent)
                    .on_press(|_state: &mut State, tx: &mut rune::Tx| {
                        tx.open_folder(
                            rune::FileDialogOptions::default(),
                            |state: &mut State, result, _tx| {
                                if let Ok(Some(path)) = result {
                                    state.workspace.dialog_input =
                                        rune::TextEdit::new(path.to_string_lossy().into_owned());
                                }
                            },
                        );
                    }),
            );
        }
    } else {
        let message = match dialog {
            WorkspaceDialog::Delete { .. } => label(lang, "fileDeleteMessage"),
            WorkspaceDialog::RemoveWorkspace { name, .. } => {
                format!("{} — {}", label(lang, "workspaceRemoveConfirmTitle"), name)
            },
            _ => String::new(),
        };
        card = card.child(
            crate::dynamic_text(message)
                .key("workspace-dialog-message")
                .font(type_::LABEL)
                .color(t.text_secondary)
                .wrap(),
        );
    }
    card = card.child(
        row()
            .key("workspace-dialog-actions")
            .w_full()
            .justify_end()
            .gap(8.0)
            .child(
                raw_text(label(lang, "cancel"))
                    .key("workspace-dialog-cancel")
                    .role("button")
                    .focusable(true)
                    .font(type_::LABEL)
                    .color(t.text_secondary)
                    .on_press(|state: &mut State| state.workspace.close_dialog()),
            )
            .child(
                raw_text(label(lang, dialog.confirm_key()))
                    .key("workspace-dialog-confirm")
                    .role("button")
                    .focusable(true)
                    .font(type_::LABEL)
                    .color(t.accent)
                    .on_press(|state: &mut State| confirm_dialog(state)),
            ),
    );
    el().key("workspace-dialog-backdrop")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .fill(t.bg_overlay)
        .center()
        .child(card)
}

pub(crate) fn apply_bundle(state: &mut State, bundle: crate::transport::WorkspaceBundle) {
    state.workspace.recent = bundle.recent;
    state.workspace.current = bundle.current;
    state.workspace.trees = bundle.trees;
    state.workspace.git = bundle.git;
    state.workspace.git_errors = bundle.git_errors;
    state.workspace.children.clear();
    state.workspace.dir_loading.clear();
    state.workspace.dir_errors.clear();
    for (workspace_path, error) in bundle.tree_errors {
        state.workspace.dir_errors.insert(dir_key(&workspace_path, ""), error);
    }
    state.workspace.ensure_selected();
    if let Some(current) = &state.workspace.current {
        let root = current.root_path.clone();
        state.workspace.expanded.insert(dir_key(&root, ""));
    }
    let expanded: Vec<String> = state.workspace.expanded.iter().cloned().collect();
    for key in expanded {
        if let Some((workspace_path, relative_path)) = key.split_once('\n') {
            if !relative_path.is_empty() && !state.workspace.children.contains_key(&key) {
                request_dir(state, workspace_path, relative_path);
            }
        }
    }
}

pub(crate) fn apply_update(
    state: &mut State,
    _op: &WorkspaceOp,
    result: Result<crate::transport::WorkspaceUpdate, String>,
) {
    let update = match result {
        Ok(update) => update,
        Err(error) => {
            state.workspace.loading = false;
            state.workspace.search_loading = false;
            state.workspace.banner_error = Some(error.clone());
            state.shell.push_toast(error, ToastKind::Error);
            return;
        },
    };
    match update {
        crate::transport::WorkspaceUpdate::Bundle(Ok(bundle)) => {
            state.workspace.loading = false;
            state.workspace.banner_error = None;
            apply_bundle(state, bundle);
            state.workspace.generation = state.workspace.generation.saturating_add(1);
        },
        crate::transport::WorkspaceUpdate::Bundle(Err(error)) => {
            state.workspace.loading = false;
            state.workspace.banner_error = Some(error);
        },
        crate::transport::WorkspaceUpdate::Dir { workspace_path, relative_path, result } => {
            let key = dir_key(&workspace_path, &relative_path);
            state.workspace.dir_loading.remove(&key);
            match result {
                Ok(children) => {
                    state.workspace.dir_errors.remove(&key);
                    state.workspace.children.insert(key, children);
                },
                Err(error) => {
                    state.workspace.dir_errors.insert(key, error);
                },
            }
            state.workspace.generation = state.workspace.generation.saturating_add(1);
        },
        crate::transport::WorkspaceUpdate::File {
            workspace_path,
            relative_path,
            result,
            outline,
        } => {
            crate::editor_ui::apply_file_update(
                state,
                &workspace_path,
                &relative_path,
                result,
                outline,
            );
            state.workspace.generation = state.workspace.generation.saturating_add(1);
        },
        crate::transport::WorkspaceUpdate::Saved { workspace_path, relative_path, result } => {
            match result {
                Ok(doc) => {
                    let tab_id = state
                        .editor
                        .tabs
                        .iter()
                        .find(|tab| {
                            tab.workspace_path == workspace_path
                                && tab.relative_path == relative_path
                        })
                        .map(|tab| tab.id);
                    if let Some(id) = tab_id {
                        state.editor.mark_saved(id, &doc);
                    }
                    state.workspace.file_doc = Some(doc);
                    state.workspace.file_error = None;
                    crate::request_workspace_op(state, WorkspaceOp::Refresh);
                },
                Err(error) => {
                    crate::editor_ui::dismiss_save_error(state, error);
                },
            }
            state.workspace.generation = state.workspace.generation.saturating_add(1);
        },
        crate::transport::WorkspaceUpdate::Diff { workspace_path, relative_path, result } => {
            state.editor.apply_diff(&workspace_path, &relative_path, result);
            state.workspace.generation = state.workspace.generation.saturating_add(1);
        },
        crate::transport::WorkspaceUpdate::Media { workspace_path, relative_path, result } => {
            state.editor.apply_media(&workspace_path, &relative_path, result);
            state.workspace.generation = state.workspace.generation.saturating_add(1);
        },
        crate::transport::WorkspaceUpdate::Search {
            mode,
            query,
            offset,
            workspace_path,
            result,
        } => {
            if query != state.workspace.search_query
                || mode != state.workspace.search_mode
                || workspace_path != state.workspace.workspace_root_for_selected()
            {
                return;
            }
            state.workspace.search_loading = false;
            match result {
                Ok(SearchPageResult::Content { hits, has_more }) => {
                    if offset == 0 {
                        state.workspace.search_hits = hits;
                    } else {
                        state.workspace.search_hits.extend(hits);
                    }
                    state.workspace.search_has_more = has_more;
                    state.workspace.search_offset = state.workspace.search_hits.len();
                    state.workspace.search_error = None;
                },
                Ok(SearchPageResult::FileName { hits, has_more }) => {
                    if offset == 0 {
                        state.workspace.search_file_hits = hits;
                    } else {
                        state.workspace.search_file_hits.extend(hits);
                    }
                    state.workspace.search_has_more = has_more;
                    state.workspace.search_offset = state.workspace.search_file_hits.len();
                    state.workspace.search_error = None;
                },
                Err(error) => {
                    state.workspace.search_error = Some(error);
                },
            }
            state.workspace.generation = state.workspace.generation.saturating_add(1);
        },
        crate::transport::WorkspaceUpdate::Error(error) => {
            state.workspace.banner_error = Some(error.clone());
            state.shell.push_toast(error, ToastKind::Error);
        },
    }
}
