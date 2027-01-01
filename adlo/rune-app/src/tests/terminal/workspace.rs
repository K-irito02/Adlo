use super::super::support::*;
use crate::app::scenes;
use crate::app::state::AppState;
use crate::app::update::Action;
use crate::app::update::Effect;
use crate::app::update::update;
use crate::features::files::FileEditor;
use crate::i18n;
use adlo_protocol::TerminalSessionInfo;
use adlo_protocol::WorkspaceFileDocument;

#[test]
fn r4b_terminal_group_new_sessions_use_default_or_selected_workspace_cwd() {
    let mut state = AppState::new(Some("http://127.0.0.1:1".into()), None);
    scenes::scene_shell(&mut state);
    let first = r3_changes_workspace();
    let mut second = first.clone();
    second.id = "workspace-second".into();
    second.name = "second".into();
    second.path = "E:/workspaces/second".into();
    second.root_path = "E:/workspaces/second".into();
    state.files.workspaces = vec![first.clone(), second.clone()];
    state.files.current = Some(first);

    update(&mut state, Action::TerminalToggleGroup("second".into()));
    assert!(state.terminal.collapsed_groups.contains("second"));
    let effects = update(
        &mut state,
        Action::TerminalNewSessionInGroup(Some(second.id.clone())),
    );
    assert!(matches!(
        effects.iter().find(|effect| matches!(effect, Effect::TerminalCreate { .. })),
        Some(Effect::TerminalCreate { cwd: Some(cwd), .. }) if cwd == &second.root_path
    ));
    assert!(
        effects
            .iter()
            .any(|effect| matches!(effect, Effect::PersistUiState(_)))
    );
    assert_eq!(
        state.terminal.preferred_workspace.as_deref(),
        Some(second.id.as_str())
    );
    assert!(!state.terminal.collapsed_groups.contains("second"));
    let info = TerminalSessionInfo {
        session_id: "term-second".into(),
        shell: "powershell".into(),
        cwd: second.root_path.clone(),
        cols: 48,
        rows: 32,
        running: true,
        exit_code: None,
    };
    update(&mut state, Action::TerminalSessionCreated(info));

    let default_group = crate::i18n::t(state.language, "terminal.defaultDirectory").to_string();
    update(
        &mut state,
        Action::TerminalToggleGroup(default_group.clone()),
    );
    assert!(state.terminal.collapsed_groups.contains(&default_group));
    let effects = update(&mut state, Action::TerminalNewSessionInGroup(None));
    assert!(matches!(
        effects.as_slice(),
        [Effect::TerminalCreate { cwd: None, .. }]
    ));
    assert!(!state.terminal.collapsed_groups.contains(&default_group));
}

#[test]
fn r4b_workspace_remove_dialog_traps_escape_and_flushes_dirty_editor_first() {
    let mut state = AppState::new(Some("http://127.0.0.1:1".into()), None);
    scenes::scene_workspace_remove_confirm(&mut state);
    state.files.editor = Some(FileEditor::from_document(&WorkspaceFileDocument {
        path: "src/main.rs".into(),
        content: "fn main() {}\n".into(),
        last_modified_at: 1,
    }));
    state.files.editor.as_mut().unwrap().text.text = "fn main() { changed }\n".into();
    update(&mut state, Action::WorkspaceEditorChanged);
    state
        .terminal
        .workspace_default_profiles
        .insert("workspace-demo".into(), "pwsh".into());
    state.terminal.preferred_workspace = Some("workspace-demo".into());
    state.terminal.collapsed_groups.insert("adlo-demo".into());

    let mut rt = runtime(state, 1280.0, 800.0);
    assert!(rt.find("workspace-remove-dialog").is_some());
    assert_eq!(
        focused_key(&rt).as_deref(),
        Some("workspace-remove-confirm")
    );
    press(&mut rt, rune::Key::Escape);
    assert!(rt.find("workspace-remove-layer").is_none());
    assert!(rt.state.files.workspace_remove_confirm.is_none());
    assert!(rt.state.files.workspace_remove_pending.is_none());
    assert_eq!(rt.state.terminal.sessions.len(), 2);

    rt.update(|s, _| {
        update(
            s,
            Action::TerminalOpenGroupMenu {
                group: "adlo-demo".into(),
                workspace_id: Some("workspace-demo".into()),
                anchor: "terminal-group-more-1".into(),
            },
        );
    });
    rt.frame(0.0);
    click(&mut rt, "terminal-group-menu-remove");
    assert!(rt.find("terminal-group-menu").is_none());
    assert!(rt.find("workspace-remove-dialog").is_some());
    click(&mut rt, "workspace-remove-confirm");
    assert!(rt.state.files.workspace_remove_confirm.is_none());
    assert_eq!(
        rt.state.files.workspace_remove_pending.as_deref(),
        Some("workspace-demo")
    );
    assert!(rt.state.files.editor.as_ref().unwrap().saving);
    assert!(rt.state.files.editor.as_ref().unwrap().dirty);
    assert!(rt.state.terminal.sessions.len() == 2);

    let effects = update(
        &mut rt.state,
        Action::WorkspaceEditorSaved(WorkspaceFileDocument {
            path: "src/main.rs".into(),
            content: "fn main() { changed }\n".into(),
            last_modified_at: 2,
        }),
    );
    assert!(
        effects
            .iter()
            .any(|effect| matches!(effect, Effect::WorkspaceRemove(id) if id == "workspace-demo"))
    );
    assert!(
        effects
            .iter()
            .any(|effect| matches!(effect, Effect::WorkspaceRemove(_)))
    );
    assert!(!rt.state.files.editor.as_ref().unwrap().dirty);
    assert!(!rt.state.files.editor.as_ref().unwrap().saving);
    assert_eq!(
        rt.state.files.workspace_remove_pending.as_deref(),
        Some("workspace-demo")
    );

    let effects = update(
        &mut rt.state,
        Action::WorkspaceRemoved {
            removed: true,
            current: None,
            workspaces: Vec::new(),
        },
    );
    assert_eq!(
        effects
            .iter()
            .filter(|effect| matches!(effect, Effect::TerminalKill { .. }))
            .count(),
        2
    );
    assert!(rt.state.files.workspace_remove_pending.is_none());
    assert!(rt.state.files.current.is_none());
    assert!(rt.state.files.workspaces.is_empty());
    assert!(rt.state.files.editor.is_none());
    assert!(rt.state.terminal.sessions.is_empty());
    assert!(rt.state.terminal.active_session_id.is_none());
    assert!(
        !rt.state
            .terminal
            .workspace_default_profiles
            .contains_key("workspace-demo")
    );
    assert!(rt.state.terminal.preferred_workspace.is_none());
    assert!(!rt.state.terminal.collapsed_groups.contains("adlo-demo"));
}

#[test]
fn r4b_workspace_remove_warns_on_failed_save_and_still_removes() {
    let mut state = AppState::new(Some("http://127.0.0.1:1".into()), None);
    scenes::scene_workspace_remove_confirm(&mut state);
    state.files.editor = Some(FileEditor::from_document(&WorkspaceFileDocument {
        path: "src/main.rs".into(),
        content: "fn main() {}\n".into(),
        last_modified_at: 1,
    }));
    state.files.editor.as_mut().unwrap().text.text = "discarded\n".into();
    update(&mut state, Action::WorkspaceEditorChanged);
    update(&mut state, Action::WorkspaceRemoveConfirmed);
    assert_eq!(
        state.files.workspace_remove_pending.as_deref(),
        Some("workspace-demo")
    );
    let effects = update(
        &mut state,
        Action::WorkspaceEditorSaveFailed("disk full".into()),
    );
    assert!(
        effects
            .iter()
            .any(|effect| matches!(effect, Effect::WorkspaceRemove(id) if id == "workspace-demo"))
    );
    assert!(state.files.editor.as_ref().unwrap().dirty);
    assert!(!state.files.editor.as_ref().unwrap().saving);
    let warning = state
        .toasts
        .iter()
        .find(|toast| toast.kind == crate::app::state::ToastKind::Warning)
        .expect("save failure warning");
    assert_eq!(
        warning.text,
        i18n::t(state.language, "workspace.unsavedDiscardedOnRemove")
    );
    assert_eq!(
        state.files.workspace_remove_pending.as_deref(),
        Some("workspace-demo")
    );
}

#[test]
fn r4b_workspace_remove_non_current_keeps_current_content_and_only_kills_its_sessions() {
    let mut state = AppState::new(Some("http://127.0.0.1:1".into()), None);
    scenes::scene_terminal(&mut state);
    let current = state.files.current.clone().unwrap();
    let mut other = current.clone();
    other.id = "workspace-other".into();
    other.name = "other".into();
    other.path = "E:/workspaces/other".into();
    other.root_path = "E:/workspaces/other".into();
    state.files.workspaces = vec![current.clone(), other.clone()];
    state.files.document_error = Some("keep current content".into());
    state.files.selected = Some("keep.txt".into());
    state.terminal.sessions.push(TerminalSessionInfo {
        session_id: "term-other".into(),
        shell: "powershell".into(),
        cwd: other.root_path.clone(),
        cols: 48,
        rows: 32,
        running: true,
        exit_code: None,
    });
    state
        .terminal
        .workspace_default_profiles
        .insert(other.id.clone(), "pwsh".into());
    state.terminal.preferred_workspace = Some(other.id.clone());
    state.terminal.collapsed_groups.insert("other".into());

    let effects = update(
        &mut state,
        Action::WorkspaceRemoveRequested {
            id: other.id.clone(),
        },
    );
    assert!(effects.is_empty());
    assert_eq!(
        state.files.workspace_remove_confirm.as_deref(),
        Some("workspace-other")
    );
    let effects = update(&mut state, Action::WorkspaceRemoveConfirmed);
    assert!(matches!(
        effects.as_slice(),
        [Effect::WorkspaceRemove(id)] if id == "workspace-other"
    ));
    let effects = update(
        &mut state,
        Action::WorkspaceRemoved {
            removed: true,
            current: Some(current.clone()),
            workspaces: vec![current.clone()],
        },
    );
    let kills: Vec<&str> = effects
        .iter()
        .filter_map(|effect| match effect {
            Effect::TerminalKill { session_id } => Some(session_id.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(kills, vec!["term-other"]);
    assert_eq!(
        state
            .files
            .current
            .as_ref()
            .map(|workspace| workspace.id.as_str()),
        Some("workspace-demo")
    );
    assert_eq!(state.files.workspaces.len(), 1);
    assert_eq!(state.files.selected.as_deref(), Some("keep.txt"));
    assert_eq!(
        state.files.document_error.as_deref(),
        Some("keep current content")
    );
    assert_eq!(state.terminal.sessions.len(), 2);
    assert!(
        state
            .terminal
            .sessions
            .iter()
            .all(|session| session.session_id != "term-other")
    );
    assert!(
        !state
            .terminal
            .workspace_default_profiles
            .contains_key("workspace-other")
    );
    assert!(state.terminal.preferred_workspace.is_none());
    assert!(!state.terminal.collapsed_groups.contains("other"));
    assert!(
        effects
            .iter()
            .any(|effect| matches!(effect, Effect::PersistUiState(_)))
    );
}

#[test]
fn r4b_workspace_remove_failure_keeps_workspace_and_reports_error() {
    let mut state = AppState::new(Some("http://127.0.0.1:1".into()), None);
    scenes::scene_workspace_remove_confirm(&mut state);
    let current = state.files.current.clone();
    let workspaces = state.files.workspaces.clone();
    let effects = update(&mut state, Action::WorkspaceRemoveConfirmed);
    assert!(matches!(
        effects.as_slice(),
        [Effect::WorkspaceRemove(id)] if id == "workspace-demo"
    ));
    let effects = update(
        &mut state,
        Action::WorkspaceRemoved {
            removed: false,
            current: current.clone(),
            workspaces,
        },
    );
    assert!(effects.is_empty());
    assert!(state.files.workspace_remove_pending.is_none());
    assert_eq!(
        state
            .files
            .current
            .as_ref()
            .map(|workspace| workspace.id.as_str()),
        Some("workspace-demo")
    );
    assert_eq!(state.terminal.sessions.len(), 2);
    let error = state.toasts.last().expect("remove error toast");
    assert_eq!(error.kind, crate::app::state::ToastKind::Error);
    assert_eq!(
        error.text,
        i18n::t(state.language, "workspace.removeFailed")
    );
}
