#![forbid(unsafe_code)]

//! Adlo shell skeleton on Rune (Slice 4).
//!
//! Shared source renders on desktop and `wasm32`; the shell talks to the local
//! `adl-server` over HTTP (`/health`, `/env/status`, `/env/install`,
//! `/env/recheck`, `/env/select-source`) and exposes the first-run wizard
//! (node → git → bash → cef → dsh → opencode) plus the read-only CEF row in
//! environment settings.

mod browser;
mod i18n;
mod model;
mod terminal;
mod transport;
mod workspace;

use browser::{
    BookmarkView, BrowserClient, BrowserState, DownloadEntry, EngineLaunch, HistoryView,
    SiteRuleView,
};
use model::*;
#[cfg(target_arch = "wasm32")]
use rune::AppHandle;
#[cfg(not(target_arch = "wasm32"))]
use rune::Latest;
use rune::tok::{self, type_};
use rune::{AppSpec, Cx, El, ScrollSpec, SurfaceFit, TextEdit, Tx, col, el, row, text_input};
use terminal::{TerminalClient, TerminalState};
use transport::Op;
use workspace::{FileNode, GitView, WorkspaceView};

const DEFAULT_TITLE: &str = "Adlo";

fn text(value: impl Into<String>) -> El {
    rune::text(i18n::tr(&value.into()))
}

fn raw_text(value: impl Into<String>) -> El {
    let rendered: String = value.into();
    rune::text(rendered)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Screen {
    #[default]
    Wizard,
    Settings,
    Workspace,
    Terminal,
    Browser,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
enum Status {
    #[default]
    Unconfigured,
    Loading,
    Ready(Box<Snapshot>),
    Error(String),
}

struct State {
    base_url: Option<String>,
    status: Status,
    screen: Screen,
    busy: Option<String>,
    last_error: Option<(String, String)>,
    last_message: Option<String>,
    waker: Option<rune::Waker>,
    terminal: Option<TerminalClient>,
    terminal_fixture: Option<TerminalState>,
    terminal_input: TextEdit,
    terminal_last_gen: u64,
    browser: Option<BrowserClient>,
    browser_fixture: Option<BrowserState>,
    browser_url_input: TextEdit,
    browser_last_gen: u64,
    #[cfg(not(target_arch = "wasm32"))]
    latest: Latest<(Op, Result<Snapshot, String>)>,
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
            screen: Screen::Wizard,
            busy: None,
            last_error: None,
            last_message: None,
            waker: None,
            terminal: None,
            terminal_fixture: None,
            terminal_input: TextEdit::new(""),
            terminal_last_gen: 0,
            browser: None,
            browser_fixture: None,
            browser_url_input: TextEdit::new(""),
            browser_last_gen: 0,
            latest: Latest::default(),
        }
    }

    #[cfg(target_arch = "wasm32")]
    fn new(base_url: Option<String>, handle: AppHandle<State>) -> Self {
        let status = if base_url.is_some() { Status::Loading } else { Status::Unconfigured };
        Self {
            base_url,
            status,
            screen: Screen::Wizard,
            busy: None,
            last_error: None,
            last_message: None,
            waker: None,
            terminal: None,
            terminal_fixture: None,
            terminal_input: TextEdit::new(""),
            terminal_last_gen: 0,
            browser: None,
            browser_fixture: None,
            browser_url_input: TextEdit::new(""),
            browser_last_gen: 0,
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
            Op::Install { .. } | Op::SelectHost { .. } => {
                Err("浏览器模式暂不支持环境安装/来源写入，请在桌面端执行".to_string())
            },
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

fn apply_op_result(state: &mut State, op: Op, result: Result<Snapshot, String>) {
    state.busy = None;
    match result {
        Ok(snapshot) => {
            state.status = Status::Ready(Box::new(snapshot));
            state.last_message = Some(format!("{}完成", op.busy_label()));
            state.last_error = None;
            if matches!(&op, Op::SelectHost { .. }) {
                state.screen = Screen::Settings;
            }
        },
        Err(error) => {
            let initial_probe = matches!(&op, Op::Probe { .. }) && state.snapshot().is_none();
            if initial_probe {
                state.status = Status::Error(error);
            } else {
                let key = match &op {
                    Op::Install { dep } => dep.clone(),
                    Op::Recheck { dep: Some(dep) } => dep.clone(),
                    _ => "server".to_string(),
                };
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

fn open_terminal(state: &mut State) {
    state.screen = Screen::Terminal;
    if state.terminal.is_none() {
        if let (Some(base_url), Some(waker)) = (state.base_url.clone(), state.waker.clone()) {
            state.terminal_last_gen = 0;
            state.terminal = Some(TerminalClient::start(&base_url, waker));
        }
    }
}

fn submit_terminal_input(state: &mut State) {
    let line = state.terminal_input.text.trim_end_matches(['\r', '\n']).to_string();
    if let Some(client) = &state.terminal {
        client.send_input(format!("{line}\r"));
    }
    state.terminal_input.clear();
}

fn terminal_snapshot(state: &State) -> TerminalState {
    if let Some(client) = &state.terminal {
        let shared = client.state();
        if let Ok(guard) = shared.lock() {
            return guard.clone();
        }
    }
    if let Some(fixture) = &state.terminal_fixture {
        return fixture.clone();
    }
    TerminalState {
        status: if state.base_url.is_some() {
            "尚未连接".to_string()
        } else {
            "未配置服务器".to_string()
        },
        cols: 80,
        rows: 24,
        ..TerminalState::default()
    }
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
    let profile = std::path::Path::new(data_dir).join("browser").join("rune-profile");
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
    state.screen = Screen::Browser;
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
    if let Some(client) = &state.browser {
        client.navigate(url);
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
        if let Some((op, result)) = state.latest.take() {
            let initial = matches!(&op, Op::Probe { initial: true });
            apply_op_result(state, op, result);
            if initial {
                tx.instant();
            }
            changed = true;
        }
        let terminal_gen = state.terminal.as_ref().and_then(|client| {
            let shared = client.state();
            shared.lock().ok().map(|guard| guard.generation)
        });
        let fixture_gen = state.terminal_fixture.as_ref().map(|fixture| fixture.generation);
        let generation = terminal_gen.or(fixture_gen);
        if let Some(generation) = generation {
            if generation != state.terminal_last_gen {
                state.terminal_last_gen = generation;
                changed = true;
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

fn wizard_view(state: &State, snapshot: &Snapshot, t: tok::Theme, dark: bool) -> El {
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
                    text("安装")
                        .key(format!("wizard-install-{}", id.key()))
                        .font(type_::LABEL)
                        .color(tok::accent(0, dark))
                        .on_press(move |state: &mut State| request_install(state, dep.clone())),
                );
            } else if id == WizardItemId::Bash {
                actions = actions.child(
                    text("验证")
                        .key("wizard-verify-bash")
                        .font(type_::LABEL)
                        .color(tok::accent(0, dark))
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
            .child(text("六项准备完成").font(type_::BODY).color(t.text))
            .child(
                text("钉定宿主来源并进入设置")
                    .key("wizard-finish")
                    .font(type_::LABEL)
                    .color(tok::accent(0, dark))
                    .on_press(|state: &mut State| request_select_host(state)),
            )
    } else {
        row()
            .key("wizard-footer")
            .w_full()
            .justify_between()
            .center_y()
            .child(
                text("失败项可稍后在「环境设置」补装").font(type_::LABEL).color(t.text_secondary),
            )
            .child(
                text("前往环境设置")
                    .key("wizard-goto-settings")
                    .font(type_::LABEL)
                    .color(tok::accent(0, dark))
                    .on_press(|state: &mut State| state.screen = Screen::Settings),
            )
    };
    col()
        .key("wizard")
        .w_full()
        .shrink()
        .gap(8.0)
        .child(
            text("首启运行准备 · node → git → bash → cef → dsh → opencode")
                .key("wizard-title")
                .font(type_::BODY)
                .color(t.text),
        )
        .child(list)
        .child(footer)
}

fn settings_view(snapshot: &Snapshot, t: tok::Theme, dark: bool) -> El {
    let deps = [
        ("node", "Node.js"),
        ("git", "Git"),
        ("bash", "Bash"),
        ("cef", "CEF 浏览器引擎（只读）"),
        ("webview2", "WebView2"),
        ("adlserver", "adl-server"),
    ];
    let mut list = col().key("env-list").w_full().gap(8.0);
    for (key, label) in deps {
        let dep = snapshot.dep(key);
        let mut row_el = row()
            .key(format!("env-row-{key}"))
            .w_full()
            .justify_between()
            .center_y()
            .padding(12.0)
            .radius(10.0)
            .fill(t.card)
            .gap(8.0)
            .child(
                col()
                    .gap(4.0)
                    // i18n-allow: static dependency label
                    .child(text(label).font(type_::BODY).color(t.text))
                    .child(
                        // i18n-allow: status template with static labels and ASCII versions
                        text(dep.display_line())
                            .key(format!("env-summary-{key}"))
                            .font(type_::LABEL)
                            .color(t.text_secondary),
                    )
                    .child(
                        raw_text(format!(
                            "{}{}",
                            i18n::tr("路径："),
                            dep.path.as_deref().unwrap_or("—")
                        ))
                        .key(format!("env-path-{key}"))
                        .font(type_::LABEL)
                        .color(t.text_secondary),
                    ),
            );
        if key == "cef" {
            row_el = row_el.child(
                row()
                    .key("env-cef-readonly")
                    .gap(8.0)
                    .center_y()
                    .child(
                        text("只读 · 宿主托管")
                            .key("env-cef-readonly-label")
                            .font(type_::LABEL)
                            .color(t.text_secondary),
                    )
                    .child(
                        text("刷新")
                            .key("env-refresh-cef")
                            .font(type_::LABEL)
                            .color(tok::accent(0, dark))
                            .on_press(|state: &mut State| {
                                request_recheck(state, Some("cef".to_string()))
                            }),
                    ),
            );
        }
        list = list.child(row_el);
    }
    let task_line = match &snapshot.task {
        Some(task) if task.is_running() => {
            format!("{} {}%", task.kind, task.percent.unwrap_or(0))
        },
        Some(task) => format!("{} {}", task.kind, task.error.as_deref().unwrap_or("已结束")),
        None => "空闲".to_string(),
    };
    col()
        .key("settings-env")
        .w_full()
        .shrink()
        .gap(8.0)
        .child(
            row()
                .key("settings-header")
                .w_full()
                .justify_between()
                .center_y()
                .child(text("设置 · 环境 → 基础依赖").font(type_::BODY).color(t.text))
                .child(
                    text("重新检测全部")
                        .key("env-refresh-all")
                        .font(type_::LABEL)
                        .color(tok::accent(0, dark))
                        .on_press(|state: &mut State| request_recheck(state, None)),
                ),
        )
        .child(list)
        .child(
            raw_text(format!(
                "{}{} · {}{task_line}",
                i18n::tr("数据根："),
                snapshot.data_dir,
                i18n::tr("任务：")
            ))
            .key("env-footer")
            .font(type_::LABEL)
            .color(t.text_secondary),
        )
}

fn workspace_view(_state: &State, snapshot: &Snapshot, t: tok::Theme, dark: bool) -> El {
    let ws = &snapshot.workspace;
    let header = row()
        .key("workspace-header")
        .w_full()
        .justify_between()
        .center_y()
        .gap(8.0)
        .child(
            col()
                .gap(4.0)
                .child(
                    raw_text(if ws.open {
                        format!("{}{}", i18n::tr("工作区 · "), ws.name)
                    } else {
                        i18n::tr("工作区")
                    })
                    .key("workspace-name")
                    .font(type_::BODY)
                    .color(t.text),
                )
                .child(
                    raw_text(if ws.open { ws.root_path.clone() } else { i18n::tr_note(&ws.note) })
                        .key("workspace-root")
                        .font(type_::LABEL)
                        .color(t.text_secondary),
                ),
        )
        .child(
            text("刷新")
                .key("workspace-refresh")
                .font(type_::LABEL)
                .color(tok::accent(0, dark))
                .on_press(|state: &mut State| request_probe(state, false)),
        );
    if !ws.open {
        return col().key("workspace").w_full().shrink().gap(8.0).child(header).child(
            raw_text(i18n::tr_note(&ws.note))
                .key("workspace-empty")
                .font(type_::LABEL)
                .color(t.text_secondary),
        );
    }
    let mut files_col = col().key("workspace-files").grow(1.0).shrink().h(380.0).gap(4.0).child(
        // i18n-allow: count-only template
        text(format!("文件（{}）", ws.files.len()))
            .key("workspace-files-title")
            .font(type_::LABEL)
            .color(t.text_secondary),
    );
    for (idx, node) in ws.files.iter().enumerate() {
        let indent = "  ".repeat(node.depth);
        let prefix = if node.kind == "dir" { "> " } else { "- " };
        files_col = files_col.child(
            raw_text(format!("{indent}{prefix}{}", node.name))
                .key(format!("file-node-{idx}"))
                .font(type_::LABEL)
                .color(t.text),
        );
    }
    let git = &ws.git;
    let mut changes_col = col().key("workspace-changes").w(320.0).h(380.0).shrink().gap(4.0).child(
        // i18n-allow: count-only template
        text(format!("变更（{}）", git.total_changes()))
            .key("workspace-changes-title")
            .font(type_::LABEL)
            .color(t.text_secondary),
    );
    if !git.is_repo {
        changes_col = changes_col.child(
            text("非 Git 仓库").key("git-not-repo").font(type_::LABEL).color(t.text_secondary),
        );
    } else {
        changes_col = changes_col.child(
            raw_text(format!("{}{}", i18n::tr("分支："), git.branch.as_deref().unwrap_or("—")))
                .key("git-branch")
                .font(type_::LABEL)
                .color(t.text),
        );
        let groups: [(&str, &str, &[String]); 4] = [
            ("staged", "已暂存", &git.staged),
            ("unstaged", "未暂存", &git.unstaged),
            ("untracked", "未跟踪", &git.untracked),
            ("conflicts", "冲突", &git.conflicts),
        ];
        for (code, label, list) in groups {
            if list.is_empty() {
                continue;
            }
            changes_col = changes_col.child(
                // i18n-allow: static change-group label with count
                text(format!("{label}（{}）", list.len()))
                    .key(format!("git-{code}-title"))
                    .font(type_::LABEL)
                    .color(t.text_secondary),
            );
            for (idx, path) in list.iter().enumerate() {
                changes_col = changes_col.child(
                    raw_text(format!("  {path}"))
                        .key(format!("git-{code}-{idx}"))
                        .font(type_::LABEL)
                        .color(t.text),
                );
            }
        }
        if git.total_changes() == 0 {
            changes_col = changes_col.child(
                text("无未提交变更").key("git-clean").font(type_::LABEL).color(t.text_secondary),
            );
        }
    }
    let mut body = col().key("workspace").w_full().shrink().gap(8.0).child(header).child(
        row()
            .key("workspace-body")
            .w_full()
            .gap(16.0)
            .child(files_col.scroll(ScrollSpec { stick_bottom: false }))
            .child(changes_col),
    );
    if !ws.note.is_empty() {
        body = body.child(
            raw_text(i18n::tr_note(&ws.note))
                .key("workspace-note")
                .font(type_::LABEL)
                .color(t.text_secondary),
        );
    }
    body
}

fn terminal_view(state: &State, t: tok::Theme, dark: bool) -> El {
    let ts = terminal_snapshot(state);
    let status = if ts.connected {
        format!("已连接 · session {}", ts.session_id.as_deref().unwrap_or("—"))
    } else {
        ts.status.clone()
    };
    let header = row()
        .key("terminal-header")
        .w_full()
        .justify_between()
        .center_y()
        .gap(8.0)
        .child(
            col()
                .gap(4.0)
                .child(
                    text("终端 · /pty WebSocket")
                        .key("terminal-title")
                        .font(type_::BODY)
                        .color(t.text),
                )
                .child(
                    raw_text(format!(
                        "{}×{} · {}{}",
                        ts.cols,
                        ts.rows,
                        i18n::tr("帧 "),
                        ts.frame_count
                    ))
                    .key("terminal-dims")
                    .font(type_::LABEL)
                    .color(t.text_secondary),
                ),
        )
        .child(
            row()
                .key("terminal-actions")
                .gap(8.0)
                .center_y()
                .child(
                    text("调整尺寸 100×30")
                        .key("terminal-resize")
                        .font(type_::LABEL)
                        .color(tok::accent(0, dark))
                        .on_press(|state: &mut State| {
                            if let Some(client) = &state.terminal {
                                client.resize(100, 30);
                            }
                        }),
                )
                .child(
                    text("重连")
                        .key("terminal-reconnect")
                        .font(type_::LABEL)
                        .color(tok::accent(0, dark))
                        .on_press(|state: &mut State| {
                            if let Some(client) = &state.terminal {
                                client.reconnect();
                            }
                        }),
                ),
        );
    let mut output = col()
        .key("terminal-output")
        .w_full()
        .h(360.0)
        .shrink()
        .padding(12.0)
        .radius(10.0)
        .fill(t.card)
        .gap(2.0)
        .child(
            raw_text(i18n::tr_status(&status))
                .key("terminal-status")
                .font(type_::LABEL)
                .color(if ts.connected { tok::accent(0, dark) } else { t.text_secondary }),
        );
    if ts.lines.is_empty() {
        output = output.child(
            text("等待终端输出…")
                .key("terminal-output-empty")
                .font(type_::BODY.mono())
                .color(t.text_secondary),
        );
    } else {
        let skip = ts.lines.len().saturating_sub(80);
        for (idx, line) in ts.lines.iter().skip(skip).enumerate() {
            let display = if line.is_empty() { " ".to_string() } else { line.clone() };
            output = output.child(
                raw_text(display)
                    .key(format!("terminal-line-{idx}"))
                    .font(type_::BODY.mono())
                    .color(t.text),
            );
        }
    }
    let input = text_input(&state.terminal_input, type_::BODY)
        .key("terminal-input")
        .label(i18n::tr("终端输入"))
        .placeholder(i18n::tr("输入命令后回车（支持 IME 组合输入）"), t.text_secondary)
        .color(t.text)
        .grow(1.0)
        .h(44.0)
        .padding(12.0)
        .radius(10.0)
        .fill(t.card)
        .on_edit(|state: &mut State| &mut state.terminal_input)
        .on_submit(|state: &mut State, _| submit_terminal_input(state));
    col()
        .key("terminal")
        .w_full()
        .shrink()
        .gap(8.0)
        .child(header)
        .child(output.scroll(ScrollSpec { stick_bottom: true }))
        .child(row().key("terminal-input-row").w_full().gap(8.0).child(input))
}

fn browser_view(state: &State, t: tok::Theme, dark: bool) -> El {
    let bs = browser_snapshot(state);
    let header = row()
        .key("browser-header")
        .w_full()
        .justify_between()
        .center_y()
        .gap(8.0)
        .child(
            col()
                .gap(4.0)
                .child(
                    text("浏览器 · CEF OSR sidecar")
                        .key("browser-title")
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
                    .key("browser-metrics")
                    .font(type_::LABEL)
                    .color(t.text_secondary),
                ),
        )
        .child(
            col()
                .gap(4.0)
                .child(
                    raw_text(i18n::tr_status(&bs.status))
                        .key("browser-status")
                        .font(type_::LABEL)
                        .color(if bs.connected { tok::accent(0, dark) } else { t.text_secondary }),
                )
                .child(
                    row()
                        .key("browser-nav")
                        .gap(8.0)
                        .center_y()
                        .child(
                            text("后退")
                                .key("browser-back")
                                .font(type_::LABEL)
                                .color(if bs.can_go_back {
                                    tok::accent(0, dark)
                                } else {
                                    t.text_secondary
                                })
                                .on_press(|state: &mut State| {
                                    if let Some(client) = &state.browser {
                                        client.go_back();
                                    }
                                }),
                        )
                        .child(
                            text("前进")
                                .key("browser-forward")
                                .font(type_::LABEL)
                                .color(if bs.can_go_forward {
                                    tok::accent(0, dark)
                                } else {
                                    t.text_secondary
                                })
                                .on_press(|state: &mut State| {
                                    if let Some(client) = &state.browser {
                                        client.go_forward();
                                    }
                                }),
                        )
                        .child(
                            text("刷新")
                                .key("browser-reload")
                                .font(type_::LABEL)
                                .color(tok::accent(0, dark))
                                .on_press(|state: &mut State| {
                                    if let Some(client) = &state.browser {
                                        client.reload();
                                    }
                                }),
                        )
                        .child(
                            text("收藏")
                                .key("browser-add-bookmark")
                                .font(type_::LABEL)
                                .color(tok::accent(0, dark))
                                .on_press(bookmark_current),
                        )
                        .child(
                            text("清空历史")
                                .key("browser-clear-history")
                                .font(type_::LABEL)
                                .color(t.text_secondary)
                                .on_press(clear_browser_history),
                        ),
                ),
        );
    let input = text_input(&state.browser_url_input, type_::BODY)
        .key("browser-url-input")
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
    let open_button = text("打开")
        .key("browser-open")
        .font(type_::LABEL)
        .color(tok::accent(0, dark))
        .on_press(submit_browser_navigate);
    let url_row =
        row().key("browser-url-row").w_full().gap(8.0).center_y().child(input).child(open_button);
    let mut frame = col()
        .key("browser-frame-wrap")
        .w_full()
        .h(420.0)
        .shrink()
        .padding(8.0)
        .radius(10.0)
        .fill(t.card)
        .gap(4.0);
    if let Some(pixels) = &bs.pixels {
        frame = frame.child(
            el().key("browser-frame")
                .w_full()
                .grow(1.0)
                .radius(8.0)
                .clip_rounded(8.0)
                .pixels_fit(pixels, SurfaceFit::Fit),
        );
    } else if let Some(texture) = &bs.last_shared_texture {
        frame = frame.child(
            // i18n-allow: numeric texture handle template
            text(format!("共享纹理帧（D3D11）：{texture}"))
                .key("browser-shared-texture")
                .font(type_::BODY.mono())
                .color(t.text),
        );
    } else {
        frame = frame.child(
            text("等待 CEF 首帧…")
                .key("browser-frame-empty")
                .font(type_::BODY)
                .color(t.text_secondary),
        );
    }
    let mut content = col()
        .key("browser")
        .w_full()
        .shrink()
        .gap(8.0)
        .child(header)
        .child(url_row)
        .child(frame)
        .child(
            raw_text(if bs.tab_title.is_empty() {
                format!("{}{}", i18n::tr("当前标签："), bs.tab_url)
            } else {
                format!("{}{} — {}", i18n::tr("当前标签："), bs.tab_title, bs.tab_url)
            })
            .key("browser-tab-url")
            .font(type_::LABEL)
            .color(t.text_secondary),
        );
    if let Some(error) = &bs.error {
        content = content.child(
            raw_text(format!("{}{}", i18n::tr("错误："), error))
                .key("browser-error")
                .font(type_::LABEL)
                .color(t.text_secondary),
        );
    }
    if let Some(texture) = &bs.last_shared_texture {
        content = content.child(
            // i18n-allow: numeric texture handle template
            text(format!("共享纹理：{texture}"))
                .key("browser-texture")
                .font(type_::LABEL)
                .color(t.text_secondary),
        );
    }
    let skip = bs.events.len().saturating_sub(4);
    for (idx, event) in bs.events.iter().skip(skip).enumerate() {
        content = content.child(
            raw_text(event.clone())
                .key(format!("browser-event-{idx}"))
                .font(type_::LABEL)
                .color(t.text_secondary),
        );
    }
    if !bs.downloads.is_empty() {
        content = content.child(
            // i18n-allow: count-only template
            text(format!("下载（{}）", bs.downloads.len()))
                .key("browser-downloads")
                .font(type_::LABEL)
                .color(t.text),
        );
        let skip = bs.downloads.len().saturating_sub(4);
        for (idx, entry) in bs.downloads.iter().skip(skip).enumerate() {
            let detail = match &entry.error {
                Some(error) => {
                    format!("{} · {} · {} B · {error}", entry.name, entry.state, entry.bytes)
                },
                None => format!("{} · {} · {} B", entry.name, entry.state, entry.bytes),
            };
            content = content.child(
                raw_text(detail)
                    .key(format!("browser-download-{idx}"))
                    .font(type_::LABEL)
                    .color(t.text_secondary),
            );
        }
    }
    if !bs.bookmarks.is_empty() {
        content = content.child(
            // i18n-allow: count-only template
            text(format!("书签（{}）", bs.bookmarks.len()))
                .key("browser-bookmarks")
                .font(type_::LABEL)
                .color(t.text),
        );
        let skip = bs.bookmarks.len().saturating_sub(6);
        for (idx, entry) in bs.bookmarks.iter().skip(skip).enumerate() {
            let detail = if entry.title.is_empty() {
                entry.url.clone()
            } else {
                format!("{} — {}", entry.title, entry.url)
            };
            content = content.child(
                raw_text(detail)
                    .key(format!("browser-bookmark-{idx}"))
                    .font(type_::LABEL)
                    .color(t.text_secondary),
            );
        }
    }
    if !bs.history.is_empty() {
        content = content.child(
            // i18n-allow: count-only template
            text(format!("历史（{}）", bs.history.len()))
                .key("browser-history")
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
                raw_text(detail)
                    .key(format!("browser-history-{idx}"))
                    .font(type_::LABEL)
                    .color(t.text_secondary),
            );
        }
    }
    if !bs.site_rules.is_empty() {
        content = content.child(
            // i18n-allow: count-only template
            text(format!("站点规则（{}）", bs.site_rules.len()))
                .key("browser-site-rules")
                .font(type_::LABEL)
                .color(t.text),
        );
        let skip = bs.site_rules.len().saturating_sub(6);
        for (idx, rule) in bs.site_rules.iter().skip(skip).enumerate() {
            let decision = if rule.allow { "允许" } else { "拒绝" };
            content = content.child(
                raw_text(format!("{} · {} · {}", rule.origin, rule.kind, i18n::tr(decision)))
                    .key(format!("browser-site-rule-{idx}"))
                    .font(type_::LABEL)
                    .color(t.text_secondary),
            );
        }
    }
    content = content.child(
        // i18n-allow: count-only template
        text(format!("CDP 账本：pending {} · events {}", bs.cdp_pending, bs.cdp_events))
            .key("browser-cdp")
            .font(type_::LABEL)
            .color(t.text_secondary),
    );
    content
}

fn view(state: &State, cx: &mut Cx<State>) -> El {
    let dark = cx.system_dark();
    let t = tok::theme(dark);
    let header = row()
        .key("header")
        .w_full()
        .justify_between()
        .center_y()
        .gap(8.0)
        .child(
            // i18n-allow: constant product name
            col().gap(4.0).child(text(DEFAULT_TITLE).font(type_::TITLE).color(t.text)).child(
                text("Rune 壳 · 首启准备与环境设置")
                    .key("subtitle")
                    .font(type_::LABEL)
                    .color(t.text_secondary),
            ),
        )
        .child(
            row()
                .key("nav")
                .gap(8.0)
                .center_y()
                .child(
                    text("首启准备")
                        .key("nav-wizard")
                        .font(type_::LABEL)
                        .color(if state.screen == Screen::Wizard {
                            tok::accent(0, dark)
                        } else {
                            t.text_secondary
                        })
                        .on_press(|state: &mut State| state.screen = Screen::Wizard),
                )
                .child(
                    text("环境设置")
                        .key("nav-settings")
                        .font(type_::LABEL)
                        .color(if state.screen == Screen::Settings {
                            tok::accent(0, dark)
                        } else {
                            t.text_secondary
                        })
                        .on_press(|state: &mut State| state.screen = Screen::Settings),
                )
                .child(
                    text("文件与变更")
                        .key("nav-workspace")
                        .font(type_::LABEL)
                        .color(if state.screen == Screen::Workspace {
                            tok::accent(0, dark)
                        } else {
                            t.text_secondary
                        })
                        .on_press(|state: &mut State| state.screen = Screen::Workspace),
                )
                .child(
                    text("终端")
                        .key("nav-terminal")
                        .font(type_::LABEL)
                        .color(if state.screen == Screen::Terminal {
                            tok::accent(0, dark)
                        } else {
                            t.text_secondary
                        })
                        .on_press(open_terminal),
                )
                .child(
                    text("浏览器")
                        .key("nav-browser")
                        .font(type_::LABEL)
                        .color(if state.screen == Screen::Browser {
                            tok::accent(0, dark)
                        } else {
                            t.text_secondary
                        })
                        .on_press(open_browser),
                ),
        );
    let busy_or_refresh = match &state.busy {
        // i18n-allow: static busy label
        Some(label) => text(format!("进行中：{label}"))
            .key("server-busy")
            .font(type_::LABEL)
            .color(t.text_secondary),
        None => text("刷新")
            .key("refresh")
            .font(type_::LABEL)
            .color(tok::accent(0, dark))
            .on_press(|state: &mut State| request_recheck(state, None)),
    };
    let mut body =
        col().key("root").w_full().h_full().padding(24.0).gap(12.0).fill(t.bg).child(header).child(
            row()
                .key("server-status")
                .w_full()
                .justify_between()
                .center_y()
                .padding(12.0)
                .radius(10.0)
                .fill(t.card)
                .child(
                    if let Status::Error(error) = &state.status {
                        raw_text(i18n::tr_status(&format!("adl-server：连接失败 · {error}")))
                    } else {
                        raw_text(i18n::tr_status(&status_line(state)))
                    }
                    .font(type_::BODY)
                    .color(t.text),
                )
                .child(busy_or_refresh),
        );
    if let Some((dep, error)) = &state.last_error {
        body = body.child(
            raw_text(format!("{} [{dep}]: {error}", i18n::tr("操作失败")))
                .key("last-error")
                .font(type_::LABEL)
                .color(t.text_secondary),
        );
    }
    if state.screen == Screen::Terminal {
        body = body.child(terminal_view(state, t, dark));
    } else if state.screen == Screen::Browser {
        body = body.child(browser_view(state, t, dark));
    } else if let Some(snapshot) = state.snapshot() {
        let content = match state.screen {
            Screen::Wizard => wizard_view(state, snapshot, t, dark),
            Screen::Settings => settings_view(snapshot, t, dark),
            Screen::Workspace => workspace_view(state, snapshot, t, dark),
            Screen::Terminal => terminal_view(state, t, dark),
            Screen::Browser => browser_view(state, t, dark),
        };
        body = body.child(content);
    } else if state.busy.is_none() && matches!(state.status, Status::Unconfigured) {
        body = body.child(
            text("启动 adl-server 后设置 ADL_SERVER_URL 或 ADL_SERVER_PORT")
                .key("unconfigured-hint")
                .font(type_::LABEL)
                .color(t.text_secondary),
        );
    }
    body
}

fn setup_state(state: &mut State, waker: rune::Waker) {
    state.waker = Some(waker.clone());
    #[cfg(not(target_arch = "wasm32"))]
    state.latest.set_waker(waker);
    #[cfg(target_arch = "wasm32")]
    {
        let _ = waker;
    }
}

fn scene_ready(state: &mut State) {
    state.base_url = Some("http://127.0.0.1:3080".to_string());
    state.screen = Screen::Settings;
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
    state.screen = Screen::Workspace;
    if let Status::Ready(snapshot) = &mut state.status {
        snapshot.workspace = WorkspaceView {
            open: true,
            name: "Adlo".into(),
            root_path: "/repo/adlo".into(),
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
    state.screen = Screen::Wizard;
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
    state.screen = Screen::Terminal;
    state.terminal_fixture = Some(TerminalState {
        connected: true,
        status: "已连接（场景）".to_string(),
        session_id: Some("scene-term".to_string()),
        cols: 80,
        rows: 24,
        lines: vec![
            "PS C:\\dev> echo hi".to_string(),
            "hi".to_string(),
            "PS C:\\dev> ".to_string(),
        ],
        error: None,
        frame_count: 3,
        generation: 1,
    });
}

fn scene_browser(state: &mut State) {
    scene_ready(state);
    state.screen = Screen::Browser;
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
        last_shared_texture: Some("tex-demo".to_string()),
        events: vec!["扩展 popup：abcdefghijklmnopabcdefghijklmnop → popup.html".to_string()],
        downloads: vec![DownloadEntry {
            id: "file_1".to_string(),
            name: "demo.txt".to_string(),
            bytes: 12,
            state: "completed".to_string(),
            path: "/tmp/demo.txt".to_string(),
            error: None,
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
        error: None,
        generation: 1,
    });
}

fn scene_error(state: &mut State) {
    state.base_url = Some("http://127.0.0.1:9".to_string());
    state.screen = Screen::Wizard;
    state.status = Status::Error("请求 http://127.0.0.1:9/health 失败".into());
}

#[cfg_attr(target_arch = "wasm32", wasm_bindgen::prelude::wasm_bindgen(start))]
pub fn start() {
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
    ];
    spec.setup = Some(setup_state);
    spec.poll = Some(poll_state);
    let app = rune::App::new(spec);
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
        assert_eq!(state.screen, Screen::Settings);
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
