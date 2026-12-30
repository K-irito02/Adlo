//! Multi-tab / split terminal workspace for the Rune shell (Slice 4).
#![cfg_attr(target_arch = "wasm32", allow(dead_code))]

use rune::tok::type_;
use rune::{Color, El, TextEdit, Tx, col, el, row, text_input};

use crate::State;
use crate::components::{ICON_CLOSE, ICON_FOLDER_PLUS, ICON_TERMINAL, icon_button};
use crate::i18n::{Lang, t_lang};
use crate::terminal::{TerminalClient, TerminalOptions, TerminalState};
use crate::theme::Theme;

fn raw_text(value: impl Into<String>) -> El {
    rune::text(crate::i18n::tr_live(&value.into()))
}

fn label(lang: Lang, key: &str) -> String {
    t_lang(lang, key)
}

pub struct TerminalPane {
    pub id: u64,
    pub title: String,
    pub client: Option<TerminalClient>,
    pub fixture: Option<TerminalState>,
    pub input: TextEdit,
    pub last_gen: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum TerminalLayout {
    #[default]
    Single,
    SplitV,
    SplitH,
}

impl TerminalLayout {
    pub fn id(self) -> &'static str {
        match self {
            Self::Single => "single",
            Self::SplitV => "split_v",
            Self::SplitH => "split_h",
        }
    }

    pub fn from_id(value: &str) -> Self {
        match value {
            "split_v" => Self::SplitV,
            "split_h" => Self::SplitH,
            _ => Self::Single,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PersistedTerminalPane {
    pub title: String,
    pub cwd: Option<String>,
}

/// Persisted WSL profile injected into terminal menus (mirrors the React
/// shell's `InjectedWslProfile`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct InjectedWslProfile {
    pub name: String,
    pub version: Option<u32>,
    pub status: String,
    pub in_menus: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TerminalSessionSnapshot {
    pub layout: TerminalLayout,
    pub shell: String,
    pub default_profile: String,
    pub injected_wsl_profiles: Vec<InjectedWslProfile>,
    pub panes: Vec<PersistedTerminalPane>,
}

const TERMINAL_SESSION_FILE: &str = "rune-terminal-session.json";

/// Serialize the terminal workspace (layout, shell, pane titles + cwds) for
/// session restore. Pure; persistence I/O lives in `save_terminal_session`.
pub fn encode_terminal_session(manager: &TerminalManager, base_url: Option<&str>) -> String {
    let panes: Vec<serde_json::Value> = manager
        .panes
        .iter()
        .map(|pane| {
            let snapshot = pane_snapshot(pane, base_url);
            serde_json::json!({
                "title": pane.title,
                "cwd": snapshot.cwd.clone().filter(|cwd| !cwd.is_empty()),
            })
        })
        .collect();
    let profiles: Vec<serde_json::Value> = manager
        .injected_wsl_profiles
        .iter()
        .map(|profile| {
            serde_json::json!({
                "name": profile.name,
                "version": profile.version,
                "status": profile.status,
                "inMenus": profile.in_menus,
            })
        })
        .collect();
    serde_json::json!({
        "layout": manager.layout.id(),
        "shell": manager.shell.clone(),
        "defaultProfile": manager.default_profile.clone(),
        "injectedWslProfiles": profiles,
        "panes": panes,
    })
    .to_string()
}

pub fn parse_terminal_session(json: &str) -> Option<TerminalSessionSnapshot> {
    let value: serde_json::Value = serde_json::from_str(json).ok()?;
    let panes = value
        .get("panes")
        .and_then(|v| v.as_array())
        .map(|items| {
            items
                .iter()
                .take(8)
                .map(|pane| PersistedTerminalPane {
                    title: pane.get("title").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                    cwd: pane.get("cwd").and_then(|v| v.as_str()).map(str::to_string),
                })
                .collect()
        })
        .unwrap_or_default();
    let injected_wsl_profiles = value
        .get("injectedWslProfiles")
        .and_then(|v| v.as_array())
        .map(|items| {
            items
                .iter()
                .filter_map(|profile| {
                    let name = profile.get("name").and_then(|v| v.as_str())?;
                    if name.is_empty() {
                        return None;
                    }
                    Some(InjectedWslProfile {
                        name: name.to_string(),
                        version: profile.get("version").and_then(|v| v.as_u64()).map(|v| v as u32),
                        status: profile
                            .get("status")
                            .and_then(|v| v.as_str())
                            .unwrap_or("active")
                            .to_string(),
                        in_menus: profile.get("inMenus").and_then(|v| v.as_bool()).unwrap_or(true),
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    Some(TerminalSessionSnapshot {
        layout: TerminalLayout::from_id(
            value.get("layout").and_then(|v| v.as_str()).unwrap_or("single"),
        ),
        shell: value.get("shell").and_then(|v| v.as_str()).unwrap_or("default").to_string(),
        default_profile: value
            .get("defaultProfile")
            .and_then(|v| v.as_str())
            .unwrap_or("powershell")
            .to_string(),
        injected_wsl_profiles,
        panes,
    })
}

#[cfg(not(target_arch = "wasm32"))]
fn session_path(state: &State) -> Option<std::path::PathBuf> {
    let data_dir = state.snapshot().map(|snap| snap.data_dir.clone()).unwrap_or_default();
    if data_dir.trim().is_empty() {
        return None;
    }
    Some(std::path::Path::new(&data_dir).join(TERMINAL_SESSION_FILE))
}

#[cfg(not(target_arch = "wasm32"))]
pub fn save_terminal_session(state: &State) {
    let Some(path) = session_path(state) else {
        return;
    };
    let json = encode_terminal_session(&state.terminals, state.base_url.as_deref());
    let _ = std::fs::write(&path, json);
}

#[cfg(target_arch = "wasm32")]
pub fn save_terminal_session(_state: &State) {}

/// Restore saved terminal workspace on startup when no panes exist yet.
/// Returns true when a saved session was found and re-opened.
#[cfg(target_arch = "wasm32")]
pub fn restore_terminal_session(_state: &mut State) -> bool {
    false
}

/// Restore saved terminal workspace on startup when no panes exist yet.
/// Returns true when a saved session was found and re-opened.
#[cfg(not(target_arch = "wasm32"))]
pub fn restore_terminal_session(state: &mut State) -> bool {
    if !state.terminals.panes.is_empty() {
        return false;
    }
    let Some(path) = session_path(state) else {
        return false;
    };
    let Ok(json) = std::fs::read_to_string(&path) else {
        return false;
    };
    let Some(saved) = parse_terminal_session(&json) else {
        return false;
    };
    if saved.panes.is_empty() {
        return false;
    }
    state.terminals.layout = saved.layout;
    state.terminals.shell = saved.shell.clone();
    state.terminals.default_profile = saved.default_profile;
    state.terminals.injected_wsl_profiles = saved.injected_wsl_profiles;
    let shell = state.terminals.shell_for_new_pane();
    for pane in saved.panes {
        let options = TerminalOptions {
            shell: shell.clone(),
            cwd: pane.cwd.or_else(|| state.workspace.workspace_root_for_selected()),
        };
        state.terminals.open_pane(state.base_url.as_deref(), state.waker.clone(), options, None);
    }
    true
}

fn shell_for_profile(profile: &str) -> Option<String> {
    match profile {
        "powershell" => Some("powershell".to_string()),
        "cmd" => Some("cmd".to_string()),
        "bash" => Some("bash".to_string()),
        "wsl" => Some("wsl".to_string()),
        value if value.starts_with("wsl:") && value.len() > 4 => Some(value.to_string()),
        _ => None,
    }
}

pub struct TerminalManager {
    pub panes: Vec<TerminalPane>,
    pub active: Option<u64>,
    next_id: u64,
    pub layout: TerminalLayout,
    pub shell: String,
    pub default_profile: String,
    pub injected_wsl_profiles: Vec<InjectedWslProfile>,
    pub menu_open: bool,
    pub search_open: bool,
    pub search_input: TextEdit,
    pub search_query: String,
}

impl Default for TerminalManager {
    fn default() -> Self {
        Self::new()
    }
}

impl TerminalManager {
    pub fn new() -> Self {
        Self {
            panes: Vec::new(),
            active: None,
            next_id: 1,
            layout: TerminalLayout::Single,
            shell: "default".to_string(),
            default_profile: "powershell".to_string(),
            injected_wsl_profiles: Vec::new(),
            menu_open: false,
            search_open: false,
            search_input: TextEdit::new(""),
            search_query: String::new(),
        }
    }

    pub fn shell_for_new_pane(&self) -> Option<String> {
        let profile = if self.shell == "default" {
            self.default_profile.as_str()
        } else {
            self.shell.as_str()
        };
        shell_for_profile(profile)
    }

    pub fn set_wsl_profile_injected(&mut self, name: &str, version: Option<u32>, injected: bool) {
        if injected {
            if let Some(existing) = self.injected_wsl_profiles.iter_mut().find(|p| p.name == name) {
                if version.is_some() {
                    existing.version = version;
                }
                existing.status = "active".to_string();
                existing.in_menus = true;
            } else {
                self.injected_wsl_profiles.push(InjectedWslProfile {
                    name: name.to_string(),
                    version,
                    status: "active".to_string(),
                    in_menus: true,
                });
            }
        } else {
            self.remove_injected_wsl_profile(name);
        }
    }

    pub fn remove_injected_wsl_profile(&mut self, name: &str) {
        self.injected_wsl_profiles.retain(|profile| profile.name != name);
        let profile_id = format!("wsl:{name}");
        if self.default_profile == profile_id {
            self.default_profile = "powershell".to_string();
        }
        if self.shell == profile_id {
            self.shell = "default".to_string();
        }
    }

    pub fn reconcile_wsl_profiles(&mut self, distros: &[crate::periph::WslDistroView]) {
        for profile in &mut self.injected_wsl_profiles {
            if let Some(distro) = distros.iter().find(|distro| distro.name == profile.name) {
                profile.version = Some(distro.version);
                profile.status = "active".to_string();
            } else if profile.status == "active" {
                profile.status = "deleted".to_string();
            }
        }
    }

    pub fn reset_wsl_profiles(&mut self) {
        self.injected_wsl_profiles.clear();
        if self.default_profile.starts_with("wsl:") {
            self.default_profile = "powershell".to_string();
        }
        if self.shell.starts_with("wsl:") {
            self.shell = "default".to_string();
        }
    }

    pub fn active_pane(&self) -> Option<&TerminalPane> {
        let id = self.active?;
        self.panes.iter().find(|pane| pane.id == id).or_else(|| self.panes.first())
    }

    pub fn pane(&self, id: u64) -> Option<&TerminalPane> {
        self.panes.iter().find(|pane| pane.id == id)
    }

    pub fn open_pane(
        &mut self,
        base_url: Option<&str>,
        waker: Option<rune::Waker>,
        options: TerminalOptions,
        fixture: Option<TerminalState>,
    ) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        let shell_name = options
            .shell
            .as_deref()
            .map(|shell| shell.trim_end_matches(".exe").to_string())
            .unwrap_or_else(|| "shell".to_string());
        let client = match (base_url, waker) {
            (Some(base), Some(waker)) => {
                Some(TerminalClient::start_with_options(base, waker, options.clone()))
            },
            _ => None,
        };
        self.panes.push(TerminalPane {
            id,
            title: shell_name,
            client,
            fixture,
            input: TextEdit::new(""),
            last_gen: 0,
        });
        self.active = Some(id);
        self.menu_open = false;
        id
    }

    pub fn close_pane(&mut self, id: u64) {
        let Some(index) = self.panes.iter().position(|pane| pane.id == id) else {
            return;
        };
        self.panes.remove(index);
        if self.active == Some(id) {
            self.active =
                self.panes.get(index.min(self.panes.len().saturating_sub(1))).map(|pane| pane.id);
        }
    }

    pub fn poll_generation(&mut self) -> bool {
        let mut changed = false;
        for pane in &mut self.panes {
            let generation = pane
                .client
                .as_ref()
                .and_then(|client| client.state().lock().ok().map(|guard| guard.generation))
                .or_else(|| pane.fixture.as_ref().map(|fixture| fixture.generation));
            if let Some(generation) = generation
                && generation != pane.last_gen
            {
                pane.last_gen = generation;
                changed = true;
            }
        }
        changed
    }

    pub fn input_mut(&mut self, id: u64) -> &mut TextEdit {
        let index = self.panes.iter().position(|pane| pane.id == id).unwrap_or(0);
        &mut self.panes[index].input
    }
}

pub fn ensure_terminal(state: &mut State) {
    if state.terminals.panes.is_empty() {
        let options = TerminalOptions {
            shell: state.terminals.shell_for_new_pane(),
            cwd: state.workspace.workspace_root_for_selected(),
        };
        state.terminals.open_pane(state.base_url.as_deref(), state.waker.clone(), options, None);
    }
}

pub(crate) fn open_new_pane(state: &mut State) {
    let options = TerminalOptions {
        shell: state.terminals.shell_for_new_pane(),
        cwd: state.workspace.workspace_root_for_selected(),
    };
    state.terminals.open_pane(state.base_url.as_deref(), state.waker.clone(), options, None);
}

pub(crate) fn submit_input_for(state: &mut State, id: u64) {
    let Some(pane) = state.terminals.panes.iter_mut().find(|pane| pane.id == id) else {
        return;
    };
    let line = pane.input.text.trim_end_matches(['\r', '\n']).to_string();
    if let Some(client) = &pane.client {
        client.send_input(format!("{line}\r"));
    }
    pane.input.clear();
}

fn pane_snapshot(pane: &TerminalPane, base_url: Option<&str>) -> TerminalState {
    if let Some(client) = &pane.client
        && let Ok(guard) = client.state().lock()
    {
        return guard.clone();
    }
    if let Some(fixture) = &pane.fixture {
        return fixture.clone();
    }
    TerminalState {
        status: if base_url.is_some() {
            "尚未连接".to_string()
        } else {
            "未配置服务器".to_string()
        },
        cols: 80,
        rows: 24,
        ..TerminalState::default()
    }
}

pub fn terminal_view(state: &State, t: &Theme, lang: Lang, prefix: &str) -> El {
    let manager = &state.terminals;
    let k = |name: &str| format!("{prefix}{name}");
    let mut root = col().key(k("terminal")).w_full().h_full().min_h(0.0).gap(8.0);
    if manager.panes.is_empty() {
        root = root.child(
            raw_text(label(lang, "noOpenTerminalSessions"))
                .key(k("terminal-empty"))
                .font(type_::LABEL)
                .color(t.text_secondary),
        );
        root = root.child(
            raw_text(label(lang, "terminalNewTerminal"))
                .key(k("terminal-new"))
                .role("button")
                .focusable(true)
                .font(type_::LABEL)
                .color(t.accent)
                .padding(8.0)
                .on_press(|state: &mut State| open_new_pane(state)),
        );
        return root;
    }
    let active_id = manager.active_pane().map(|pane| pane.id);
    let mut tabs = row().key(k("terminal-tabs")).w_full().center_y().gap(2.0);
    for pane in &manager.panes {
        let id = pane.id;
        let active = Some(id) == active_id;
        let title = pane
            .fixture
            .as_ref()
            .and_then(|f| f.session_id.clone())
            .or_else(|| {
                pane.client.as_ref().and_then(|client| {
                    client.state().lock().ok().and_then(|state| state.session_id.clone())
                })
            })
            .map(|sid| format!("{} · {sid}", pane.title))
            .unwrap_or_else(|| format!("{} · #{}", pane.title, id));
        tabs = tabs.child(
            row()
                .key(k(&format!("terminal-tab-{id}")))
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
                .on_press(move |state: &mut State| state.terminals.active = Some(id))
                .child(raw_text(title).font(type_::LABEL).color(if active {
                    t.text
                } else {
                    t.text_secondary
                }))
                .child(icon_button(
                    k(&format!("terminal-tab-close-{id}")),
                    &ICON_CLOSE,
                    label(lang, "close"),
                    false,
                    t,
                    move |state: &mut State, _tx: &mut Tx| state.terminals.close_pane(id),
                )),
        );
    }
    tabs = tabs.child(icon_button(
        k("terminal-new"),
        &ICON_FOLDER_PLUS,
        label(lang, "terminalNewTerminal"),
        false,
        t,
        |state: &mut State, _tx: &mut Tx| open_new_pane(state),
    ));

    let mut shell_row = row().key(k("terminal-shell-row")).w_full().center_y().gap(4.0).child(
        raw_text(label(lang, "shellTypeSelect"))
            .key(k("terminal-shell-label"))
            .font(type_::LABEL)
            .color(t.text_secondary),
    );
    for (shell, label_text) in [
        ("default", "shell"),
        ("powershell", "PowerShell"),
        ("cmd", "cmd"),
        ("bash", "Bash"),
        ("wsl", "WSL"),
    ] {
        let active = manager.shell == shell;
        shell_row = shell_row.child(
            raw_text(label_text)
                .key(k(&format!("terminal-shell-{shell}")))
                .role("button")
                .label(label_text)
                .checked(active)
                .focusable(true)
                .h(26.0)
                .px(6.0)
                .center_y()
                .radius(6.0)
                .fill(if active { t.bg_active } else { Color::TRANSPARENT })
                .hover(t.bg_hover)
                .press(t.bg_active)
                .on_press(move |state: &mut State| state.terminals.shell = shell.to_string())
                .font(type_::LABEL)
                .color(if active { t.text } else { t.text_secondary }),
        );
    }
    let wsl_profiles: Vec<String> = manager
        .injected_wsl_profiles
        .iter()
        .filter(|profile| profile.in_menus && profile.status == "active")
        .map(|profile| profile.name.clone())
        .collect();
    for (idx, name) in wsl_profiles.into_iter().enumerate() {
        let profile = format!("wsl:{name}");
        let active = manager.shell == profile;
        let profile_owned = profile.clone();
        shell_row = shell_row.child(
            raw_text(name.clone())
                .key(k(&format!("terminal-shell-wsl-{idx}")))
                .role("button")
                .label(name)
                .checked(active)
                .focusable(true)
                .h(26.0)
                .px(6.0)
                .center_y()
                .radius(6.0)
                .fill(if active { t.bg_active } else { Color::TRANSPARENT })
                .hover(t.bg_hover)
                .press(t.bg_active)
                .on_press(move |state: &mut State| state.terminals.shell = profile_owned.clone())
                .font(type_::LABEL)
                .color(if active { t.text } else { t.text_secondary }),
        );
    }
    shell_row = shell_row
        .child(el().grow(1.0))
        .child(icon_button(
            k("terminal-menu"),
            &ICON_TERMINAL,
            label(lang, "appMenu"),
            manager.menu_open,
            t,
            |state: &mut State, _tx: &mut Tx| {
                state.terminals.menu_open = !state.terminals.menu_open;
            },
        ))
        .child(icon_button(
            k("terminal-search-toggle"),
            &ICON_TERMINAL,
            label(lang, "searchPanelSearch"),
            manager.search_open || !manager.search_query.is_empty(),
            t,
            |state: &mut State, _tx: &mut Tx| {
                state.terminals.search_open = !state.terminals.search_open;
            },
        ));

    let mut content = col().key(k("terminal-content")).w_full().grow(1.0).min_h(0.0).gap(8.0);
    let pane_ids: Vec<u64> = match manager.layout {
        TerminalLayout::Single => active_id.into_iter().collect(),
        TerminalLayout::SplitV | TerminalLayout::SplitH => {
            manager.panes.iter().take(2).map(|pane| pane.id).collect()
        },
    };
    let pane_els: Vec<El> = pane_ids
        .into_iter()
        .filter_map(|id| manager.pane(id))
        .map(|pane| pane_view(state, pane, t, lang, &k, Some(pane.id) == active_id))
        .collect();
    match manager.layout {
        TerminalLayout::Single => {
            if let Some(pane) = pane_els.into_iter().next() {
                content = content.child(pane);
            }
        },
        TerminalLayout::SplitV => {
            content = content.child(
                row()
                    .key(k("terminal-split-v"))
                    .w_full()
                    .grow(1.0)
                    .min_h(0.0)
                    .gap(8.0)
                    .children(pane_els),
            );
        },
        TerminalLayout::SplitH => {
            content = content.child(
                col()
                    .key(k("terminal-split-h"))
                    .w_full()
                    .grow(1.0)
                    .min_h(0.0)
                    .gap(8.0)
                    .children(pane_els),
            );
        },
    }
    let mut toolbar = col().key(k("terminal-toolbar")).w_full().gap(6.0);
    if manager.menu_open {
        toolbar = toolbar.child(
            row()
                .key(k("terminal-menu-popover"))
                .w_full()
                .gap(10.0)
                .center_y()
                .child(
                    raw_text(label(lang, "terminalNewTerminal"))
                        .key(k("terminal-menu-new"))
                        .role("button")
                        .focusable(true)
                        .font(type_::LABEL)
                        .color(t.accent)
                        .on_press(|state: &mut State| open_new_pane(state)),
                )
                .child(
                    raw_text(label(lang, "terminalLayoutModeLabel"))
                        .key(k("terminal-layout-single"))
                        .role("button")
                        .focusable(true)
                        .font(type_::LABEL)
                        .color(if manager.layout == TerminalLayout::Single {
                            t.accent
                        } else {
                            t.text_secondary
                        })
                        .on_press(|state: &mut State| {
                            state.terminals.layout = TerminalLayout::Single;
                            state.terminals.menu_open = false;
                        }),
                )
                .child(
                    raw_text(label(lang, "terminalSplitRight"))
                        .key(k("terminal-layout-split-v"))
                        .role("button")
                        .focusable(true)
                        .font(type_::LABEL)
                        .color(if manager.layout == TerminalLayout::SplitV {
                            t.accent
                        } else {
                            t.text_secondary
                        })
                        .on_press(|state: &mut State| {
                            state.terminals.layout = TerminalLayout::SplitV;
                            state.terminals.menu_open = false;
                        }),
                )
                .child(
                    raw_text(label(lang, "terminalSplitDown"))
                        .key(k("terminal-layout-split-h"))
                        .role("button")
                        .focusable(true)
                        .font(type_::LABEL)
                        .color(if manager.layout == TerminalLayout::SplitH {
                            t.accent
                        } else {
                            t.text_secondary
                        })
                        .on_press(|state: &mut State| {
                            state.terminals.layout = TerminalLayout::SplitH;
                            state.terminals.menu_open = false;
                        }),
                ),
        );
    }
    if manager.search_open || !manager.search_query.is_empty() {
        toolbar = toolbar.child(
            row()
                .key(k("terminal-search-bar"))
                .w_full()
                .center_y()
                .gap(6.0)
                .child(
                    text_input(&manager.search_input, type_::BODY)
                        .key(k("terminal-search-input"))
                        .label(label(lang, "searchPanelSearch"))
                        .placeholder(label(lang, "searchPlaceholder"), t.text_secondary)
                        .color(t.text)
                        .grow(1.0)
                        .h(28.0)
                        .padding(6.0)
                        .radius(6.0)
                        .fill(t.bg_input)
                        .on_edit(|state: &mut State| &mut state.terminals.search_input)
                        .on_submit(|state: &mut State, _| {
                            state.terminals.search_query =
                                state.terminals.search_input.text.trim().to_string();
                        }),
                )
                .child(
                    raw_text(label(lang, "terminalSearchLabel"))
                        .key(k("terminal-search-label"))
                        .font(type_::LABEL)
                        .color(t.text_secondary),
                ),
        );
    }
    root = root.child(tabs).child(shell_row).child(toolbar).child(content);
    root
}

fn pane_view(
    state: &State,
    pane: &TerminalPane,
    t: &Theme,
    lang: Lang,
    k: &dyn Fn(&str) -> String,
    active: bool,
) -> El {
    let ts = pane_snapshot(pane, state.base_url.as_deref());
    let status = if ts.connected {
        format!(
            "{} · {}",
            crate::i18n::tr_status(&ts.status),
            ts.session_id.as_deref().unwrap_or("—")
        )
    } else {
        crate::i18n::tr_status(&ts.status)
    };
    let id = pane.id;
    let header = row()
        .key(k(&format!("terminal-header-{id}")))
        .w_full()
        .justify_between()
        .center_y()
        .gap(8.0)
        .child(
            col()
                .gap(2.0)
                .child(
                    raw_text(format!(
                        "{} {}×{}",
                        ts.cwd.as_deref().unwrap_or(&pane.title),
                        ts.cols,
                        ts.rows
                    ))
                    .key(k(&format!("terminal-title-{id}")))
                    .font(type_::LABEL)
                    .color(if active { t.text } else { t.text_secondary })
                    .truncate(),
                )
                .child(
                    raw_text(format!("{} · frames {}", status, ts.frame_count))
                        .key(k(&format!("terminal-status-{id}")))
                        .font(type_::LABEL)
                        .color(if ts.connected { t.accent } else { t.text_secondary }),
                ),
        )
        .child(
            row()
                .key(k(&format!("terminal-actions-{id}")))
                .gap(8.0)
                .center_y()
                .child(
                    raw_text("100×30")
                        .key(k(&format!("terminal-resize-{id}")))
                        .role("button")
                        .focusable(true)
                        .font(type_::LABEL)
                        .color(t.accent)
                        .on_press(move |state: &mut State| {
                            if let Some(pane) =
                                state.terminals.panes.iter().find(|pane| pane.id == id)
                                && let Some(client) = &pane.client
                            {
                                client.resize(100, 30);
                            }
                        }),
                )
                .child(
                    raw_text(label(lang, "retry"))
                        .key(k(&format!("terminal-reconnect-{id}")))
                        .role("button")
                        .focusable(true)
                        .font(type_::LABEL)
                        .color(t.accent)
                        .on_press(move |state: &mut State| {
                            if let Some(pane) =
                                state.terminals.panes.iter().find(|pane| pane.id == id)
                                && let Some(client) = &pane.client
                            {
                                client.reconnect();
                            }
                        }),
                ),
        );
    let query = state.terminals.search_query.to_ascii_lowercase();
    let matching: Vec<&String> = ts
        .lines
        .iter()
        .filter(|line| query.is_empty() || line.to_ascii_lowercase().contains(&query))
        .collect();
    let color_rows: Vec<(i32, &Vec<crate::terminal::TerminalCell>, String)> = ts
        .cell_lines
        .iter()
        .map(|(y, cells)| {
            let text: String = cells
                .iter()
                .map(|cell| if cell.text.is_empty() { " " } else { cell.text.as_str() })
                .collect();
            (*y, cells, text)
        })
        .filter(|(_, _, text)| query.is_empty() || text.to_ascii_lowercase().contains(&query))
        .collect();
    let line_total = if ts.cell_lines.is_empty() { matching.len() } else { color_rows.len() };
    let mut output = col()
        .key(k(&format!("terminal-output-{id}")))
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .padding(12.0)
        .radius(10.0)
        .fill(t.card)
        .gap(2.0)
        .child(
            raw_text(format!("{} ({line_total})", label(lang, "terminalOutputLabel")))
                .key(k(&format!("terminal-output-count-{id}")))
                .font(type_::LABEL)
                .color(t.text_secondary),
        );
    if ts.lines.is_empty() && ts.cell_lines.is_empty() {
        output = output.child(
            raw_text(label(lang, "loading"))
                .key(k(&format!("terminal-output-empty-{id}")))
                .font(type_::BODY.mono())
                .color(t.text_secondary),
        );
    } else if ts.cell_lines.is_empty() {
        let skip = matching.len().saturating_sub(200);
        for (idx, line) in matching.iter().skip(skip).enumerate() {
            let display = if line.is_empty() { " ".to_string() } else { (*line).clone() };
            output = output.child(
                raw_text(display)
                    .key(k(&format!("terminal-line-{idx}")))
                    .font(type_::BODY.mono())
                    .color(if !query.is_empty() { t.accent } else { t.text }),
            );
        }
    } else {
        let skip = color_rows.len().saturating_sub(200);
        for (idx, (y, cells, text)) in color_rows.iter().skip(skip).enumerate() {
            let mut spans = Vec::new();
            let mut offset = 0usize;
            let selection = ts.row_selection.get(y).copied();
            for (cell_idx, cell) in cells.iter().enumerate() {
                let piece = if cell.text.is_empty() { " " } else { cell.text.as_str() };
                let end = offset + piece.len();
                let cursor_here = ts.cursor.visible
                    && ts.cursor.y == *y
                    && ts.cursor.x as usize == cell_idx
                    && !ts.cursor.wide_tail;
                let selected = cell.selected
                    || selection.is_some_and(|(start, end_col)| {
                        let index = cell_idx as u16;
                        index >= start && index < end_col
                    });
                let mut span = if cursor_here {
                    rune::Span::new(offset, end)
                        .color(rune::Color::srgb_u8(
                            ts.default_bg.0,
                            ts.default_bg.1,
                            ts.default_bg.2,
                        ))
                        .bg(
                            rune::Color::srgb_u8(
                                ts.cursor_color.0,
                                ts.cursor_color.1,
                                ts.cursor_color.2,
                            ),
                            0.0,
                        )
                } else {
                    rune::Span::new(offset, end)
                        .color(rune::Color::srgb_u8(cell.fg.0, cell.fg.1, cell.fg.2))
                };
                if !cursor_here && selected {
                    span = span.bg(t.accent_soft, 0.0);
                } else if !cursor_here && cell.bg != ts.default_bg {
                    span = span.bg(rune::Color::srgb_u8(cell.bg.0, cell.bg.1, cell.bg.2), 0.0);
                }
                spans.push(span);
                offset = end;
            }
            let line_el = if spans.is_empty() {
                raw_text(text.clone()).font(type_::BODY.mono()).color(t.text)
            } else {
                rune::rich(text.clone(), spans).font(type_::BODY.mono()).color(t.text)
            };
            let row_el = row().key(k(&format!("terminal-line-{idx}"))).w_full().child(line_el);
            output =
                output.child(if query.is_empty() { row_el } else { row_el.fill(t.accent_soft) });
        }
    }
    for (idx, placement) in ts.image_placements.iter().enumerate() {
        let Some(image) = ts.images.get(&placement.image_id) else {
            continue;
        };
        let pixels = rune::Pixels::from_rgba(image.width, image.height, image.rgba.clone());
        output = output.child(
            col()
                .key(k(&format!("terminal-image-{idx}")))
                .w_full()
                .gap(2.0)
                .child(
                    raw_text(format!(
                        "Kitty 图片 #{} · {}×{} · 网格 {}×{}",
                        placement.image_id,
                        placement.pixel_width,
                        placement.pixel_height,
                        placement.grid_cols,
                        placement.grid_rows
                    ))
                    .key(k(&format!("terminal-image-meta-{idx}")))
                    .font(type_::LABEL)
                    .color(t.text_secondary),
                )
                .child(
                    el().key(k(&format!("terminal-image-pixels-{idx}")))
                        .w_full()
                        .h(160.0)
                        .pixels_fit(&pixels, rune::SurfaceFit::Fit),
                ),
        );
    }
    let input = text_input(&pane.input, type_::BODY)
        .key(k(&format!("terminal-input-{id}")))
        .label(label(lang, "terminalInputLabel"))
        .placeholder(label(lang, "terminalInputLabel"), t.text_secondary)
        .color(t.text)
        .grow(1.0)
        .h(42.0)
        .padding(10.0)
        .radius(10.0)
        .fill(t.card)
        .on_edit(move |state: &mut State| state.terminals.input_mut(id))
        .on_submit(move |state: &mut State, _| submit_input_for(state, id));
    col()
        .key(k(&format!("terminal-pane-{id}")))
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(6.0)
        .child(
            row()
                .key(k("terminal-pane-select"))
                .w_full()
                .on_press(move |state: &mut State| state.terminals.active = Some(id))
                .child(header),
        )
        .child(output.scroll(rune::ScrollSpec { stick_bottom: true }))
        .child(row().key(k("terminal-input-row")).w_full().gap(8.0).child(input))
}

pub(crate) fn add_fixture_pane(state: &mut State) {
    state.terminals.panes.clear();
    state.terminals.open_pane(
        None,
        None,
        TerminalOptions::default(),
        Some(TerminalState {
            connected: true,
            status: "已连接（场景）".to_string(),
            session_id: Some("scene-term".to_string()),
            cwd: Some("/repo/adlo".to_string()),
            cols: 80,
            rows: 24,
            lines: vec![
                "PS C:\\dev> echo hi".to_string(),
                "hi".to_string(),
                "PS C:\\dev> ".to_string(),
            ],
            cell_lines: std::collections::BTreeMap::from([
                (
                    0,
                    vec![crate::terminal::TerminalCell {
                        text: "PS C:\\dev> echo hi".to_string(),
                        fg: (220, 220, 220),
                        bg: (12, 12, 12),
                        flags: 0,
                        underline: None,
                        selected: false,
                    }],
                ),
                (
                    1,
                    vec![crate::terminal::TerminalCell {
                        text: "hi".to_string(),
                        fg: (80, 220, 120),
                        bg: (12, 12, 12),
                        flags: 0,
                        underline: None,
                        selected: false,
                    }],
                ),
            ]),
            row_selection: std::collections::BTreeMap::from([(1, (0, 2))]),
            cursor: crate::terminal::TerminalCursor {
                x: 0,
                y: 1,
                visible: true,
                ..Default::default()
            },
            cursor_color: (220, 220, 220),
            default_bg: (12, 12, 12),
            default_fg: (220, 220, 220),
            image_placements: vec![crate::terminal::TerminalImagePlacement {
                image_id: 1,
                viewport_col: 0,
                viewport_row: 2,
                grid_cols: 1,
                grid_rows: 1,
                pixel_width: 1,
                pixel_height: 1,
            }],
            images: std::collections::BTreeMap::from([(
                1,
                crate::terminal::TerminalImage {
                    image_id: 1,
                    width: 1,
                    height: 1,
                    rgba: vec![255, 0, 0, 255],
                },
            )]),
            error: None,
            frame_count: 3,
            generation: 1,
            ..TerminalState::default()
        }),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn terminal_session_round_trips_layout_shell_and_panes() {
        let mut manager = TerminalManager::new();
        manager.layout = TerminalLayout::SplitV;
        manager.shell = "powershell".into();
        manager.open_pane(
            None,
            None,
            TerminalOptions::default(),
            Some(TerminalState { cwd: Some("C:/repo".into()), ..TerminalState::default() }),
        );
        manager.open_pane(None, None, TerminalOptions::default(), None);
        let json = encode_terminal_session(&manager, None);
        let parsed = parse_terminal_session(&json).expect("parse session");
        assert_eq!(parsed.layout, TerminalLayout::SplitV);
        assert_eq!(parsed.shell, "powershell");
        assert_eq!(parsed.panes.len(), 2);
        assert_eq!(parsed.panes[0].cwd.as_deref(), Some("C:/repo"));
        assert!(parsed.panes[1].cwd.is_none());
        assert!(parse_terminal_session("not json").is_none());
    }

    #[test]
    fn terminal_wsl_profiles_toggle_reconcile_and_persist() {
        let mut manager = TerminalManager::new();
        assert_eq!(manager.shell_for_new_pane().as_deref(), Some("powershell"));
        manager.shell = "wsl".into();
        assert_eq!(manager.shell_for_new_pane().as_deref(), Some("wsl"));
        manager.shell = "default".into();
        manager.set_wsl_profile_injected("Ubuntu 24.04", Some(2), true);
        manager.default_profile = "wsl:Ubuntu 24.04".into();
        assert_eq!(manager.shell_for_new_pane().as_deref(), Some("wsl:Ubuntu 24.04"));
        manager.shell = "wsl:Ubuntu 24.04".into();
        manager.set_wsl_profile_injected("CentOS 7", Some(1), true);
        manager.reconcile_wsl_profiles(&[crate::periph::WslDistroView {
            name: "Ubuntu 24.04".into(),
            version: 2,
            is_default: true,
            duplicate_count: 1,
        }]);
        let centos = manager
            .injected_wsl_profiles
            .iter()
            .find(|profile| profile.name == "CentOS 7")
            .expect("centos row");
        assert_eq!(centos.status, "deleted");
        let json = encode_terminal_session(&manager, None);
        let parsed = parse_terminal_session(&json).expect("parse session");
        assert_eq!(parsed.default_profile, "wsl:Ubuntu 24.04");
        assert_eq!(parsed.injected_wsl_profiles.len(), 2);
        assert_eq!(parsed.injected_wsl_profiles[1].status, "deleted");
        manager.remove_injected_wsl_profile("Ubuntu 24.04");
        assert_eq!(manager.default_profile, "powershell");
        assert_eq!(manager.shell, "default");
        manager.set_wsl_profile_injected("Debian", Some(2), true);
        manager.reset_wsl_profiles();
        assert!(manager.injected_wsl_profiles.is_empty());
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn restore_terminal_session_reopens_saved_panes_from_data_dir() {
        let dir = std::env::temp_dir().join(format!("adlo-rune-term-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut state = State::new(None);
        let snap =
            crate::model::Snapshot { data_dir: dir.display().to_string(), ..Default::default() };
        state.status = crate::Status::Ready(Box::new(snap));
        let saved = serde_json::json!({
            "layout": "split_h",
            "shell": "bash",
            "panes": [
                {"title": "bash", "cwd": "C:/repo"},
                {"title": "bash", "cwd": null}
            ]
        });
        std::fs::write(dir.join(TERMINAL_SESSION_FILE), saved.to_string()).unwrap();
        assert!(restore_terminal_session(&mut state));
        assert_eq!(state.terminals.layout, TerminalLayout::SplitH);
        assert_eq!(state.terminals.shell, "bash");
        assert_eq!(state.terminals.panes.len(), 2);
        assert!(!restore_terminal_session(&mut state));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
