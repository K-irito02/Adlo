#![forbid(unsafe_code)]

//! Adlo Rune UI. Desktop and wasm share one view and one root state.
//!
//! Module map: `app` (state/update/effects/scenes), `shell` (regions),
//! `design` (tokens/Kit), `kit` (component facade), `features` (settings and
//! environment), `transport` (HTTP/WS), `i18n` (messages), `platform` (native
//! capability port placeholders).

pub mod app;
pub mod design;
pub mod features;
pub mod i18n;
pub mod icons;
pub mod kit;
pub mod platform;
pub mod shell;
pub mod transport;

use std::sync::OnceLock;

use adlo_protocol::ThemeMode;
use rune::{AppSpec, Cx, El, Waker, col};

use crate::app::ops;
use crate::app::state::{AppState, Screen, ToolId};
use crate::app::update::{Action, dispatch};

#[derive(Clone, Debug, Default)]
struct LaunchOptions {
    server_url: Option<String>,
    theme_override: Option<ThemeMode>,
    external_open: Option<String>,
}

static LAUNCH: OnceLock<LaunchOptions> = OnceLock::new();

fn resolve_server_url() -> Option<String> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        if let Ok(raw) = std::env::var("ADLO_SERVER_URL")
            && let Some(url) = transport::normalize_base(&raw)
        {
            return Some(url);
        }
        let port = std::env::var("ADLO_SERVER_PORT").ok()?;
        let port: u16 = port.trim().parse().ok()?;
        Some(format!("http://127.0.0.1:{port}"))
    }
    #[cfg(target_arch = "wasm32")]
    {
        let global = js_sys::global();
        let key = wasm_bindgen::JsValue::from_str("__ADLO_SERVER_URL__");
        let value = js_sys::Reflect::get(&global, &key).ok()?;
        let raw = value.as_string()?;
        transport::normalize_base(&raw)
    }
}

fn init_state() -> AppState {
    let options = LAUNCH.get().cloned().unwrap_or_default();
    let mut state = AppState::new(options.server_url, options.theme_override);
    state.pending_external_open = options.external_open;
    state
}

/// Root view: one root state, tokens resolved from theme preference and the
/// system's dark-mode flag.
pub fn view(state: &AppState, cx: &mut Cx<AppState>) -> El {
    let (width, height) = cx.window_size();
    let mode = state.theme_override.unwrap_or(state.theme_mode);
    let dark = mode.resolve(cx.system_dark());
    let tokens = design::tokens(dark);
    if state.screen == Screen::Gallery {
        app::gallery::view(state, tokens)
    } else {
        shell::view(state, tokens, width, height, cx.is_maximized()).on_pointer_move_local(
            |state: &mut AppState, event: rune::PointerEvent, _tx: &mut rune::Tx| {
                crate::features::terminal::view::terminal_add_pane_pointer_move_any(state, &event);
            },
        )
    }
}

/// Startup callback: worker waker, authoritative bootstrap, then the event
/// stream. Setup runs before the first frame and never inside `view`.
pub fn setup_state(state: &mut AppState, waker: Waker) {
    state.waker = Some(waker);
    ops::bootstrap(state);
}

/// Rune poll callback drains worker answers into the pure reducer.
pub fn poll_state(state: &mut AppState, _seconds: f64, tx: &mut rune::Tx) -> bool {
    state.settings_ui.clock = tx.clock();
    if state.revealed_center_tab != state.shell.center_active_tab_id {
        state.revealed_center_tab = state.shell.center_active_tab_id.clone();
        if let Some(id) = state.shell.center_active_tab_id.as_deref() {
            tx.scroll_into_view(format!("center-tab-{id}"));
        }
    }
    const SETTINGS_WAKE: rune::WakeKey = rune::WakeKey::new(4);
    let mut settings_reschedule = false;
    if let Some(jump) = state.settings_ui.jump.clone() {
        state.settings_ui.jump = None;
        match jump.kind {
            crate::features::settings::model::JumpKind::Row => {
                let key = format!("settings-anchor-{}-{}", jump.group.key(), jump.anchor);
                state.settings_ui.revealed_anchor = Some(key.clone());
                tx.scroll_into_view(key.clone());
                tx.focus(key, false);
            }
            crate::features::settings::model::JumpKind::Group => {
                state.settings_ui.revealed_anchor =
                    Some(format!("settings-nav-{}", jump.group.key()));
                tx.scroll_into_view(format!("settings-nav-{}", jump.group.key()));
            }
        }
        settings_reschedule = true;
    }
    if let Some(pending) = state.settings_ui.workspace_pending.as_ref() {
        let due = pending.due;
        let clock = tx.clock();
        if clock >= due {
            dispatch(state, Action::SettingsWorkspaceFlush);
            settings_reschedule = true;
        } else {
            tx.wake_at_key(SETTINGS_WAKE, due);
            settings_reschedule = true;
        }
    } else {
        tx.cancel_wake(SETTINGS_WAKE);
    }
    const SYSMON_WAKE: rune::WakeKey = rune::WakeKey::new(1);
    let mut reschedule = false;
    let active = state.screen != Screen::Gallery
        && !state.shell.left_collapsed
        && state.sysmon.window_focused;
    if active {
        let interval = state.sysmon.interval(state.shell.sysmon_collapsed);
        let clock = tx.clock();
        let due = match state.sysmon.next_due {
            Some(due) => due,
            None => {
                tx.wake_at_key(SYSMON_WAKE, clock);
                clock
            }
        };
        if clock >= due {
            state.sysmon.next_due = Some(clock + interval);
            tx.wake_at_key(SYSMON_WAKE, clock + interval);
            dispatch(state, Action::SysmonPoll);
            reschedule = true;
        } else {
            tx.wake_at_key(SYSMON_WAKE, due);
        }
        state.sysmon.was_active = true;
    } else if state.sysmon.was_active || state.sysmon.next_due.is_some() {
        state.sysmon.was_active = false;
        state.sysmon.next_due = None;
        tx.cancel_wake(SYSMON_WAKE);
    }
    const TERMINAL_WAKE: rune::WakeKey = rune::WakeKey::new(2);
    let center_terminal_visible = state.screen == Screen::Shell
        && state
            .shell
            .active_center_tab()
            .is_some_and(|tab| tab.kind == crate::app::state::CenterTabKind::Terminal);
    let center_terminal = center_terminal_visible && !state.terminal.center_chooser_open;
    let terminal_active = state.screen != Screen::Gallery
        && (state.shell.active_tool == ToolId::Terminal || center_terminal);
    if state.screen != Screen::Gallery
        && state.base_url.is_some()
        && (state.shell.active_tool == ToolId::Terminal || center_terminal_visible)
        && !state.terminal.profiles_loaded
        && !state.terminal.profiles_loading
    {
        dispatch(state, Action::TerminalProfilesRequest);
        reschedule = true;
    }
    if state.screen != Screen::Gallery
        && state.shell.active_tool == ToolId::Plugins
        && state.base_url.is_some()
        && !state.plugins.loaded
        && !state.plugins.loading
    {
        dispatch(state, Action::PluginRefresh);
        reschedule = true;
    }
    if terminal_active {
        if !state.terminal.has_panel_sessions()
            && !state.terminal.creating
            && !state.terminal.auto_started
            && state.base_url.is_some()
        {
            dispatch(state, Action::TerminalEnsureSession);
            reschedule = true;
        } else if state.terminal.any_running() {
            let clock = tx.clock();
            let elapsed = (clock - state.terminal.cursor_blink_epoch).max(0.0);
            let hidden = ((elapsed / 0.6).floor() as u64) % 2 == 1;
            if state.terminal.cursor_blink_hidden != hidden {
                state.terminal.cursor_blink_hidden = hidden;
                reschedule = true;
            }
            let due = state.terminal.next_poll_at.unwrap_or(clock);
            if clock >= due {
                state.terminal.next_poll_at = Some(clock + 0.15);
                tx.wake_at_key(TERMINAL_WAKE, clock + 0.15);
                dispatch(state, Action::TerminalPoll);
                reschedule = true;
            } else {
                tx.wake_at_key(TERMINAL_WAKE, due);
            }
        } else {
            state.terminal.next_poll_at = None;
            tx.cancel_wake(TERMINAL_WAKE);
        }
    } else {
        state.terminal.next_poll_at = None;
        tx.cancel_wake(TERMINAL_WAKE);
    }
    let browser_visible = state.screen == Screen::Shell
        && (state.shell.active_tool == ToolId::Browser
            || state
                .shell
                .active_center_tab()
                .is_some_and(|tab| tab.kind == crate::app::state::CenterTabKind::Browser));
    if browser_visible && state.base_url.is_some() {
        if !state.browser.loaded && !state.browser.loading {
            dispatch(state, Action::BrowserFetchState { silent: false });
            reschedule = true;
        } else if state.browser.loaded
            && state.browser.connected
            && state.browser.tabs.is_empty()
            && !state.browser.creating
            && state.browser.error.is_none()
        {
            dispatch(state, Action::BrowserNewTab);
            reschedule = true;
        }
        if !state.browser.library_loaded && !state.browser.library_loading {
            dispatch(state, Action::BrowserFetchLibrary { silent: false });
            reschedule = true;
        }
    }
    if state.screen != Screen::Gallery
        && state.shell.active_tool == ToolId::Settings
        && state.base_url.is_some()
    {
        let needs_load = match state.shell.settings_group {
            crate::app::state::SettingsGroup::Network => {
                !state.network.loaded && !state.network.loading
            }
            crate::app::state::SettingsGroup::Dsh => {
                let page = &state.harness.dsh;
                !page.version.loaded && !page.version.loading
            }
            crate::app::state::SettingsGroup::Opencode => {
                let page = &state.harness.opencode;
                !page.version.loaded && !page.version.loading
            }
            _ => false,
        };
        if needs_load {
            dispatch(state, Action::SettingsGroupEnsureLoaded);
            reschedule = true;
        }
    }
    const HARNESS_WAKE: rune::WakeKey = rune::WakeKey::new(4);
    let pending_kind = if state.harness.dsh.version.pending.is_some() {
        Some(crate::features::harness::HarnessKind::Dsh)
    } else if state.harness.opencode.version.pending.is_some() {
        Some(crate::features::harness::HarnessKind::Opencode)
    } else {
        None
    };
    if state.screen != Screen::Gallery
        && state.base_url.is_some()
        && let Some(kind) = pending_kind
    {
        let clock = tx.clock();
        let due = state.harness_task_next_poll.unwrap_or(clock);
        if clock >= due {
            state.harness_task_next_poll = Some(clock + 0.15);
            tx.wake_at_key(HARNESS_WAKE, clock + 0.15);
            dispatch(state, Action::HarnessTaskPoll { kind });
            reschedule = true;
        } else {
            tx.wake_at_key(HARNESS_WAKE, due);
        }
    } else {
        state.harness_task_next_poll = None;
        tx.cancel_wake(HARNESS_WAKE);
    }
    const UPDATE_WAKE: rune::WakeKey = rune::WakeKey::new(6);
    let update_online = state.screen != Screen::Gallery
        && state.base_url.is_some()
        && matches!(
            state.connection,
            crate::app::state::ConnectionState::Connected(_)
        );
    if update_online {
        let clock = tx.clock();
        let due = match state.update_check.next_check_at {
            Some(due) => due,
            None => {
                // The startup check is dispatched by `ops::bootstrap`; periodic
                // re-checks follow the same six-hour cadence.
                let due = clock + 6.0 * 3600.0;
                state.update_check.next_check_at = Some(due);
                due
            }
        };
        if clock >= due {
            let next = clock + 6.0 * 3600.0;
            state.update_check.next_check_at = Some(next);
            tx.wake_at_key(UPDATE_WAKE, next);
            if !state.update_check.checking {
                dispatch(state, Action::UpdateCheckRequested { manual: false });
            }
            reschedule = true;
        } else {
            tx.wake_at_key(UPDATE_WAKE, due);
        }
    } else {
        state.update_check.next_check_at = None;
        tx.cancel_wake(UPDATE_WAKE);
    }
    if state.notifications.panel_open {
        let now = crate::features::notifications::system_now_ms();
        if now / 60_000 != state.notifications.now_ms / 60_000 {
            state.notifications.now_ms = now;
            reschedule = true;
        }
    }
    const DSH_WAKE: rune::WakeKey = rune::WakeKey::new(5);
    let dsh_visible = state.screen == crate::app::state::Screen::Shell
        && state.base_url.is_some()
        && ((state.shell.active_tool == ToolId::Settings
            && state.shell.settings_group == crate::app::state::SettingsGroup::Dsh)
            || state
                .shell
                .active_center_tab()
                .is_some_and(|tab| tab.kind == crate::app::state::CenterTabKind::Launcher));
    if dsh_visible {
        let clock = tx.clock();
        let due = match state.dsh.next_poll_at {
            Some(due) => due,
            None => {
                tx.wake_at_key(DSH_WAKE, clock);
                clock
            }
        };
        if clock >= due {
            let interval = if state.dsh.starting || state.dsh.restarting || state.dsh.opening {
                1.0
            } else {
                5.0
            };
            state.dsh.next_poll_at = Some(clock + interval);
            tx.wake_at_key(DSH_WAKE, clock + interval);
            dispatch(state, Action::DshPoll);
            reschedule = true;
        } else {
            tx.wake_at_key(DSH_WAKE, due);
        }
    } else if state.dsh.next_poll_at.is_some() {
        state.dsh.next_poll_at = None;
        tx.cancel_wake(DSH_WAKE);
    }
    const GROUP_MENU_WAKE: rune::WakeKey = rune::WakeKey::new(3);
    let pending_hide = state
        .terminal
        .group_menu
        .as_ref()
        .and_then(|menu| menu.default_submenu_hide_at);
    if let Some(due) = pending_hide {
        let clock = tx.clock();
        if clock >= due {
            dispatch(state, Action::TerminalGroupMenuDefaultHideDue { clock });
            reschedule = true;
        } else {
            tx.wake_at_key(GROUP_MENU_WAKE, due);
        }
    } else {
        tx.cancel_wake(GROUP_MENU_WAKE);
    }
    ops::poll(state) || reschedule || settings_reschedule
}

/// Entry point. Rune's own flags (`--scene`, `--tree`, `--snap`, `--script`,
/// `--size`) pass through; `--theme` is Adlo's screenshot/theme override.
#[cfg_attr(target_arch = "wasm32", wasm_bindgen::prelude::wasm_bindgen(start))]
pub fn start() {
    let raw_args: Vec<String> = std::env::args().skip(1).collect();
    let mut rune_args = Vec::new();
    let mut theme_override = None;
    let mut index = 0;
    while index < raw_args.len() {
        let arg = &raw_args[index];
        if arg == "--theme" {
            if let Some(value) = raw_args.get(index + 1) {
                theme_override = ThemeMode::parse(value.trim().to_ascii_lowercase().as_str());
                index += 2;
                continue;
            }
        } else if let Some(value) = arg.strip_prefix("--theme=") {
            theme_override = ThemeMode::parse(value.trim().to_ascii_lowercase().as_str());
            index += 1;
            continue;
        }
        rune_args.push(arg.clone());
        index += 1;
    }
    let (external_open, rune_args) = app::external_open::parse_external_open_args(&rune_args);
    let _ = LAUNCH.set(LaunchOptions {
        server_url: resolve_server_url(),
        theme_override,
        external_open,
    });
    let mut spec = AppSpec::new("Adlo", (1280.0, 800.0), init_state, view);
    spec.min_size = Some((640.0, 480.0));
    spec.scenes = &[
        ("base", app::scenes::scene_base),
        ("gallery", app::scenes::scene_gallery),
        ("shell", app::scenes::scene_shell),
        ("leftbar", app::scenes::scene_leftbar),
        ("files", app::scenes::scene_files),
        ("files-search", app::scenes::scene_files_search),
        ("files-preview", app::scenes::scene_files_preview),
        ("files-outline", app::scenes::scene_files_outline),
        (
            "files-markdown-preview",
            app::scenes::scene_files_markdown_preview,
        ),
        (
            "files-image-preview",
            app::scenes::scene_files_image_preview,
        ),
        ("changes", app::scenes::scene_changes),
        ("changes-diff", app::scenes::scene_changes_diff),
        ("changes-commit", app::scenes::scene_changes_commit),
        (
            "changes-discard-file",
            app::scenes::scene_changes_discard_file,
        ),
        ("terminal", app::scenes::scene_terminal),
        (
            "terminal-profile-menu",
            app::scenes::scene_terminal_profile_menu,
        ),
        ("terminal-more-menu", app::scenes::scene_terminal_more_menu),
        (
            "terminal-scrollback",
            app::scenes::scene_terminal_scrollback,
        ),
        ("terminal-search", app::scenes::scene_terminal_search),
        ("terminal-tab-menu", app::scenes::scene_terminal_tab_menu),
        (
            "terminal-group-menu",
            app::scenes::scene_terminal_group_menu,
        ),
        (
            "workspace-remove-confirm",
            app::scenes::scene_workspace_remove_confirm,
        ),
        ("terminal-rename", app::scenes::scene_terminal_rename),
        ("center-terminal", app::scenes::scene_center_terminal),
        (
            "center-terminal-chooser",
            app::scenes::scene_center_terminal_chooser,
        ),
        ("terminal-split", app::scenes::scene_terminal_split),
        (
            "terminal-split-free",
            app::scenes::scene_terminal_split_free,
        ),
        (
            "terminal-layout-card",
            app::scenes::scene_terminal_layout_card,
        ),
        (
            "terminal-layout-card-swap",
            app::scenes::scene_terminal_layout_card_swap,
        ),
        (
            "terminal-add-pane-menu",
            app::scenes::scene_terminal_add_pane_menu,
        ),
        (
            "terminal-add-pane-tooltip",
            app::scenes::scene_terminal_add_pane_tooltip,
        ),
        ("settings-general", app::scenes::scene_settings_general),
        (
            "settings-environment",
            app::scenes::scene_settings_environment,
        ),
        (
            "settings-terminal-wsl",
            app::scenes::scene_settings_terminal_wsl,
        ),
        (
            "settings-terminal-wsl-empty",
            app::scenes::scene_settings_terminal_wsl_empty,
        ),
        ("wizard", app::scenes::scene_wizard),
        ("browser-landing", app::scenes_m2::scene_browser_landing),
        (
            "browser-navigator-bookmarks",
            app::scenes_m2::scene_browser_navigator_bookmarks,
        ),
        ("browser-history", app::scenes_m2::scene_browser_history),
        ("browser-search", app::scenes_m2::scene_browser_search),
        ("browser-downloads", app::scenes_m2::scene_browser_downloads),
        (
            "browser-bookmark-dialog",
            app::scenes_m2::scene_browser_bookmark_dialog,
        ),
        (
            "browser-delete-all",
            app::scenes_m2::scene_browser_delete_all,
        ),
        ("plugins-navigator", app::scenes_m2::scene_plugins_navigator),
        (
            "settings-workspace",
            app::scenes_m2_settings::scene_settings_workspace,
        ),
        (
            "settings-shortcuts",
            app::scenes_m2_settings::scene_settings_shortcuts,
        ),
        (
            "settings-storage",
            app::scenes_m2_settings::scene_settings_storage,
        ),
        (
            "settings-browser",
            app::scenes_m2_settings::scene_settings_browser,
        ),
        (
            "settings-open-method",
            app::scenes_m2_settings::scene_settings_open_method,
        ),
        ("settings-dsh", app::scenes_m2_settings::scene_settings_dsh),
        (
            "settings-opencode",
            app::scenes_m2_settings::scene_settings_opencode,
        ),
        (
            "settings-network",
            app::scenes_m2_settings::scene_settings_network,
        ),
        (
            "settings-about",
            app::scenes_m2_settings::scene_settings_about,
        ),
        (
            "dsh-port-conflict",
            app::scenes_m2_settings::scene_dsh_port_conflict,
        ),
        (
            "notifications-center",
            app::scenes_m2_settings::scene_notifications_center,
        ),
    ];
    spec.setup = Some(setup_state);
    spec.poll = Some(poll_state);
    rune::App::new(spec)
        .args(rune_args)
        .titlebar(rune::Titlebar::new(design::TITLEBAR_HEIGHT).controls(false))
        .modifier_keys()
        .on_focus(|state, focused, tx| {
            state.sysmon.window_focused = focused;
            state.sysmon.next_due = None;
            tx.wake_after(std::time::Duration::ZERO);
        })
        .on_ime(on_ime_hook)
        .run();
}

/// Route IME events to the focused browser frame first, then the terminal.
pub(crate) fn on_ime_hook(state: &mut AppState, event: &rune::Ime, tx: &mut rune::Tx) -> bool {
    if features::browser::view::browser_on_ime(state, event, tx) {
        return true;
    }
    features::terminal::view::terminal_on_ime(state, event, tx)
}

/// A stable root used by the wasm host when it renders the initial frame.
#[allow(dead_code)]
fn empty_root() -> El {
    col()
}

#[cfg(test)]
mod tests;
