mod runtime;

pub(crate) use runtime::*;

use crate::app::scenes;
use crate::app::state::AppState;
use crate::app::update::Action;
use crate::app::update::Effect;
use crate::app::update::update;
use adlo_protocol::GitSnapshot;
use adlo_protocol::TerminalSessionInfo;
use adlo_protocol::TerminalSnapshot;
use adlo_protocol::WorkspaceChangePreview;
use adlo_protocol::WorkspaceMeta;
use adlo_protocol::WslDistroInfo;

pub(crate) fn r3_changes_snapshot(is_repo: bool) -> GitSnapshot {
    GitSnapshot {
        is_repo,
        branch: if is_repo { Some("main".into()) } else { None },
        head: if is_repo {
            Some("abc1234".into())
        } else {
            None
        },
        ahead: None,
        behind: None,
        staged: Vec::new(),
        unstaged: Vec::new(),
        untracked: Vec::new(),
        conflicts: Vec::new(),
        captured_at: 1,
    }
}

pub(crate) fn r3_changes_workspace() -> WorkspaceMeta {
    WorkspaceMeta {
        id: "workspace-changes".into(),
        path: "E:/workspaces/adlo-changes".into(),
        root_path: "E:/workspaces/adlo-changes".into(),
        name: "adlo-changes".into(),
        created_at: 1,
        updated_at: 1,
        last_opened_at: 1,
    }
}

pub(crate) fn r3b_preview_fixture() -> WorkspaceChangePreview {
    WorkspaceChangePreview {
        path: "README.md".into(),
        change_kind: adlo_protocol::WorkspaceChangeKind::Modified,
        status: adlo_protocol::WorkspaceChangeStatus::Modified,
        base_exists: true,
        current_exists: true,
        base_content: "# Adlo 工作区\n\n旧的一行\n\n## 功能\n\n- 文件树\n".into(),
        current_content: "# Adlo 工作区\n\n更新的一行\n\n## 功能\n\n- 文件树\n- 变更\n".into(),
    }
}

pub(crate) fn r3b_changes_state_with_preview() -> AppState {
    let mut state = AppState::new(None, None);
    scenes::scene_changes(&mut state);
    state.changes.select_file("README.md".into());
    let generation = state.changes.begin_preview_request(false);
    assert!(
        state
            .changes
            .apply_preview(r3b_preview_fixture(), generation)
    );
    state
}

pub(crate) fn wsl_distro(
    name: &str,
    version: u32,
    is_default: bool,
    duplicate_count: u32,
) -> WslDistroInfo {
    WslDistroInfo {
        name: name.into(),
        version,
        is_default,
        duplicate_count,
    }
}

pub(crate) fn begin_panel_split_fixture(state: &mut AppState, new_id: &str) {
    state.terminal.viewport_rect = Some([0.0, 0.0, 700.0, 480.0]);
    let effects = update(
        state,
        Action::TerminalSplitSession {
            direction: "right".into(),
        },
    );
    assert!(matches!(
        effects.as_slice(),
        [Effect::TerminalCreate { .. }]
    ));
    assert!(state.terminal.creating);
    assert!(state.terminal.split_pending.is_some());
    let effects = update(
        state,
        Action::TerminalSessionCreated(TerminalSessionInfo {
            session_id: new_id.into(),
            shell: "powershell".into(),
            cwd: "E:/workspaces/adlo-demo".into(),
            cols: 48,
            rows: 32,
            running: true,
            exit_code: None,
        }),
    );
    assert!(effects.iter().any(
        |effect| matches!(effect, Effect::TerminalSnapshot { session_id } if session_id == new_id)
    ));
    assert!(!state.terminal.creating);
    assert!(state.terminal.split_pending.is_none());
    let mut lines = vec!["split pane line".to_string()];
    lines.extend(std::iter::repeat_n(String::new(), 31));
    update(
        state,
        Action::TerminalSnapshotLoaded(TerminalSnapshot {
            session_id: new_id.into(),
            revision: 1,
            running: true,
            exit_code: None,
            cols: 48,
            rows: 32,
            lines,
            scrollback: Vec::new(),
            cursor_row: 1,
            cursor_col: 0,
            ..Default::default()
        }),
    );
}

pub(crate) fn pane_layout_ui_state(state: &mut AppState) -> adlo_protocol::UiState {
    let effects = update(state, Action::TerminalPersistPaneLayout);
    effects
        .into_iter()
        .find_map(|effect| match effect {
            Effect::PersistUiState(ui) => Some(ui),
            _ => None,
        })
        .expect("layout change should persist the UI state")
}

pub(crate) fn restore_ui_state(ui: adlo_protocol::UiState) -> AppState {
    restore_ui_state_with_effects(ui).0
}

pub(crate) fn restore_ui_state_with_effects(ui: adlo_protocol::UiState) -> (AppState, Vec<Effect>) {
    let mut state = AppState::new(Some("http://127.0.0.1:1".into()), None);
    let effects = update(
        &mut state,
        Action::BootstrapLoaded(crate::app::state::BootstrapData {
            health: adlo_protocol::HealthResponse {
                ok: true,
                protocol_version: adlo_protocol::PROTOCOL_VERSION,
                version: "test".into(),
                port: 9,
                data_dir: "fixture".into(),
            },
            preferences: adlo_protocol::Preferences::default(),
            env: adlo_protocol::EnvStatusResponse {
                deps: Vec::new(),
                tasks: Vec::new(),
                wizard: adlo_protocol::WizardState::default(),
            },
            ui_state: ui,
        }),
    );
    (state, effects)
}

pub(crate) fn session_fixture(id: &str) -> TerminalSessionInfo {
    TerminalSessionInfo {
        session_id: id.into(),
        shell: "powershell".into(),
        cwd: "E:/workspaces/adlo-demo".into(),
        cols: 49,
        rows: 43,
        running: true,
        exit_code: None,
    }
}
