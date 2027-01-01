#![allow(clippy::redundant_closure_call, unreachable_patterns)]
use super::*;

// Mechanical partition of reduce() match arms; behavior is unchanged.
pub(super) fn reduce_part3(
    state: &mut AppState,
    action: Option<Action>,
) -> (Vec<Effect>, Option<Action>) {
    let Some(action) = action else {
        return (Vec::new(), None);
    };
    match action {
        Action::BrowserSearchEngineMenuToggle => (
            (|| -> Vec<Effect> {
                state.browser.search_engine_menu_open = !state.browser.search_engine_menu_open;
                if !state.browser.search_engine_menu_open {
                    state.browser.search_engine_form = None;
                    state.browser.search_engine_error = None;
                }
                Vec::new()
            })(),
            None,
        ),
        Action::BrowserSearchEngineMenuClose => (
            (|| -> Vec<Effect> {
                state.browser.search_engine_menu_open = false;
                state.browser.search_engine_form = None;
                state.browser.search_engine_error = None;
                Vec::new()
            })(),
            None,
        ),
        Action::BrowserSearchEngineAddStart => (
            (|| -> Vec<Effect> {
                state.browser.search_engine_menu_open = true;
                state.browser.search_engine_form = Some(BrowserSearchEngineFormState {
                    editing_id: None,
                    name: rune::TextEdit::new(""),
                    url_template: rune::TextEdit::new(""),
                    error: None,
                });
                state.browser.search_engine_error = None;
                Vec::new()
            })(),
            None,
        ),
        Action::BrowserSearchEngineEditStart(id) => (
            (|| -> Vec<Effect> {
                let Some(engine) = state
                    .browser
                    .search_engines
                    .iter()
                    .find(|engine| engine.id == id)
                    .cloned()
                else {
                    return Vec::new();
                };
                state.browser.search_engine_menu_open = true;
                state.browser.search_engine_form = Some(BrowserSearchEngineFormState {
                    editing_id: Some(id),
                    name: rune::TextEdit::new(engine.name),
                    url_template: rune::TextEdit::new(engine.url_template),
                    error: None,
                });
                state.browser.search_engine_error = None;
                Vec::new()
            })(),
            None,
        ),
        Action::BrowserSearchEngineFormCancel => (
            (|| -> Vec<Effect> {
                state.browser.search_engine_form = None;
                state.browser.search_engine_error = None;
                Vec::new()
            })(),
            None,
        ),
        Action::BrowserSearchEngineFormSave => (
            (|| -> Vec<Effect> {
                let Some(mut form) = state.browser.search_engine_form.take() else {
                    return Vec::new();
                };
                let name = form.name.text.trim().to_string();
                let template = form.url_template.text.trim().to_string();
                if let Err(error) = validate_search_engine_template(&template) {
                    form.error = Some(error);
                    state.browser.search_engine_form = Some(form);
                    return Vec::new();
                }
                state.browser.search_engine_error = None;
                library_mutation_effect(
                    state,
                    Effect::BrowserSearchEngineSave {
                        id: form.editing_id,
                        name,
                        url_template: template,
                    },
                )
            })(),
            None,
        ),
        Action::BrowserSearchEngineDelete(id) => (
            (|| -> Vec<Effect> {
                if state
                    .browser
                    .search_engine_form
                    .as_ref()
                    .and_then(|form| form.editing_id.as_deref())
                    == Some(id.as_str())
                {
                    state.browser.search_engine_form = None;
                }
                library_mutation_effect(state, Effect::BrowserSearchEngineDelete(id))
            })(),
            None,
        ),
        Action::BrowserNavigatorToggle => (
            (|| -> Vec<Effect> {
                state.shell.browser_navigator_collapsed = !state.shell.browser_navigator_collapsed;
                persist_ui(state)
            })(),
            None,
        ),
        Action::BrowserNavigatorModeSelected(mode) => (
            (|| -> Vec<Effect> {
                state.shell.browser_navigator_mode = mode;
                persist_ui(state)
            })(),
            None,
        ),
        Action::BrowserNavScopeSelected(scope) => (
            (|| -> Vec<Effect> {
                state.browser.nav_scope = scope;
                Vec::new()
            })(),
            None,
        ),
        Action::BrowserNavFolderToggle(id) => (
            (|| -> Vec<Effect> {
                let current = state.browser.nav_expanded.get(&id).copied().unwrap_or(true);
                state.browser.nav_expanded.insert(id, !current);
                Vec::new()
            })(),
            None,
        ),
        Action::BrowserNavFolderSelect(id) => (
            (|| -> Vec<Effect> {
                state.shell.browser_selected_folder_id = id;
                persist_ui(state)
            })(),
            None,
        ),
        Action::BrowserNavExpandAll => (
            (|| -> Vec<Effect> {
                let ids: Vec<String> = state
                    .browser
                    .folders
                    .iter()
                    .map(|folder| folder.id.clone())
                    .collect();
                for id in ids {
                    state.browser.nav_expanded.insert(id, true);
                }
                Vec::new()
            })(),
            None,
        ),
        Action::BrowserNavCollapseAll => (
            (|| -> Vec<Effect> {
                let ids: Vec<String> = state
                    .browser
                    .folders
                    .iter()
                    .map(|folder| folder.id.clone())
                    .collect();
                for id in ids {
                    state.browser.nav_expanded.insert(id, false);
                }
                Vec::new()
            })(),
            None,
        ),
        Action::BrowserOpenUrl { url, mode } => (
            (|| -> Vec<Effect> { open_url_effects(state, &url, mode) })(),
            None,
        ),
        Action::BrowserCloseOthers { keep_tab_id } => (
            (|| -> Vec<Effect> {
                let keep = keep_tab_id
                    .filter(|id| state.browser.tab(id).is_some())
                    .or_else(|| focused_tab_id(state))
                    .or_else(|| state.browser.active_tab_id.clone());
                let ids: Vec<String> = state
                    .browser
                    .tabs
                    .iter()
                    .filter(|tab| Some(tab.id.as_str()) != keep.as_deref())
                    .map(|tab| tab.id.clone())
                    .collect();
                let mut effects = Vec::new();
                let mut center_changed = false;
                for id in ids {
                    let (mut close_effects, changed) = close_browser_tab(state, &id);
                    effects.append(&mut close_effects);
                    center_changed |= changed;
                }
                if center_changed {
                    effects.extend(persist_ui(state));
                }
                effects
            })(),
            None,
        ),
        Action::BrowserCloseAll => (
            (|| -> Vec<Effect> {
                let ids: Vec<String> = state
                    .browser
                    .tabs
                    .iter()
                    .map(|tab| tab.id.clone())
                    .collect();
                let mut effects = Vec::new();
                let mut center_changed = false;
                for id in ids {
                    let (mut close_effects, changed) = close_browser_tab(state, &id);
                    effects.append(&mut close_effects);
                    center_changed |= changed;
                }
                if center_changed {
                    effects.extend(persist_ui(state));
                }
                effects
            })(),
            None,
        ),
        Action::BrowserBookmarkDialogOpen => (
            (|| -> Vec<Effect> {
                let Some(tab_id) = focused_tab_id(state) else {
                    return Vec::new();
                };
                let Some(tab) = state.browser.tab(&tab_id).cloned() else {
                    return Vec::new();
                };
                if is_new_tab_url(&tab.url) {
                    return Vec::new();
                }
                let title = display_title(&tab.title, &tab.url);
                let selected = state
                    .shell
                    .browser_selected_folder_id
                    .clone()
                    .filter(|id| state.browser.folder(id).is_some());
                state.browser.bookmark_dialog = Some(BrowserBookmarkDialogState {
                    url: tab.url,
                    title: title.clone(),
                    title_input: rune::TextEdit::new(title),
                    selected_folder_id: selected,
                    creating_folder: false,
                    new_folder_name: rune::TextEdit::new(""),
                });
                state.browser.search_engine_menu_open = false;
                Vec::new()
            })(),
            None,
        ),
        Action::BrowserBookmarkDialogClose => (
            (|| -> Vec<Effect> {
                state.browser.bookmark_dialog = None;
                Vec::new()
            })(),
            None,
        ),
        Action::BrowserBookmarkDialogSelectFolder(id) => (
            (|| -> Vec<Effect> {
                let valid = id.clone().filter(|id| state.browser.folder(id).is_some());
                if let Some(dialog) = state.browser.bookmark_dialog.as_mut() {
                    dialog.selected_folder_id = valid.clone();
                    dialog.creating_folder = false;
                }
                state.shell.browser_selected_folder_id = valid;
                Vec::new()
            })(),
            None,
        ),
        Action::BrowserBookmarkDialogNewFolderToggle => (
            (|| -> Vec<Effect> {
                if let Some(dialog) = state.browser.bookmark_dialog.as_mut() {
                    dialog.creating_folder = !dialog.creating_folder;
                    if dialog.creating_folder {
                        dialog.new_folder_name = rune::TextEdit::new("");
                        dialog.selected_folder_id = None;
                    }
                }
                Vec::new()
            })(),
            None,
        ),
        Action::BrowserBookmarkDialogSubmit { open_after } => (
            (|| -> Vec<Effect> {
                let Some(dialog) = state.browser.bookmark_dialog.take() else {
                    return Vec::new();
                };
                if state.base_url.is_none() {
                    state.browser.bookmark_dialog = Some(dialog);
                    state.browser.library_error =
                        Some(i18n::t(state.language, "browser.offline").to_string());
                    return Vec::new();
                }
                let title = dialog.title_input.text.trim().to_string();
                let title = if title.is_empty() {
                    dialog.title.clone()
                } else {
                    title
                };
                let new_folder = if dialog.creating_folder {
                    let name = dialog.new_folder_name.text.trim().to_string();
                    if name.is_empty() {
                        state.browser.bookmark_dialog = Some(dialog);
                        state.browser.library_error =
                            Some(i18n::t(state.language, "browser.folderNameRequired").to_string());
                        return Vec::new();
                    }
                    Some(name)
                } else {
                    None
                };
                let folder_id = if new_folder.is_none() {
                    dialog.selected_folder_id.clone()
                } else {
                    None
                };
                let source_tab_id = focused_tab_id(state).filter(|id| {
                    state
                        .browser
                        .tab(id)
                        .is_some_and(|tab| tab.url == dialog.url)
                });
                state.browser.bookmark_open_after = if open_after {
                    Some(dialog.url.clone())
                } else {
                    None
                };
                library_mutation_effect(
                    state,
                    Effect::BrowserBookmarksAdd(BrowserAddBookmarkRequest {
                        url: dialog.url,
                        title,
                        folder_id,
                        workspace_id: None,
                        new_folder_name: new_folder,
                        source_tab_id,
                        icon_uri: None,
                    }),
                )
            })(),
            None,
        ),
        Action::BrowserDeleteAllBookmarksRequest => (
            (|| -> Vec<Effect> {
                state.browser.delete_all_confirm = true;
                Vec::new()
            })(),
            None,
        ),
        Action::BrowserDeleteAllBookmarksCancel => (
            (|| -> Vec<Effect> {
                state.browser.delete_all_confirm = false;
                Vec::new()
            })(),
            None,
        ),
        Action::BrowserDeleteAllBookmarksConfirm => (
            (|| -> Vec<Effect> {
                state.browser.delete_all_confirm = false;
                library_mutation_effect(state, Effect::BrowserBookmarksDeleteAll)
            })(),
            None,
        ),
        other => (Vec::new(), Some(other)),
    }
}
