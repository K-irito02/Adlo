//! Deterministic scene fixtures for the M0/M1 screens. Live scenes leave
//! `base_url` untouched: when `ADLO_SERVER_URL` / `ADLO_SERVER_PORT` is set
//! (`ADLO_SERVER_PORT`), setup replaces fixture data with real server data.

use std::collections::BTreeMap;

use adlo_protocol::{
    ClipboardItem, ClipboardKind, DiskStat, ENV_DEP_KEYS, EnvDepStatus, EnvStatusKind, EnvTask,
    GitSnapshot, NetStat, ProcessStat, SourceMode, SystemSnapshot, TaskAction, TaskStatus,
    TerminalSessionInfo, TerminalSnapshot, WizardState, WorkspaceChangePreview,
    WorkspaceFileDocument, WorkspaceMeta, WorkspaceOutlineItem, WorkspaceSearchHit,
    WorkspaceSearchResponse, WorkspaceTreeNode, WslDetectionResult, WslDistroInfo,
};

use crate::app::state::{
    AppState, CenterTab, CenterTabKind, ConnectionState, EnvironmentUiState, HealthInfo, Screen,
    SettingsGroup, ToolId, WizardRunState,
};
use crate::features::files::{FileEditor, FilesNavigatorMode, FilesSearchMode};
use crate::features::terminal::{InjectedWslProfile, WslProfileStatus};

fn fixture_connected(state: &mut AppState) {
    state.connection = ConnectionState::Connected(HealthInfo {
        port: 0,
        data_dir: "fixture-adlo-data".to_string(),
        version: adlo_protocol::APP_VERSION.to_string(),
    });
    state.ws_connected = true;
    state.preferences_loaded = true;
}

fn modes() -> Vec<SourceMode> {
    vec![
        SourceMode::Auto,
        SourceMode::System,
        SourceMode::Host,
        SourceMode::Custom,
    ]
}

#[allow(clippy::too_many_arguments)]
fn dep(
    key: &str,
    version: Option<&str>,
    baseline: &str,
    status: EnvStatusKind,
    effective: Option<SourceMode>,
    mode: SourceMode,
    path: Option<&str>,
    error: Option<&str>,
    custom_path: Option<&str>,
) -> EnvDepStatus {
    EnvDepStatus {
        key: key.to_string(),
        version: version.map(str::to_string),
        baseline: baseline.to_string(),
        status,
        effective,
        mode,
        supported_modes: modes(),
        path: path.map(str::to_string),
        error: error.map(str::to_string),
        custom_path: custom_path.map(str::to_string),
    }
}

fn fixture_deps(with_task: bool) -> (Vec<EnvDepStatus>, Vec<EnvTask>) {
    let deps = vec![
        dep(
            "node",
            Some("24.22.1"),
            "24.22.1",
            EnvStatusKind::Ready,
            Some(SourceMode::Host),
            SourceMode::Auto,
            Some("C:/Adlo/data/env-hosted/node/24.22.1/node.exe"),
            None,
            None,
        ),
        dep(
            "git",
            Some("2.56.0"),
            "2.56.0",
            EnvStatusKind::Ready,
            Some(SourceMode::System),
            SourceMode::System,
            Some("C:/Program Files/Git/cmd/git.exe"),
            None,
            None,
        ),
        dep(
            "bash",
            Some("5.2.37"),
            "",
            EnvStatusKind::Ready,
            Some(SourceMode::System),
            SourceMode::Auto,
            Some("C:/Program Files/Git/bin/bash.exe"),
            None,
            None,
        ),
        dep(
            "cef",
            None,
            "158.1.0",
            EnvStatusKind::Invalid,
            None,
            SourceMode::Custom,
            None,
            Some("missing required CEF file: Adlo Browser Engine/libcef.dll"),
            Some("D:/tools/cef-158.1.0"),
        ),
        dep(
            "dsh",
            None,
            "",
            EnvStatusKind::Missing,
            None,
            SourceMode::Host,
            None,
            Some("dsh is not installed from the host source"),
            None,
        ),
        dep(
            "opencode",
            Some("1.4.0"),
            "",
            EnvStatusKind::Ready,
            Some(SourceMode::System),
            SourceMode::Auto,
            Some("C:/Users/demo/.local/bin/opencode.exe"),
            None,
            None,
        ),
    ];
    let tasks = if with_task {
        vec![EnvTask {
            id: "fixture-dsh-task".to_string(),
            dep: "dsh".to_string(),
            action: TaskAction::Install,
            status: TaskStatus::Running,
            progress: 0.62,
            error: None,
            attempt: 1,
        }]
    } else {
        Vec::new()
    };
    (deps, tasks)
}

fn fixture_environment(state: &mut AppState, with_task: bool) {
    let (deps, tasks) = fixture_deps(with_task);
    state.environment = EnvironmentUiState {
        loading: false,
        deps,
        tasks,
        error: None,
        row_errors: BTreeMap::new(),
        drafts: BTreeMap::new(),
        source_menu_open: None,
        wizard: WizardState {
            required: false,
            completed: true,
            dismissed: false,
        },
        wizard_visible: false,
        wizard_initialized: true,
        suppress_wizard_autoshow: true,
        wizard_run: WizardRunState::default(),
        last_copied: None,
    };
    state.environment.sync_drafts();
}

fn hide_wizard(state: &mut AppState) {
    state.environment.wizard_visible = false;
    state.environment.wizard_initialized = true;
    state.environment.suppress_wizard_autoshow = true;
}

/// M0 connection scene. With no server it shows a deterministic connected
/// fixture; with `ADLO_SERVER_URL` set, setup replaces it with real health.
pub fn scene_base(state: &mut AppState) {
    fixture_connected(state);
    state.screen = Screen::Base;
    hide_wizard(state);
    state.environment.loading = false;
}

/// Component gallery in either `--theme light|dark`.
pub fn scene_gallery(state: &mut AppState) {
    state.screen = Screen::Gallery;
    fixture_connected(state);
}

/// M1 shell skeleton.
pub fn scene_shell(state: &mut AppState) {
    state.screen = Screen::Shell;
    fixture_connected(state);
    hide_wizard(state);
    state.environment.loading = false;
    state.shell = Default::default();
}

/// R2a Files tool fixture: a real-shape workspace tree with one preloaded
/// directory; the tree is still collapsed initially so the expand script works.
pub fn scene_files(state: &mut AppState) {
    scene_shell(state);
    state.shell.active_tool = ToolId::Files;
    state.files.current = Some(WorkspaceMeta {
        id: "workspace-demo".into(),
        path: "E:/workspaces/adlo-demo".into(),
        root_path: "E:/workspaces/adlo-demo".into(),
        name: "adlo-demo".into(),
        created_at: 1,
        updated_at: 1,
        last_opened_at: 1,
    });
    state.files.root_children = vec![
        WorkspaceTreeNode {
            path: "src".into(),
            name: "src".into(),
            kind: "directory".into(),
            children: Vec::new(),
        },
        WorkspaceTreeNode {
            path: "tests".into(),
            name: "tests".into(),
            kind: "directory".into(),
            children: Vec::new(),
        },
        WorkspaceTreeNode {
            path: "Cargo.toml".into(),
            name: "Cargo.toml".into(),
            kind: "file".into(),
            children: Vec::new(),
        },
        WorkspaceTreeNode {
            path: "README.md".into(),
            name: "README.md".into(),
            kind: "file".into(),
            children: Vec::new(),
        },
    ];
    state.files.expanded_children.insert(
        "src".into(),
        vec![
            WorkspaceTreeNode {
                path: "src/lib.rs".into(),
                name: "lib.rs".into(),
                kind: "file".into(),
                children: Vec::new(),
            },
            WorkspaceTreeNode {
                path: "src/main.rs".into(),
                name: "main.rs".into(),
                kind: "file".into(),
                children: Vec::new(),
            },
        ],
    );
    state.files.loaded = true;
}

/// R2b search result fixture. Runtime results come from real workspace search.
pub fn scene_files_search(state: &mut AppState) {
    scene_files(state);
    state.files.selected = Some("src/main.rs".into());
    state.files.navigator_mode = FilesNavigatorMode::Search;
    state.files.search = rune::TextEdit::new("main");
    state.files.search_mode = FilesSearchMode::Content;
    state.files.search_match_case = false;
    state.files.content_hits = Some(WorkspaceSearchResponse {
        hits: vec![
            WorkspaceSearchHit {
                path: "src/main.rs".into(),
                line: 1,
                preview: "fn main() {".into(),
            },
            WorkspaceSearchHit {
                path: "src/lib.rs".into(),
                line: 12,
                preview: "pub fn main_entry() {}".into(),
            },
        ],
        has_more: false,
    });
    let document = WorkspaceFileDocument {
        path: "src/main.rs".into(),
        content: "fn main() {\n    println!(\"adlo workspace\");\n}\n".into(),
        last_modified_at: 1,
    };
    state.files.editor = Some(FileEditor::from_document(&document));
    state.files.document = Some(document);
}

/// R2c editable document fixture.
pub fn scene_files_preview(state: &mut AppState) {
    scene_files(state);
    state.files.selected = Some("src/main.rs".into());
    let document = WorkspaceFileDocument {
        path: "src/main.rs".into(),
        content: "fn main() {\n    println!(\"adlo workspace\");\n}\n".into(),
        last_modified_at: 1,
    };
    state.files.editor = Some(FileEditor::from_document(&document));
    state.files.document = Some(document);
}

/// R2b outline fixture for deterministic visual coverage.
pub fn scene_files_outline(state: &mut AppState) {
    scene_files(state);
    state.files.selected = Some("src/main.rs".into());
    state.files.outline = Some((
        "src/main.rs".into(),
        vec![
            WorkspaceOutlineItem {
                id: "line-1".into(),
                label: "main".into(),
                kind: "function".into(),
                line: 1,
            },
            WorkspaceOutlineItem {
                id: "line-8".into(),
                label: "WorkspacePreview".into(),
                kind: "struct".into(),
                line: 8,
            },
        ],
    ));
}

/// R2c2b Markdown preview fixture with headings, list and fenced code.
pub fn scene_files_markdown_preview(state: &mut AppState) {
    scene_files(state);
    state.files.selected = Some("README.md".into());
    state.files.preview_mode = true;
    let document = WorkspaceFileDocument {
        path: "README.md".into(),
        content: "# Adlo 工作区\n\n这是一个 **Markdown** 预览示例。\n\n## 功能\n\n- 文件树\n- 搜索\n\n| 文件 | 类型 |\n| --- | --- |\n| README.md | Markdown |\n\n```rust\nfn main() {\n    println!(\"preview\");\n}\n```\n".into(),
        last_modified_at: 1,
    };
    state.files.editor = Some(FileEditor::from_document(&document));
    state.files.document = Some(document);
}

/// R2c2c image-preview fixture. Runtime pixels come from workspace media bytes.
pub fn scene_files_image_preview(state: &mut AppState) {
    scene_files(state);
    state.files.root_children.push(WorkspaceTreeNode {
        path: "logo.png".into(),
        name: "logo.png".into(),
        kind: "file".into(),
        children: Vec::new(),
    });
    state.files.selected = Some("logo.png".into());
    state.files.preview_mode = true;
    let image = image::RgbaImage::from_fn(320, 180, |x, y| {
        image::Rgba([(x * 255 / 320) as u8, (y * 255 / 180) as u8, 160, 255])
    });
    let pixels = rune::Pixels::from_rgba(320, 180, image.into_raw());
    state.files.media_preview = Some(("logo.png".into(), pixels));
}

/// R3a Changes fixture: deterministic Git snapshot with every status class.
/// Runtime values still come from the real `/workspace/git/status` endpoint.
pub fn scene_changes(state: &mut AppState) {
    scene_files(state);
    state.shell.active_tool = ToolId::Changes;
    let snapshot = GitSnapshot {
        is_repo: true,
        branch: Some("main".into()),
        head: Some("a1b2c3d".into()),
        ahead: None,
        behind: None,
        staged: vec!["src/lib.rs".into(), "README.md".into()],
        unstaged: vec!["src/main.rs".into(), "README.md".into()],
        untracked: vec!["notes/todo.md".into(), "scratch.txt".into()],
        conflicts: vec!["Cargo.lock".into()],
        captured_at: 1,
    };
    let generation = state.changes.generation;
    assert!(state.changes.apply_status(snapshot, generation));
    state.changes.expanded.insert("src".into());
    state.changes.expanded.insert("notes".into());
}

/// R3b diff fixture. Runtime copies still come from `/workspace/change-preview`.
pub fn scene_changes_diff(state: &mut AppState) {
    scene_changes(state);
    state.changes.select_file("README.md".into());
    let generation = state.changes.begin_preview_request(false);
    assert!(state.changes.apply_preview(
        WorkspaceChangePreview {
            path: "README.md".into(),
            change_kind: adlo_protocol::WorkspaceChangeKind::Modified,
            status: adlo_protocol::WorkspaceChangeStatus::Modified,
            base_exists: true,
            current_exists: true,
            base_content: "# Adlo 工作区\n\n旧的一行\n\n## 功能\n\n- 文件树\n".into(),
            current_content:
                "# Adlo 工作区\n\n更新的一行\n\n## 功能\n\n- 文件树\n- 变更面板\n".into(),
        },
        generation,
    ));
}

/// R3c commit dialog fixture. The form is local UI state only.
pub fn scene_changes_commit(state: &mut AppState) {
    scene_changes_diff(state);
    state.changes.commit_open = true;
    state.changes.commit_message = rune::TextEdit::new("完善变更面板");
    state.changes.commit_stage_all = false;
    state.changes.commit_error = None;
    state.changes.action_error = None;
}

/// R3c destructive-discard confirmation fixture. Nothing is modified here.
pub fn scene_changes_discard_file(state: &mut AppState) {
    scene_changes_diff(state);
    state.changes.discard_file_confirm = Some("src/main.rs".into());
    state.changes.action_error = None;
}

/// R4a terminal fixture. Real PTY output still comes from `/api/v1/pty/*`.
pub fn scene_terminal(state: &mut AppState) {
    scene_shell(state);
    state.shell.active_tool = ToolId::Terminal;
    state.files.current = Some(WorkspaceMeta {
        id: "workspace-demo".into(),
        path: "E:/workspaces/adlo-demo".into(),
        root_path: "E:/workspaces/adlo-demo".into(),
        name: "adlo-demo".into(),
        created_at: 1,
        updated_at: 1,
        last_opened_at: 1,
    });
    state.terminal.sessions = vec![
        TerminalSessionInfo {
            session_id: "term-fixture".into(),
            shell: "powershell".into(),
            cwd: "E:/workspaces/adlo-demo".into(),
            cols: 48,
            rows: 32,
            running: true,
            exit_code: None,
        },
        TerminalSessionInfo {
            session_id: "term-fixture-2".into(),
            shell: "powershell".into(),
            cwd: "E:/workspaces/adlo-demo".into(),
            cols: 48,
            rows: 32,
            running: true,
            exit_code: None,
        },
    ];
    state.terminal.active_session_id = Some("term-fixture".into());
    let mut lines = vec![
        "Adlo Terminal".to_string(),
        "PS E:\\workspaces\\adlo-demo> echo hello".to_string(),
        "hello".to_string(),
        "PS E:\\workspaces\\adlo-demo> git status".to_string(),
        "On branch main".to_string(),
        "nothing to commit, working tree clean".to_string(),
        "PS E:\\workspaces\\adlo-demo> ".to_string(),
    ];
    while lines.len() < 32 {
        lines.push(String::new());
    }
    state.terminal.snapshots.insert(
        "term-fixture".into(),
        TerminalSnapshot {
            session_id: "term-fixture".into(),
            revision: 1,
            running: true,
            exit_code: None,
            cols: 48,
            rows: 32,
            lines,
            scrollback: Vec::new(),
            cursor_row: 6,
            cursor_col: 29,
            ..Default::default()
        },
    );
    let mut second_lines = vec![
        "Adlo Terminal".to_string(),
        "PS E:\\workspaces\\adlo-demo> echo second session".to_string(),
        "second session".to_string(),
        "PS E:\\workspaces\\adlo-demo> ".to_string(),
    ];
    while second_lines.len() < 32 {
        second_lines.push(String::new());
    }
    state.terminal.snapshots.insert(
        "term-fixture-2".into(),
        TerminalSnapshot {
            session_id: "term-fixture-2".into(),
            revision: 1,
            running: true,
            exit_code: None,
            cols: 48,
            rows: 32,
            lines: second_lines,
            scrollback: Vec::new(),
            cursor_row: 3,
            cursor_col: 25,
            ..Default::default()
        },
    );
    state.terminal.auto_started = true;
}

/// R4b terminal profile menu fixture: detected shell list with the selector
/// menu open. The scene stays offline; real detection is exercised live.
pub fn scene_terminal_profile_menu(state: &mut AppState) {
    scene_terminal(state);
    if let Some(current) = state.files.current.clone() {
        state.files.workspaces = vec![
            current,
            WorkspaceMeta {
                id: "workspace-second".into(),
                path: "E:/workspaces/second".into(),
                root_path: "E:/workspaces/second".into(),
                name: "second".into(),
                created_at: 1,
                updated_at: 1,
                last_opened_at: 1,
            },
        ];
    }
    state.terminal.profiles_loaded = true;
    state.terminal.available_profiles = vec![
        "powershell".into(),
        "pwsh".into(),
        "cmd".into(),
        "wsl:Ubuntu-26.04".into(),
    ];
    state.terminal.wsl_injected_profiles = vec![InjectedWslProfile {
        name: "Ubuntu-26.04".into(),
        version: Some(2),
        status: WslProfileStatus::Active,
        in_menus: true,
    }];
    state.terminal.selector_menu_open = true;
}

/// R4b terminal more menu fixture: display toggles, font controls and the
/// kill/restart action are shown above a real active session.
pub fn scene_terminal_more_menu(state: &mut AppState) {
    scene_terminal(state);
    state.terminal.more_menu_open = true;
    state.terminal.more_menu_host = Some("terminal".into());
}

/// R4b scrollback fixture: rows above the visible screen are kept as history
/// ahead of the live screen lines. `stick_bottom` shows the bottom at rest.
pub fn scene_terminal_scrollback(state: &mut AppState) {
    scene_terminal(state);
    if let Some(snapshot) = state.terminal.snapshots.get_mut("term-fixture") {
        snapshot.scrollback = (1..=40)
            .map(|index| format!("history line {index:02}"))
            .collect();
    }
}

/// R4b terminal search fixture: history rows plus the visible screen contain
/// repeated case-sensitive terms; the current hit sits inside the visible area.
pub fn scene_terminal_search(state: &mut AppState) {
    scene_terminal_scrollback(state);
    if let Some(snapshot) = state.terminal.snapshots.get_mut("term-fixture") {
        for (index, line) in snapshot.scrollback.iter_mut().enumerate() {
            if index % 8 == 5 {
                *line = format!("history line {:02}  search target", index + 1);
            }
        }
        if let Some(line) = snapshot.lines.get_mut(1) {
            *line = "search target in the live screen".into();
        }
        snapshot.revision += 1;
    }
    state.terminal.search_open = true;
    state.terminal.search_host = Some("terminal".into());
    state.terminal.search_input = rune::TextEdit::new("search target");
    state.terminal.search_index_query = "search target".into();
    state.terminal.search_current = 4;
}

/// R4b tab context menu fixture: the first session's right-click menu is open.
pub fn scene_terminal_tab_menu(state: &mut AppState) {
    scene_terminal(state);
    state.terminal.tab_menu = Some(crate::features::terminal::TerminalTabMenu {
        session_id: "term-fixture".into(),
        x: 912.0,
        y: 200.0,
    });
}

/// R4b terminal directory group menu fixture: the workspace group exposes its
/// actions and the default-profile submenu with the workspace default checked.
pub fn scene_terminal_group_menu(state: &mut AppState) {
    scene_terminal(state);
    state.terminal.profiles_loaded = true;
    state.terminal.available_profiles = vec![
        "powershell".into(),
        "pwsh".into(),
        "cmd".into(),
        "wsl:Ubuntu-26.04".into(),
    ];
    state.terminal.wsl_injected_profiles = vec![InjectedWslProfile {
        name: "Ubuntu-26.04".into(),
        version: Some(2),
        status: WslProfileStatus::Active,
        in_menus: true,
    }];
    state
        .terminal
        .workspace_default_profiles
        .insert("workspace-demo".into(), "powershell".into());
    state.terminal.group_menu = Some(crate::features::terminal::TerminalGroupMenu {
        group: "adlo-demo".into(),
        workspace_id: Some("workspace-demo".into()),
        anchor: "terminal-group-more-1".into(),
        pointer: None,
        default_submenu_open: true,
        default_submenu_hide_at: None,
    });
}

/// R4b workspace removal confirmation fixture, layered over the terminal
/// workspace group that opened it.
pub fn scene_workspace_remove_confirm(state: &mut AppState) {
    scene_terminal(state);
    state.files.workspace_remove_confirm = Some("workspace-demo".into());
}

/// R4b inline rename fixture: the first session directory row is in edit mode.
pub fn scene_terminal_rename(state: &mut AppState) {
    scene_terminal(state);
    state.terminal.renaming_session_id = Some("term-fixture".into());
    state.terminal.rename_input = rune::TextEdit::new("Build shell");
}

/// R4b center-terminal fixture: right panel remains on Files while the active
/// center tab hosts its own PTY tab, independent from the two panel sessions.
pub fn scene_center_terminal(state: &mut AppState) {
    scene_terminal(state);
    state.terminal.sessions.push(TerminalSessionInfo {
        session_id: "term-center-fixture".into(),
        shell: "powershell".into(),
        cwd: "E:/workspaces/adlo-demo".into(),
        cols: 48,
        rows: 32,
        running: true,
        exit_code: None,
    });
    let mut center_lines = vec![
        "Adlo Center Terminal".to_string(),
        "PS E:\\workspaces\\adlo-demo> echo center session".to_string(),
        "center session".to_string(),
        "PS E:\\workspaces\\adlo-demo> ".to_string(),
    ];
    while center_lines.len() < 32 {
        center_lines.push(String::new());
    }
    state.terminal.snapshots.insert(
        "term-center-fixture".into(),
        TerminalSnapshot {
            session_id: "term-center-fixture".into(),
            revision: 1,
            running: true,
            exit_code: None,
            cols: 48,
            rows: 32,
            lines: center_lines,
            scrollback: Vec::new(),
            cursor_row: 3,
            cursor_col: 25,
            ..Default::default()
        },
    );
    state
        .terminal
        .center_sessions
        .insert("term-center-fixture".into());
    state.shell.active_tool = ToolId::Files;
    state.shell.center_tabs = vec![CenterTab {
        id: "center-terminal".into(),
        kind: CenterTabKind::Terminal,
        ref_id: Some("term-center-fixture".into()),
    }];
    state.shell.center_active_tab_id = Some("center-terminal".into());
}

/// R4b center-terminal chooser fixture: the entry page converted the launcher
/// to a center terminal tab and the terminal type/workspace chooser is shown.
pub fn scene_center_terminal_chooser(state: &mut AppState) {
    scene_terminal(state);
    state.shell.active_tool = ToolId::Files;
    state.shell.center_tabs = vec![CenterTab {
        id: "center-terminal".into(),
        kind: CenterTabKind::Terminal,
        ref_id: None,
    }];
    state.shell.center_active_tab_id = Some("center-terminal".into());
    state.terminal.center_chooser_open = true;
}

/// R4b center-terminal split fixture: the center tab owns two real-shape PTY
/// panes side by side, with focus on the right pane.
pub fn scene_terminal_split(state: &mut AppState) {
    use crate::features::terminal::{PaneNode, PaneOrientation};

    scene_center_terminal(state);
    state.terminal.sessions.push(TerminalSessionInfo {
        session_id: "term-split-fixture-2".into(),
        shell: "powershell".into(),
        cwd: "E:/workspaces/adlo-demo".into(),
        cols: 48,
        rows: 32,
        running: true,
        exit_code: None,
    });
    let mut lines = vec![
        "Adlo Split Terminal".to_string(),
        "PS E:\\workspaces\\adlo-demo> echo right pane".to_string(),
        "right pane".to_string(),
        "PS E:\\workspaces\\adlo-demo> ".to_string(),
    ];
    while lines.len() < 32 {
        lines.push(String::new());
    }
    state.terminal.snapshots.insert(
        "term-split-fixture-2".into(),
        TerminalSnapshot {
            session_id: "term-split-fixture-2".into(),
            revision: 1,
            running: true,
            exit_code: None,
            cols: 48,
            rows: 32,
            lines,
            scrollback: Vec::new(),
            cursor_row: 3,
            cursor_col: 25,
            ..Default::default()
        },
    );
    state
        .terminal
        .center_sessions
        .insert("term-split-fixture-2".into());
    state.terminal.tab_panes.insert(
        "term-center-fixture".into(),
        vec!["term-center-fixture".into(), "term-split-fixture-2".into()],
    );
    state
        .terminal
        .pane_active
        .insert("term-center-fixture".into(), "term-split-fixture-2".into());
    state.terminal.tab_layouts.insert(
        "term-center-fixture".into(),
        PaneNode::Split {
            orientation: PaneOrientation::Row,
            ratio: 0.5,
            first: Box::new(PaneNode::Leaf("term-center-fixture".into())),
            second: Box::new(PaneNode::Leaf("term-split-fixture-2".into())),
        },
    );
    // Deterministic measurement for the 1280x800 fixture: the center terminal
    // body spans x=180..900 and y=67..800. Headless scene/golden rendering
    // settles in one frame, while live hosts receive the same rect from
    // on_layout.
    state
        .terminal
        .split_rects
        .insert("term-center-fixture".into(), [0.0, 0.0, 720.0, 733.0]);
}

/// R4b free-layout fixture: the split center terminal has switched to free
/// mode, with the two equal-derived pane rectangles and eight resize handles.
pub fn scene_terminal_split_free(state: &mut AppState) {
    scene_terminal_split(state);
    state.terminal.set_layout_mode(
        "term-center-fixture",
        crate::features::terminal::PaneLayoutMode::Free,
    );
}

/// R4b custom layout card fixture: the equal split center tab shows the
/// minimap with one-character pane labels and distinct identity colors.
pub fn scene_terminal_layout_card(state: &mut AppState) {
    scene_terminal_split(state);
    state
        .terminal
        .ensure_pane_color("term-center-fixture", "term-center-fixture");
    state
        .terminal
        .ensure_pane_color("term-center-fixture", "term-split-fixture-2");
    state
        .terminal
        .pane_labels
        .insert("term-center-fixture".into(), "L".into());
    state
        .terminal
        .pane_labels
        .insert("term-split-fixture-2".into(), "R".into());
    state
        .terminal
        .toggle_layout_card("center-terminal", "term-center-fixture");
}

/// R4b custom layout card swap fixture: the first tile is selected and the
/// confirm/revert/cancel row is visible.
pub fn scene_terminal_layout_card_swap(state: &mut AppState) {
    scene_terminal_layout_card(state);
    state.terminal.layout_card.swap_mode = true;
    state
        .terminal
        .layout_card
        .selected
        .push("term-center-fixture".into());
}

/// R4b add-pane keyboard menu fixture: the center terminal shows the four
/// direction choices anchored under its toolbar button.
pub fn scene_terminal_add_pane_menu(state: &mut AppState) {
    scene_terminal_split(state);
    state.terminal.close_more_menu();
    state.terminal.close_tab_menu();
    state.terminal.selector_menu_open = false;
    state.terminal.add_pane_hover = None;
    state.terminal.add_pane_menu_host = Some("center-terminal".into());
}

/// R4b add-pane hover fixture: hovering the left wedge of the center add
/// button shows its directional tooltip while the split layout stays idle.
pub fn scene_terminal_add_pane_tooltip(state: &mut AppState) {
    scene_center_terminal(state);
    state.terminal.close_more_menu();
    state.terminal.close_tab_menu();
    state.terminal.selector_menu_open = false;
    state.terminal.add_pane_menu_host = None;
    state.terminal.add_pane_hover = Some((
        "center-terminal".into(),
        "left".into(),
        [0.0, 0.0, 28.0, 28.0],
    ));
}

/// R1 left-bar fixture with real-shape clipboard and sysmon payloads. This is
/// deterministic test data only; production entries come from the server.
pub fn scene_leftbar(state: &mut AppState) {
    scene_shell(state);
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_millis() as i64)
        .unwrap_or(0);
    let item = |id: &str, kind: ClipboardKind, content: Option<&str>, at: i64| ClipboardItem {
        id: id.into(),
        kind,
        content: content.map(str::to_string),
        digest: None,
        image_width: (kind == ClipboardKind::Image).then_some(1280),
        image_height: (kind == ClipboardKind::Image).then_some(720),
        image_bytes: (kind == ClipboardKind::Image).then_some(48_000),
        source_app: None,
        created_at: at,
    };
    state.clipboard.items = vec![
        item(
            "clip-1",
            ClipboardKind::Text,
            Some("Alpha Beta 这是一个可编辑的文本条目"),
            now,
        ),
        item("clip-2", ClipboardKind::Image, None, now - 120_000),
        item(
            "clip-3",
            ClipboardKind::Html,
            Some("Rich text sample"),
            now - 3_600_000,
        ),
        item(
            "clip-4",
            ClipboardKind::Rtf,
            Some("RTF sample"),
            now - 86_400_000,
        ),
    ];
    let image = image::RgbaImage::from_fn(640, 360, |x, y| {
        image::Rgba([
            40u8.saturating_add((x / 6) as u8),
            110u8.saturating_add((y / 4) as u8),
            200,
            255,
        ])
    });
    let pixels = rune::Pixels::from_rgba(640, 360, image.into_raw());
    state
        .clipboard
        .thumbnails
        .insert("clip-2".into(), pixels.clone());
    state.clipboard.full_images.insert("clip-2".into(), pixels);
    state.clipboard.loaded = true;
    state.clipboard.visible_count = 30;
    state.sysmon.snapshot = Some(SystemSnapshot {
        cpu_total: 42.0,
        cpu_per_core: vec![40.0, 44.0, 42.0, 42.0],
        memory_used: 8 * 1024 * 1024 * 1024,
        memory_total: 32 * 1024 * 1024 * 1024,
        swap_used: 512 * 1024 * 1024,
        swap_total: 4 * 1024 * 1024 * 1024,
        disks: vec![DiskStat {
            mount: "C:".into(),
            total: 512 * 1024 * 1024 * 1024,
            available: 256 * 1024 * 1024 * 1024,
        }],
        networks: vec![NetStat {
            name: "Ethernet".into(),
            rx_bps: 12_000,
            tx_bps: 4_000,
        }],
        processes: vec![ProcessStat {
            pid: 4242,
            name: "adlo".into(),
            cpu_usage: 12.5,
            memory: 128 * 1024 * 1024,
        }],
        uptime_secs: 7_320,
    });
    state.sysmon.loading = false;
    state.shell.sysmon_collapsed = true;
}

/// Settings General scene.
pub fn scene_settings_general(state: &mut AppState) {
    state.screen = Screen::Shell;
    fixture_connected(state);
    state.shell.active_tool = ToolId::Settings;
    state.shell.settings_group = SettingsGroup::General;
    fixture_environment(state, false);
}

/// Settings Environment scene with six rows, CEF error, custom input and a
/// running task.
pub fn scene_settings_environment(state: &mut AppState) {
    state.screen = Screen::Shell;
    fixture_connected(state);
    state.shell.active_tool = ToolId::Settings;
    state.shell.settings_group = SettingsGroup::Environment;
    fixture_environment(state, true);
    if let Some(draft) = state.environment.drafts.get_mut("cef") {
        draft.text = "D:/tools/cef-158.1.0".to_string();
    }
}

/// Settings · Terminal · WSL distributions with detected, injected, duplicate
/// and stale entries so the complete row/badge/control states are smoke-tested.
pub fn scene_settings_terminal_wsl(state: &mut AppState) {
    state.screen = Screen::Shell;
    fixture_connected(state);
    state.shell.active_tool = ToolId::Settings;
    state.shell.settings_group = SettingsGroup::Terminal;
    state.terminal.wsl_detection_result = Some(WslDetectionResult {
        supported: true,
        distros: vec![
            WslDistroInfo {
                name: "Ubuntu 24.04".to_string(),
                version: 2,
                is_default: true,
                duplicate_count: 1,
            },
            WslDistroInfo {
                name: "Ubuntu-22.04".to_string(),
                version: 2,
                is_default: false,
                duplicate_count: 1,
            },
            WslDistroInfo {
                name: "Legacy".to_string(),
                version: 1,
                is_default: false,
                duplicate_count: 2,
            },
        ],
    });
    state.terminal.wsl_injected_profiles = vec![
        InjectedWslProfile {
            name: "Ubuntu 24.04".to_string(),
            version: Some(2),
            status: WslProfileStatus::Active,
            in_menus: true,
        },
        InjectedWslProfile {
            name: "Legacy".to_string(),
            version: Some(1),
            status: WslProfileStatus::Active,
            in_menus: false,
        },
        InjectedWslProfile {
            name: "Debian".to_string(),
            version: Some(2),
            status: WslProfileStatus::Deleted,
            in_menus: false,
        },
    ];
}

/// Settings · Terminal · WSL before the user has requested detection.
pub fn scene_settings_terminal_wsl_empty(state: &mut AppState) {
    state.screen = Screen::Shell;
    fixture_connected(state);
    state.shell.active_tool = ToolId::Settings;
    state.shell.settings_group = SettingsGroup::Terminal;
}

/// First-run wizard scene (fresh data root semantics, mixed statuses and
/// failed summary).
pub fn scene_wizard(state: &mut AppState) {
    state.screen = Screen::Shell;
    fixture_connected(state);
    state.shell.active_tool = ToolId::Settings;
    state.shell.settings_group = SettingsGroup::Environment;
    fixture_environment(state, false);
    let (mut deps, _) = fixture_deps(false);
    for dep in &mut deps {
        dep.mode = SourceMode::Auto;
        if dep.key == "git" {
            dep.status = EnvStatusKind::Missing;
            dep.version = None;
        }
        dep.effective = match dep.status {
            EnvStatusKind::Ready => Some(SourceMode::System),
            _ => None,
        };
        if dep.status != EnvStatusKind::Ready {
            dep.path = None;
            dep.error = Some(format!(
                "{} is not installed; the host install source is unavailable",
                dep.key
            ));
        }
    }
    let tasks = vec![
        EnvTask {
            id: "fixture-git-task".to_string(),
            dep: "git".to_string(),
            action: TaskAction::Install,
            status: TaskStatus::Failed,
            progress: 0.25,
            error: Some("host install source unavailable for git".to_string()),
            attempt: 1,
        },
        EnvTask {
            id: "fixture-cef-task".to_string(),
            dep: "cef".to_string(),
            action: TaskAction::Install,
            status: TaskStatus::Cancelled,
            progress: 0.1,
            error: None,
            attempt: 1,
        },
    ];
    state.environment = EnvironmentUiState {
        loading: false,
        deps,
        tasks,
        error: None,
        row_errors: BTreeMap::new(),
        drafts: BTreeMap::new(),
        source_menu_open: None,
        wizard: WizardState {
            required: true,
            completed: false,
            dismissed: false,
        },
        wizard_visible: true,
        wizard_initialized: true,
        suppress_wizard_autoshow: false,
        wizard_run: WizardRunState {
            running: false,
            awaiting_dep: None,
            awaiting_task_id: None,
            attempted: vec!["git".into(), "cef".into()],
            failed: vec!["git".into(), "cef".into()],
            error: None,
        },
        last_copied: None,
    };
    state.environment.sync_drafts();
}

/// A wizard scene where some dependencies are already ready (used by tests).
pub fn fixture_all_ready(state: &mut AppState) {
    let (mut deps, _) = fixture_deps(false);
    for dep in &mut deps {
        dep.status = EnvStatusKind::Ready;
        dep.error = None;
        dep.effective = Some(SourceMode::System);
    }
    state.environment.deps = deps;
    state.environment.tasks.clear();
    state.environment.sync_drafts();
}

#[allow(dead_code)]
fn _six_keys() -> [&'static str; 6] {
    ENV_DEP_KEYS
}
