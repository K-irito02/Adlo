#![forbid(unsafe_code)]

//! Adlo shell skeleton on Rune (Slice 4).
//!
//! Shared source renders on desktop and `wasm32`; the shell talks to the local
//! `adl-server` over HTTP (`/health`, `/env/status`, `/env/install`,
//! `/env/recheck`, `/env/select-source`) and exposes the first-run wizard
//! (node → git → bash → cef → dsh → opencode) plus the read-only CEF row in
//! environment settings.

mod background_asset;
mod browser;
mod commands;
mod components;
mod default_browser;
mod editor;
mod editor_ui;
mod git_vis;
mod git_vis_ui;
mod harness;
mod harness_ui;
mod i18n;
mod i18n_catalog;
mod media_session;
mod model;
mod patch;
mod patch_ui;
mod periph;
mod periph_ui;
mod port_scan;
mod settings_ui;
mod shell;
mod single_instance;
mod terminal;
mod terminal_ui;
mod theme;
mod transport;
mod update;
mod workspace;
mod workspace_events;
mod workspace_ui;

use browser::{
    BookmarkView, BrowserClient, BrowserState, BrowserTabView, DownloadEntry, EngineLaunch,
    HistoryView, SiteRuleView,
};
use commands::{CommandId, command_for, display_shortcut, step_zoom};
use components::{
    ICON_ACTIVITY, ICON_CLIPBOARD, ICON_CLOSE, ICON_FILES, ICON_FOLDER_PLUS, ICON_GIT_FORK,
    ICON_GLOBE, ICON_MENU, ICON_PANEL_LEFT, ICON_PANEL_RIGHT, ICON_PANELS_COLLAPSE,
    ICON_PANELS_EXPAND, ICON_PLUG, ICON_SETTINGS, ICON_TERMINAL, icon_button, panel_card,
    toast_card,
};
use editor::EditorState;
use i18n::Lang;
use model::*;
#[cfg(target_arch = "wasm32")]
use rune::AppHandle;
#[cfg(not(target_arch = "wasm32"))]
use rune::Latest;
use rune::tok::type_;
use rune::{
    AppSpec, Color, Cx, El, Key, KeyEvent, SurfaceFit, TextEdit, Titlebar, Tx, col, el, icon, row,
    text_input,
};
use shell::{CenterTabKind, SettingsGroup, ShellState, ToastKind, ToolId};
use std::collections::VecDeque;
use terminal_ui::TerminalManager;
use theme::{SIDEBAR_COLLAPSED_WIDTH, SIDEBAR_WIDTH, TITLEBAR_HEIGHT, Theme, ThemeMode};
use transport::{Op, WorkspaceOp, WorkspaceUpdate};
use workspace::{
    FileDocument, FileNode, GitView, OutlineItem, RecentWorkspace, SelectedFile, TreeNode,
    WorkspaceDialog, WorkspaceState, WorkspaceView, dir_key,
};

const DEFAULT_TITLE: &str = "Adlo";

fn text(value: impl Into<String>) -> El {
    rune::text(i18n::tr_live(&value.into()))
}

fn raw_text(value: impl Into<String>) -> El {
    let rendered: String = value.into();
    rune::text(i18n::tr_live(&rendered))
}

pub(crate) fn dynamic_text(value: impl Into<String>) -> El {
    rune::text(value.into())
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
enum Status {
    #[default]
    Unconfigured,
    Loading,
    Ready(Box<Snapshot>),
    Error(String),
}

#[cfg(not(target_arch = "wasm32"))]
type PdfRenderOutput = (String, String, u32, Result<(u32, u32, Vec<u8>), String>);

struct State {
    base_url: Option<String>,
    status: Status,
    shell: ShellState,
    theme_mode: ThemeMode,
    lang: Lang,
    zoom: f32,
    workspace: WorkspaceState,
    editor: EditorState,
    workspace_queue: VecDeque<WorkspaceOp>,
    workspace_inflight: bool,
    workspace_events_last_gen: u64,
    #[cfg(not(target_arch = "wasm32"))]
    workspace_events: Option<workspace_events::WorkspaceEventsClient>,
    busy: Option<String>,
    last_error: Option<(String, String)>,
    last_message: Option<String>,
    waker: Option<rune::Waker>,
    terminals: TerminalManager,
    terminal_restored: bool,
    terminal_session_sig: Option<String>,
    wizard_state_restored: bool,
    git_vis: git_vis_ui::GitVisUiState,
    #[cfg(not(target_arch = "wasm32"))]
    git_vis_latest: Latest<(String, git_vis::GitVisBundle)>,
    harness: harness_ui::HarnessUiState,
    harness_queue: VecDeque<harness::HarnessOp>,
    harness_inflight: bool,
    #[cfg(not(target_arch = "wasm32"))]
    harness_latest: Latest<(harness::HarnessOp, harness::HarnessUpdate)>,
    dsh_port_conflict: Option<harness::DshPortConflict>,
    env_custom_input: TextEdit,
    env_report_open: bool,
    env_report_note: Option<String>,
    settings_search_input: TextEdit,
    settings_highlight: Option<String>,
    update_progress: Option<update::DownloadProgress>,
    patch_ui: patch_ui::PatchUiState,
    #[cfg(not(target_arch = "wasm32"))]
    patch_latest: Latest<(patch::PatchOp, patch::PatchUpdate)>,
    periph: periph_ui::PeripheralUiState,
    periph_queue: VecDeque<periph::PeripheralOp>,
    periph_inflight: bool,
    #[cfg(not(target_arch = "wasm32"))]
    periph_latest: Latest<(periph::PeripheralOp, periph::PeripheralUpdate)>,
    browser: Option<BrowserClient>,
    browser_fixture: Option<BrowserState>,
    browser_url_input: TextEdit,
    browser_last_gen: u64,
    browser_profile: String,
    browser_inspect: bool,
    browser_bookmarks_export: Option<String>,
    browser_bookmarks_export_note: Option<String>,
    browser_background_path: Option<String>,
    browser_background_note: Option<String>,
    browser_bookmarks_import_open: bool,
    browser_bookmarks_import_text: TextEdit,
    browser_cdp_method: TextEdit,
    browser_cdp_params: TextEdit,
    #[cfg(not(target_arch = "wasm32"))]
    latest: Latest<(Op, Result<Snapshot, String>)>,
    #[cfg(not(target_arch = "wasm32"))]
    workspace_latest: Latest<(WorkspaceOp, Result<WorkspaceUpdate, String>)>,
    #[cfg(not(target_arch = "wasm32"))]
    pdf_latest: Latest<PdfRenderOutput>,
    #[cfg(target_arch = "wasm32")]
    handle: AppHandle<State>,
    #[cfg(target_arch = "wasm32")]
    seq: u64,
}

impl State {
    #[cfg(not(target_arch = "wasm32"))]
    fn new(base_url: Option<String>) -> Self {
        let status = if base_url.is_some() { Status::Loading } else { Status::Unconfigured };
        Self {
            base_url,
            status,
            shell: ShellState::new(),
            theme_mode: ThemeMode::from_env(),
            lang: i18n::detect_lang(),
            zoom: 1.0,
            workspace: WorkspaceState::default(),
            editor: EditorState::default(),
            workspace_queue: VecDeque::new(),
            workspace_inflight: false,
            workspace_events_last_gen: 0,
            workspace_events: None,
            busy: None,
            last_error: None,
            last_message: None,
            waker: None,
            terminals: TerminalManager::default(),
            terminal_restored: false,
            terminal_session_sig: None,
            wizard_state_restored: false,
            git_vis: git_vis_ui::GitVisUiState::default(),
            git_vis_latest: Latest::default(),
            harness: harness_ui::HarnessUiState::default(),
            harness_queue: VecDeque::new(),
            harness_inflight: false,
            harness_latest: Latest::default(),
            dsh_port_conflict: None,
            env_custom_input: TextEdit::new(""),
            env_report_open: false,
            env_report_note: None,
            settings_search_input: TextEdit::new(""),
            settings_highlight: None,
            update_progress: None,
            patch_ui: patch_ui::PatchUiState::default(),
            patch_latest: Latest::default(),
            periph: periph_ui::PeripheralUiState::default(),
            periph_queue: VecDeque::new(),
            periph_inflight: false,
            periph_latest: Latest::default(),
            browser: None,
            browser_fixture: None,
            browser_url_input: TextEdit::new(""),
            browser_last_gen: 0,
            browser_profile: "shared".to_string(),
            browser_inspect: false,
            browser_bookmarks_export: None,
            browser_bookmarks_export_note: None,
            browser_background_path: None,
            browser_background_note: None,
            browser_bookmarks_import_open: false,
            browser_bookmarks_import_text: TextEdit::new(""),
            browser_cdp_method: TextEdit::new("Runtime.evaluate"),
            browser_cdp_params: TextEdit::new("{}"),
            latest: Latest::default(),
            workspace_latest: Latest::default(),
            pdf_latest: Latest::default(),
        }
    }

    #[cfg(target_arch = "wasm32")]
    fn new(base_url: Option<String>, handle: AppHandle<State>) -> Self {
        let status = if base_url.is_some() { Status::Loading } else { Status::Unconfigured };
        Self {
            base_url,
            status,
            shell: ShellState::new(),
            theme_mode: ThemeMode::from_env(),
            lang: i18n::detect_lang(),
            zoom: 1.0,
            workspace: WorkspaceState::default(),
            editor: EditorState::default(),
            workspace_queue: VecDeque::new(),
            workspace_inflight: false,
            workspace_events_last_gen: 0,
            busy: None,
            last_error: None,
            last_message: None,
            waker: None,
            terminals: TerminalManager::default(),
            terminal_restored: false,
            terminal_session_sig: None,
            wizard_state_restored: false,
            git_vis: git_vis_ui::GitVisUiState::default(),
            harness: harness_ui::HarnessUiState::default(),
            harness_queue: VecDeque::new(),
            harness_inflight: false,
            dsh_port_conflict: None,
            env_custom_input: TextEdit::new(""),
            env_report_open: false,
            env_report_note: None,
            settings_search_input: TextEdit::new(""),
            settings_highlight: None,
            update_progress: None,
            patch_ui: patch_ui::PatchUiState::default(),
            periph: periph_ui::PeripheralUiState::default(),
            periph_queue: VecDeque::new(),
            periph_inflight: false,
            browser: None,
            browser_fixture: None,
            browser_url_input: TextEdit::new(""),
            browser_last_gen: 0,
            browser_profile: "shared".to_string(),
            browser_inspect: false,
            browser_bookmarks_export: None,
            browser_bookmarks_export_note: None,
            browser_background_path: None,
            browser_background_note: None,
            browser_bookmarks_import_open: false,
            browser_bookmarks_import_text: TextEdit::new(""),
            browser_cdp_method: TextEdit::new("Runtime.evaluate"),
            browser_cdp_params: TextEdit::new("{}"),
            handle,
            seq: 0,
        }
    }

    fn snapshot(&self) -> Option<&Snapshot> {
        match &self.status {
            Status::Ready(snapshot) => Some(snapshot),
            _ => None,
        }
    }
}

/// Resolve the `adl-server` base URL from the shell environment.
fn resolve_server_url() -> Option<String> {
    if let Ok(url) = std::env::var("ADL_SERVER_URL") {
        let url = url.trim().trim_end_matches('/').to_string();
        if !url.is_empty() {
            return Some(url);
        }
    }
    let port = std::env::var("ADL_SERVER_PORT").ok()?;
    let port: u16 = port.trim().parse().ok()?;
    Some(format!("http://127.0.0.1:{port}"))
}

#[cfg(not(target_arch = "wasm32"))]
fn request_op(state: &mut State, op: Op) {
    if state.busy.is_some() {
        return;
    }
    let Some(base_url) = state.base_url.clone() else {
        state.status = Status::Unconfigured;
        return;
    };
    let initial = matches!(&op, Op::Probe { initial: true });
    if initial {
        state.status = Status::Loading;
    }
    state.busy = Some(op.busy_label());
    state.last_error = None;
    let previous = state.snapshot().cloned();
    state.latest.request((op, base_url, previous), |(op, base_url, previous)| {
        let result = transport::run_op(&base_url, &op, previous.as_ref());
        (op, result)
    });
}

#[cfg(target_arch = "wasm32")]
fn request_op(state: &mut State, op: Op) {
    if state.busy.is_some() {
        return;
    }
    let Some(base_url) = state.base_url.clone() else {
        state.status = Status::Unconfigured;
        return;
    };
    if matches!(&op, Op::Probe { initial: true }) {
        state.status = Status::Loading;
    }
    state.busy = Some(op.busy_label());
    state.last_error = None;
    state.seq = state.seq.wrapping_add(1);
    let (id, handle) = (state.seq, state.handle.clone());
    js_sys::futures::spawn_local(async move {
        let op_for_result = op.clone();
        let result = match &op {
            Op::Probe { .. } => transport::wasm_probe_snapshot(&base_url).await,
            Op::Recheck { dep } => transport::wasm_recheck(&base_url, dep.as_deref()).await,
            _ => Err("浏览器模式暂不支持环境安装/来源写入，请在桌面端执行".to_string()),
        };
        handle.update_if(move |state, tx| {
            if state.seq != id {
                return false;
            }
            apply_op_result(state, op_for_result.clone(), result);
            tx.instant();
            true
        });
    });
}

#[cfg(not(target_arch = "wasm32"))]
fn start_next_workspace_op(state: &mut State) {
    if state.workspace_inflight {
        return;
    }
    let Some(base_url) = state.base_url.clone() else {
        return;
    };
    let Some(op) = state.workspace_queue.pop_front() else {
        return;
    };
    state.workspace_inflight = true;
    state.workspace_latest.request((op, base_url), |(op, base_url)| {
        let result = transport::run_workspace_op(&base_url, &op);
        (op, result)
    });
}

fn request_workspace_op(state: &mut State, op: WorkspaceOp) {
    #[cfg(not(target_arch = "wasm32"))]
    {
        if state.base_url.is_none() {
            state.workspace.banner_error = Some(i18n::tr_status(&status_line(state)));
            return;
        }
        state.workspace.loading = true;
        state.last_message = Some(op.busy_label().to_string());
        state.workspace_queue.push_back(op);
        start_next_workspace_op(state);
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _ = op;
        state.workspace.banner_error =
            Some(i18n::t_lang(state.lang, "settingsAgentDesktopOnlyHint"));
    }
}

#[cfg(not(target_arch = "wasm32"))]
const WIZARD_STATE_FILE: &str = "first-run-wizard.json";

#[cfg(not(target_arch = "wasm32"))]
fn wizard_state_path(state: &State) -> Option<std::path::PathBuf> {
    let data_dir = state.snapshot().map(|snap| snap.data_dir.clone()).unwrap_or_default();
    let trimmed = data_dir.trim();
    if trimmed.is_empty() {
        return None;
    }
    Some(std::path::Path::new(trimmed).join(WIZARD_STATE_FILE))
}

#[cfg(not(target_arch = "wasm32"))]
fn load_wizard_dismissed(state: &State) -> bool {
    let Some(path) = wizard_state_path(state) else {
        return false;
    };
    let Ok(text) = std::fs::read_to_string(&path) else {
        return false;
    };
    serde_json::from_str::<serde_json::Value>(&text)
        .ok()
        .and_then(|value| value.get("dismissed").and_then(|flag| flag.as_bool()))
        .unwrap_or(false)
}

#[cfg(target_arch = "wasm32")]
fn load_wizard_dismissed(_state: &State) -> bool {
    false
}

#[cfg(not(target_arch = "wasm32"))]
fn persist_wizard_dismissed(state: &State, dismissed: bool) {
    let Some(path) = wizard_state_path(state) else {
        return;
    };
    let json = serde_json::json!({ "dismissed": dismissed }).to_string();
    let _ = std::fs::write(&path, json);
}

#[cfg(target_arch = "wasm32")]
fn persist_wizard_dismissed(_state: &State, _dismissed: bool) {}

fn dismiss_wizard(state: &mut State) {
    state.shell.wizard_open = false;
    persist_wizard_dismissed(state, true);
}

pub(crate) fn reopen_wizard(state: &mut State) {
    state.shell.wizard_open = true;
    persist_wizard_dismissed(state, false);
}

fn apply_op_result(state: &mut State, op: Op, result: Result<Snapshot, String>) {
    state.busy = None;
    match result {
        Ok(snapshot) => {
            state.status = Status::Ready(Box::new(snapshot));
            let message = format!("{}完成", op.busy_label());
            state.last_message = Some(message.clone());
            state.last_error = None;
            if matches!(&op, Op::Probe { .. }) && !state.wizard_state_restored {
                state.wizard_state_restored = true;
                if load_wizard_dismissed(state) {
                    state.shell.wizard_open = false;
                }
            }
            if matches!(&op, Op::SelectHost { .. }) {
                dismiss_wizard(state);
                state.shell.open_settings_group(SettingsGroup::Environment);
            }
            #[cfg(not(target_arch = "wasm32"))]
            if matches!(&op, Op::Probe { .. })
                && state.workspace.recent.is_empty()
                && state.base_url.is_some()
            {
                request_workspace_op(state, WorkspaceOp::Refresh);
            }
            #[cfg(not(target_arch = "wasm32"))]
            if matches!(&op, Op::Probe { .. })
                && state.workspace_events.is_none()
                && let (Some(base_url), Some(waker)) = (state.base_url.clone(), state.waker.clone())
            {
                state.workspace_events =
                    Some(workspace_events::WorkspaceEventsClient::start(&base_url, waker));
            }
            if matches!(&op, Op::Probe { .. }) {
                if !state.terminal_restored {
                    state.terminal_restored = true;
                    terminal_ui::restore_terminal_session(state);
                }
                if state.periph.app_info.is_none() {
                    periph_ui::request(state, periph::PeripheralOp::LoadAppInfo);
                }
                if state.periph.plugins.is_empty() {
                    periph_ui::request(state, periph::PeripheralOp::LoadPlugins);
                }
                for id in [harness::HarnessId::Dsh, harness::HarnessId::Opencode] {
                    if !state.harness.panel(id).loaded {
                        request_harness(state, harness::HarnessOp::Load { id });
                    }
                }
            }
            if !matches!(&op, Op::Probe { .. }) {
                state.shell.push_toast(message, ToastKind::Success);
            }
        },
        Err(error) => {
            let initial_probe = matches!(&op, Op::Probe { .. }) && state.snapshot().is_none();
            if initial_probe {
                state.status = Status::Error(error);
            } else {
                let key = match &op {
                    Op::Install { dep }
                    | Op::SelectSource { dep, .. }
                    | Op::SetCustomPath { dep, .. }
                    | Op::Uninstall { dep } => dep.clone(),
                    Op::Recheck { dep: Some(dep) } => dep.clone(),
                    _ => "server".to_string(),
                };
                state.shell.push_toast(error.clone(), ToastKind::Error);
                state.last_error = Some((key, error));
            }
        },
    }
}

fn request_probe(state: &mut State, initial: bool) {
    request_op(state, Op::Probe { initial });
}

fn request_recheck(state: &mut State, dep: Option<String>) {
    request_op(state, Op::Recheck { dep });
}

fn request_install(state: &mut State, dep: String) {
    request_op(state, Op::Install { dep });
}

fn request_select_host(state: &mut State) {
    let mut deps = Vec::new();
    if let Some(snapshot) = state.snapshot() {
        for (key, dep) in [
            ("node", &snapshot.node),
            ("git", &snapshot.git),
            ("bash", &snapshot.bash),
            ("cef", &snapshot.cef),
        ] {
            if dep.effective != "system" {
                deps.push(key.to_string());
            }
        }
    }
    if deps.is_empty() {
        deps = vec!["node".into(), "git".into(), "bash".into(), "cef".into()];
    }
    request_op(state, Op::SelectHost { deps });
}

#[cfg(not(target_arch = "wasm32"))]
fn start_next_harness(state: &mut State) {
    #[cfg(not(target_arch = "wasm32"))]
    {
        if state.harness_inflight {
            return;
        }
        let Some(base_url) = state.base_url.clone() else {
            return;
        };
        let Some(op) = state.harness_queue.pop_front() else {
            return;
        };
        state.harness_inflight = true;
        state.harness_latest.request((op, base_url), |(op, base_url)| {
            let update = harness::run(&base_url, &op);
            (op, update)
        });
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _ = state;
    }
}

fn request_harness(state: &mut State, op: harness::HarnessOp) {
    #[cfg(not(target_arch = "wasm32"))]
    {
        if state.base_url.is_none() {
            let panel = state.harness.panel_mut(op.id());
            panel.error = Some("adl-server 未连接".to_string());
            return;
        }
        state.last_message = Some(op.busy_label());
        state.harness_queue.push_back(op);
        start_next_harness(state);
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _ = (state, op);
    }
}

fn request_patch(state: &mut State, op: patch::PatchOp) {
    #[cfg(not(target_arch = "wasm32"))]
    {
        let Some(base_url) = state.base_url.clone() else {
            state.patch_ui.error = Some("adl-server 未连接".to_string());
            state.patch_ui.loading = false;
            return;
        };
        state.last_message = Some(op.busy_label().to_string());
        state.patch_latest.request((op, base_url), |(op, base_url)| {
            let update = patch::run(&base_url, &op);
            (op, update)
        });
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _ = (state, op);
    }
}

fn request_git_vis(state: &mut State, root_path: String) {
    #[cfg(not(target_arch = "wasm32"))]
    {
        let Some(base_url) = state.base_url.clone() else {
            state.git_vis.error = Some("adl-server 未连接".to_string());
            return;
        };
        state.git_vis.root_path = root_path.clone();
        state.git_vis.loading = true;
        state.git_vis.error = None;
        state.last_message = Some("读取 Git 可视化".to_string());
        state.git_vis_latest.request((root_path, base_url), |(root_path, base_url)| {
            let bundle = git_vis::load(&base_url, &root_path);
            (root_path, bundle)
        });
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _ = (state, root_path);
    }
}

fn open_terminal(state: &mut State) {
    state.shell.open_center(CenterTabKind::Terminal);
    terminal_ui::ensure_terminal(state);
}

#[cfg(not(target_arch = "wasm32"))]
fn browser_launch_for(state: &State) -> Result<(String, Option<EngineLaunch>), String> {
    if let Ok(path) = std::env::var("ADLO_BROWSER_ENGINE_SOCKET") {
        let path = path.trim().to_string();
        if !path.is_empty() {
            return Ok((path, None));
        }
    }
    let Some(snapshot) = state.snapshot() else {
        return Err("尚未连接 adl-server，无法定位已安装的 CEF 引擎".to_string());
    };
    if snapshot.cef.effective != "host" || !snapshot.cef.meets_baseline {
        return Err("CEF 引擎未就绪或未通过服务端信任与基线校验".to_string());
    }
    let data_dir = snapshot.data_dir.trim();
    if data_dir.is_empty() {
        return Err("adl-server 未返回数据根，无法定位 CEF 引擎".to_string());
    }
    let base = std::path::Path::new(data_dir).join("env-hosted").join("cef");
    let selected = std::fs::read_to_string(base.join("selected.txt"))
        .map_err(|error| format!("读取 CEF selected.txt 失败：{error}"))?
        .trim()
        .to_string();
    let valid_version = selected.split(['.', '-']).count() == 4
        && selected.split(['.', '-']).all(|part| part.parse::<u32>().is_ok())
        && !selected.contains(['/', '\\']);
    if !valid_version {
        return Err(format!("CEF 已安装版本无效：{selected}"));
    }
    let version_dir = base.join("installed").join(&selected);
    for rel in [
        "Adlo Browser Engine/adlo-browser-engine.exe",
        "Adlo Browser Engine/adlo-browser-engine.dll",
        "Adlo Browser Engine/chrome_elf.dll",
        "Adlo Browser Engine/libcef.dll",
    ] {
        if !version_dir.join(rel).is_file() {
            return Err(format!("CEF 引擎安装不完整，缺少 {rel}"));
        }
    }
    let executable = version_dir.join("Adlo Browser Engine").join("adlo-browser-engine.exe");
    let trust = std::fs::read_to_string(version_dir.join("trust"))
        .map_err(|error| format!("CEF 引擎缺少信任记录：{error}"))?;
    let marker_ok = trust.split_whitespace().all(|part| {
        part.strip_prefix("rule=").is_some_and(|rule| !rule.is_empty())
            || part
                .strip_prefix("sha256=")
                .is_some_and(|sha| sha.len() == 64 && sha.chars().all(|c| c.is_ascii_hexdigit()))
    }) && trust.contains("rule=")
        && trust.contains(" sha256=");
    if !marker_ok {
        return Err("CEF 引擎信任记录格式无效".to_string());
    }
    let socket = std::env::temp_dir()
        .join(format!("adlo-rune-cef-{}.sock", std::process::id()))
        .display()
        .to_string();
    let _ = std::fs::remove_file(&socket);
    let profile_dir = browser::profile_dir_name(&state.browser_profile);
    let profile = std::path::Path::new(data_dir).join("browser").join(profile_dir);
    std::fs::create_dir_all(&profile)
        .map_err(|error| format!("创建 CEF profile 目录失败：{error}"))?;
    Ok((
        socket,
        Some(EngineLaunch {
            executable: executable.display().to_string(),
            profile: profile.display().to_string(),
        }),
    ))
}

#[cfg(target_arch = "wasm32")]
fn browser_launch_for(_state: &State) -> Result<(String, Option<EngineLaunch>), String> {
    Ok((std::env::temp_dir().join("adlo-browser-engine.sock").display().to_string(), None))
}

fn browser_default_url() -> String {
    std::env::var("ADLO_BROWSER_URL")
        .ok()
        .map(|url| url.trim().to_string())
        .filter(|url| !url.is_empty())
        .unwrap_or_else(|| "https://example.com".to_string())
}

fn open_browser(state: &mut State) {
    state.shell.open_center(CenterTabKind::Browser);
    if state.browser.is_none() {
        if let Some(waker) = state.waker.clone() {
            let typed = state.browser_url_input.text.trim().to_string();
            let url = if typed.is_empty() { browser_default_url() } else { typed };
            match browser_launch_for(state) {
                Ok((socket, launch)) => {
                    state.browser_url_input = TextEdit::new(url.clone());
                    state.browser_last_gen = 0;
                    state.browser =
                        Some(BrowserClient::start_with_engine(socket, url, waker, launch));
                },
                Err(error) => {
                    state.last_error = Some(("cef".to_string(), error));
                    state.last_message = None;
                },
            }
        }
    }
}

fn submit_browser_navigate(state: &mut State) {
    let url = state.browser_url_input.text.trim().to_string();
    if url.is_empty() {
        return;
    }
    if crate::browser::is_dsh_local_app_url(&url) {
        state.last_message = Some("正在获取 DSH 认证入口…".to_string());
        request_harness(state, harness::HarnessOp::OpenDsh { force: false });
        return;
    }
    navigate_browser(state, &url);
}

fn navigate_browser(state: &mut State, url: &str) {
    state.browser_url_input = TextEdit::new(url.to_string());
    if let Some(client) = &state.browser {
        client.navigate(url.to_string());
    } else {
        open_browser(state);
    }
}

fn bookmark_current(state: &mut State) {
    let snapshot = browser_snapshot(state);
    if snapshot.tab_url.is_empty() {
        return;
    }
    if let Some(client) = &state.browser {
        client.add_bookmark(snapshot.tab_url, snapshot.tab_title);
    }
}

fn clear_browser_history(state: &mut State) {
    if let Some(client) = &state.browser {
        client.clear_history();
    }
}

fn browser_snapshot(state: &State) -> BrowserState {
    if let Some(client) = &state.browser {
        let shared = client.state();
        if let Ok(guard) = shared.lock() {
            return guard.clone();
        }
    }
    if let Some(fixture) = &state.browser_fixture {
        return fixture.clone();
    }
    BrowserState {
        status: if state.base_url.is_some() {
            "尚未连接浏览器引擎".to_string()
        } else {
            "未配置服务器".to_string()
        },
        tab_url: state.browser_url_input.text.clone(),
        ..BrowserState::default()
    }
}

fn poll_state(state: &mut State, _seconds: f64, tx: &mut Tx) -> bool {
    #[cfg(not(target_arch = "wasm32"))]
    {
        let mut changed = false;
        for arg in single_instance::take_pending_args() {
            if arg.starts_with("http://") || arg.starts_with("https://") {
                navigate_browser(state, &arg);
            } else if let Some(path) =
                dropped_workspace_path(&[std::path::PathBuf::from(arg.clone())])
            {
                request_workspace_op(
                    state,
                    WorkspaceOp::Open { workspace_path: path, create: false },
                );
            }
        }
        if let Some((op, result)) = state.latest.take() {
            let initial = matches!(&op, Op::Probe { initial: true });
            apply_op_result(state, op, result);
            if initial {
                tx.instant();
            }
            changed = true;
        }
        if state.terminals.poll_generation() {
            changed = true;
        }
        let progress = update::progress();
        if state.update_progress.as_ref() != Some(&progress) {
            state.update_progress = Some(progress);
            changed = true;
        }
        let terminal_sig =
            terminal_ui::encode_terminal_session(&state.terminals, state.base_url.as_deref());
        if state.terminal_session_sig.as_deref() != Some(terminal_sig.as_str()) {
            state.terminal_session_sig = Some(terminal_sig);
            if state.terminal_restored {
                terminal_ui::save_terminal_session(state);
            }
        }
        let browser_gen = state.browser.as_ref().and_then(|client| {
            let shared = client.state();
            shared.lock().ok().map(|guard| guard.generation)
        });
        let browser_fixture_gen = state.browser_fixture.as_ref().map(|fixture| fixture.generation);
        let generation = browser_gen.or(browser_fixture_gen);
        if let Some(generation) = generation {
            if generation != state.browser_last_gen {
                state.browser_last_gen = generation;
                changed = true;
            }
        }
        if let Some((op, result)) = state.workspace_latest.take() {
            state.workspace_inflight = false;
            workspace_ui::apply_update(state, &op, result);
            start_next_workspace_op(state);
            changed = true;
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            if let Some((workspace_path, relative_path, page, result)) = state.pdf_latest.take() {
                let media = &mut state.editor.media;
                if media.matches(&workspace_path, &relative_path) && media.pdf_page == page {
                    media.pdf_loading = false;
                    match result {
                        Ok((width, height, rgba)) => {
                            media.width = width;
                            media.height = height;
                            media.pixels = Some(rune::Pixels::from_rgba(width, height, rgba));
                            media.pdf_error = None;
                        },
                        Err(error) => {
                            media.pdf_error = Some(error);
                        },
                    }
                    changed = true;
                }
            }
            let pending = {
                let media = &state.editor.media;
                if media.kind == "pdf"
                    && !media.pdf_loading
                    && media.pdf_error.is_none()
                    && media.pixels.is_none()
                {
                    media.source_bytes.clone().map(|bytes| {
                        (
                            media.workspace_path.clone(),
                            media.relative_path.clone(),
                            media.pdf_page,
                            bytes,
                        )
                    })
                } else {
                    None
                }
            };
            if let Some((workspace_path, relative_path, page, bytes)) = pending {
                state.editor.media.pdf_loading = true;
                state.pdf_latest.request(
                    (workspace_path, relative_path, page, bytes),
                    |(workspace_path, relative_path, page, bytes)| {
                        let result = crate::editor::render_pdf_page_bytes(&bytes, page, 1200);
                        (workspace_path, relative_path, page, result)
                    },
                );
                changed = true;
            }
        }
        if let Some((_op, update)) = state.periph_latest.take() {
            state.periph_inflight = false;
            periph_ui::apply_update(state, update);
            periph_ui::start_next(state);
            changed = true;
        }
        if let Some((root_path, bundle)) = state.git_vis_latest.take() {
            state.git_vis.loading = false;
            state.git_vis.root_path = root_path;
            state.git_vis.error = None;
            state.git_vis.bundle = Some(bundle);
            changed = true;
        }
        if let Some((_op, update)) = state.harness_latest.take() {
            state.harness_inflight = false;
            let opened_url = update.bundle.opened_url.clone();
            let port_conflict = update.bundle.port_conflict.clone();
            harness_ui::apply_update(state, update);
            if let Some(conflict) = port_conflict {
                state.dsh_port_conflict = Some(conflict);
            }
            if let Some(url) = opened_url {
                state.dsh_port_conflict = None;
                navigate_browser(state, &url);
            }
            start_next_harness(state);
            changed = true;
        }
        if let Some((_op, update)) = state.patch_latest.take() {
            patch_ui::apply_update(state, update);
            changed = true;
        }
        let events_gen = state
            .workspace_events
            .as_ref()
            .and_then(|client| client.state().lock().ok().map(|guard| guard.generation));
        if let Some(generation) = events_gen
            && generation != state.workspace_events_last_gen
        {
            state.workspace_events_last_gen = generation;
            if !state.workspace_queue.iter().any(|op| matches!(op, WorkspaceOp::Refresh)) {
                request_workspace_op(state, WorkspaceOp::Refresh);
            }
            changed = true;
        }
        changed
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _ = (state, _seconds, tx);
        false
    }
}

fn error_for<'a>(state: &'a State, key: &str) -> Option<&'a str> {
    state.last_error.as_ref().filter(|(dep, _)| dep == key).map(|(_, message)| message.as_str())
}

fn status_line(state: &State) -> String {
    match &state.status {
        Status::Unconfigured => {
            "adl-server：未配置（设置 ADL_SERVER_URL 或 ADL_SERVER_PORT）".to_string()
        },
        Status::Loading => "adl-server：连接中…".to_string(),
        Status::Error(error) => format!("adl-server：连接失败 · {error}"),
        Status::Ready(snapshot) => {
            let port = snapshot
                .health_port
                .map(|port| port.to_string())
                .unwrap_or_else(|| "?".to_string());
            format!("adl-server：已连接 · port {port}")
        },
    }
}

fn wizard_status_text(state: &State, snapshot: &Snapshot, id: WizardItemId) -> String {
    if wizard_item_ready(snapshot, id) {
        return "已完成".to_string();
    }
    if error_for(state, id.key()).is_some() {
        return "失败".to_string();
    }
    let installing = match (id, state.busy.as_deref()) {
        (WizardItemId::Node, Some("安装 node"))
        | (WizardItemId::Git, Some("安装 git"))
        | (WizardItemId::Cef, Some("安装 cef")) => true,
        (WizardItemId::Bash, Some(label)) => label.starts_with("安装") || label.starts_with("刷新"),
        _ => false,
    };
    if installing { "进行中…".to_string() } else { "待处理".to_string() }
}

fn wizard_view(state: &State, snapshot: &Snapshot, t: &Theme) -> El {
    let mut list = col().key("wizard-list").w_full().gap(8.0);
    for id in WIZARD_ORDER {
        let ready = wizard_item_ready(snapshot, id);
        let status_text = wizard_status_text(state, snapshot, id);
        let (note, note_is_error) = match error_for(state, id.key()) {
            Some(error) => (error.to_string(), true),
            None => (wizard_item_note(snapshot, id), false),
        };
        let mut row_el = row()
            .key(format!("wizard-{}", id.key()))
            .w_full()
            .justify_between()
            .center_y()
            .padding(12.0)
            .radius(10.0)
            .fill(t.card)
            .gap(8.0)
            .child(
                // i18n-allow: static wizard label
                col().gap(4.0).child(text(id.label()).font(type_::BODY).color(t.text)).child(
                    raw_text(format!(
                        "{} · {}",
                        i18n::tr(&status_text),
                        if note_is_error { note } else { i18n::tr(&note) }
                    ))
                    .key(format!("wizard-note-{}", id.key()))
                    .font(type_::LABEL)
                    .color(t.text_secondary),
                ),
            );
        let mut actions = row().key(format!("wizard-actions-{}", id.key())).gap(8.0).center_y();
        if !ready {
            if wizard_actionable(id) {
                let dep = id.key().to_string();
                actions = actions.child(
                    raw_text("安装")
                        .key(format!("wizard-install-{}", id.key()))
                        .font(type_::LABEL)
                        .color(t.accent)
                        .on_press(move |state: &mut State| request_install(state, dep.clone())),
                );
            } else if id == WizardItemId::Bash {
                actions = actions.child(
                    raw_text("验证")
                        .key("wizard-verify-bash")
                        .font(type_::LABEL)
                        .color(t.accent)
                        .on_press(|state: &mut State| {
                            request_recheck(state, Some("bash".to_string()))
                        }),
                );
            }
        }
        row_el = row_el.child(actions);
        list = list.child(row_el);
    }
    let all_done = WIZARD_ORDER.iter().all(|&id| wizard_item_ready(snapshot, id));
    let footer = if all_done {
        row()
            .key("wizard-footer")
            .w_full()
            .justify_between()
            .center_y()
            .child(raw_text("六项准备完成").font(type_::BODY).color(t.text))
            .child(
                raw_text("钉定宿主来源并进入设置")
                    .key("wizard-finish")
                    .font(type_::LABEL)
                    .color(t.accent)
                    .on_press(|state: &mut State| request_select_host(state)),
            )
    } else {
        row()
            .key("wizard-footer")
            .w_full()
            .justify_between()
            .center_y()
            .child(
                raw_text("失败项可稍后在「环境设置」补装")
                    .font(type_::LABEL)
                    .color(t.text_secondary),
            )
            .child(
                raw_text("前往环境设置")
                    .key("wizard-goto-settings")
                    .font(type_::LABEL)
                    .color(t.accent)
                    .on_press(|state: &mut State| {
                        state.shell.open_settings_group(SettingsGroup::Environment)
                    }),
            )
    };
    col()
        .key("wizard")
        .w_full()
        .shrink()
        .gap(8.0)
        .child(
            raw_text("首启运行准备 · node → git → bash → cef → dsh → opencode")
                .key("wizard-title")
                .font(type_::BODY)
                .color(t.text),
        )
        .child(list)
        .child(footer)
}

fn browser_view(state: &State, t: &Theme, lang: Lang, prefix: &str) -> El {
    let k = |name: &str| format!("{prefix}{name}");
    let bs = browser_snapshot(state);
    let mut tabs_strip = row().key(k("browser-tabs")).w_full().center_y().gap(4.0);
    for tab in &bs.tabs {
        let id = tab.tab_id;
        let active = id == bs.active_tab_id;
        let title = if !tab.title.is_empty() {
            tab.title.clone()
        } else if !tab.url.is_empty() {
            tab.url.clone()
        } else {
            crate::i18n::tr_live("新标签页")
        };
        tabs_strip = tabs_strip.child(
            row()
                .key(k(&format!("browser-tab-{id}")))
                .role("tab")
                .label(title.clone())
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
                    if let Some(client) = &state.browser {
                        client.select_tab(id);
                    }
                })
                .child(crate::dynamic_text(title).font(type_::LABEL).color(if active {
                    t.text
                } else {
                    t.text_secondary
                }))
                .child(
                    raw_text("截")
                        .key(k(&format!("browser-tab-screenshot-{id}")))
                        .font(type_::LABEL)
                        .color(t.accent)
                        .on_press(move |state: &mut State| {
                            if let Some(client) = &state.browser {
                                client.capture_tab_screenshot(id);
                            }
                        }),
                )
                .child(
                    text("×")
                        .key(k(&format!("browser-tab-close-{id}")))
                        .font(type_::LABEL)
                        .color(t.text_secondary)
                        .on_press(move |state: &mut State| {
                            if let Some(client) = &state.browser {
                                client.close_tab(id);
                            }
                        }),
                ),
        );
    }
    tabs_strip = tabs_strip.child(
        text("＋")
            .key(k("browser-new-tab"))
            .role("button")
            .focusable(true)
            .font(type_::LABEL)
            .color(t.accent)
            .padding(4.0)
            .on_press(|state: &mut State| {
                if let Some(client) = &state.browser {
                    client.open_tab("about:blank".to_string());
                }
            }),
    );
    let mut profile_row = row().key(k("browser-profile-row")).w_full().center_y().gap(6.0).child(
        raw_text("Profile/UDF")
            .key(k("browser-profile-label"))
            .font(type_::LABEL)
            .color(t.text_secondary),
    );
    for (mode, mode_label) in [("shared", "共享"), ("isolated", "独立"), ("silent", "静默")] {
        let active = state.browser_profile == mode;
        let mode_label = crate::i18n::tr_live(mode_label);
        profile_row = profile_row.child(
            raw_text(mode_label.clone())
                .key(k(&format!("browser-profile-{mode}")))
                .role("button")
                .label(mode_label)
                .checked(active)
                .focusable(true)
                .h(26.0)
                .px(6.0)
                .center_y()
                .radius(6.0)
                .fill(if active { t.bg_active } else { Color::TRANSPARENT })
                .hover(t.bg_hover)
                .press(t.bg_active)
                .on_press(move |state: &mut State| {
                    if state.browser_profile == mode {
                        return;
                    }
                    state.browser_profile = mode.to_string();
                    let url = browser_snapshot(state).tab_url;
                    state.browser = None;
                    state.browser_fixture = None;
                    state.browser_url_input = TextEdit::new(url);
                    open_browser(state);
                })
                .font(type_::LABEL)
                .color(if active { t.text } else { t.text_secondary }),
        );
    }
    let favicon_label = match &bs.favicon {
        Some(data_url) => format!("站点图标：已加载（data URL，{} 字节）", data_url.len()),
        None => "站点图标：无".to_string(),
    };
    let favicon_row = row().key(k("browser-favicon-row")).w_full().center_y().child(
        raw_text(favicon_label)
            .key(k("browser-favicon"))
            .font(type_::LABEL)
            .color(t.text_secondary),
    );
    let header = row()
        .key(k("browser-header"))
        .w_full()
        .justify_between()
        .center_y()
        .gap(8.0)
        .child(
            col()
                .gap(4.0)
                .child(
                    raw_text("浏览器 · CEF OSR sidecar")
                        .key(k("browser-title"))
                        .font(type_::BODY)
                        .color(t.text),
                )
                .child(
                    raw_text(format!(
                        "{}{} · {}{} · {}×{}",
                        i18n::tr("帧 "),
                        bs.cpu_frames,
                        i18n::tr("共享纹理 "),
                        bs.shared_frames,
                        bs.width,
                        bs.height
                    ))
                    .key(k("browser-metrics"))
                    .font(type_::LABEL)
                    .color(t.text_secondary),
                ),
        )
        .child(
            col()
                .gap(4.0)
                .child(
                    crate::dynamic_text(i18n::tr_status(&bs.status))
                        .key(k("browser-status"))
                        .font(type_::LABEL)
                        .color(if bs.connected { t.accent } else { t.text_secondary }),
                )
                .child(
                    row()
                        .key(k("browser-nav"))
                        .gap(8.0)
                        .center_y()
                        .child(
                            raw_text("后退")
                                .key(k("browser-back"))
                                .font(type_::LABEL)
                                .color(if bs.can_go_back { t.accent } else { t.text_secondary })
                                .on_press(|state: &mut State| {
                                    if let Some(client) = &state.browser {
                                        client.go_back();
                                    }
                                }),
                        )
                        .child(
                            raw_text("前进")
                                .key(k("browser-forward"))
                                .font(type_::LABEL)
                                .color(if bs.can_go_forward { t.accent } else { t.text_secondary })
                                .on_press(|state: &mut State| {
                                    if let Some(client) = &state.browser {
                                        client.go_forward();
                                    }
                                }),
                        )
                        .child(
                            raw_text("刷新")
                                .key(k("browser-reload"))
                                .font(type_::LABEL)
                                .color(t.accent)
                                .on_press(|state: &mut State| {
                                    if let Some(client) = &state.browser {
                                        client.reload();
                                    }
                                }),
                        )
                        .child(
                            raw_text("停止")
                                .key(k("browser-stop"))
                                .font(type_::LABEL)
                                .color(if bs.tab_loading { t.accent } else { t.text_secondary })
                                .on_press(|state: &mut State| {
                                    if let Some(client) = &state.browser {
                                        client.stop();
                                    }
                                }),
                        )
                        .child(
                            text("－")
                                .key(k("browser-zoom-out"))
                                .font(type_::LABEL)
                                .color(t.text_secondary)
                                .on_press(|state: &mut State| {
                                    if let Some(client) = &state.browser {
                                        let next = browser::step_zoom(
                                            client.state().lock().map(|s| s.zoom).unwrap_or(1.0),
                                            -0.1,
                                        );
                                        client.set_zoom(next);
                                    }
                                }),
                        )
                        .child(
                            raw_text(format!("{:.0}%", bs.zoom * 100.0))
                                .key(k("browser-zoom"))
                                .font(type_::LABEL)
                                .color(t.text)
                                .on_press(|state: &mut State| {
                                    if let Some(client) = &state.browser {
                                        client.set_zoom(1.0);
                                    }
                                }),
                        )
                        .child(
                            text("＋")
                                .key(k("browser-zoom-in"))
                                .font(type_::LABEL)
                                .color(t.text_secondary)
                                .on_press(|state: &mut State| {
                                    if let Some(client) = &state.browser {
                                        let next = browser::step_zoom(
                                            client.state().lock().map(|s| s.zoom).unwrap_or(1.0),
                                            0.1,
                                        );
                                        client.set_zoom(next);
                                    }
                                }),
                        )
                        .child(
                            crate::dynamic_text(i18n::tr(if bs.muted {
                                "取消静音"
                            } else {
                                "静音"
                            }))
                            .key(k("browser-mute"))
                            .font(type_::LABEL)
                            .color(if bs.muted { t.accent } else { t.text_secondary })
                            .on_press(|state: &mut State| {
                                if let Some(client) = &state.browser {
                                    let next =
                                        !client.state().lock().map(|s| s.muted).unwrap_or(false);
                                    client.set_audio_muted(next);
                                }
                            }),
                        )
                        .child(
                            raw_text("收藏")
                                .key(k("browser-add-bookmark"))
                                .font(type_::LABEL)
                                .color(t.accent)
                                .on_press(bookmark_current),
                        )
                        .child(
                            raw_text("截图")
                                .key(k("browser-screenshot"))
                                .font(type_::LABEL)
                                .color(t.accent)
                                .on_press(|state: &mut State| {
                                    if let Some(client) = &state.browser {
                                        client.capture_screenshot();
                                    }
                                }),
                        )
                        .child(
                            raw_text("清空历史")
                                .key(k("browser-clear-history"))
                                .font(type_::LABEL)
                                .color(t.text_secondary)
                                .on_press(clear_browser_history),
                        )
                        .child(
                            raw_text(if state.browser_inspect {
                                "DevTools 开"
                            } else {
                                "DevTools"
                            })
                            .key(k("browser-devtools"))
                            .font(type_::LABEL)
                            .color(if state.browser_inspect { t.accent } else { t.text_secondary })
                            .on_press(|state: &mut State| {
                                state.browser_inspect = !state.browser_inspect;
                                let enabled = state.browser_inspect;
                                if let Some(client) = &state.browser {
                                    client.set_inspect(enabled);
                                }
                            }),
                        )
                        .child(
                            raw_text("清理站点")
                                .key(k("browser-clear-site"))
                                .font(type_::LABEL)
                                .color(t.text_secondary)
                                .on_press(|state: &mut State| {
                                    if let Some(client) = &state.browser {
                                        client.clear_site();
                                    }
                                }),
                        )
                        .child(
                            raw_text("清理全部")
                                .key(k("browser-clear-profile"))
                                .font(type_::LABEL)
                                .color(t.text_secondary)
                                .on_press(|state: &mut State| {
                                    if let Some(client) = &state.browser {
                                        client.clear_profile_data();
                                    }
                                }),
                        ),
                ),
        );
    let input = text_input(&state.browser_url_input, type_::BODY)
        .key(k("browser-url-input"))
        .label(i18n::tr("地址栏"))
        .placeholder(i18n::tr("输入网址后回车"), t.text_secondary)
        .color(t.text)
        .grow(1.0)
        .h(44.0)
        .padding(12.0)
        .radius(10.0)
        .fill(t.card)
        .on_edit(|state: &mut State| &mut state.browser_url_input)
        .on_submit(|state: &mut State, _| submit_browser_navigate(state));
    let open_button = raw_text("打开")
        .key(k("browser-open"))
        .font(type_::LABEL)
        .color(t.accent)
        .on_press(submit_browser_navigate);
    let url_row = row()
        .key(k("browser-url-row"))
        .w_full()
        .gap(8.0)
        .center_y()
        .child(input)
        .child(open_button);
    let mut frame = col()
        .key(k("browser-frame-wrap"))
        .w_full()
        .h(420.0)
        .shrink()
        .padding(8.0)
        .radius(10.0)
        .fill(t.card)
        .gap(4.0);
    if let Some(pixels) = &bs.pixels {
        frame = frame.child(
            el().key(k("browser-frame"))
                .w_full()
                .grow(1.0)
                .radius(8.0)
                .clip_rounded(8.0)
                .pixels_fit(pixels, SurfaceFit::Fit),
        );
    } else if let Some(texture) = &bs.last_shared_texture {
        frame = frame.child(
            // i18n-allow: numeric texture handle template
            raw_text(format!("共享纹理帧（D3D11）：{texture}"))
                .key(k("browser-shared-texture"))
                .font(type_::BODY.mono())
                .color(t.text),
        );
    } else {
        frame = frame.child(
            raw_text("等待 CEF 首帧…")
                .key(k("browser-frame-empty"))
                .font(type_::BODY)
                .color(t.text_secondary),
        );
    }
    let mut content = col()
        .key(k("browser"))
        .w_full()
        .shrink()
        .gap(8.0)
        .child(tabs_strip)
        .child(profile_row)
        .child(favicon_row)
        .child(header)
        .child(url_row)
        .child(frame)
        .child(
            crate::dynamic_text(if bs.tab_title.is_empty() {
                format!("{}{}", i18n::tr("当前标签："), bs.tab_url)
            } else {
                format!("{}{} — {}", i18n::tr("当前标签："), bs.tab_title, bs.tab_url)
            })
            .key(k("browser-tab-url"))
            .font(type_::LABEL)
            .color(t.text_secondary),
        );
    if let Some(error) = &bs.error {
        content = content.child(
            crate::dynamic_text(format!("{}{}", i18n::tr("错误："), error))
                .key(k("browser-error"))
                .font(type_::LABEL)
                .color(t.text_secondary),
        );
    }
    if let Some(texture) = &bs.last_shared_texture {
        content = content.child(
            // i18n-allow: numeric texture handle template
            raw_text(format!("共享纹理：{texture}"))
                .key(k("browser-texture"))
                .font(type_::LABEL)
                .color(t.text_secondary),
        );
    }
    if let Some(pixels) = &bs.screenshot {
        content = content.child(
            col()
                .key(k("browser-screenshot-panel"))
                .w_full()
                .gap(4.0)
                .child(
                    row()
                        .key(k("browser-screenshot-header"))
                        .w_full()
                        .center_y()
                        .gap(6.0)
                        .child(
                            raw_text(if bs.screenshot_tab > 0 {
                                format!("页面截图（标签 #{}）", bs.screenshot_tab)
                            } else {
                                "页面截图".to_string()
                            })
                            .key(k("browser-screenshot-title"))
                            .font(type_::LABEL)
                            .color(t.text)
                            .grow(1.0),
                        )
                        .child(
                            raw_text("关闭")
                                .key(k("browser-screenshot-clear"))
                                .font(type_::LABEL)
                                .color(t.text_secondary)
                                .on_press(|state: &mut State| {
                                    if let Some(client) = &state.browser {
                                        client.clear_screenshot();
                                    }
                                }),
                        ),
                )
                .child(
                    el().key(k("browser-screenshot-image"))
                        .w_full()
                        .h(220.0)
                        .radius(6.0)
                        .clip_rounded(6.0)
                        .pixels_fit(pixels, SurfaceFit::Fit),
                ),
        );
    }
    let skip = bs.events.len().saturating_sub(4);
    for (idx, event) in bs.events.iter().skip(skip).enumerate() {
        content = content.child(
            crate::dynamic_text(event.clone())
                .key(format!("{}browser-event-{idx}", prefix))
                .font(type_::LABEL)
                .color(t.text_secondary),
        );
    }
    if !bs.downloads.is_empty() {
        content = content.child(
            row()
                .key(k("browser-downloads-row"))
                .w_full()
                .center_y()
                .gap(6.0)
                .child(
                    raw_text(format!("下载（{}）", bs.downloads.len()))
                        .key(k("browser-downloads"))
                        .font(type_::LABEL)
                        .color(t.text)
                        .grow(1.0),
                )
                .child(
                    raw_text("清空")
                        .key(k("browser-downloads-clear"))
                        .font(type_::LABEL)
                        .color(t.text_secondary)
                        .on_press(|state: &mut State| {
                            if let Some(client) = &state.browser {
                                client.clear_downloads();
                            }
                        }),
                ),
        );
        let skip = bs.downloads.len().saturating_sub(8);
        for (idx, entry) in bs.downloads.iter().skip(skip).enumerate() {
            let detail = match &entry.error {
                Some(error) => {
                    format!("{} · {} · {} B · {error}", entry.name, entry.state, entry.bytes)
                },
                None => format!("{} · {} · {} B", entry.name, entry.state, entry.bytes),
            };
            let entry_id = entry.id.clone();
            let source_url = entry.source_url.clone();
            let failed = entry.error.is_some() || entry.state == "failed";
            content = content.child(
                row()
                    .key(format!("{}browser-download-row-{idx}", prefix))
                    .w_full()
                    .center_y()
                    .gap(6.0)
                    .child(
                        crate::dynamic_text(detail)
                            .key(format!("{}browser-download-{idx}", prefix))
                            .font(type_::LABEL)
                            .color(if failed { t.danger } else { t.text_secondary })
                            .grow(1.0),
                    )
                    .child(
                        raw_text("重下")
                            .key(format!("{}browser-download-redownload-{idx}", prefix))
                            .font(type_::LABEL)
                            .color(if source_url.is_some() { t.accent } else { t.text_muted })
                            .on_press(move |state: &mut State| {
                                if let (Some(client), Some(url)) =
                                    (&state.browser, source_url.clone())
                                {
                                    client.navigate(url);
                                }
                            }),
                    )
                    .child(
                        raw_text("移除")
                            .key(format!("{}browser-download-remove-{idx}", prefix))
                            .font(type_::LABEL)
                            .color(t.text_secondary)
                            .on_press(move |state: &mut State| {
                                if let Some(client) = &state.browser {
                                    client.remove_download(&entry_id);
                                }
                            }),
                    ),
            );
        }
    }
    {
        let mut bookmarks_header = row()
            .key(k("browser-bookmarks-row"))
            .w_full()
            .center_y()
            .gap(6.0)
            .child(
                // i18n-allow: count-only template
                raw_text(format!("书签（{}）", bs.bookmarks.len()))
                    .key(k("browser-bookmarks"))
                    .font(type_::LABEL)
                    .color(t.text)
                    .grow(1.0),
            )
            .child(
                raw_text("导出")
                    .key(k("browser-bookmarks-export"))
                    .font(type_::LABEL)
                    .color(t.accent)
                    .on_press(|state: &mut State| {
                        let bookmarks = browser_snapshot(state).bookmarks;
                        state.browser_bookmarks_export =
                            Some(browser::bookmarks_to_html(&bookmarks));
                        state.browser_bookmarks_import_open = false;
                    }),
            )
            .child(
                raw_text("导入")
                    .key(k("browser-bookmarks-import"))
                    .font(type_::LABEL)
                    .color(t.accent)
                    .on_press(|state: &mut State| {
                        state.browser_bookmarks_import_open = true;
                        state.browser_bookmarks_export = None;
                    }),
            );
        bookmarks_header = bookmarks_header.child(el().w(0.0));
        content = content.child(bookmarks_header);
        for (idx, entry) in
            bs.bookmarks.iter().enumerate().skip(bs.bookmarks.len().saturating_sub(6))
        {
            let detail = if entry.title.is_empty() {
                entry.url.clone()
            } else {
                format!("{} — {}", entry.title, entry.url)
            };
            let bookmark_id = entry.id;
            content = content.child(
                row()
                    .key(format!("{}browser-bookmark-row-{idx}", prefix))
                    .w_full()
                    .center_y()
                    .gap(6.0)
                    .child(
                        crate::dynamic_text(detail)
                            .key(format!("{}browser-bookmark-{idx}", prefix))
                            .font(type_::LABEL)
                            .color(t.text_secondary)
                            .grow(1.0),
                    )
                    .child(
                        raw_text("移除")
                            .key(format!("{}browser-bookmark-remove-{idx}", prefix))
                            .font(type_::LABEL)
                            .color(t.text_secondary)
                            .on_press(move |state: &mut State| {
                                if let Some(client) = &state.browser {
                                    client.remove_bookmark(bookmark_id);
                                }
                            }),
                    ),
            );
        }
    }
    if let Some(html) = &state.browser_bookmarks_export {
        let html_for_press = html.clone();
        let export_title = i18n::t_lang(lang, "bookmarkExportConfirm");
        let mut panel = col()
            .key(k("browser-bookmarks-export-panel"))
            .w_full()
            .gap(4.0)
            .child(
                crate::dynamic_text(html.clone())
                    .key(k("browser-bookmarks-export-html"))
                    .font(type_::LABEL.mono())
                    .color(t.text_secondary)
                    .wrap(),
            )
            .child(
                row()
                    .key(k("browser-bookmarks-export-actions"))
                    .w_full()
                    .center_y()
                    .gap(8.0)
                    .child(
                        raw_text(export_title.clone())
                            .key(k("browser-bookmarks-export-save"))
                            .role("button")
                            .focusable(true)
                            .font(type_::LABEL)
                            .color(t.accent)
                            .on_press(move |_state: &mut State, tx: &mut rune::Tx| {
                                let html_to_save = html_for_press.clone();
                                let options = rune::FileDialogOptions {
                                    title: export_title.clone(),
                                    file_name: Some("bookmarks.html".to_string()),
                                    ..Default::default()
                                }
                                .filter("HTML", &["html"]);
                                tx.save_file(options, move |state: &mut State, result, _tx| {
                                    match result {
                                        Ok(Some(path)) => {
                                            match std::fs::write(&path, html_to_save.as_bytes()) {
                                                Ok(()) => {
                                                    state.browser_bookmarks_export_note =
                                                        Some(i18n::tr_live(&format!(
                                                            "已导出到 {}",
                                                            path.display()
                                                        )));
                                                },
                                                Err(error) => {
                                                    state.browser_bookmarks_export_note =
                                                        Some(i18n::tr_live(&format!(
                                                            "导出失败：{error}"
                                                        )));
                                                },
                                            }
                                        },
                                        Ok(None) => {},
                                        Err(error) => {
                                            state.browser_bookmarks_export_note =
                                                Some(i18n::tr_live(&format!("导出失败：{error}")));
                                        },
                                    }
                                });
                            }),
                    )
                    .child(
                        raw_text("关闭")
                            .key(k("browser-bookmarks-export-close"))
                            .font(type_::LABEL)
                            .color(t.accent)
                            .on_press(|state: &mut State| {
                                state.browser_bookmarks_export = None;
                                state.browser_bookmarks_export_note = None;
                            }),
                    ),
            );
        if let Some(note) = &state.browser_bookmarks_export_note {
            panel = panel.child(
                crate::dynamic_text(note.clone())
                    .key(k("browser-bookmarks-export-note"))
                    .font(type_::LABEL)
                    .color(t.text_secondary)
                    .wrap(),
            );
        }
        content = content.child(panel);
    }
    if state.browser_bookmarks_import_open {
        content = content.child(
            col()
                .key(k("browser-bookmarks-import-panel"))
                .w_full()
                .gap(4.0)
                .child(
                    text_input(&state.browser_bookmarks_import_text, type_::LABEL.mono())
                        .key(k("browser-bookmarks-import-input"))
                        .label("bookmark html")
                        .placeholder(i18n::tr_live("粘贴书签 HTML"), t.text_secondary)
                        .color(t.text)
                        .w_full()
                        .h(72.0)
                        .padding(6.0)
                        .radius(6.0)
                        .fill(t.bg_input)
                        .return_inserts_newline(true)
                        .on_edit(|state: &mut State| &mut state.browser_bookmarks_import_text),
                )
                .child(
                    row()
                        .key(k("browser-bookmarks-import-actions"))
                        .gap(8.0)
                        .child(
                            raw_text("导入")
                                .key(k("browser-bookmarks-import-confirm"))
                                .font(type_::LABEL)
                                .color(t.accent)
                                .on_press(|state: &mut State| {
                                    let parsed = browser::parse_bookmark_html(
                                        &state.browser_bookmarks_import_text.text,
                                    );
                                    if let Some(client) = &state.browser {
                                        for (url, title) in parsed {
                                            client.add_bookmark(url, title);
                                        }
                                    }
                                    state.browser_bookmarks_import_text.clear();
                                    state.browser_bookmarks_import_open = false;
                                }),
                        )
                        .child(
                            raw_text("取消")
                                .key(k("browser-bookmarks-import-cancel"))
                                .font(type_::LABEL)
                                .color(t.text_secondary)
                                .on_press(|state: &mut State| {
                                    state.browser_bookmarks_import_open = false;
                                }),
                        ),
                ),
        );
    }
    if !bs.history.is_empty() {
        content = content.child(
            raw_text(format!("历史（{}）", bs.history.len()))
                .key(k("browser-history"))
                .font(type_::LABEL)
                .color(t.text),
        );
        let skip = bs.history.len().saturating_sub(6);
        for (idx, entry) in bs.history.iter().skip(skip).enumerate() {
            let detail = if entry.title.is_empty() {
                entry.url.clone()
            } else {
                format!("{} — {}", entry.title, entry.url)
            };
            content = content.child(
                crate::dynamic_text(detail)
                    .key(format!("{}browser-history-{idx}", prefix))
                    .font(type_::LABEL)
                    .color(t.text_secondary),
            );
        }
    }
    {
        let current_origin = browser::origin_from_url(&bs.tab_url);
        let mut rule_header =
            row().key(k("browser-site-rules-row")).w_full().center_y().gap(6.0).child(
                raw_text(format!("站点规则（{}）", bs.site_rules.len()))
                    .key(k("browser-site-rules"))
                    .font(type_::LABEL)
                    .color(t.text)
                    .grow(1.0),
            );
        for (key, kind, allow, label) in [
            ("browser-rule-allow-location", "location", true, "位置允许"),
            ("browser-rule-deny-location", "location", false, "位置拒绝"),
            ("browser-rule-allow-notifications", "notifications", true, "通知允许"),
            ("browser-rule-deny-notifications", "notifications", false, "通知拒绝"),
        ] {
            let origin = current_origin.clone();
            rule_header = rule_header.child(
                raw_text(label)
                    .key(k(key))
                    .role("button")
                    .focusable(true)
                    .font(type_::LABEL)
                    .color(if origin.is_some() { t.accent } else { t.text_muted })
                    .on_press(move |state: &mut State| {
                        if let (Some(client), Some(origin)) = (&state.browser, origin.clone()) {
                            client.set_site_rule(origin, kind.to_string(), allow);
                        }
                    }),
            );
        }
        content = content.child(rule_header);
        let skip = bs.site_rules.len().saturating_sub(6);
        for (idx, rule) in bs.site_rules.iter().skip(skip).enumerate() {
            let decision = if rule.allow { "允许" } else { "拒绝" };
            let origin = rule.origin.clone();
            let rule_kind = rule.kind.clone();
            let toggle_origin = rule.origin.clone();
            let toggle_kind = rule.kind.clone();
            let next_allow = !rule.allow;
            content = content.child(
                row()
                    .key(format!("{}browser-site-rule-row-{idx}", prefix))
                    .w_full()
                    .center_y()
                    .gap(6.0)
                    .child(
                        raw_text(format!(
                            "{} · {} · {}",
                            rule.origin,
                            rule.kind,
                            i18n::tr(decision)
                        ))
                        .key(format!("{}browser-site-rule-{idx}", prefix))
                        .font(type_::LABEL)
                        .color(t.text_secondary)
                        .grow(1.0),
                    )
                    .child(
                        raw_text("切换")
                            .key(format!("{}browser-site-rule-toggle-{idx}", prefix))
                            .font(type_::LABEL)
                            .color(t.accent)
                            .on_press(move |state: &mut State| {
                                if let Some(client) = &state.browser {
                                    client.set_site_rule(
                                        toggle_origin.clone(),
                                        toggle_kind.clone(),
                                        next_allow,
                                    );
                                }
                            }),
                    )
                    .child(
                        raw_text("移除")
                            .key(format!("{}browser-site-rule-remove-{idx}", prefix))
                            .font(type_::LABEL)
                            .color(t.text_secondary)
                            .on_press(move |state: &mut State| {
                                if let Some(client) = &state.browser {
                                    client.remove_site_rule(origin.clone(), rule_kind.clone());
                                }
                            }),
                    ),
            );
        }
    }
    content = content.child(
        row()
            .key(k("browser-cdp-row"))
            .w_full()
            .center_y()
            .gap(6.0)
            .child(
                // i18n-allow: count-only template
                text(format!("CDP 账本：pending {} · events {}", bs.cdp_pending, bs.cdp_events))
                    .key(k("browser-cdp"))
                    .font(type_::LABEL)
                    .color(t.text_secondary)
                    .grow(1.0),
            )
            .child(
                raw_text("刷新")
                    .key(k("browser-cdp-refresh"))
                    .font(type_::LABEL)
                    .color(t.accent)
                    .on_press(|state: &mut State| {
                        if let Some(client) = &state.browser {
                            client.refresh_cdp_ledger();
                        }
                    }),
            ),
    );
    content = content.child(
        row()
            .key(k("browser-cdp-call-row"))
            .w_full()
            .center_y()
            .gap(6.0)
            .child(
                text_input(&state.browser_cdp_method, type_::LABEL.mono())
                    .key(k("browser-cdp-method"))
                    .label("CDP method")
                    .placeholder(i18n::tr_live("CDP 方法"), t.text_secondary)
                    .color(t.text)
                    .grow(1.0)
                    .h(32.0)
                    .padding(6.0)
                    .radius(6.0)
                    .fill(t.bg_input)
                    .on_edit(|state: &mut State| &mut state.browser_cdp_method),
            )
            .child(
                text_input(&state.browser_cdp_params, type_::LABEL.mono())
                    .key(k("browser-cdp-params"))
                    .label("CDP params")
                    .placeholder(i18n::tr_live("参数 JSON"), t.text_secondary)
                    .color(t.text)
                    .grow(1.0)
                    .h(32.0)
                    .padding(6.0)
                    .radius(6.0)
                    .fill(t.bg_input)
                    .on_edit(|state: &mut State| &mut state.browser_cdp_params),
            )
            .child(
                raw_text("执行")
                    .key(k("browser-cdp-run"))
                    .font(type_::LABEL)
                    .color(t.accent)
                    .on_press(|state: &mut State| {
                        let method = state.browser_cdp_method.text.trim().to_string();
                        if method.is_empty() {
                            return;
                        }
                        let params = serde_json::from_str::<serde_json::Value>(
                            state.browser_cdp_params.text.trim(),
                        )
                        .unwrap_or(serde_json::Value::Null);
                        if let Some(client) = &state.browser {
                            client.cdp_call(method, params);
                        }
                    }),
            ),
    );
    if let Some(last) = &bs.cdp_last {
        content = content.child(
            crate::dynamic_text(last.clone())
                .key(k("browser-cdp-last"))
                .font(type_::LABEL.mono())
                .color(t.text_secondary)
                .wrap(),
        );
    }
    content
}

/// Resolve the workspace directory a dropped file/folder should open.
fn dropped_workspace_path(paths: &[std::path::PathBuf]) -> Option<String> {
    let first = paths.first()?;
    let directory = if first.is_dir() { first.clone() } else { first.parent()?.to_path_buf() };
    let rendered = directory.to_string_lossy().into_owned();
    if rendered.trim().is_empty() { None } else { Some(rendered) }
}

fn view(state: &State, cx: &mut Cx<State>) -> El {
    i18n::set_current_lang(state.lang);
    let t = Theme::for_mode(state.theme_mode, cx.system_dark());
    let dark = t.dark;
    let lang = state.lang;
    cx.zoom(state.zoom);
    cx.titlebar_height(TITLEBAR_HEIGHT);
    cx.caption_color(if dark { Color::WHITE } else { Color::BLACK });
    let insets = cx.chrome_insets();
    let mut root = col()
        .key("root")
        .w_full()
        .h_full()
        .fill(t.bg)
        .child(titlebar(state, &t, lang, insets))
        .child(el().key("titlebar-border").w_full().h(1.0).fill(t.border))
        .child(shell_body(state, &t, lang, dark))
        .child(status_bar(state, &t, lang))
        .on_drop_files(|state: &mut State, files: &[std::path::PathBuf], _tx: &mut Tx| {
            if let Some(workspace_path) = dropped_workspace_path(files) {
                request_workspace_op(state, WorkspaceOp::Open { workspace_path, create: false });
            }
        });
    if state.shell.hamburger_open {
        root = root.child(hamburger_menu(state, &t, lang));
    }
    if state.shell.wizard_open && state.snapshot().is_some() {
        root = root.child(wizard_overlay(state, &t, lang));
    }
    if !state.shell.toasts.is_empty() {
        root = root.child(toast_region(state, &t, lang));
    }
    if state.workspace.dialog.is_open() {
        root = root.child(workspace_ui::dialog_overlay(state, &t, lang));
    }
    if state.periph.clipboard_open {
        root = root.child(periph_ui::clipboard_overlay(state, &t, lang));
    }
    if state.periph.sysmon_open {
        root = root.child(periph_ui::sysmon_overlay(state, &t, lang));
    }
    if state.dsh_port_conflict.is_some() {
        root = root.child(dsh_port_conflict_overlay(state, &t));
    }
    root
}

fn dsh_port_conflict_overlay(state: &State, t: &Theme) -> El {
    let Some(conflict) = &state.dsh_port_conflict else {
        return el().key("dsh-conflict-overlay-empty");
    };
    let mut processes = col().key("dsh-conflict-list").w_full().gap(2.0);
    for (idx, process) in conflict.processes.iter().enumerate() {
        let suffix = if process.is_dsh { " · DSH" } else { "" };
        processes = processes.child(
            crate::dynamic_text(format!("{} (pid {}){}", process.name, process.pid, suffix))
                .key(format!("dsh-conflict-process-{idx}"))
                .font(type_::LABEL)
                .color(t.text),
        );
    }
    el().key("dsh-conflict-overlay")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .fill(t.bg_overlay)
        .center()
        .child(
            col()
                .key("dsh-conflict-dialog")
                .w(420.0)
                .padding(16.0)
                .gap(10.0)
                .radius(10.0)
                .fill(t.surface_raised)
                .border(1.0, t.border)
                .child(
                    raw_text(format!("DSH 端口 {} 被占用", conflict.port))
                        .key("dsh-conflict-title")
                        .font(type_::BODY)
                        .color(t.text),
                )
                .child(processes)
                .child(
                    raw_text("确认后将结束占用进程并重新启动 DSH。")
                        .key("dsh-conflict-hint")
                        .font(type_::LABEL)
                        .color(t.text_secondary)
                        .wrap(),
                )
                .child(
                    row()
                        .key("dsh-conflict-actions")
                        .w_full()
                        .justify_end()
                        .gap(8.0)
                        .child(
                            raw_text("取消")
                                .key("dsh-conflict-cancel")
                                .role("button")
                                .focusable(true)
                                .font(type_::LABEL)
                                .color(t.text_secondary)
                                .on_press(|state: &mut State, _tx: &mut Tx| {
                                    state.dsh_port_conflict = None;
                                }),
                        )
                        .child(
                            raw_text("结束占用进程并重启")
                                .key("dsh-conflict-confirm")
                                .role("button")
                                .focusable(true)
                                .font(type_::LABEL)
                                .color(t.danger)
                                .on_press(|state: &mut State, _tx: &mut Tx| {
                                    state.dsh_port_conflict = None;
                                    request_harness(
                                        state,
                                        harness::HarnessOp::OpenDsh { force: true },
                                    );
                                }),
                        ),
                ),
        )
}

fn titlebar(state: &State, t: &Theme, lang: Lang, insets: rune::ChromeInsets) -> El {
    let leading = insets.leading.max(8.0);
    let trailing = insets.trailing.max(8.0);
    let both_collapsed = state.shell.left_collapsed && state.shell.right_collapsed;
    let mut tabs = row().key("center-tab-strip").gap(4.0).center_y().grow(1.0).min_w(0.0).h_full();
    for tab in &state.shell.center_tabs {
        let active = tab.id == state.shell.center_active;
        let label = i18n::t_lang(lang, tab.kind.label_key());
        let id = tab.id;
        let mut tab_el = row()
            .key(format!("center-tab-{}", tab.id))
            .role("tab")
            .label(label.clone())
            .checked(active)
            .focusable(true)
            .h(26.0)
            .px(10.0)
            .center_y()
            .gap(6.0)
            .radius(6.0)
            .fill(if active { t.bg_active } else { Color::TRANSPARENT })
            .hover(t.bg_hover)
            .press(t.bg_active)
            .on_press(move |state: &mut State, _tx: &mut Tx| {
                state.shell.select_center(id);
                state.shell.close_hamburger();
            })
            .child(raw_text(label).font(type_::LABEL).color(if active {
                t.text
            } else {
                t.text_secondary
            }));
        if tab.kind != CenterTabKind::Launcher {
            tab_el = tab_el.child(icon_button(
                format!("center-tab-close-{}", tab.id),
                &ICON_CLOSE,
                i18n::t_lang(lang, "close"),
                false,
                t,
                move |state: &mut State, _tx: &mut Tx| state.shell.close_center(id),
            ));
        }
        tabs = tabs.child(tab_el);
    }
    tabs = tabs.child(icon_button(
        "center-tab-new",
        &ICON_FOLDER_PLUS,
        i18n::t_lang(lang, "centerNewTab"),
        false,
        t,
        |state: &mut State, _tx: &mut Tx| {
            state.shell.open_center(CenterTabKind::Launcher);
        },
    ));
    row()
        .key("titlebar")
        .w_full()
        .h(TITLEBAR_HEIGHT)
        .fill(t.surface)
        .center_y()
        .pl(leading + 8.0)
        .pr(trailing + 8.0)
        .gap(6.0)
        .window_drag()
        .child(row().key("titlebar-left").center_y().gap(4.0).no_window_drag().child(icon_button(
            "shell-menu-button",
            &ICON_MENU,
            i18n::t_lang(lang, "appMenu"),
            state.shell.hamburger_open,
            t,
            |state: &mut State, _tx: &mut Tx| state.shell.toggle_hamburger(),
        )))
        .child(el().key("titlebar-drag-lane").w(16.0).h_full().window_drag())
        .child(tabs)
        .child(
            row()
                .key("titlebar-right")
                .center_y()
                .gap(4.0)
                .no_window_drag()
                .child(icon_button(
                    "titlebar-add-workspace",
                    &ICON_FOLDER_PLUS,
                    i18n::t_lang(lang, "addWorkspace"),
                    false,
                    t,
                    |state: &mut State, _tx: &mut Tx| {
                        state.workspace.start_dialog(WorkspaceDialog::AddWorkspace, "");
                    },
                ))
                .child(icon_button(
                    "titlebar-toggle-both",
                    if both_collapsed { &ICON_PANELS_EXPAND } else { &ICON_PANELS_COLLAPSE },
                    i18n::t_lang(lang, "panelToggleBoth"),
                    both_collapsed,
                    t,
                    |state: &mut State, _tx: &mut Tx| state.shell.toggle_both(),
                ))
                .child(icon_button(
                    "titlebar-toggle-left",
                    &ICON_PANEL_LEFT,
                    i18n::t_lang(lang, "panelToggleLeft"),
                    state.shell.left_collapsed,
                    t,
                    |state: &mut State, _tx: &mut Tx| state.shell.toggle_left(),
                ))
                .child(icon_button(
                    "titlebar-toggle-right",
                    &ICON_PANEL_RIGHT,
                    i18n::t_lang(lang, "panelToggleRight"),
                    state.shell.right_collapsed,
                    t,
                    |state: &mut State, _tx: &mut Tx| state.shell.toggle_right(),
                )),
        )
}

fn shell_body(state: &State, t: &Theme, lang: Lang, dark: bool) -> El {
    row()
        .key("shell-body")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .child(left_sidebar(state, t, lang))
        .child(center_pane(state, t, lang))
        .child(right_panel(state, t, lang, dark))
}

fn left_sidebar(state: &State, t: &Theme, lang: Lang) -> El {
    let collapsed = state.shell.left_collapsed;
    let width = if collapsed { SIDEBAR_COLLAPSED_WIDTH } else { SIDEBAR_WIDTH };
    let mut sidebar =
        col().key("leftbar").w(width).h_full().shrink().padding(8.0).gap(8.0).fill(t.bg_secondary);
    if collapsed {
        sidebar = sidebar
            .child(icon(&ICON_CLIPBOARD, 16.0).color(t.text_secondary))
            .child(icon(&ICON_ACTIVITY, 16.0).color(t.text_secondary));
    } else {
        sidebar = sidebar
            .child(sidebar_card(
                "leftbar-clipboard",
                &ICON_CLIPBOARD,
                i18n::t_lang(lang, "clipboardHistory"),
                t,
                |state: &mut State, _tx: &mut Tx| periph_ui::open_clipboard(state),
            ))
            .child(sidebar_card(
                "leftbar-sysmon",
                &ICON_ACTIVITY,
                i18n::t_lang(lang, "systemMonitor"),
                t,
                |state: &mut State, _tx: &mut Tx| periph_ui::open_sysmon(state),
            ));
    }
    sidebar
}

fn sidebar_card<S: 'static>(
    key: &'static str,
    glyph: &'static rune::Icon,
    label: String,
    t: &Theme,
    on_press: impl Fn(&mut S, &mut Tx) + 'static,
) -> El {
    panel_card(t)
        .key(key)
        .role("button")
        .label(label.clone())
        .focusable(true)
        .w_full()
        .padding(10.0)
        .gap(6.0)
        .on_press(on_press)
        .child(
            row()
                .center_y()
                .gap(8.0)
                .child(icon(glyph, 16.0).color(t.text_secondary))
                .child(raw_text(label).font(type_::LABEL).color(t.text)),
        )
}

fn center_pane(state: &State, t: &Theme, lang: Lang) -> El {
    let content = match state.shell.active_center_kind() {
        CenterTabKind::Launcher => launcher_view(state, t, lang),
        CenterTabKind::Terminal => col()
            .key("center-terminal")
            .w_full()
            .h_full()
            .padding(16.0)
            .child(terminal_ui::terminal_view(state, t, lang, "")),
        CenterTabKind::Browser => col()
            .key("center-browser")
            .w_full()
            .h_full()
            .padding(16.0)
            .child(browser_view(state, t, lang, "")),
        CenterTabKind::File => editor_ui::editor_view(state, t, lang),
        CenterTabKind::Diff => editor_ui::diff_view(state, t, lang),
    };
    col().key("center-pane").grow(1.0).min_w(0.0).h_full().min_h(0.0).fill(t.bg).child(content)
}

fn launcher_view(_state: &State, t: &Theme, lang: Lang) -> El {
    col().key("center-launcher").w_full().h_full().center().fill(t.bg).child(
        col()
            .key("launcher-entries")
            .w(320.0)
            .gap(8.0)
            .child(launcher_entry(
                "center-launcher-dsh",
                &ICON_PLUG,
                i18n::t_lang(lang, "centerLauncherOpenDsh"),
                t,
                |state: &mut State, _tx: &mut Tx| {
                    let message = i18n::t_lang(state.lang, "quickSkillsComingSoon");
                    state.shell.push_toast(message, ToastKind::Info);
                },
            ))
            .child(launcher_entry(
                "center-launcher-browser",
                &ICON_GLOBE,
                i18n::t_lang(lang, "centerLauncherOpenBrowser"),
                t,
                |state: &mut State, _tx: &mut Tx| open_browser(state),
            ))
            .child(launcher_entry(
                "center-launcher-terminal",
                &ICON_TERMINAL,
                i18n::t_lang(lang, "centerLauncherOpenTerminal"),
                t,
                |state: &mut State, _tx: &mut Tx| open_terminal(state),
            )),
    )
}

fn launcher_entry<S: 'static>(
    key: &'static str,
    glyph: &'static rune::Icon,
    label: String,
    t: &Theme,
    on_press: impl Fn(&mut S, &mut Tx) + 'static,
) -> El {
    row()
        .key(key)
        .role("button")
        .label(label.clone())
        .focusable(true)
        .w_full()
        .h(44.0)
        .px(14.0)
        .center_y()
        .gap(10.0)
        .radius(8.0)
        .fill(t.surface_raised)
        .border(1.0, t.border)
        .hover(t.bg_hover)
        .press(t.bg_active)
        .on_press(on_press)
        .child(icon(glyph, 16.0).color(t.text))
        .child(raw_text(label).font(type_::BODY).color(t.text))
}

fn right_panel(state: &State, t: &Theme, lang: Lang, dark: bool) -> El {
    let mut switcher =
        row().key("tool-switcher").w_full().center_y().gap(2.0).padding(4.0).fill(t.surface);
    for tool in ToolId::ALL {
        let active = state.shell.active_tool == tool;
        let glyph = match tool {
            ToolId::Files => &ICON_FILES,
            ToolId::Changes => &ICON_GIT_FORK,
            ToolId::Browser => &ICON_GLOBE,
            ToolId::Terminal => &ICON_TERMINAL,
            ToolId::Plugins => &ICON_PLUG,
            ToolId::Settings => &ICON_SETTINGS,
        };
        switcher = switcher.child(icon_button(
            format!("tool-{}", tool.id()),
            glyph,
            i18n::t_lang(lang, tool.label_key()),
            active,
            t,
            move |state: &mut State, _tx: &mut Tx| {
                state.shell.open_tool(tool);
                if tool == ToolId::Plugins {
                    periph_ui::request(state, periph::PeripheralOp::LoadPlugins);
                }
            },
        ));
    }
    let content = tool_content(state, t, lang, dark);
    col()
        .key("rightpanel")
        .w(360.0)
        .min_w(theme::RIGHT_PANEL_MIN)
        .h_full()
        .shrink()
        .fill(t.surface)
        .child(switcher)
        .child(el().w_full().h(1.0).fill(t.border_subtle))
        .child(
            col()
                .key("rightpanel-content")
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .padding(12.0)
                .child(content),
        )
}

fn tool_content(state: &State, t: &Theme, lang: Lang, dark: bool) -> El {
    let snapshot = state.snapshot();
    match state.shell.active_tool {
        ToolId::Files => {
            let _ = snapshot;
            workspace_ui::files_view(state, t, lang)
        },
        ToolId::Changes => {
            let _ = snapshot;
            workspace_ui::changes_view(state, t, lang)
        },
        ToolId::Browser => browser_view(state, t, lang, "panel-"),
        ToolId::Terminal => terminal_ui::terminal_view(state, t, lang, "panel-"),
        ToolId::Plugins => periph_ui::plugins_view(state, t, lang),
        ToolId::Settings => settings_view(state, snapshot, t, lang, dark),
    }
}

fn settings_view(
    state: &State,
    snapshot: Option<&Snapshot>,
    t: &Theme,
    lang: Lang,
    _dark: bool,
) -> El {
    let query = state.settings_search_input.text.trim().to_lowercase();
    let search_entries = if query.is_empty() {
        Vec::new()
    } else {
        settings_ui::search_settings_entries(lang, &query)
    };
    let mut search_row = row().key("settings-search-row").w_full().center_y().gap(4.0).child(
        text_input(&state.settings_search_input, type_::LABEL)
            .key("settings-search")
            .label(i18n::tr_live("搜索设置"))
            .placeholder(i18n::tr_live("搜索设置"), t.text_secondary)
            .color(t.text)
            .grow(1.0)
            .h(28.0)
            .padding(6.0)
            .radius(6.0)
            .fill(t.bg_input)
            .on_edit(|state: &mut State| &mut state.settings_search_input),
    );
    if !query.is_empty() {
        search_row = search_row.child(
            raw_text("清除")
                .key("settings-search-clear")
                .role("button")
                .focusable(true)
                .font(type_::LABEL)
                .color(t.accent)
                .on_press(|state: &mut State| {
                    state.settings_search_input.clear();
                    state.settings_highlight = None;
                }),
        );
    }
    let mut nav = col().key("settings-nav").w(150.0).shrink().gap(2.0).child(search_row);
    let mut visible_groups = 0usize;
    for group in SettingsGroup::ALL {
        let group_label = i18n::t_lang(lang, group.label_key());
        if !query.is_empty()
            && !group_label.to_lowercase().contains(&query)
            && !group.id().to_lowercase().contains(&query)
        {
            continue;
        }
        visible_groups += 1;
        let active = state.shell.settings_group == group;
        nav = nav.child(
            el().key(format!("settings-group-{}", group.id()))
                .role("tab")
                .label(group_label.clone())
                .checked(active)
                .focusable(true)
                .h(28.0)
                .px(8.0)
                .center_y()
                .radius(6.0)
                .fill(if active { t.bg_active } else { Color::TRANSPARENT })
                .hover(t.bg_hover)
                .press(t.bg_active)
                .on_press(move |state: &mut State, _tx: &mut Tx| {
                    state.shell.open_settings_group(group);
                    state.settings_highlight = None;
                })
                .child(raw_text(group_label).font(type_::LABEL).color(if active {
                    t.text
                } else {
                    t.text_secondary
                })),
        );
    }
    if !search_entries.is_empty() {
        let mut results = col().key("settings-search-results").w_full().gap(2.0);
        for (idx, entry) in search_entries.iter().enumerate() {
            let entry_group = entry.group;
            let anchor = entry.anchor.to_string();
            let target_key = entry.target_key.to_string();
            let title = format!(
                "{} · {}",
                i18n::t_lang(lang, entry_group.label_key()),
                i18n::t_lang(lang, entry.label_key)
            );
            results = results.child(
                raw_text(title)
                    .key(format!("settings-search-result-{idx}"))
                    .role("button")
                    .focusable(true)
                    .font(type_::LABEL)
                    .color(t.text_secondary)
                    .hover(t.bg_hover)
                    .px(4.0)
                    .h(24.0)
                    .center_y()
                    .radius(6.0)
                    .on_press(move |state: &mut State, tx: &mut Tx| {
                        state.shell.open_settings_group(entry_group);
                        state.settings_highlight = Some(anchor.clone());
                        tx.scroll_into_view_in("settings-content", target_key.clone());
                    }),
            );
        }
        nav = nav.child(results);
    }
    if visible_groups == 0 && search_entries.is_empty() {
        nav = nav.child(
            raw_text("无匹配设置")
                .key("settings-search-empty")
                .font(type_::LABEL)
                .color(t.text_secondary),
        );
    }
    let group = state.shell.settings_group;
    let content = settings_ui::group_content(state, snapshot, group, t, lang);
    row().key("settings-panel").w_full().gap(12.0).child(nav).child(
        col()
            .key("settings-content")
            .grow(1.0)
            .min_w(0.0)
            .min_h(0.0)
            .h_full()
            .scroll(rune::ScrollSpec { stick_bottom: false })
            .child(content),
    )
}

fn status_bar(state: &State, t: &Theme, lang: Lang) -> El {
    let status_text = if let Status::Error(error) = &state.status {
        crate::dynamic_text(i18n::tr_status(&format!("adl-server：连接失败 · {error}")))
    } else {
        crate::dynamic_text(i18n::tr_status(&status_line(state)))
    };
    let busy_or_refresh = match &state.busy {
        Some(label) => raw_text(format!("进行中：{label}"))
            .key("server-busy")
            .font(type_::LABEL)
            .color(t.text_secondary),
        None => raw_text("刷新")
            .key("refresh")
            .font(type_::LABEL)
            .color(t.accent)
            .on_press(|state: &mut State| request_recheck(state, None)),
    };
    let mut status_row = row()
        .key("status-bar")
        .w_full()
        .h(26.0)
        .px(12.0)
        .center_y()
        .justify_between()
        .gap(12.0)
        .fill(t.surface)
        .child(status_text.key("server-status").font(type_::LABEL).color(
            if matches!(state.status, Status::Error(_)) { t.danger } else { t.text_secondary },
        ))
        .child(busy_or_refresh);
    if let Some((dep, error)) = &state.last_error {
        let message = format!("{} [{dep}]: {error}", i18n::tr("操作失败"));
        status_row = status_row.child(
            crate::dynamic_text(message).key("last-error").font(type_::LABEL).color(t.danger),
        );
    }
    let _ = lang;
    status_row
}

fn wizard_overlay(state: &State, t: &Theme, lang: Lang) -> El {
    let Some(snapshot) = state.snapshot() else {
        return el().key("wizard-overlay-empty");
    };
    el().key("wizard-overlay")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .fill(t.bg_overlay)
        .center()
        .child(
            col()
                .key("wizard-sheet")
                .w(680.0)
                .padding(20.0)
                .gap(12.0)
                .radius(12.0)
                .fill(t.surface_raised)
                .border(1.0, t.border)
                .child(wizard_view(state, snapshot, t))
                .child(
                    row().key("wizard-sheet-close").w_full().justify_end().child(
                        raw_text(i18n::t_lang(lang, "close"))
                            .key("wizard-sheet-close-button")
                            .font(type_::LABEL)
                            .color(t.accent)
                            .on_press(|state: &mut State| dismiss_wizard(state)),
                    ),
                ),
        )
}

fn toast_region(state: &State, t: &Theme, lang: Lang) -> El {
    let mut region = col().key("toast-region").pin(None, None, Some(16.0), Some(40.0)).gap(8.0);
    for toast in &state.shell.toasts {
        let id = toast.id;
        region =
            region.child(toast_card(toast, lang, t, move |state: &mut State, _tx: &mut Tx| {
                state.shell.dismiss_toast(id)
            }));
    }
    region
}

fn menu_item<S: 'static>(
    key: String,
    label: String,
    shortcut: Option<String>,
    t: &Theme,
    on_press: impl Fn(&mut S, &mut Tx) + 'static,
) -> El {
    let mut row_el = row()
        .key(key)
        .role("menuitem")
        .label(label.clone())
        .focusable(true)
        .w_full()
        .h(28.0)
        .px(10.0)
        .center_y()
        .justify_between()
        .gap(12.0)
        .radius(4.0)
        .fill(Color::TRANSPARENT)
        .hover(t.bg_hover)
        .press(t.bg_active)
        .on_press(on_press)
        .child(raw_text(label).font(type_::LABEL).color(t.text));
    if let Some(shortcut) = shortcut {
        row_el = row_el.child(raw_text(shortcut).font(type_::LABEL).color(t.text_muted));
    }
    row_el
}

fn menu_separator(key: &'static str, t: &Theme) -> El {
    el().key(key).w_full().h(1.0).fill(t.border_subtle).my(4.0)
}

fn hamburger_menu(_state: &State, t: &Theme, lang: Lang) -> El {
    let mac = cfg!(target_os = "macos");
    let shortcut = |command: CommandId| display_shortcut(command, mac);
    let mut menu = col()
        .key("hamburger-menu")
        .pin(Some(8.0), Some(TITLEBAR_HEIGHT + 4.0), None, None)
        .w(240.0)
        .padding(6.0)
        .gap(1.0)
        .radius(8.0)
        .fill(t.surface_raised)
        .border(1.0, t.border)
        .child(
            raw_text(i18n::t_lang(lang, "menuFile"))
                .key("hamburger-section-file")
                .px(10.0)
                .py(4.0)
                .font(type_::LABEL)
                .color(t.text_muted),
        )
        .child(menu_item(
            "menu-item-workspace-new".to_string(),
            i18n::t_lang(lang, "menuNewWorkspace"),
            shortcut(CommandId::WorkspaceNew),
            t,
            |state: &mut State, tx: &mut Tx| {
                state.shell.close_hamburger();
                dispatch_command(state, CommandId::WorkspaceNew, tx);
            },
        ))
        .child(menu_item(
            "menu-item-workspace-open".to_string(),
            i18n::t_lang(lang, "menuAddWorkspace"),
            shortcut(CommandId::WorkspaceOpen),
            t,
            |state: &mut State, tx: &mut Tx| {
                state.shell.close_hamburger();
                dispatch_command(state, CommandId::WorkspaceOpen, tx);
            },
        ))
        .child(menu_separator("menu-sep-file", t))
        .child(menu_item(
            "menu-item-exit".to_string(),
            i18n::t_lang(lang, "menuExit"),
            Some(if mac { "⌘Q".to_string() } else { "Alt+F4".to_string() }),
            t,
            |state: &mut State, tx: &mut Tx| {
                state.shell.close_hamburger();
                tx.close_window();
            },
        ))
        .child(
            raw_text(i18n::t_lang(lang, "menuView"))
                .key("hamburger-section-view")
                .px(10.0)
                .py(4.0)
                .font(type_::LABEL)
                .color(t.text_muted),
        );
    for command in [
        CommandId::ViewFiles,
        CommandId::ViewChanges,
        CommandId::ViewBrowser,
        CommandId::ViewPlugins,
        CommandId::ViewTerminal,
    ] {
        menu = menu.child(menu_item(
            format!("menu-item-{}", command.id()),
            i18n::t_lang(lang, command.title_key()),
            shortcut(command),
            t,
            move |state: &mut State, tx: &mut Tx| {
                state.shell.close_hamburger();
                dispatch_command(state, command, tx);
            },
        ));
    }
    menu = menu.child(menu_separator("menu-sep-view", t));
    for command in [CommandId::ZoomIn, CommandId::ZoomOut, CommandId::ZoomReset] {
        menu = menu.child(menu_item(
            format!("menu-item-{}", command.id()),
            i18n::t_lang(lang, command.title_key()),
            shortcut(command),
            t,
            move |state: &mut State, tx: &mut Tx| {
                state.shell.close_hamburger();
                dispatch_command(state, command, tx);
            },
        ));
    }
    menu = menu
        .child(menu_separator("menu-sep-view-2", t))
        .child(menu_item(
            "menu-item-settings".to_string(),
            i18n::t_lang(lang, "menuSettings"),
            shortcut(CommandId::SettingsOpen),
            t,
            |state: &mut State, tx: &mut Tx| {
                state.shell.close_hamburger();
                dispatch_command(state, CommandId::SettingsOpen, tx);
            },
        ))
        .child(
            raw_text(i18n::t_lang(lang, "menuHelp"))
                .key("hamburger-section-help")
                .px(10.0)
                .py(4.0)
                .font(type_::LABEL)
                .color(t.text_muted),
        )
        .child(menu_item(
            "menu-item-shortcuts".to_string(),
            i18n::t_lang(lang, "menuShortcuts"),
            None,
            t,
            |state: &mut State, tx: &mut Tx| {
                state.shell.close_hamburger();
                dispatch_command(state, CommandId::SettingsShortcuts, tx);
            },
        ))
        .child(menu_item(
            "menu-item-license".to_string(),
            i18n::t_lang(lang, "menuLicense"),
            None,
            t,
            |state: &mut State, _tx: &mut Tx| {
                state.shell.close_hamburger();
                let message = i18n::t_lang(state.lang, "quickSkillsComingSoon");
                state.shell.push_toast(message, ToastKind::Info);
            },
        ));
    menu
}

fn dispatch_command(state: &mut State, command: CommandId, tx: &mut Tx) {
    match command {
        CommandId::WorkspaceNew => {
            state.workspace.start_dialog(WorkspaceDialog::CreateWorkspace, "");
        },
        CommandId::WorkspaceOpen => {
            state.workspace.start_dialog(WorkspaceDialog::OpenWorkspace, "");
        },
        CommandId::SettingsOpen => state.shell.open_tool(ToolId::Settings),
        CommandId::SettingsShortcuts => state.shell.open_settings_group(SettingsGroup::Shortcuts),
        CommandId::ViewFiles => state.shell.open_tool(ToolId::Files),
        CommandId::ViewChanges => state.shell.open_tool(ToolId::Changes),
        CommandId::ViewBrowser => {
            state.shell.open_tool(ToolId::Browser);
        },
        CommandId::ViewPlugins => state.shell.open_tool(ToolId::Plugins),
        CommandId::ViewTerminal => {
            state.shell.open_tool(ToolId::Terminal);
        },
        CommandId::ZoomIn => state.zoom = step_zoom(state.zoom, 0.1),
        CommandId::ZoomOut => state.zoom = step_zoom(state.zoom, -0.1),
        CommandId::ZoomReset => state.zoom = 1.0,
        CommandId::FileSave => editor_ui::save_active_editor(state),
    }
    let _ = tx;
}

fn on_key_capture(state: &mut State, ev: &KeyEvent, tx: &mut Tx) -> bool {
    if ev.key == Key::Escape && state.shell.hamburger_open {
        state.shell.close_hamburger();
        return true;
    }
    if let Some(command) = command_for(ev) {
        dispatch_command(state, command, tx);
        return true;
    }
    false
}

fn setup_state(state: &mut State, waker: rune::Waker) {
    state.waker = Some(waker.clone());
    #[cfg(not(target_arch = "wasm32"))]
    {
        state.latest.set_waker(waker.clone());
        state.workspace_latest.set_waker(waker.clone());
        state.periph_latest.set_waker(waker.clone());
        state.git_vis_latest.set_waker(waker.clone());
        state.harness_latest.set_waker(waker.clone());
        state.patch_latest.set_waker(waker.clone());
        state.pdf_latest.set_waker(waker);
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _ = waker;
    }
}

fn scene_ready(state: &mut State) {
    state.base_url = Some("http://127.0.0.1:3080".to_string());
    state.shell.wizard_open = false;
    state.shell.open_settings_group(SettingsGroup::Environment);
    let snapshot = Snapshot {
        health_port: Some(3080),
        node: DepSummary {
            effective: "host".into(),
            baseline_version: "24.22.1".into(),
            installed_version: Some("24.22.1".into()),
            meets_baseline: true,
            mode: "host".into(),
            path: Some("/hosted/node/24.22.1/node.exe".into()),
        },
        git: DepSummary {
            effective: "host".into(),
            baseline_version: "2.56.0".into(),
            installed_version: Some("2.56.0".into()),
            meets_baseline: true,
            mode: "host".into(),
            path: Some("/hosted/git/2.56.0/cmd/git.exe".into()),
        },
        bash: DepSummary {
            effective: "host".into(),
            baseline_version: String::new(),
            installed_version: None,
            meets_baseline: true,
            mode: "host".into(),
            path: Some("/hosted/git/2.56.0/bin/bash.exe".into()),
        },
        cef: DepSummary {
            effective: "host".into(),
            baseline_version: "158.0.7.77".into(),
            installed_version: Some("158.0.7.77".into()),
            meets_baseline: true,
            mode: "host".into(),
            path: Some("/hosted/cef/158.0.7.77/Adlo Browser Engine/adlo-browser-engine.exe".into()),
        },
        webview2: DepSummary {
            effective: "system".into(),
            baseline_version: "140.0.0.0".into(),
            installed_version: Some("159.0.4402.78".into()),
            meets_baseline: true,
            mode: "auto".into(),
            path: None,
        },
        adlserver: DepSummary {
            effective: "system".into(),
            baseline_version: String::new(),
            installed_version: None,
            meets_baseline: true,
            mode: "auto".into(),
            path: Some("/app/adl-server.exe".into()),
        },
        task: None,
        dsh_ready: true,
        dsh_note: "宿主 0.2.1".into(),
        opencode_ready: true,
        opencode_note: "系统 1.2.3".into(),
        workspace: WorkspaceView::default(),
        data_dir: "/tmp/adlo-dev".into(),
    };
    state.status = Status::Ready(Box::new(snapshot));
}

fn scene_workspace(state: &mut State) {
    scene_ready(state);
    state.shell.open_tool(ToolId::Files);
    let root = "/repo/adlo";
    state.workspace.recent = vec![RecentWorkspace {
        id: "ws-1".into(),
        path: root.into(),
        root_path: root.into(),
        name: "Adlo".into(),
        available: true,
        ..Default::default()
    }];
    state.workspace.current =
        Some(workspace::WorkspaceSummary { name: "Adlo".into(), root_path: root.into() });
    state.workspace.selected_workspace = Some(root.into());
    state.workspace.expanded.insert(dir_key(root, ""));
    state.workspace.expanded.insert(dir_key(root, "src"));
    state.workspace.trees.insert(
        root.into(),
        vec![
            TreeNode {
                path: "src".into(),
                name: "src".into(),
                kind: "dir".into(),
                children: vec![],
            },
            TreeNode {
                path: "README.md".into(),
                name: "README.md".into(),
                kind: "file".into(),
                children: vec![],
            },
        ],
    );
    state.workspace.children.insert(
        dir_key(root, "src"),
        vec![TreeNode {
            path: "src/main.rs".into(),
            name: "main.rs".into(),
            kind: "file".into(),
            children: vec![],
        }],
    );
    state.workspace.git.insert(
        root.into(),
        GitView {
            is_repo: true,
            branch: Some("slot-1".into()),
            staged: vec!["src/main.rs".into()],
            unstaged: vec!["README.md".into()],
            untracked: vec!["notes.txt".into()],
            conflicts: vec![],
        },
    );
    state.workspace.selected_file =
        Some(SelectedFile { workspace_path: root.into(), relative_path: "src/main.rs".into() });
    let scene_doc = FileDocument {
        path: "src/main.rs".into(),
        content: "fn main() {\n    println!(\"hello\");\n}\n".into(),
        last_modified_at: 1,
    };
    let scene_outline = vec![OutlineItem {
        id: "1".into(),
        label: "fn main".into(),
        kind: "function".into(),
        line: 1,
        end_line: Some(3),
        depth: Some(0),
    }];
    state.editor.open_document(root, "src/main.rs", scene_doc.clone(), scene_outline.clone());
    state.workspace.file_doc = Some(scene_doc);
    state.workspace.outline = scene_outline;
    state.shell.open_center(CenterTabKind::File);
    if let Status::Ready(snapshot) = &mut state.status {
        snapshot.workspace = WorkspaceView {
            open: true,
            name: "Adlo".into(),
            root_path: root.into(),
            files: vec![
                FileNode { path: "src".into(), name: "src".into(), kind: "dir".into(), depth: 0 },
                FileNode {
                    path: "src/main.rs".into(),
                    name: "main.rs".into(),
                    kind: "file".into(),
                    depth: 1,
                },
                FileNode {
                    path: "README.md".into(),
                    name: "README.md".into(),
                    kind: "file".into(),
                    depth: 0,
                },
            ],
            git: GitView {
                is_repo: true,
                branch: Some("slot-1".into()),
                staged: vec!["src/main.rs".into()],
                unstaged: vec!["README.md".into()],
                untracked: vec!["notes.txt".into()],
                conflicts: vec![],
            },
            note: String::new(),
        };
    }
}

fn scene_wizard(state: &mut State) {
    scene_ready(state);
    state.shell.wizard_open = true;
    if let Status::Ready(snapshot) = &mut state.status {
        snapshot.node.effective = "system".into();
        snapshot.node.installed_version = Some("24.15.0".into());
        snapshot.node.meets_baseline = false;
        snapshot.git.effective = "system".into();
        snapshot.git.installed_version = Some("2.55.0".into());
        snapshot.git.meets_baseline = false;
        snapshot.bash.effective = "system".into();
        snapshot.cef.effective = "none".into();
        snapshot.cef.installed_version = None;
        snapshot.cef.meets_baseline = false;
        snapshot.cef.path = None;
        snapshot.dsh_ready = false;
        snapshot.dsh_note = String::new();
        snapshot.opencode_ready = false;
        snapshot.opencode_note = String::new();
    }
}

fn scene_terminal(state: &mut State) {
    scene_ready(state);
    state.shell.open_center(CenterTabKind::Terminal);
    state.shell.open_tool(ToolId::Files);
    terminal_ui::add_fixture_pane(state);
}

fn scene_browser(state: &mut State) {
    scene_ready(state);
    state.shell.open_center(CenterTabKind::Browser);
    state.shell.open_tool(ToolId::Files);
    state.browser_url_input = TextEdit::new("https://example.com/");
    let pixels = rune::Pixels::from_rgba(
        4,
        3,
        vec![
            240, 120, 60, 255, 240, 120, 60, 255, 40, 120, 240, 255, 40, 120, 240, 255, 60, 200,
            90, 255, 60, 200, 90, 255, 230, 230, 230, 255, 230, 230, 230, 255, 128, 64, 200, 255,
            128, 64, 200, 255, 240, 200, 50, 255, 240, 200, 50, 255,
        ],
    );
    state.browser_fixture = Some(BrowserState {
        status: "CPU 帧 · 4×3".to_string(),
        connected: true,
        cpu_frames: 2,
        shared_frames: 1,
        frame_id: 9,
        width: 4,
        height: 3,
        pixels: Some(pixels),
        tab_url: "https://example.com/".to_string(),
        tab_title: "Example Domain".to_string(),
        tab_loading: false,
        can_go_back: true,
        can_go_forward: false,
        zoom: 1.0,
        muted: false,
        tabs: vec![BrowserTabView {
            tab_id: 1,
            url: "https://example.com/".to_string(),
            title: "Example Domain".to_string(),
            ..BrowserTabView::default()
        }],
        active_tab_id: 1,
        next_tab_id: 2,
        favicon: Some("data:image/png;base64,AA==".to_string()),
        screenshot: Some(rune::Pixels::from_rgba(1, 1, vec![10, 20, 30, 255])),
        screenshot_tab: 1,
        last_shared_texture: Some("tex-demo".to_string()),
        events: vec!["扩展 popup：abcdefghijklmnopabcdefghijklmnop → popup.html".to_string()],
        downloads: vec![DownloadEntry {
            id: "file_1".to_string(),
            name: "demo.txt".to_string(),
            bytes: 12,
            state: "completed".to_string(),
            path: "/tmp/demo.txt".to_string(),
            error: None,
            source_url: Some("https://example.com/demo.txt".to_string()),
        }],
        bookmarks: vec![BookmarkView {
            id: 1,
            url: "https://example.com/".to_string(),
            title: "Example Domain".to_string(),
        }],
        history: vec![HistoryView {
            url: "https://example.com/".to_string(),
            title: "Example Domain".to_string(),
            visited_at: 1,
        }],
        site_rules: vec![SiteRuleView {
            origin: "https://example.com".to_string(),
            kind: "notifications".to_string(),
            allow: true,
        }],
        cdp_pending: 1,
        cdp_events: 2,
        cdp_request_id: 2,
        cdp_last: Some("cdp #1 ok=true: {\"result\":{\"value\":1}}".to_string()),
        error: None,
        generation: 1,
    });
}

fn scene_error(state: &mut State) {
    state.base_url = Some("http://127.0.0.1:9".to_string());
    state.shell.wizard_open = false;
    state.shell.open_tool(ToolId::Files);
    state.status = Status::Error("请求 http://127.0.0.1:9/health 失败".into());
}

fn scene_shell(state: &mut State) {
    scene_ready(state);
    state.shell = ShellState::new();
    state.shell.wizard_open = false;
}

#[cfg_attr(target_arch = "wasm32", wasm_bindgen::prelude::wasm_bindgen(start))]
pub fn start() {
    #[cfg(not(target_arch = "wasm32"))]
    let _single_instance_guard = {
        let args: Vec<String> = std::env::args().skip(1).collect();
        let headless = args.iter().any(|arg| {
            matches!(arg.as_str(), "--scene" | "--tree" | "--snap" | "--script" | "--headless")
        });
        if headless || std::env::var_os("ADL_SINGLE_INSTANCE_DISABLE").is_some() {
            None
        } else {
            match single_instance::acquire_or_forward(&single_instance::instance_id(), &args) {
                Ok(Some(guard)) => {
                    single_instance::queue_args(&args);
                    Some(guard)
                },
                Ok(None) => return,
                Err(_) => None,
            }
        }
    };
    let base_url = resolve_server_url();
    let mut spec = AppSpec::new(DEFAULT_TITLE, (820.0, 640.0), || unreachable!(), view);
    spec.min_size = Some((720.0, 520.0));
    spec.scenes = &[
        ("ready", scene_ready),
        ("wizard", scene_wizard),
        ("workspace", scene_workspace),
        ("terminal", scene_terminal),
        ("browser", scene_browser),
        ("error", scene_error),
        ("shell", scene_shell),
    ];
    spec.setup = Some(setup_state);
    spec.poll = Some(poll_state);
    let app = rune::App::new(spec)
        .titlebar(Titlebar::new(TITLEBAR_HEIGHT))
        .on_key_capture(on_key_capture);
    let handle = app.handle();
    #[cfg(target_arch = "wasm32")]
    let wasm_handle = handle.clone();
    app.init(move || {
        #[cfg(not(target_arch = "wasm32"))]
        {
            State::new(base_url)
        }
        #[cfg(target_arch = "wasm32")]
        {
            State::new(base_url, wasm_handle)
        }
    })
    .on_ready(move |_| {
        handle.update(|state, tx| {
            tx.instant();
            request_probe(state, true);
        });
    })
    .run();
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::rune_json::Value;
    use std::collections::BTreeMap;

    fn find_node<'a>(node: &'a Value, pred: &impl Fn(&Value) -> bool) -> Option<&'a Value> {
        if pred(node) {
            return Some(node);
        }
        node.get("children")?.as_array()?.iter().find_map(|child| find_node(child, pred))
    }

    fn by_key<'a>(tree: &'a Value, key: &str) -> Option<&'a Value> {
        find_node(tree, &|n| n.get("key").and_then(Value::as_str) == Some(key))
    }

    fn node_text<'a>(tree: &'a Value, key: &str) -> Option<&'a str> {
        let node = by_key(tree, key)?;
        node.get("name")
            .and_then(Value::as_str)
            .or_else(|| node.get("value").and_then(Value::as_str))
            .or_else(|| {
                find_node(node, &|n| {
                    n.get("value").and_then(Value::as_str).is_some()
                        || n.get("name").and_then(Value::as_str).is_some()
                })
                .and_then(|n| {
                    n.get("value")
                        .and_then(Value::as_str)
                        .or_else(|| n.get("name").and_then(Value::as_str))
                })
            })
    }

    #[test]
    fn browser_scene_exposes_profile_tabs_and_download_actions() {
        let mut state = State::new(None);
        scene_browser(&mut state);
        state.browser_bookmarks_export = Some("<html></html>".to_string());
        let mut rt = rune::Runtime::new(state, view, (1280.0, 800.0), rune::Env::new(true, 1.0));
        rt.frame(0.0);
        let tree = rt.accessibility_json();
        for key in [
            "browser-tabs",
            "browser-tab-1",
            "browser-tab-screenshot-1",
            "browser-new-tab",
            "browser-profile-row",
            "browser-profile-shared",
            "browser-profile-isolated",
            "browser-profile-silent",
            "browser-downloads",
            "browser-downloads-clear",
            "browser-download-0",
            "browser-download-redownload-0",
            "browser-download-remove-0",
            "browser-bookmarks-export",
            "browser-bookmarks-export-save",
            "browser-bookmarks-export-close",
            "browser-bookmarks-import",
            "browser-devtools",
            "browser-clear-site",
            "browser-clear-profile",
            "browser-rule-allow-location",
            "browser-rule-deny-location",
            "browser-rule-allow-notifications",
            "browser-rule-deny-notifications",
            "browser-cdp-row",
            "browser-cdp-refresh",
            "browser-cdp-call-row",
            "browser-cdp-method",
            "browser-cdp-params",
            "browser-cdp-run",
            "browser-cdp-last",
            "browser-favicon-row",
            "browser-favicon",
            "browser-screenshot",
            "browser-screenshot-panel",
            "browser-screenshot-title",
            "browser-screenshot-clear",
            "browser-screenshot-image",
        ] {
            assert!(by_key(&tree, key).is_some(), "missing browser key {key}");
        }
    }

    #[test]
    fn terminal_scene_supports_tabs_split_shell_menu_and_search() {
        let mut state = State::new(None);
        scene_terminal(&mut state);
        let mut rt = rune::Runtime::new(state, view, (1280.0, 800.0), rune::Env::new(true, 1.0));
        rt.frame(0.0);
        let tree = rt.accessibility_json();
        for key in [
            "terminal-tabs",
            "terminal-tab-1",
            "terminal-new",
            "terminal-shell-row",
            "terminal-shell-powershell",
            "terminal-shell-wsl",
            "terminal-menu",
            "terminal-search-toggle",
            "terminal-pane-1",
            "terminal-output-1",
            "terminal-input-1",
            "terminal-line-0",
        ] {
            assert!(by_key(&tree, key).is_some(), "missing terminal key {key}");
        }
        rt.click("terminal-shell-wsl");
        rt.frame(0.016);
        assert_eq!(rt.state.terminals.shell, "wsl");
        rt.click("terminal-new");
        rt.frame(0.016);
        let tree = rt.accessibility_json();
        assert!(by_key(&tree, "terminal-tab-2").is_some());
        assert_eq!(rt.state.terminals.panes.len(), 2);
        rt.click("terminal-menu");
        rt.frame(0.016);
        let tree = rt.accessibility_json();
        assert!(by_key(&tree, "terminal-menu-popover").is_some());
        rt.click("terminal-layout-split-v");
        rt.frame(0.016);
        let tree = rt.accessibility_json();
        assert!(by_key(&tree, "terminal-split-v").is_some());
        rt.click("terminal-search-toggle");
        rt.frame(0.016);
        assert!(by_key(&rt.accessibility_json(), "terminal-search-input").is_some());
        rt.click("terminal-tab-close-2");
        rt.frame(0.016);
        assert_eq!(rt.state.terminals.panes.len(), 1);
    }

    #[test]
    fn settings_groups_expose_general_shortcuts_harness_and_about_content() {
        let mut state = State::new(None);
        scene_ready(&mut state);
        let mut rt = rune::Runtime::new(state, view, (1280.0, 800.0), rune::Env::new(true, 1.0));
        rt.frame(0.0);
        for (group, expected_key) in [
            (SettingsGroup::General, "settings-general"),
            (SettingsGroup::Shortcuts, "settings-shortcuts"),
            (SettingsGroup::Workspace, "settings-workspace-group"),
            (SettingsGroup::Storage, "settings-storage"),
            (SettingsGroup::Browser, "settings-browser"),
            (SettingsGroup::OpenMethod, "settings-open-method"),
            (SettingsGroup::Terminal, "settings-terminal"),
            (SettingsGroup::Network, "settings-network"),
            (SettingsGroup::Dsh, "settings-dsh"),
            (SettingsGroup::Opencode, "settings-opencode"),
            (SettingsGroup::About, "settings-about"),
        ] {
            rt.click(&format!("settings-group-{}", group.id()));
            rt.frame(0.016);
            let tree = rt.accessibility_json();
            assert!(by_key(&tree, expected_key).is_some(), "missing {expected_key}");
            if group == SettingsGroup::Network {
                for key in [
                    "settings-network-refresh",
                    "settings-network-dsh-source",
                    "settings-network-opencode-source",
                ] {
                    assert!(by_key(&tree, key).is_some(), "missing network key {key}");
                }
            }
        }
        rt.click("settings-group-general");
        rt.frame(0.016);
        let tree = rt.accessibility_json();
        assert!(by_key(&tree, "theme-mode-dark").is_some());
        assert!(by_key(&tree, "language-en").is_some());
        rt.click("theme-mode-dark");
        rt.frame(0.016);
        assert_eq!(rt.state.theme_mode, ThemeMode::Dark);
        rt.click("language-en");
        rt.frame(0.016);
        assert_eq!(rt.state.lang, Lang::EnUs);
        rt.click("settings-group-shortcuts");
        rt.frame(0.016);
        assert!(by_key(&rt.accessibility_json(), "shortcut-file.save").is_some());
    }

    #[test]
    fn shell_scene_exposes_regions_tools_settings_nav_and_menu() {
        let mut state = State::new(None);
        scene_shell(&mut state);
        let mut rt = rune::Runtime::new(state, view, (1280.0, 800.0), rune::Env::new(true, 1.0));
        rt.frame(0.0);
        let tree = rt.accessibility_json();
        for key in [
            "titlebar",
            "shell-menu-button",
            "center-tab-strip",
            "leftbar",
            "center-pane",
            "rightpanel",
            "tool-files",
            "tool-changes",
            "tool-browser",
            "tool-terminal",
            "tool-plugins",
            "tool-settings",
            "titlebar-toggle-left",
            "titlebar-toggle-right",
            "titlebar-toggle-both",
            "status-bar",
            "server-status",
            "center-launcher-browser",
            "center-launcher-terminal",
        ] {
            assert!(by_key(&tree, key).is_some(), "missing shell key {key}");
        }
        assert!(by_key(&tree, "nav-wizard").is_none(), "old top-nav must be gone");
        rt.click("tool-settings");
        rt.frame(0.016);
        let tree = rt.accessibility_json();
        assert!(by_key(&tree, "settings-nav").is_some());
        for group in SettingsGroup::ALL {
            let key = format!("settings-group-{}", group.id());
            assert!(by_key(&tree, &key).is_some(), "missing {key}");
        }
        rt.click("settings-group-browser");
        rt.frame(0.016);
        assert!(by_key(&rt.accessibility_json(), "settings-browser-cef").is_some());
        rt.click("shell-menu-button");
        rt.frame(0.016);
        let tree = rt.accessibility_json();
        assert!(by_key(&tree, "hamburger-menu").is_some());
        assert!(by_key(&tree, "menu-item-view.files").is_some());
        assert!(by_key(&tree, "menu-item-settings").is_some());
    }

    #[test]
    fn en_us_keeps_dynamic_workspace_and_file_names_verbatim() {
        let mut state = State::new(None);
        state.lang = i18n::Lang::EnUs;
        scene_workspace(&mut state);
        state.workspace.current.as_mut().unwrap().name = "更新".into();
        if let Some(nodes) = state.workspace.trees.get_mut("/repo/adlo") {
            nodes[1].name = "安装 任务：x.txt".into();
        }
        if let Some(tab) = state.editor.active_tab_mut() {
            tab.edit.text = "安装 任务：line\n".into();
        }
        state.periph.clipboard = vec![periph::ClipboardItemView {
            id: "c1".into(),
            kind: "text".into(),
            preview: "安装 任务：clip".into(),
            source_app: Some("notepad".into()),
            created_at: 1,
        }];
        state.periph.clipboard_open = true;
        let mut rt = rune::Runtime::new(state, view, (1280.0, 800.0), rune::Env::new(true, 1.0));
        rt.frame(0.0);
        let tree = rt.accessibility_json();
        assert_eq!(node_text(&tree, "workspace-name"), Some("更新"));
        assert_eq!(node_text(&tree, "file-node-/repo/adlo-README.md"), Some("安装 任务：x.txt"));
        assert_eq!(node_text(&tree, "file-rename"), Some("Rename"));
        let json = format!("{tree:?}");
        assert!(json.contains("安装 任务：line"), "editor line was rewritten: {json}");
        assert!(
            node_text(&tree, "clipboard-item-0")
                .is_some_and(|text| text.contains("安装 任务：clip")),
            "clipboard preview was rewritten"
        );
        assert!(
            !json.contains("\"name\":\"Update\"") && !json.contains("Install 任务"),
            "dynamic text rewritten"
        );
        i18n::set_current_lang(i18n::Lang::ZhCn);
    }

    #[test]
    fn workspace_scene_shows_tree_changes_file_preview_and_dialog() {
        let mut state = State::new(None);
        scene_workspace(&mut state);
        let mut rt = rune::Runtime::new(state, view, (1280.0, 800.0), rune::Env::new(true, 1.0));
        rt.frame(0.0);
        let tree = rt.accessibility_json();
        for key in [
            "files-toolbar",
            "workspace-search-input",
            "workspace-root-ws-1",
            "file-node-/repo/adlo-src",
            "file-node-/repo/adlo-src/main.rs",
            "file-node-/repo/adlo-README.md",
            "file-selected",
            "editor-panel",
            "editor-tabs",
            "editor-input",
            "editor-path",
            "editor-save",
            "outline-panel",
            "outline-item-0",
        ] {
            assert!(by_key(&tree, key).is_some(), "missing workspace key {key}");
        }
        rt.click("workspace-add");
        rt.frame(0.016);
        let tree = rt.accessibility_json();
        assert!(by_key(&tree, "workspace-dialog").is_some());
        assert!(by_key(&tree, "workspace-dialog-input").is_some());
        assert!(by_key(&tree, "workspace-dialog-browse").is_some());
        rt.click("workspace-dialog-cancel");
        rt.frame(0.016);
        assert!(by_key(&rt.accessibility_json(), "workspace-dialog").is_none());
        rt.click("tool-changes");
        rt.frame(0.016);
        let tree = rt.accessibility_json();
        assert!(by_key(&tree, "workspace-changes").is_some());
        assert!(by_key(&tree, "changes-root-ws-1").is_some());
        assert!(by_key(&tree, "changes-branch-ws-1").is_some());
        assert!(by_key(&tree, "change-node-ws-1-staged-0").is_some());
        assert!(by_key(&tree, "change-node-ws-1-unstaged-0").is_some());
    }

    #[test]
    fn workspace_updates_apply_bundle_dir_file_and_search() {
        let mut state = State::new(None);
        let root = "/repo/demo";
        let bundle = transport::WorkspaceBundle {
            recent: vec![RecentWorkspace {
                id: "ws-1".into(),
                path: root.into(),
                root_path: root.into(),
                name: "demo".into(),
                available: true,
                ..Default::default()
            }],
            current: Some(workspace::WorkspaceSummary {
                name: "demo".into(),
                root_path: root.into(),
            }),
            trees: BTreeMap::from([(
                root.to_string(),
                vec![TreeNode {
                    path: "src".into(),
                    name: "src".into(),
                    kind: "dir".into(),
                    children: vec![],
                }],
            )]),
            tree_errors: BTreeMap::new(),
            git: BTreeMap::from([(
                root.to_string(),
                GitView {
                    is_repo: true,
                    branch: Some("main".into()),
                    staged: vec!["a.rs".into()],
                    ..Default::default()
                },
            )]),
            git_errors: BTreeMap::new(),
        };
        workspace_ui::apply_update(
            &mut state,
            &WorkspaceOp::Refresh,
            Ok(WorkspaceUpdate::Bundle(Ok(bundle))),
        );
        assert_eq!(state.workspace.selected_workspace.as_deref(), Some(root));
        assert!(state.workspace.dir_expanded(root, ""));
        assert_eq!(state.workspace.total_changes(), 1);

        workspace_ui::apply_update(
            &mut state,
            &WorkspaceOp::LoadDir { workspace_path: root.into(), relative_path: "src".into() },
            Ok(WorkspaceUpdate::Dir {
                workspace_path: root.into(),
                relative_path: "src".into(),
                result: Ok(vec![TreeNode {
                    path: "src/main.rs".into(),
                    name: "main.rs".into(),
                    kind: "file".into(),
                    children: vec![],
                }]),
            }),
        );
        assert_eq!(state.workspace.children_for(root, "src").map(|c| c.len()), Some(1));

        state.workspace.selected_file =
            Some(SelectedFile { workspace_path: root.into(), relative_path: "src/main.rs".into() });
        workspace_ui::apply_update(
            &mut state,
            &WorkspaceOp::OpenFile {
                workspace_path: root.into(),
                relative_path: "src/main.rs".into(),
            },
            Ok(WorkspaceUpdate::File {
                workspace_path: root.into(),
                relative_path: "src/main.rs".into(),
                result: Ok(FileDocument {
                    path: "src/main.rs".into(),
                    content: "fn main() {}".into(),
                    last_modified_at: 1,
                }),
                outline: Ok(vec![OutlineItem {
                    id: "1".into(),
                    label: "fn main".into(),
                    kind: "function".into(),
                    line: 1,
                    end_line: None,
                    depth: Some(0),
                }]),
            }),
        );
        assert!(state.workspace.file_doc.is_some());
        assert_eq!(state.workspace.outline.len(), 1);

        state.workspace.search_input = TextEdit::new("main");
        state.workspace.search_query = "main".into();
        state.workspace.search_mode = workspace::SearchMode::FileName;
        workspace_ui::apply_update(
            &mut state,
            &WorkspaceOp::Search {
                mode: workspace::SearchMode::FileName,
                query: "main".into(),
                offset: 0,
                limit: 100,
                workspace_path: Some(root.into()),
                match_case: false,
            },
            Ok(WorkspaceUpdate::Search {
                mode: workspace::SearchMode::FileName,
                query: "main".into(),
                offset: 0,
                workspace_path: Some(root.into()),
                result: Ok(transport::SearchPageResult::FileName {
                    hits: vec![workspace::FileNameHit {
                        path: "src/main.rs".into(),
                        name: "main.rs".into(),
                    }],
                    has_more: true,
                }),
            }),
        );
        assert_eq!(state.workspace.search_file_hits.len(), 1);
        assert!(state.workspace.search_has_more);
        assert!(!state.workspace.search_loading);
    }

    #[test]
    fn editor_diff_and_saved_updates_apply_to_state() {
        let mut state = State::new(None);
        let root = "/repo/demo";
        state.workspace.recent = vec![RecentWorkspace {
            id: "ws-1".into(),
            path: root.into(),
            root_path: root.into(),
            name: "demo".into(),
            available: true,
            ..Default::default()
        }];
        state.workspace.selected_workspace = Some(root.into());
        let id = state.editor.open_document(
            root,
            "src/main.rs",
            FileDocument { path: "src/main.rs".into(), content: "old".into(), last_modified_at: 1 },
            vec![],
        );
        state.editor.edit_for(id).text = "changed".into();
        state.editor.recompute_dirty(id);
        assert!(state.editor.active_tab().unwrap().dirty);
        workspace_ui::apply_update(
            &mut state,
            &WorkspaceOp::SaveFile {
                workspace_path: root.into(),
                relative_path: "src/main.rs".into(),
                content: "changed".into(),
            },
            Ok(WorkspaceUpdate::Saved {
                workspace_path: root.into(),
                relative_path: "src/main.rs".into(),
                result: Ok(FileDocument {
                    path: "src/main.rs".into(),
                    content: "changed".into(),
                    last_modified_at: 2,
                }),
            }),
        );
        assert!(!state.editor.active_tab().unwrap().dirty);
        assert_eq!(state.editor.active_tab().unwrap().saved_content, "changed");
        editor_ui::open_diff(&mut state, root.into(), "src/main.rs".into());
        workspace_ui::apply_update(
            &mut state,
            &WorkspaceOp::ChangePreview {
                workspace_path: root.into(),
                relative_path: "src/main.rs".into(),
            },
            Ok(WorkspaceUpdate::Diff {
                workspace_path: root.into(),
                relative_path: "src/main.rs".into(),
                result: Ok(workspace::ChangePreview {
                    path: "src/main.rs".into(),
                    change_kind: "modified".into(),
                    status: "modified".into(),
                    base_exists: true,
                    current_exists: true,
                    base_content: "old".into(),
                    current_content: "changed".into(),
                }),
            }),
        );
        assert!(state.editor.diff.preview.is_some());
        assert_eq!(state.shell.active_center_kind(), CenterTabKind::Diff);
    }

    #[test]
    fn dropped_workspace_path_resolves_folder_or_parent_directory() {
        let root = std::env::temp_dir().join(format!("adlo-rune-drop-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let file = root.join("demo.txt");
        std::fs::write(&file, "x").unwrap();
        let root_text = root.to_string_lossy().into_owned();
        assert_eq!(dropped_workspace_path(std::slice::from_ref(&root)), Some(root_text.clone()));
        assert_eq!(dropped_workspace_path(std::slice::from_ref(&file)), Some(root_text));
        assert_eq!(dropped_workspace_path(&[]), None);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn workspace_dialog_empty_input_warns_without_network() {
        let mut state = State::new(None);
        state
            .workspace
            .start_dialog(WorkspaceDialog::CreateFile { workspace_path: "/repo/demo".into() }, "");
        workspace_ui::confirm_dialog(&mut state);
        assert!(state.workspace.dialog.is_open());
        assert!(state.workspace.banner_error.is_some());
        assert_eq!(state.shell.toasts.len(), 1);
        assert_eq!(state.shell.toasts[0].kind, ToastKind::Warning);
    }

    #[test]
    fn apply_install_error_records_dep_specific_message() {
        let mut state = State::new(None);
        state.status = Status::Ready(Box::default());
        apply_op_result(
            &mut state,
            Op::Install { dep: "cef".into() },
            Err("network failed".into()),
        );
        assert!(state.busy.is_none());
        assert_eq!(error_for(&state, "cef"), Some("network failed"));
        assert!(error_for(&state, "node").is_none());
    }

    #[test]
    fn apply_probe_success_replaces_snapshot() {
        let mut state = State::new(None);
        let snapshot = Snapshot { health_port: Some(41234), ..Snapshot::default() };
        apply_op_result(&mut state, Op::Probe { initial: true }, Ok(snapshot));
        assert_eq!(state.snapshot().and_then(|s| s.health_port), Some(41234));
        assert!(state.last_message.is_some());
    }

    #[test]
    fn apply_initial_probe_error_sets_status_error() {
        let mut state = State::new(None);
        apply_op_result(&mut state, Op::Probe { initial: true }, Err("unreachable".into()));
        assert!(matches!(state.status, Status::Error(_)));
    }

    #[test]
    fn apply_select_host_success_switches_to_settings() {
        let mut state = State::new(None);
        apply_op_result(
            &mut state,
            Op::SelectHost { deps: vec!["cef".into()] },
            Ok(Snapshot::default()),
        );
        assert_eq!(state.shell.active_tool, ToolId::Settings);
        assert_eq!(state.shell.settings_group, SettingsGroup::Environment);
        assert!(!state.shell.wizard_open);
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn wizard_dismiss_state_persists_and_restores_on_probe() {
        let root = std::env::temp_dir().join(format!("adlo-rune-wizard-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let data_dir = root.to_string_lossy().into_owned();
        let mut state = State::new(None);
        state.status =
            Status::Ready(Box::new(Snapshot { data_dir: data_dir.clone(), ..Default::default() }));
        dismiss_wizard(&mut state);
        assert!(!state.shell.wizard_open);
        assert!(load_wizard_dismissed(&state));

        let mut restored = State::new(None);
        apply_op_result(
            &mut restored,
            Op::Probe { initial: true },
            Ok(Snapshot { data_dir: data_dir.clone(), ..Default::default() }),
        );
        assert!(!restored.shell.wizard_open);

        reopen_wizard(&mut restored);
        assert!(restored.shell.wizard_open);
        assert!(!load_wizard_dismissed(&restored));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn select_host_propagates_http_errors() {
        let result = transport::run_op(
            "http://127.0.0.1:9",
            &Op::SelectHost { deps: vec!["cef".into()] },
            None,
        );
        let error = result.expect_err("unreachable server must fail");
        assert!(error.contains("钉定 cef"), "{error}");
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn browser_launch_for_validates_installed_trust_and_files() {
        let root = std::env::temp_dir().join(format!("adlo-rune-cef-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let version_dir = root.join("env-hosted/cef/installed/158.0.7.77");
        let engine_dir = version_dir.join("Adlo Browser Engine");
        std::fs::create_dir_all(&engine_dir).unwrap();
        for file in
            ["adlo-browser-engine.exe", "adlo-browser-engine.dll", "chrome_elf.dll", "libcef.dll"]
        {
            std::fs::write(engine_dir.join(file), b"x").unwrap();
        }
        std::fs::write(root.join("env-hosted/cef/selected.txt"), "158.0.7.77").unwrap();
        let sha = "a".repeat(64);
        std::fs::write(version_dir.join("trust"), format!("rule=index sha256={sha}")).unwrap();
        let mut state = State::new(None);
        let snapshot = |effective: &str, meets: bool| Snapshot {
            data_dir: root.display().to_string(),
            cef: DepSummary {
                effective: effective.into(),
                meets_baseline: meets,
                ..DepSummary::default()
            },
            ..Snapshot::default()
        };
        state.status = Status::Ready(Box::new(snapshot("host", true)));
        let (_, launch) = browser_launch_for(&state).expect("valid launch");
        assert!(launch.unwrap().executable.ends_with("adlo-browser-engine.exe"));
        state.status = Status::Ready(Box::new(snapshot("system", true)));
        assert!(browser_launch_for(&state).is_err());
        state.status = Status::Ready(Box::new(snapshot("host", false)));
        assert!(browser_launch_for(&state).is_err());
        state.status = Status::Ready(Box::new(snapshot("host", true)));
        std::fs::write(version_dir.join("trust"), "rule=evil sha256=zz").unwrap();
        assert!(browser_launch_for(&state).is_err());
        std::fs::write(version_dir.join("trust"), format!("rule=index sha256={sha}")).unwrap();
        std::fs::remove_file(engine_dir.join("libcef.dll")).unwrap();
        assert!(browser_launch_for(&state).is_err());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn peripheral_scenes_expose_clipboard_sysmon_and_plugins() {
        let mut state = State::new(None);
        state.shell.wizard_open = false;
        state.periph.clipboard = vec![periph::ClipboardItemView {
            id: "c1".into(),
            kind: "text".into(),
            preview: "hello".into(),
            source_app: Some("notepad".into()),
            created_at: 1,
        }];
        state.periph.clipboard_open = true;
        state.periph.sysmon = Some(periph::SysmonView {
            cpu_total: 12.5,
            memory_used: 100,
            memory_total: 400,
            uptime_secs: 60,
            processes: vec![periph::ProcessView {
                pid: 42,
                name: "adl-server".into(),
                cpu_usage: 1.5,
                memory: 64,
            }],
            ..Default::default()
        });
        state.periph.plugins = vec![periph::PluginView {
            id: "translate".into(),
            name: "Translate".into(),
            version: "1.0.0".into(),
            status: "enabled".into(),
            consented: true,
            builtin: true,
            ..Default::default()
        }];
        let mut rt = rune::Runtime::new(state, view, (1280.0, 800.0), rune::Env::new(false, 1.0));
        rt.frame(0.0);
        let tree = rt.accessibility_json();
        for key in [
            "leftbar-clipboard",
            "leftbar-sysmon",
            "clipboard-overlay",
            "clipboard-title",
            "clipboard-refresh",
            "clipboard-clear",
            "clipboard-item-0",
            "clipboard-write-0",
            "clipboard-remove-0",
            "clipboard-close",
        ] {
            assert!(by_key(&tree, key).is_some(), "missing clipboard key {key}");
        }
        let mut state2 = State::new(None);
        state2.shell.wizard_open = false;
        state2.shell.open_tool(ToolId::Plugins);
        state2.periph.plugins = vec![periph::PluginView {
            id: "translate".into(),
            name: "Translate".into(),
            version: "1.0.0".into(),
            status: "enabled".into(),
            consented: true,
            builtin: true,
            ..Default::default()
        }];
        state2.periph.content_scripts = vec![periph::ContentScriptDecisionView {
            plugin_id: "translate".into(),
            injected: true,
            reason: None,
            evals: vec!["(function(){})()".into()],
        }];
        let mut rt = rune::Runtime::new(state2, view, (1280.0, 800.0), rune::Env::new(false, 1.0));
        rt.frame(0.0);
        let tree = rt.accessibility_json();
        for key in [
            "plugins-panel",
            "plugins-dev-doc",
            "plugins-refresh",
            "plugin-row-0",
            "plugin-toggle-0",
            "plugin-stop-0",
            "plugin-uninstall-0",
            "plugins-content-scripts",
            "plugins-content-scripts-check",
            "plugins-content-scripts-url",
            "plugin-content-script-row-0",
            "plugin-content-script-0",
            "plugin-content-script-inject-0",
        ] {
            assert!(by_key(&tree, key).is_some(), "missing plugins key {key}");
        }
        let mut state3 = State::new(None);
        state3.shell.wizard_open = false;
        state3.periph.sysmon_open = true;
        state3.periph.sysmon = Some(periph::SysmonView {
            cpu_total: 3.0,
            memory_used: 10,
            memory_total: 20,
            uptime_secs: 5,
            processes: vec![periph::ProcessView {
                pid: 7,
                name: "adl-server".into(),
                cpu_usage: 2.0,
                memory: 4,
            }],
            ..Default::default()
        });
        let mut rt = rune::Runtime::new(state3, view, (1280.0, 800.0), rune::Env::new(false, 1.0));
        rt.frame(0.0);
        let tree = rt.accessibility_json();
        for key in [
            "sysmon-overlay",
            "sysmon-title",
            "sysmon-refresh",
            "sysmon-summary",
            "sysmon-process-0",
            "sysmon-close",
        ] {
            assert!(by_key(&tree, key).is_some(), "missing sysmon key {key}");
        }
    }

    #[test]
    fn harness_settings_show_version_status_catalog_and_task() {
        let mut state = State::new(None);
        state.shell.wizard_open = false;
        state.shell.open_settings_group(SettingsGroup::Dsh);
        state.harness.dsh.loaded = true;
        state.harness.dsh.bundle = harness::HarnessBundle {
            status: Some(harness::HarnessVersionStatus {
                current_selected: Some("1.0.0".into()),
                installed: vec!["1.0.0".into(), "0.9.0".into()],
                latest_available: Some("1.1.0".into()),
                has_update: true,
                prerelease_available: Some("1.2.0-beta.1".into()),
                has_prerelease_update: true,
            }),
            catalog: Some(harness::HarnessCatalog {
                stable: vec!["1.1.0".into(), "1.0.0".into()],
                prerelease: vec!["1.2.0-beta.1".into()],
                latest_stable: Some("1.1.0".into()),
                latest_prerelease: Some("1.2.0-beta.1".into()),
            }),
            task: Some(harness::HarnessTask {
                kind: "dsh-install".into(),
                version: "1.1.0".into(),
                phase: "installing".into(),
                percent: Some(40),
                done: 4,
                total: 10,
                cancellable: true,
            }),
            source: Some(harness::DshSourceStatusView {
                system_path: Some("C:/bin/dsh.exe".into()),
                system_version: Some("0.2.1".into()),
                running: Some(harness::DshRunningView {
                    url: "http://127.0.0.1:3080".into(),
                    port: 3080,
                    managed: true,
                    version: Some("1.0.0".into()),
                    source: Some("host".into()),
                }),
                version_source_mode: Some("auto".into()),
                effective: Some("host".into()),
                host_version: Some("1.0.0".into()),
                npm_registry: Some("https://registry.npmjs.org".into()),
                proxy_mode: Some("auto".into()),
                ..Default::default()
            }),
            source_errors: Vec::new(),
            action_note: Some("DSH 已启动：http://127.0.0.1:3080/".into()),
            test_result: Some(harness::DshTestView {
                reachable: true,
                latency_ms: Some(42),
                error_kind: None,
                http_status: None,
            }),
            test_error: None,
            opened_url: None,
            port_conflict: None,
            errors: Vec::new(),
        };
        let mut rt = rune::Runtime::new(state, view, (1280.0, 800.0), rune::Env::new(false, 1.0));
        rt.frame(0.0);
        let tree = rt.accessibility_json();
        for key in [
            "settings-dsh",
            "dsh-settings",
            "dsh-refresh",
            "dsh-update",
            "dsh-reinstall",
            "dsh-version-status",
            "dsh-version-prerelease",
            "dsh-installed-version-0",
            "dsh-revert-1",
            "dsh-uninstall-1",
            "dsh-task",
            "dsh-task-cancel",
            "dsh-install-input",
            "dsh-install-button",
            "dsh-catalog-stable-0",
            "dsh-catalog-install-stable-0",
            "dsh-source",
            "dsh-source-mode-auto",
            "dsh-source-mode-system",
            "dsh-source-mode-host",
            "dsh-source-system",
            "dsh-source-running",
            "dsh-source-registry",
            "dsh-source-proxy",
            "dsh-mirror-input",
            "dsh-mirror-save",
            "dsh-test-input",
            "dsh-test-button",
            "dsh-test-result",
            "dsh-runtime-row",
            "dsh-open",
            "dsh-restart",
            "dsh-action-note",
        ] {
            assert!(by_key(&tree, key).is_some(), "missing harness key {key}");
        }
    }

    #[test]
    fn dsh_port_conflict_overlay_confirms_or_cancels() {
        let mut state = State::new(None);
        state.shell.wizard_open = false;
        state.dsh_port_conflict = Some(harness::DshPortConflict {
            port: 3080,
            processes: vec![harness::DshPortProcess {
                pid: 42,
                name: "node.exe".into(),
                is_dsh: true,
            }],
        });
        let view = |state: &State, _cx: &mut rune::Cx<State>| {
            let t = Theme::new(true);
            dsh_port_conflict_overlay(state, &t)
        };
        let mut rt = rune::Runtime::new(state, view, (1280.0, 800.0), rune::Env::new(false, 1.0));
        rt.frame(0.0);
        let tree = rt.accessibility_json();
        for key in [
            "dsh-conflict-overlay",
            "dsh-conflict-dialog",
            "dsh-conflict-title",
            "dsh-conflict-process-0",
            "dsh-conflict-cancel",
            "dsh-conflict-confirm",
        ] {
            assert!(by_key(&tree, key).is_some(), "missing conflict key {key}");
        }
        rt.click("dsh-conflict-cancel");
        rt.frame(0.0);
        assert!(by_key(&rt.accessibility_json(), "dsh-conflict-overlay").is_none());

        let mut state = State::new(None);
        state.shell.wizard_open = false;
        state.dsh_port_conflict = Some(harness::DshPortConflict {
            port: 3080,
            processes: vec![harness::DshPortProcess {
                pid: 7,
                name: "other.exe".into(),
                is_dsh: false,
            }],
        });
        let mut rt = rune::Runtime::new(state, view, (1280.0, 800.0), rune::Env::new(false, 1.0));
        rt.frame(0.0);
        rt.click("dsh-conflict-confirm");
        rt.frame(0.0);
        assert!(by_key(&rt.accessibility_json(), "dsh-conflict-overlay").is_none());
    }

    #[test]
    fn environment_settings_show_dep_actions_and_custom_path() {
        let mut state = State::new(None);
        state.shell.wizard_open = false;
        state.shell.open_settings_group(SettingsGroup::Environment);
        let snapshot = Snapshot {
            data_dir: std::env::temp_dir()
                .join(format!("adlo-rune-env-{}", std::process::id()))
                .to_string_lossy()
                .into_owned(),
            node: DepSummary {
                effective: "host".into(),
                mode: "host".into(),
                installed_version: Some("24.22.1".into()),
                baseline_version: "24.22.1".into(),
                meets_baseline: true,
                path: Some("C:/hosted/node/node.exe".into()),
            },
            task: Some(TaskSummary {
                kind: "env-node-install".into(),
                phase: "installing".into(),
                percent: Some(50),
                error: None,
            }),
            ..Default::default()
        };
        state.status = Status::Ready(Box::new(snapshot));
        let mut rt = rune::Runtime::new(state, view, (1280.0, 1600.0), rune::Env::new(false, 1.0));
        rt.frame(0.0);
        let tree = rt.accessibility_json();
        for key in [
            "settings-environment",
            "env-task",
            "env-aggregate-ready",
            "env-dsh-status",
            "env-opencode-status",
            "env-diagnostics-note",
            "env-wizard-resume-row",
            "env-wizard-resume-banner",
            "env-wizard-resume",
            "env-diagnostic-actions",
            "env-diagnostic-copy",
            "env-diagnostic-preview-toggle",
            "settings-env-refresh",
            "settings-env-reset-defaults",
            "env-dep-node",
            "env-dep-line-node",
            "env-dep-path-node",
            "env-mode-node-auto",
            "env-mode-node-system",
            "env-mode-node-host",
            "env-mode-node-custom",
            "env-refresh-node",
            "env-uninstall-node",
            "env-dep-cef",
            "env-mode-cef-host",
            "env-dep-webview2",
            "env-dep-adlserver",
            "env-custom-input",
            "env-custom-save-node",
            "env-custom-save-git",
            "env-custom-save-bash",
        ] {
            assert!(by_key(&tree, key).is_some(), "missing env key {key}");
        }
        rt.click("env-diagnostic-preview-toggle");
        rt.frame(0.0);
        let tree = rt.accessibility_json();
        assert!(by_key(&tree, "env-diagnostic-preview").is_some());
        rt.click("env-diagnostic-preview-toggle");
        rt.frame(0.0);
        rt.click("env-diagnostic-copy");
        rt.frame(0.0);
        assert!(rt.state.env_report_note.is_some());
        assert!(!rt.state.shell.wizard_open);
        rt.click("env-wizard-resume");
        rt.frame(0.0);
        assert!(rt.state.shell.wizard_open);
    }

    #[test]
    fn environment_diagnostic_report_lists_all_dependencies_and_task() {
        let snapshot = Snapshot {
            data_dir: "/data/root".into(),
            health_port: Some(41234),
            node: DepSummary {
                effective: "host".into(),
                baseline_version: "24.22.1".into(),
                installed_version: Some("24.22.1".into()),
                meets_baseline: true,
                mode: "host".into(),
                path: Some("/hosted/node/node.exe".into()),
            },
            task: Some(TaskSummary {
                kind: "env-node-install".into(),
                phase: "failed".into(),
                percent: Some(40),
                error: Some("disk full".into()),
            }),
            dsh_ready: true,
            dsh_note: "system".into(),
            opencode_ready: false,
            opencode_note: "missing".into(),
            ..Default::default()
        };
        let report = settings_ui::environment_diagnostic_report(&snapshot);
        assert!(report.contains("dataDir: /data/root"));
        assert!(report.contains("healthPort: 41234"));
        assert!(report.contains("env-node-install"));
        assert!(report.contains("disk full"));
        for key in [
            "environmentDepNode",
            "environmentDepGit",
            "environmentDepBash",
            "environmentDepCef",
            "environmentDepWebview2",
            "environmentDepAdlserver",
        ] {
            assert!(report.contains(key), "missing {key}");
        }
        assert!(report.contains("dsh: ready=true note=system"));
        assert!(report.contains("opencode: ready=false note=missing"));
        assert!(report.contains("排障手册：env-node"));
        assert!(report.contains("排障手册：env-model-credential"));
    }

    #[test]
    fn terminal_settings_show_wsl_detection_results() {
        let mut state = State::new(None);
        state.shell.wizard_open = false;
        state.shell.open_settings_group(SettingsGroup::Terminal);
        state.periph.wsl = Some(periph::WslDetectionView {
            supported: true,
            distros: vec![periph::WslDistroView {
                name: "Ubuntu 24.04".into(),
                version: 2,
                is_default: true,
                duplicate_count: 1,
            }],
        });
        state.terminals.reconcile_wsl_profiles(&[periph::WslDistroView {
            name: "Ubuntu 24.04".into(),
            version: 2,
            is_default: true,
            duplicate_count: 1,
        }]);
        let mut rt = rune::Runtime::new(state, view, (1280.0, 800.0), rune::Env::new(false, 1.0));
        rt.frame(0.0);
        let tree = rt.accessibility_json();
        for key in [
            "settings-terminal",
            "settings-terminal-default-profile",
            "settings-terminal-default-powershell",
            "settings-terminal-availability",
            "settings-terminal-wsl-detect",
            "terminal-wsl-reset",
            "settings-terminal-wsl-summary",
            "settings-terminal-wsl-distro-0",
            "terminal-wsl-toggle-0",
        ] {
            assert!(by_key(&tree, key).is_some(), "missing wsl key {key}");
        }
        rt.click("terminal-wsl-toggle-0");
        rt.frame(0.0);
        assert_eq!(rt.state.terminals.injected_wsl_profiles.len(), 1);
        assert_eq!(rt.state.terminals.injected_wsl_profiles[0].name, "Ubuntu 24.04");
        rt.click("terminal-wsl-reset");
        rt.frame(0.0);
        assert!(rt.state.terminals.injected_wsl_profiles.is_empty());
    }

    #[test]
    fn app_info_preferences_apply_once_on_first_load() {
        let mut state = State::new(None);
        periph_ui::apply_update(
            &mut state,
            periph::PeripheralUpdate::AppInfo(Ok(periph::AppInfoView {
                language: Some("en-US".into()),
                theme_mode: Some("dark".into()),
                ..Default::default()
            })),
        );
        assert_eq!(state.theme_mode, ThemeMode::Dark);
        assert_eq!(state.lang, Lang::EnUs);
        assert!(state.periph.prefs_applied);
        state.theme_mode = ThemeMode::Light;
        periph_ui::apply_update(
            &mut state,
            periph::PeripheralUpdate::AppInfo(Ok(periph::AppInfoView {
                language: Some("zh-CN".into()),
                theme_mode: Some("dark".into()),
                ..Default::default()
            })),
        );
        assert_eq!(state.theme_mode, ThemeMode::Light);
        assert_eq!(state.lang, Lang::EnUs);
    }

    #[test]
    fn settings_search_filters_groups_and_general_has_reset() {
        let mut state = State::new(None);
        state.shell.wizard_open = false;
        state.shell.open_settings_group(SettingsGroup::General);
        state.settings_search_input = TextEdit::new("browser");
        let mut rt = rune::Runtime::new(state, view, (1280.0, 800.0), rune::Env::new(false, 1.0));
        rt.frame(0.0);
        let tree = rt.accessibility_json();
        for key in ["settings-search", "settings-search-clear", "settings-group-browser"] {
            assert!(by_key(&tree, key).is_some(), "missing settings search key {key}");
        }
        assert!(by_key(&tree, "settings-group-general").is_none());
        assert!(by_key(&tree, "settings-reset-preferences").is_some());

        let mut state = State::new(None);
        state.shell.wizard_open = false;
        state.shell.open_settings_group(SettingsGroup::General);
        state.settings_search_input = TextEdit::new("zzzz-no-match");
        let mut rt = rune::Runtime::new(state, view, (1280.0, 800.0), rune::Env::new(false, 1.0));
        rt.frame(0.0);
        let tree = rt.accessibility_json();
        assert!(by_key(&tree, "settings-search-empty").is_some());
    }

    #[test]
    fn settings_search_result_switches_group_and_highlights_anchor() {
        let mut state = State::new(None);
        state.shell.wizard_open = false;
        state.lang = Lang::ZhCn;
        state.shell.open_settings_group(SettingsGroup::Browser);
        state.settings_search_input = TextEdit::new("主题");
        let mut rt = rune::Runtime::new(state, view, (1280.0, 800.0), rune::Env::new(false, 1.0));
        rt.frame(0.0);
        let tree = rt.accessibility_json();
        assert!(by_key(&tree, "settings-search-results").is_some());
        assert!(by_key(&tree, "settings-search-result-0").is_some());
        rt.click("settings-search-result-0");
        rt.frame(0.0);
        assert_eq!(rt.state.shell.settings_group, SettingsGroup::General);
        assert_eq!(rt.state.settings_highlight.as_deref(), Some("general.theme"));
        let tree = rt.accessibility_json();
        assert!(by_key(&tree, "settings-theme-row").is_some());

        rt.click("settings-search-clear");
        rt.frame(0.0);
        assert!(rt.state.settings_highlight.is_none());
        assert!(by_key(&rt.accessibility_json(), "settings-search-results").is_none());
    }

    #[test]
    fn open_method_and_browser_settings_show_preferences() {
        let mut state = State::new(None);
        state.shell.wizard_open = false;
        state.shell.open_settings_group(SettingsGroup::OpenMethod);
        state.periph.app_info = Some(periph::AppInfoView {
            link_open_method: Some("panel".into()),
            agent_link_intercept: Some(false),
            ..Default::default()
        });
        let mut rt = rune::Runtime::new(state, view, (1280.0, 800.0), rune::Env::new(false, 1.0));
        rt.frame(0.0);
        let tree = rt.accessibility_json();
        for key in [
            "settings-open-method",
            "open-method-middle",
            "open-method-panel",
            "settings-open-method-current",
        ] {
            assert!(by_key(&tree, key).is_some(), "missing open method key {key}");
        }
        let mut state = State::new(None);
        state.shell.wizard_open = false;
        state.shell.open_settings_group(SettingsGroup::Browser);
        state.periph.app_info =
            Some(periph::AppInfoView { agent_link_intercept: Some(false), ..Default::default() });
        state.browser_background_path = Some("C:/bg/demo.png".to_string());
        state.periph.default_browser = Some(default_browser::DefaultBrowserStatus {
            supported: true,
            is_default: false,
            http_default: true,
            https_default: false,
            html_default: false,
        });
        let mut rt = rune::Runtime::new(state, view, (1280.0, 800.0), rune::Env::new(false, 1.0));
        rt.frame(0.0);
        let tree = rt.accessibility_json();
        for key in [
            "settings-browser-agent-intercept",
            "settings-browser-default-summary",
            "settings-browser-default-actions",
            "settings-browser-default-check",
            "settings-browser-default-register",
            "settings-browser-media-session-row",
            "settings-browser-media-play",
            "settings-browser-media-pause",
            "settings-browser-media-clear",
            "settings-browser-media-commands",
            "settings-browser-port-scan-row",
            "settings-browser-port-scan",
            "settings-browser-port-scan-label",
            "settings-browser-background-row",
            "settings-browser-background-label",
            "settings-browser-background-pick",
            "settings-browser-background-clear",
            "settings-browser-background-path",
        ] {
            assert!(by_key(&tree, key).is_some(), "missing browser key {key}");
        }
    }

    #[test]
    fn about_settings_show_app_info_fields() {
        let mut state = State::new(None);
        state.shell.wizard_open = false;
        state.shell.open_settings_group(SettingsGroup::About);
        state.periph.app_info = Some(periph::AppInfoView {
            app_name: "Adlo".into(),
            version: "1.2.3".into(),
            shell: "browser".into(),
            webview_version: Some("141.0.0".into()),
            os: "windows".into(),
            arch: "x86_64".into(),
            log_dir: "C:/logs".into(),
            language: Some("zh-CN".into()),
            theme_mode: Some("dark".into()),
            link_open_method: None,
            agent_link_intercept: None,
        });
        state.periph.update_check = Some(update::UpdateCheckView {
            current_version: "1.2.3".into(),
            available: true,
            version: Some("1.3.0".into()),
            notes: Some("修复若干问题".into()),
            source: Some("gitee".into()),
            install_url: Some("https://example.test/adlo.exe".into()),
            downloaded: true,
            install_ready: true,
            action_note: Some("更新包已下载并通过签名校验".into()),
            ..Default::default()
        });
        state.update_progress = Some(update::DownloadProgress {
            active: true,
            downloaded: 512,
            total: Some(1024),
            cancel_requested: false,
            generation: 1,
        });
        let mut rt = rune::Runtime::new(state, view, (1280.0, 800.0), rune::Env::new(false, 1.0));
        rt.frame(0.0);
        let tree = rt.accessibility_json();
        for key in [
            "settings-about",
            "about-version",
            "about-runtime",
            "about-webview",
            "about-log-dir",
            "about-refresh",
            "about-check-update",
            "about-download-update",
            "about-install-update",
            "about-update-status",
            "about-update-notes",
            "about-update-note",
            "about-update-install-note",
            "about-update-progress-row",
            "about-update-progress",
            "about-update-cancel",
        ] {
            assert!(by_key(&tree, key).is_some(), "missing about key {key}");
        }
    }

    #[test]
    fn editor_highlight_preview_renders_tokens_and_folds() {
        let mut state = State::new(None);
        state.shell.wizard_open = false;
        state.shell.open_center(CenterTabKind::File);
        state.editor.open_document(
            "/repo",
            "src/main.rs",
            workspace::FileDocument {
                path: "src/main.rs".into(),
                content: "fn a() {\n    let x = 42;\n}\n".into(),
                last_modified_at: 1,
            },
            Vec::new(),
        );
        state.editor.highlight = true;
        let mut rt = rune::Runtime::new(state, view, (1280.0, 800.0), rune::Env::new(false, 1.0));
        rt.frame(0.0);
        let tree = rt.accessibility_json();
        for key in [
            "editor-toggle-highlight",
            "editor-highlighted",
            "highlight-line-0",
            "editor-fold-0",
            "highlight-gutter-1",
            "highlight-line-2",
        ] {
            assert!(by_key(&tree, key).is_some(), "missing highlight key {key}");
        }
        let mut state = State::new(None);
        state.shell.wizard_open = false;
        state.shell.open_center(CenterTabKind::File);
        state.editor.open_document(
            "/repo",
            "src/main.rs",
            workspace::FileDocument {
                path: "src/main.rs".into(),
                content: "fn a() {\n    let x = 42;\n}\n".into(),
                last_modified_at: 1,
            },
            Vec::new(),
        );
        state.editor.highlight = true;
        state.editor.collapsed_folds.insert(0);
        let mut rt = rune::Runtime::new(state, view, (1280.0, 800.0), rune::Env::new(false, 1.0));
        rt.frame(0.0);
        let tree = rt.accessibility_json();
        assert!(by_key(&tree, "editor-fold-summary-0").is_some());
        assert!(by_key(&tree, "highlight-line-1").is_none());
    }

    #[test]
    fn editor_media_preview_renders_meta_and_image() {
        let mut state = State::new(None);
        state.shell.wizard_open = false;
        state.shell.open_center(CenterTabKind::File);
        state.editor.open_media_tab("/repo", "assets/logo.png");
        state.editor.begin_media("/repo", "assets/logo.png");
        let png = rune::image::encode_png_rgba8(2, 2, &[255, 0, 0, 255].repeat(4))
            .expect("encode png fixture");
        state.editor.apply_media("/repo", "assets/logo.png", Ok(("image/png".into(), png)));
        let mut rt = rune::Runtime::new(state, view, (1280.0, 800.0), rune::Env::new(false, 1.0));
        rt.frame(0.0);
        let tree = rt.accessibility_json();
        for key in ["editor-panel", "media-preview", "media-meta", "media-image"] {
            assert!(by_key(&tree, key).is_some(), "missing media key {key}");
        }
    }

    #[test]
    fn editor_pdf_preview_shows_page_controls_and_paging() {
        let mut state = State::new(None);
        state.shell.wizard_open = false;
        state.shell.open_center(CenterTabKind::File);
        state.editor.open_media_tab("/repo", "docs/spec.pdf");
        state.editor.begin_media("/repo", "docs/spec.pdf");
        let pdf =
            b"%PDF-1.7\n1 0 obj\n<< /Type /Page >>\nendobj\n2 0 obj\n<< /Type /Page >>\nendobj\n";
        state.editor.apply_media(
            "/repo",
            "docs/spec.pdf",
            Ok(("application/pdf".into(), pdf.to_vec())),
        );
        state.editor.media.source_bytes = None;
        let mut rt = rune::Runtime::new(state, view, (1280.0, 800.0), rune::Env::new(false, 1.0));
        rt.frame(0.0);
        let tree = rt.accessibility_json();
        for key in ["media-pdf-controls", "media-pdf-prev", "media-pdf-page", "media-pdf-next"] {
            assert!(by_key(&tree, key).is_some(), "missing pdf key {key}");
        }
        assert_eq!(rt.state.editor.media.pdf_page_count, 2);
        rt.click("media-pdf-next");
        rt.frame(0.0);
        assert_eq!(rt.state.editor.media.pdf_page, 1);
        rt.click("media-pdf-prev");
        rt.frame(0.0);
        assert_eq!(rt.state.editor.media.pdf_page, 0);
    }

    #[test]
    fn changes_patch_review_shows_set_files_hunks_and_actions() {
        let mut state = State::new(None);
        state.shell.wizard_open = false;
        state.shell.open_tool(ToolId::Changes);
        state.patch_ui.open = true;
        state.patch_ui.input = TextEdit::new("ps1");
        state.patch_ui.view = Some(patch::PatchSetView {
            id: "ps1".into(),
            title: "Fix bug".into(),
            summary: "one file".into(),
            status: "ready".into(),
            files: vec![patch::FilePatchView {
                relative_path: "src/a.rs".into(),
                hunks: vec![patch::PatchHunkView {
                    id: "h1".into(),
                    preview: "@@ -1 +1 @@".into(),
                    before_text: "old".into(),
                    after_text: "new".into(),
                    decision: "pending".into(),
                }],
            }],
        });
        let mut rt = rune::Runtime::new(state, view, (1280.0, 800.0), rune::Env::new(false, 1.0));
        rt.frame(0.0);
        let tree = rt.accessibility_json();
        for key in [
            "patch-review",
            "patch-review-title",
            "patch-id-input",
            "patch-load",
            "patch-title",
            "patch-summary",
            "patch-apply",
            "patch-rollback",
            "patch-file-0",
            "patch-file-path-0",
            "patch-hunk-0-0",
            "patch-hunk-detail-0-0",
            "patch-hunk-accept-0-0",
            "patch-hunk-reject-0-0",
            "patch-hunk-pending-0-0",
        ] {
            assert!(by_key(&tree, key).is_some(), "missing patch key {key}");
        }
        let mut state = State::new(None);
        state.shell.wizard_open = false;
        state.shell.open_tool(ToolId::Changes);
        let mut rt = rune::Runtime::new(state, view, (1280.0, 800.0), rune::Env::new(false, 1.0));
        rt.frame(0.0);
        let tree = rt.accessibility_json();
        assert!(by_key(&tree, "changes-patch-review-toggle").is_some());
    }

    #[test]
    fn git_visibility_toggle_and_view_expose_chart_sections() {
        let mut state = State::new(None);
        state.shell.wizard_open = false;
        state.shell.open_tool(ToolId::Changes);
        state.git_vis.root_path = "E:/repo".to_string();
        let mut rt = rune::Runtime::new(state, view, (1280.0, 800.0), rune::Env::new(false, 1.0));
        rt.frame(0.0);
        let tree = rt.accessibility_json();
        assert!(by_key(&tree, "changes-git-vis-toggle").is_some());

        let mut state = State::new(None);
        state.shell.wizard_open = false;
        state.shell.open_tool(ToolId::Changes);
        state.git_vis.open = true;
        state.git_vis.root_path = "E:/repo".to_string();
        state.git_vis.bundle = Some(git_vis::GitVisBundle {
            commits: vec![git_vis::CommitRowView {
                short_hash: "abc1234".into(),
                author: "Alice".into(),
                date: "2026-12-01".into(),
                message: "init".into(),
            }],
            contributor_count: 1,
            branch_nodes: vec![git_vis::BranchNodeView {
                short_hash: "abc1234".into(),
                branch: "main".into(),
                refs: vec!["HEAD".into()],
                author: "Alice".into(),
                message: "init".into(),
                ..Default::default()
            }],
            branches: vec!["main".into()],
            edges: 0,
            evolution_days: vec![git_vis::CodeEvolutionDayView {
                date: "2026-12-01".into(),
                additions: 10,
                deletions: 2,
            }],
            contributor_modules: vec![git_vis::ContributorModuleView {
                author: "Alice".into(),
                modules: vec![git_vis::ModuleEntryView { module: "src".into(), count: 3 }],
            }],
            hotspots: vec![git_vis::HotspotFileView {
                path: "src/a.rs".into(),
                change_count: 4,
                additions: 10,
                deletions: 2,
                last_modified: "2026-12-01".into(),
            }],
            first_year: Some(2024),
            errors: Vec::new(),
            daily_commits: Vec::new(),
        });
        let mut rt = rune::Runtime::new(state, view, (1280.0, 800.0), rune::Env::new(false, 1.0));
        rt.frame(0.0);
        let tree = rt.accessibility_json();
        for key in [
            "git-vis-view",
            "git-vis-title",
            "git-vis-back",
            "git-vis-refresh",
            "git-vis-root",
            "git-vis-summary",
            "git-vis-node-0",
            "git-vis-commit-0",
            "git-vis-day-0",
            "git-vis-contributor-0",
            "git-vis-hotspot-0",
        ] {
            assert!(by_key(&tree, key).is_some(), "missing git-vis key {key}");
        }
    }

    #[test]
    fn wizard_status_reflects_busy_and_error() {
        let mut state = State::new(None);
        let snapshot = Snapshot::default();
        state.busy = Some("安装 cef".into());
        assert_eq!(wizard_status_text(&state, &snapshot, WizardItemId::Cef), "进行中…");
        state.busy = None;
        state.last_error = Some(("cef".into(), "boom".into()));
        assert_eq!(wizard_status_text(&state, &snapshot, WizardItemId::Cef), "失败");
    }
}
