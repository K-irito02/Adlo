use super::*;

pub(super) fn open_folder_dialog(state: &mut AppState, tx: &mut rune::Tx) {
    let title = t(state.language, "workspace.pickFolder").to_string();
    tx.open_folder(
        FileDialogOptions {
            title,
            ..Default::default()
        },
        |state: &mut AppState, result: rune::FileDialogResult, _tx: &mut rune::Tx| match result {
            Ok(Some(path)) => {
                dispatch(
                    state,
                    Action::WorkspaceOpen(path.to_string_lossy().into_owned()),
                );
            }
            Ok(None) => {}
            Err(error) => dispatch(state, Action::WorkspaceFailed(error.to_string())),
        },
    );
}

pub(super) fn open_files_menu(state: &mut AppState, tx: &mut rune::Tx) {
    let language = state.language;
    let has_selected = state.files.selected.is_some();
    let has_editor = state.files.editor.is_some();
    let word_wrap = state
        .files
        .editor
        .as_ref()
        .is_some_and(|editor| editor.word_wrap);
    let line_numbers = state
        .files
        .editor
        .as_ref()
        .is_some_and(|editor| editor.show_line_numbers);
    let menu = rune::PopupMenu::new()
        .item(
            rune::PopupItem::new("copy-relative", t(language, "workspace.copyRelativePath"))
                .enabled(has_selected),
        )
        .item(
            rune::PopupItem::new("copy-full", t(language, "workspace.copyFullPath"))
                .enabled(has_selected),
        )
        .separator()
        .item(
            rune::PopupItem::new("word-wrap", t(language, "workspace.wordWrap"))
                .checked(word_wrap)
                .enabled(has_editor),
        )
        .item(
            rune::PopupItem::new("line-numbers", t(language, "workspace.lineNumbers"))
                .checked(line_numbers)
                .enabled(has_editor),
        )
        .item(rune::PopupItem::new("find", t(language, "workspace.find")).enabled(has_editor))
        .separator()
        .item(
            rune::PopupItem::new("font-increase", t(language, "workspace.fontIncrease"))
                .enabled(has_editor),
        )
        .item(
            rune::PopupItem::new("font-decrease", t(language, "workspace.fontDecrease"))
                .enabled(has_editor),
        );
    tx.popup_menu(
        menu,
        "files-context-menu",
        |s: &mut AppState, picked: Option<&str>, tx: &mut rune::Tx| match picked {
            Some("copy-relative") => {
                if let Some(relative) = s.files.selected.clone() {
                    tx.copy(relative);
                    s.push_toast(
                        crate::app::state::ToastKind::Info,
                        t(s.language, "workspace.pathCopied").to_string(),
                    );
                }
            }
            Some("copy-full") => {
                if let (Some(root), Some(relative)) = (
                    s.files
                        .current
                        .as_ref()
                        .map(|workspace| workspace.root_path.clone()),
                    s.files.selected.clone(),
                ) {
                    let full = if cfg!(windows) {
                        format!(
                            "{}\\{}",
                            root.trim_end_matches(['/', '\\']).replace('/', "\\"),
                            relative.replace('/', "\\")
                        )
                    } else {
                        format!(
                            "{}/{}",
                            root.trim_end_matches('/'),
                            relative.trim_start_matches('/')
                        )
                    };
                    tx.copy(full);
                    s.push_toast(
                        crate::app::state::ToastKind::Info,
                        t(s.language, "workspace.pathCopied").to_string(),
                    );
                }
            }
            Some("word-wrap") => {
                dispatch(s, Action::WorkspaceWordWrapToggle);
            }
            Some("line-numbers") => {
                dispatch(s, Action::WorkspaceLineNumbersToggle);
            }
            Some("find") => {
                dispatch(s, Action::WorkspaceEditorFindToggle);
                if s.files
                    .editor
                    .as_ref()
                    .is_some_and(|editor| editor.find_open)
                {
                    tx.focus("files-editor-find-input", true);
                }
            }
            Some("font-increase") => {
                dispatch(s, Action::WorkspaceEditorFontIncrease);
            }
            Some("font-decrease") => {
                dispatch(s, Action::WorkspaceEditorFontDecrease);
            }
            _ => {}
        },
    );
}

pub(super) fn open_workspace_menu(state: &mut AppState, tx: &mut rune::Tx) {
    let mut list = state.files.workspaces.clone();
    if list.is_empty()
        && let Some(current) = state.files.current.clone()
    {
        list.push(current);
    }
    let current_id = state
        .files
        .current
        .as_ref()
        .map(|workspace| workspace.id.clone());
    let mut menu = rune::PopupMenu::new();
    for workspace in &list {
        menu = menu.item(
            rune::PopupItem::new(workspace.id.clone(), workspace.name.clone())
                .checked(current_id.as_deref() == Some(workspace.id.as_str())),
        );
    }
    tx.popup_menu(
        menu,
        "files-workspace-switcher",
        move |s: &mut AppState, picked: Option<&str>, _tx: &mut rune::Tx| {
            if let Some(id) = picked {
                let path = s
                    .files
                    .workspaces
                    .iter()
                    .find(|workspace| workspace.id == id)
                    .or_else(|| {
                        s.files
                            .current
                            .as_ref()
                            .filter(|workspace| workspace.id == id)
                    })
                    .map(|workspace| workspace.path.clone());
                if let Some(path) = path {
                    dispatch(s, Action::WorkspaceOpen(path));
                }
            }
        },
    );
}

pub(super) fn open_op_target_menu(state: &mut AppState, tx: &mut rune::Tx) {
    let Some(form) = state.files.op.as_ref() else {
        return;
    };
    let selected = form.target_workspace_id.clone();
    let mut workspaces = state.files.workspaces.clone();
    if workspaces.is_empty()
        && let Some(current) = state.files.current.clone()
    {
        workspaces.push(current);
    }
    let mut menu = rune::PopupMenu::new();
    for workspace in &workspaces {
        menu = menu.item(
            rune::PopupItem::new(workspace.id.clone(), workspace.name.clone())
                .checked(selected.as_deref() == Some(workspace.id.as_str())),
        );
    }
    tx.popup_menu(
        menu,
        "files-op-target",
        move |s: &mut AppState, picked: Option<&str>, _tx: &mut rune::Tx| {
            if let Some(id) = picked {
                dispatch(s, Action::WorkspaceOpTargetSelected(id.to_string()));
            }
        },
    );
}
