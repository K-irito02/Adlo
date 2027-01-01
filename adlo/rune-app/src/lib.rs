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
    AppState::new(options.server_url, options.theme_override)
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
    if state.revealed_center_tab != state.shell.center_active_tab_id {
        state.revealed_center_tab = state.shell.center_active_tab_id.clone();
        if let Some(id) = state.shell.center_active_tab_id.as_deref() {
            tx.scroll_into_view(format!("center-tab-{id}"));
        }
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
    ops::poll(state) || reschedule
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
    let _ = LAUNCH.set(LaunchOptions {
        server_url: resolve_server_url(),
        theme_override,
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
    ];
    spec.setup = Some(setup_state);
    spec.poll = Some(poll_state);
    rune::App::new(spec)
        .args(rune_args)
        .titlebar(rune::Titlebar::new(design::TITLEBAR_HEIGHT).controls(false))
        .on_focus(|state, focused, tx| {
            state.sysmon.window_focused = focused;
            state.sysmon.next_due = None;
            tx.wake_after(std::time::Duration::ZERO);
        })
        .run();
}

/// A stable root used by the wasm host when it renders the initial frame.
#[allow(dead_code)]
fn empty_root() -> El {
    col()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::scenes;
    use crate::app::state::{AppState, CenterTabKind, Screen, SettingsGroup, ToolId};
    use crate::app::update::{Action, Effect, update};
    use crate::design::theme::RIGHT_MIN;
    use crate::features::changes::{ChangeState, ChangesMode, DiffLayout, GitAction};
    use crate::features::files::{FileEditor, FileOpKind, FilesSearchMode, WorkspaceMutation};
    use crate::features::terminal::{
        InjectedWslProfile, PaneLayoutMode, PaneNode, PaneOrientation, TerminalPreferences,
        WslProbeContext, WslProbeIntent, WslProfileStatus,
    };
    use adlo_protocol::{
        ClipboardKind, GitSnapshot, Language, SourceMode, TerminalCursorStyle, TerminalSessionInfo,
        TerminalSnapshot, ThemeMode, WorkspaceChangePreview, WorkspaceFileDocument,
        WorkspaceFileNameHit, WorkspaceFileNameSearchResponse, WorkspaceMeta, WorkspaceOutlineItem,
        WorkspaceSearchHit, WorkspaceSearchResponse, WslDetectionResult, WslDistroInfo,
    };
    use rune::a11y::Toggled;

    fn runtime(state: AppState, width: f32, height: f32) -> rune::Runtime<AppState> {
        let mut rt = rune::Runtime::new(state, view, (width, height), rune::Env::new(true, 1.0));
        rt.frame(0.0);
        rt
    }

    fn click(rt: &mut rune::Runtime<AppState>, key: &str) {
        let (x, y) = rt.find(key).unwrap_or_else(|| panic!("missing key {key}"));
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.0);
    }

    fn rect(rt: &rune::Runtime<AppState>, key: &str) -> [f32; 4] {
        rt.presented(key)
            .unwrap_or_else(|| panic!("no presented rect for {key}"))
            .0
    }

    fn a11y_node<'a>(tree: &'a rune::a11y::TreeUpdate, key: &str) -> &'a rune::a11y::Node {
        &tree
            .nodes
            .iter()
            .find(|(_, node)| node.author_id() == Some(key))
            .unwrap_or_else(|| panic!("missing accessibility node {key}"))
            .1
    }

    fn focus(rt: &mut rune::Runtime<AppState>, key: &str) {
        rt.update(|_, tx| tx.focus(key, true));
        rt.frame(0.0);
    }

    fn press(rt: &mut rune::Runtime<AppState>, key: rune::Key) {
        rt.key(rune::KeyEvent {
            key,
            mods: rune::Mods::default(),
        });
        rt.frame(0.0);
    }

    fn focused_key(rt: &rune::Runtime<AppState>) -> Option<String> {
        rt.elements()
            .into_iter()
            .find(|element| element.focused)
            .and_then(|element| element.key)
    }

    #[test]
    fn gallery_contains_every_component_state_key_and_checked_accessibility() {
        let mut state = AppState::new(None, None);
        scenes::scene_gallery(&mut state);
        let rt = runtime(state, 1280.0, 800.0);
        for key in [
            "gallery-root",
            "gallery-button",
            "gallery-icon-button",
            "gallery-input",
            "gallery-select",
            "gallery-checkbox",
            "gallery-radio",
            "gallery-switch",
            "gallery-badge",
            "gallery-card",
            "gallery-divider",
            "gallery-dialog",
            "gallery-menu",
            "gallery-tooltip",
            "gallery-toast",
            "gallery-tree",
            "gallery-table",
            "gallery-state-default",
            "gallery-state-hover",
            "gallery-state-press",
            "gallery-state-focus",
            "gallery-state-disabled",
        ] {
            assert!(rt.find(key).is_some(), "gallery key missing: {key}");
        }
        let tree = rt.accessibility_tree();
        for key in ["gallery-checkbox", "gallery-radio", "gallery-switch"] {
            let node = a11y_node(&tree, key);
            assert_eq!(
                node.toggled(),
                Some(Toggled::True),
                "{key} must expose checked"
            );
            assert!(node.label().is_some(), "{key} must expose a label");
        }
        let checkbox = a11y_node(&tree, "gallery-checkbox");
        assert_eq!(checkbox.label(), Some("Checkbox"));
        let disabled = a11y_node(&tree, "gallery-button-disabled");
        assert!(disabled.label().is_some());
        // Rendering the gallery in dark mode must only change tokens, not keys.
        let mut dark = AppState::new(None, Some(ThemeMode::Dark));
        scenes::scene_gallery(&mut dark);
        let dark_rt = runtime(dark, 1280.0, 800.0);
        assert!(dark_rt.find("gallery-checkbox").is_some());
        let dark_tree = dark_rt.accessibility_tree();
        assert_eq!(
            a11y_node(&dark_tree, "gallery-checkbox").toggled(),
            Some(Toggled::True)
        );
    }

    #[test]
    fn shell_scene_exposes_all_regions_and_panel_controls_collapse_and_expand() {
        let mut state = AppState::new(None, None);
        scenes::scene_shell(&mut state);
        let mut rt = runtime(state, 1280.0, 800.0);
        for key in [
            "shell-root",
            "titlebar",
            "titlebar-menu",
            "center-tab-strip",
            "center-tab-center-1",
            "center-tab-add",
            "titlebar-add-workspace",
            "titlebar-notifications",
            "titlebar-toggle-both",
            "titlebar-toggle-left",
            "titlebar-toggle-right",
            "window-minimize",
            "window-maximize",
            "window-close",
            "leftbar",
            "leftbar-clipboard-header",
            "leftbar-clipboard-body",
            "leftbar-sysmon",
            "center-pane",
            "center-entry-page",
            "entry-open-dsh",
            "entry-open-browser",
            "entry-open-terminal",
            "rightpanel",
            "rightpanel-nav",
            "tool-tab-files",
            "tool-tab-changes",
            "tool-tab-browser",
            "tool-tab-terminal",
            "tool-tab-plugins",
            "tool-tab-settings",
            "rightpanel-resize",
            "rightpanel-toolbar-toggle",
            "rightpanel-expand",
            "rightpanel-toolbar",
            "rightpanel-main",
        ] {
            assert!(rt.find(key).is_some(), "shell region key missing: {key}");
        }
        let left = rect(&rt, "leftbar");
        let center = rect(&rt, "center-pane");
        let right = rect(&rt, "rightpanel");
        assert!((left[0] + left[2] - center[0]).abs() < 0.01);
        assert!((center[0] + center[2] - right[0]).abs() < 0.01);
        assert!((right[0] + right[2] - 1280.0).abs() < 0.01);
        click(&mut rt, "titlebar-toggle-left");
        assert!(rt.state.shell.left_collapsed);
        assert!(rt.find("leftbar").is_none());
        click(&mut rt, "titlebar-toggle-left");
        assert!(!rt.state.shell.left_collapsed);
        click(&mut rt, "titlebar-toggle-right");
        assert!(rt.state.shell.right_collapsed);
        assert!(rt.find("rightpanel").is_none());
        click(&mut rt, "titlebar-toggle-right");
        assert!(!rt.state.shell.right_collapsed);
        assert!(rt.find("rightpanel-main").is_some());
        click(&mut rt, "titlebar-toggle-both");
        assert!(rt.state.shell.left_collapsed && rt.state.shell.right_collapsed);
        click(&mut rt, "titlebar-toggle-both");
        assert!(!rt.state.shell.left_collapsed && !rt.state.shell.right_collapsed);
    }

    #[test]
    fn tools_and_settings_navigation_switch_placeholder_and_real_pages() {
        let mut state = AppState::new(None, None);
        scenes::scene_shell(&mut state);
        let mut rt = runtime(state, 1280.0, 800.0);
        click(&mut rt, "tool-tab-changes");
        assert_eq!(rt.state.shell.active_tool, ToolId::Changes);
        assert!(rt.find("changes-panel").is_some());
        assert!(rt.find("tool-placeholder-changes").is_none());
        for key in ["rightpanel-nav", "changes-toolbar", "rightpanel-main"] {
            assert!(
                rt.find(key).is_some(),
                "right panel framework must survive tool switch: {key}"
            );
        }
        click(&mut rt, "tool-tab-settings");
        assert_eq!(rt.state.shell.active_tool, ToolId::Settings);
        assert!(rt.find("settings-general").is_some());
        click(&mut rt, "settings-nav-environment");
        assert_eq!(rt.state.shell.settings_group, SettingsGroup::Environment);
        assert!(rt.find("settings-environment").is_some());
        click(&mut rt, "settings-nav-storage");
        assert!(rt.find("settings-page-storage").is_some());
        assert!(rt.find("settings-placeholder-badge").is_some());
    }

    #[test]
    fn general_theme_language_and_reset_change_immediately() {
        let mut state = AppState::new(None, None);
        scenes::scene_settings_general(&mut state);
        let mut rt = runtime(state, 1280.0, 800.0);
        for key in [
            "settings-general",
            "settings-nav-general",
            "settings-nav-workspace",
            "settings-nav-storage",
            "settings-nav-shortcuts",
            "settings-nav-terminal",
            "settings-nav-browser",
            "settings-nav-openMethod",
            "settings-nav-dsh",
            "settings-nav-opencode",
            "settings-nav-network",
            "settings-nav-environment",
            "settings-nav-about",
            "theme-system",
            "theme-light",
            "theme-dark",
            "language-zh-CN",
            "language-en-US",
            "settings-reset",
        ] {
            assert!(rt.find(key).is_some(), "settings key missing: {key}");
        }
        click(&mut rt, "theme-dark");
        assert_eq!(rt.state.theme_mode, ThemeMode::Dark);
        click(&mut rt, "language-en-US");
        assert_eq!(rt.state.language, Language::EnUs);
        let tree = rt.accessibility_tree();
        assert_eq!(
            a11y_node(&tree, "settings-nav-workspace").label(),
            Some("Workspace")
        );
        assert_eq!(
            a11y_node(&tree, "settings-nav-environment").label(),
            Some("Environment")
        );
        click(&mut rt, "settings-reset");
        assert_eq!(rt.state.theme_mode, ThemeMode::System);
        assert_eq!(rt.state.language, Language::ZhCn);
        assert!(!rt.state.toasts.is_empty());
        assert!(rt.find("settings-reset").is_some());
    }

    #[test]
    fn legacy_settings_header_toggles_search_and_reset_all() {
        let mut state = AppState::new(None, None);
        scenes::scene_settings_general(&mut state);
        let mut rt = runtime(state, 1280.0, 800.0);
        assert!(rt.find("settings-search-input").is_none());
        assert!(rt.find("settings-search-toggle").is_some());
        assert!(rt.find("settings-reset").is_some());
        let reset_before = rt.find("settings-reset").unwrap();
        click(&mut rt, "theme-dark");
        let reset_after = rt.find("settings-reset").unwrap();
        assert_eq!(
            reset_before, reset_after,
            "reset stays in the header when preferences change"
        );

        click(&mut rt, "settings-search-toggle");
        assert!(rt.state.settings_search_open);
        assert!(rt.find("settings-search-input").is_some());
        assert_eq!(
            focused_key(&rt).as_deref(),
            Some("settings-search-input"),
            "the opened search field receives focus"
        );
        press(&mut rt, rune::Key::Text("网络".to_string()));
        assert_eq!(rt.state.settings_search.text, "网络");
        let groups = rt
            .elements()
            .into_iter()
            .filter(|e| {
                e.key.as_deref().is_some_and(|key| {
                    key.starts_with("settings-nav-") && key != "settings-nav-toggle"
                })
            })
            .count();
        assert_eq!(
            groups, 1,
            "group-name filtering narrows the 12-group navigator"
        );
        assert!(rt.find("settings-search-result-network").is_some());
        click(&mut rt, "settings-search-toggle");
        assert!(!rt.state.settings_search_open);
        assert!(rt.state.settings_search.text.is_empty());
        assert!(rt.find("settings-search-input").is_none());
        let groups = rt
            .elements()
            .into_iter()
            .filter(|e| {
                e.key.as_deref().is_some_and(|key| {
                    key.starts_with("settings-nav-") && key != "settings-nav-toggle"
                })
            })
            .count();
        assert_eq!(groups, 12);
    }

    #[test]
    fn environment_scene_shows_six_rows_cef_error_custom_input_and_task_progress() {
        let mut state = AppState::new(None, None);
        scenes::scene_settings_environment(&mut state);
        let rt = runtime(state, 1280.0, 800.0);
        for key in ["settings-environment", "env-recheck-all", "env-open-wizard"] {
            assert!(rt.find(key).is_some(), "environment key missing: {key}");
        }
        for dep in adlo_protocol::ENV_DEP_KEYS {
            for prefix in [
                "env-row-",
                "env-status-",
                "env-source-",
                "env-recheck-",
                "env-install-",
                "env-uninstall-",
            ] {
                let key = format!("{prefix}{dep}");
                assert!(
                    rt.find(&key).is_some(),
                    "environment row key missing: {key}"
                );
            }
        }
        assert!(rt.find("env-dep-error-cef").is_some());
        assert!(rt.find("env-custom-input-cef").is_some());
        assert!(rt.find("env-progress-dsh").is_some());
        assert!(rt.find("env-cancel-dsh").is_some());
        assert!(rt.find("env-task-dsh").is_some());
        assert!(rt.state.environment.deps.len() == 6);
        let removed = ["web", "view2"].concat();
        assert!(
            rt.state
                .environment
                .deps
                .iter()
                .all(|dep| dep.key != removed)
        );
    }

    #[test]
    fn wizard_scene_lists_six_ordered_steps_failures_and_actions() {
        let mut state = AppState::new(None, None);
        scenes::scene_wizard(&mut state);
        let mut rt = runtime(state, 1280.0, 800.0);
        for key in [
            "wizard-root",
            "wizard-start",
            "wizard-close",
            "wizard-complete",
            "wizard-summary",
            "wizard-failed-git",
            "wizard-failed-cef",
        ] {
            assert!(rt.find(key).is_some(), "wizard key missing: {key}");
        }
        for dep in adlo_protocol::ENV_DEP_KEYS {
            assert!(
                rt.find(&format!("wizard-step-{dep}")).is_some(),
                "step {dep} missing"
            );
            assert!(
                rt.find(&format!("wizard-status-{dep}")).is_some(),
                "status {dep} missing"
            );
        }
        // The dialog is dismissible without blocking the real shell.
        click(&mut rt, "wizard-close");
        assert!(!rt.state.environment.wizard_visible);
        assert!(rt.find("wizard-root").is_none());
        assert!(rt.find("shell-root").is_some());
    }

    #[test]
    fn shell_regions_fit_and_do_not_overlap_at_640x480() {
        let mut state = AppState::new(None, None);
        scenes::scene_shell(&mut state);
        let rt = runtime(state, 640.0, 480.0);
        let title = rect(&rt, "titlebar");
        let left = rect(&rt, "leftbar");
        let center = rect(&rt, "center-pane");
        let right = rect(&rt, "rightpanel");
        assert!((title[2] - 640.0).abs() < 0.01 && (title[3] - 36.0).abs() < 0.01);
        assert!((left[0] - 0.0).abs() < 0.01 && (left[2] - 180.0).abs() < 0.01);
        assert!(center[2] > 0.0, "center must remain usable");
        assert!(
            right[2] >= RIGHT_MIN && right[2] <= 460.0 + 0.01,
            "legacy right panel width: {right:?}"
        );
        assert!(
            (left[0] + left[2] - center[0]).abs() < 0.01,
            "left and center overlap"
        );
        assert!(
            (center[0] + center[2] - 640.0).abs() < 0.01,
            "center should fill the space under the legacy overlay panel"
        );
        assert!(
            (right[0] - (640.0 - right[2])).abs() < 0.01,
            "legacy overlay panel must anchor to the right edge"
        );
        assert!(
            (right[0] + right[2] - 640.0).abs() < 0.01,
            "right panel overflows the viewport"
        );
        for rect in [title, left, center, right] {
            assert!(rect[0] >= -0.01 && rect[1] >= -0.01);
            assert!(
                rect[0] + rect[2] <= 640.01,
                "region width overflow: {rect:?}"
            );
            assert!(
                rect[1] + rect[3] <= 480.01,
                "region height overflow: {rect:?}"
            );
        }
    }

    #[test]
    fn source_selection_theme_and_reset_return_pure_effects() {
        let mut state = AppState::new(Some("http://127.0.0.1:9".into()), None);
        let effects = update(&mut state, Action::ThemeSelected(ThemeMode::Dark));
        assert_eq!(state.theme_mode, ThemeMode::Dark);
        assert_eq!(state.preferences.theme_mode, ThemeMode::Dark);
        assert!(matches!(
            effects.as_slice(),
            [Effect::PatchPreferences {
                refresh_env: false,
                ..
            }]
        ));

        let effects = update(
            &mut state,
            Action::SelectSource {
                dep: "cef".into(),
                mode: SourceMode::System,
            },
        );
        assert!(
            matches!(effects.as_slice(), [Effect::SelectSource { dep, mode: SourceMode::System }] if dep == "cef")
        );

        let effects = update(&mut state, Action::ResetPreferences);
        assert_eq!(state.preferences, adlo_protocol::Preferences::default());
        assert_eq!(state.theme_mode, ThemeMode::System);
        assert_eq!(state.language, Language::ZhCn);
        assert!(matches!(
            effects.as_slice(),
            [Effect::PatchPreferences {
                refresh_env: true,
                ..
            }]
        ));
        assert_eq!(state.preferences.env_sources["cef"], SourceMode::Auto);
    }

    #[test]
    fn bootstrap_restores_ui_state_and_shell_changes_persist_with_revision() {
        let mut state = AppState::new(Some("http://127.0.0.1:9".into()), None);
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
                ui_state: adlo_protocol::UiState {
                    revision: 4,
                    shell: Some(serde_json::json!({
                        "leftCollapsed": true,
                        "rightWidth": 420.0,
                        "centerTabs": [
                            {"id": "center-9", "kind": "launcher"},
                            {"id": "browser-gone", "kind": "browser", "refId": "missing"}
                        ],
                        "centerActiveTabId": "center-9",
                        "toolbarCollapsed": {"files": true},
                        "clipboardScrollY": 77.0
                    })),
                },
            }),
        );
        assert!(effects.is_empty());
        assert!(state.ui_state_initialized);
        assert_eq!(state.ui_state_revision, 4);
        assert!(state.shell.left_collapsed);
        assert_eq!(state.shell.right_width, 420.0);
        assert_eq!(
            state.shell.center_tabs.len(),
            1,
            "dangling browser tab is pruned"
        );
        assert_eq!(
            state.shell.center_active_tab_id.as_deref(),
            Some("center-9")
        );
        assert!(state.shell.toolbar_is_collapsed(ToolId::Files));
        assert_eq!(state.clipboard.scroll_y, 77.0);

        let effects = update(&mut state, Action::ToggleLeft);
        assert!(matches!(
            effects.as_slice(),
            [Effect::PersistUiState(ui_state)]
                if ui_state.revision == 5
                    && ui_state.shell.as_ref().is_some_and(|shell| {
                        shell["leftCollapsed"] == false
                    })
        ));

        // A second bootstrap (reconnect/retry) never overwrites local shell state.
        let mut state_after_reconnect = AppState::new(Some("http://127.0.0.1:9".into()), None);
        state_after_reconnect.ui_state_initialized = true;
        state_after_reconnect.shell.left_width = 222.0;
        update(
            &mut state_after_reconnect,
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
                ui_state: adlo_protocol::UiState {
                    revision: 3,
                    shell: Some(serde_json::json!({"leftWidth": 180.0})),
                },
            }),
        );
        assert_eq!(state_after_reconnect.shell.left_width, 222.0);
    }

    #[test]
    fn wizard_runner_advances_after_failure_and_skips_ready_dependencies() {
        let mut state = AppState::new(Some("http://127.0.0.1:9".into()), None);
        scenes::scene_wizard(&mut state);
        state.environment.wizard_run = Default::default();
        let effects = update(&mut state, Action::WizardStart);
        assert!(matches!(effects.as_slice(), [Effect::Install(dep)] if dep == "git"));
        let effects = update(
            &mut state,
            Action::EnvTaskUpdated(adlo_protocol::EnvTask::running(
                "t1",
                "git",
                adlo_protocol::TaskAction::Install,
                1,
            )),
        );
        assert!(effects.is_empty());
        let mut failed =
            adlo_protocol::EnvTask::running("t1", "git", adlo_protocol::TaskAction::Install, 1);
        failed.status = adlo_protocol::TaskStatus::Failed;
        failed.error = Some("no source".into());
        let effects = update(&mut state, Action::EnvTaskUpdated(failed));
        assert!(
            state
                .environment
                .wizard_run
                .failed
                .contains(&"git".to_string())
        );
        assert!(matches!(effects.as_slice(), [Effect::Install(dep)] if dep == "cef"));
        let mut succeeded =
            adlo_protocol::EnvTask::running("t2", "cef", adlo_protocol::TaskAction::Install, 1);
        succeeded.status = adlo_protocol::TaskStatus::Succeeded;
        succeeded.progress = 1.0;
        let effects = update(&mut state, Action::EnvTaskUpdated(succeeded));
        assert!(matches!(effects.as_slice(), [Effect::Install(dep)] if dep == "dsh"));
    }

    #[test]
    fn base_scene_exposes_connection_success_and_gallery_is_its_own_screen() {
        let mut state = AppState::new(None, None);
        scenes::scene_base(&mut state);
        let rt = runtime(state, 1280.0, 800.0);
        assert!(rt.find("base-root").is_some());
        assert!(rt.find("base-connection-status").is_some());
        assert_eq!(rt.state.screen, Screen::Base);
        let tree = rt.accessibility_tree();
        let status = a11y_node(&tree, "base-connection-status");
        assert_eq!(status.label(), Some("已连接"));
        let mut gallery = AppState::new(None, None);
        scenes::scene_gallery(&mut gallery);
        assert_eq!(gallery.screen, Screen::Gallery);
    }

    #[test]
    fn legacy_titlebar_menu_opens_navigates_and_escape_dismisses() {
        let mut state = AppState::new(None, None);
        scenes::scene_shell(&mut state);
        let mut rt = runtime(state, 1280.0, 800.0);
        click(&mut rt, "titlebar-menu");
        assert_eq!(
            rt.state.shell.title_menu,
            Some(crate::app::state::TitleMenu::Root)
        );
        assert!(rt.find("title-menu-dropdown").is_some());
        assert!(rt.find("title-menu-category-file").is_some());
        assert!(rt.find("title-menu-category-view").is_some());
        assert!(rt.find("title-menu-category-help").is_some());
        assert!(rt.find("title-menu-submenu").is_none());
        let root = rect(&rt, "title-menu-dropdown");
        assert_eq!(root, [0.0, 37.0, 140.0, 100.0]);
        let (x, y) = rt.find("title-menu-category-view").unwrap();
        rt.pointer_move(x, y);
        rt.frame(0.0);
        assert_eq!(
            rt.state.shell.title_menu,
            Some(crate::app::state::TitleMenu::View)
        );
        assert!(rt.find("title-menu-submenu").is_some());
        let submenu = rect(&rt, "title-menu-submenu");
        assert_eq!((submenu[0], submenu[1], submenu[2]), (143.0, 72.0, 220.0));
        assert!(rt.find("menu-open-files").is_some());
        assert_eq!(
            rect(&rt, "menu-open-files"),
            [148.0, 77.0, 210.0, 30.0],
            "submenu item sits inside the old 5px inset"
        );
        assert!(rt.find("menu-zoom-in").is_some());
        click(&mut rt, "menu-settings");
        assert_eq!(rt.state.shell.active_tool, ToolId::Settings);
        assert!(rt.state.shell.title_menu.is_none());
        assert!(rt.find("settings-panel").is_some());
        click(&mut rt, "titlebar-menu");
        assert!(rt.find("title-menu-dropdown").is_some());
        rt.key(rune::KeyEvent {
            key: rune::Key::Escape,
            mods: rune::Mods::default(),
        });
        rt.frame(0.0);
        assert!(rt.state.shell.title_menu.is_none());
        assert!(rt.find("title-menu-dropdown").is_none());
    }

    #[test]
    fn center_tabs_add_select_close_and_keep_a_launcher() {
        let mut state = AppState::new(None, None);
        scenes::scene_shell(&mut state);
        let mut rt = runtime(state, 1280.0, 800.0);
        assert_eq!(rt.state.shell.center_tabs.len(), 1);
        assert_eq!(
            rt.state.shell.center_active_tab_id.as_deref(),
            Some("center-1")
        );
        click(&mut rt, "center-tab-add");
        assert_eq!(rt.state.shell.center_tabs.len(), 2);
        assert_eq!(
            rt.state.shell.center_active_tab_id.as_deref(),
            Some("center-2")
        );
        assert!(rt.find("center-tab-center-2").is_some());
        click(&mut rt, "center-tab-center-1");
        assert_eq!(
            rt.state.shell.center_active_tab_id.as_deref(),
            Some("center-1")
        );
        click(&mut rt, "center-tab-close-center-1");
        assert_eq!(rt.state.shell.center_tabs.len(), 1);
        assert_eq!(
            rt.state.shell.center_active_tab_id.as_deref(),
            Some("center-2")
        );
        let mut state = AppState::new(None, None);
        update(&mut state, Action::CenterTabClose("center-1".into()));
        assert_eq!(state.shell.center_tabs.len(), 1);
        assert_eq!(
            state.shell.center_tabs[0].kind,
            crate::app::state::CenterTabKind::Launcher
        );
        assert_ne!(
            state.shell.center_active_tab_id.as_deref(),
            Some("center-1")
        );
    }

    #[test]
    fn legacy_tool_switcher_and_center_tabs_rove_with_keyboard_and_select_on_focus() {
        let mut state = AppState::new(None, None);
        scenes::scene_shell(&mut state);
        let mut rt = runtime(state, 1280.0, 800.0);
        focus(&mut rt, "tool-tab-files");
        assert_eq!(focused_key(&rt).as_deref(), Some("tool-tab-files"));
        press(&mut rt, rune::Key::Right);
        assert_eq!(rt.state.shell.active_tool, ToolId::Changes);
        assert_eq!(focused_key(&rt).as_deref(), Some("tool-tab-changes"));
        let tree = rt.accessibility_tree();
        assert_eq!(
            a11y_node(&tree, "tool-tab-files").is_selected(),
            Some(false)
        );
        assert_eq!(
            a11y_node(&tree, "tool-tab-changes").is_selected(),
            Some(true)
        );
        press(&mut rt, rune::Key::End);
        assert_eq!(rt.state.shell.active_tool, ToolId::Settings);
        press(&mut rt, rune::Key::Home);
        assert_eq!(rt.state.shell.active_tool, ToolId::Files);
        press(&mut rt, rune::Key::Left);
        assert_eq!(rt.state.shell.active_tool, ToolId::Settings);
        focus(&mut rt, "settings-nav-general");
        press(&mut rt, rune::Key::Down);
        assert_eq!(rt.state.shell.settings_group, SettingsGroup::Workspace);
        assert_eq!(focused_key(&rt).as_deref(), Some("settings-nav-workspace"));
        focus(&mut rt, "tool-tab-settings");
        press(&mut rt, rune::Key::Tab);
        assert_ne!(focused_key(&rt).as_deref(), Some("tool-tab-settings"));
        rt.key(rune::KeyEvent {
            key: rune::Key::Tab,
            mods: rune::Mods {
                shift: true,
                ..Default::default()
            },
        });
        rt.frame(0.0);
        assert_eq!(
            focused_key(&rt).as_deref(),
            Some("tool-tab-settings"),
            "the roving group returns Tab focus to the active tool"
        );

        click(&mut rt, "center-tab-add");
        click(&mut rt, "center-tab-add");
        assert_eq!(
            rt.state.shell.center_active_tab_id.as_deref(),
            Some("center-3")
        );
        focus(&mut rt, "center-tab-center-1");
        press(&mut rt, rune::Key::Right);
        assert_eq!(
            rt.state.shell.center_active_tab_id.as_deref(),
            Some("center-2")
        );
        assert_eq!(focused_key(&rt).as_deref(), Some("center-tab-center-2"));
        press(&mut rt, rune::Key::Home);
        assert_eq!(
            rt.state.shell.center_active_tab_id.as_deref(),
            Some("center-1")
        );
        press(&mut rt, rune::Key::End);
        assert_eq!(
            rt.state.shell.center_active_tab_id.as_deref(),
            Some("center-3")
        );
    }

    #[test]
    fn legacy_panel_controls_resize_maximize_and_collapse_toolbar() {
        let mut state = AppState::new(None, None);
        scenes::scene_shell(&mut state);
        let mut rt = runtime(state, 1280.0, 800.0);
        let (x, y) = rt.find("leftbar-resize").unwrap();
        rt.pointer_down(x, y);
        rt.pointer_move(x + 24.0, y);
        rt.pointer_up(x + 24.0, y);
        rt.frame(0.0);
        assert!(
            rt.state.shell.left_width > 180.0,
            "leftbar drag must grow width"
        );
        let (x, y) = rt.find("rightpanel-resize").unwrap();
        rt.pointer_down(x, y);
        rt.pointer_move(x - 40.0, y);
        rt.pointer_up(x - 40.0, y);
        rt.frame(0.0);
        assert!(
            rt.state.shell.right_width > 380.0,
            "right panel drag must grow width"
        );
        click(&mut rt, "rightpanel-expand");
        assert!(rt.state.shell.right_maximized);
        for _ in 0..90 {
            rt.frame(1.0 / 60.0);
        }
        let full = rect(&rt, "rightpanel");
        assert!(
            full[2] > 700.0,
            "maximized panel should cover the center: {full:?} content={:?} main={:?}; state max={} collapsed={} right_width={} left_width={}",
            rt.presented("rightpanel-content").map(|p| p.0),
            rt.presented("rightpanel-main").map(|p| p.0),
            rt.state.shell.right_maximized,
            rt.state.shell.right_collapsed,
            rt.state.shell.right_width,
            rt.state.shell.left_width
        );
        click(&mut rt, "rightpanel-expand");
        assert!(!rt.state.shell.right_maximized);
        assert!(rt.find("rightpanel-toolbar").is_some());
        click(&mut rt, "rightpanel-toolbar-toggle");
        assert!(rt.state.shell.toolbar_is_collapsed(ToolId::Files));
        assert!(rt.find("rightpanel-toolbar").is_none());
        click(&mut rt, "rightpanel-toolbar-toggle");
        assert!(!rt.state.shell.toolbar_is_collapsed(ToolId::Files));
        assert!(rt.find("rightpanel-toolbar").is_some());
    }

    #[test]
    fn legacy_center_tab_strip_reveals_the_active_tab_when_it_overflows() {
        let mut state = AppState::new(None, None);
        scenes::scene_shell(&mut state);
        let mut rt = runtime(state, 1280.0, 800.0);
        for _ in 0..7 {
            click(&mut rt, "center-tab-add");
            rt.update(|s, tx| {
                poll_state(s, 0.0, tx);
            });
            for _ in 0..8 {
                rt.frame(1.0 / 60.0);
            }
        }
        assert_eq!(
            rt.state.shell.center_active_tab_id.as_deref(),
            Some("center-8")
        );
        let strip = rect(&rt, "center-tab-strip");
        let active = rect(&rt, "center-tab-center-8");
        assert!(
            active[0] >= strip[0] - 0.01 && active[0] + active[2] <= strip[0] + strip[2] + 0.01,
            "active tab must be inside the strip: strip={strip:?} active={active:?}"
        );
    }

    #[test]
    fn legacy_center_tab_drag_reorders_the_real_tab_order() {
        let mut state = AppState::new(None, None);
        scenes::scene_shell(&mut state);
        let mut rt = runtime(state, 1280.0, 800.0);
        click(&mut rt, "center-tab-add");
        let (x, y) = rt.find("center-tab-center-1").unwrap();
        rt.pointer_down(x, y);
        rt.pointer_move(x + 184.0, y);
        rt.pointer_up(x + 184.0, y);
        rt.frame(0.0);
        let ids: Vec<&str> = rt
            .state
            .shell
            .center_tabs
            .iter()
            .map(|tab| tab.id.as_str())
            .collect();
        assert_eq!(ids, ["center-2", "center-1"]);
    }

    #[test]
    fn legacy_leftbar_clipboard_filters_opens_viewer_and_starts_editing() {
        let mut state = AppState::new(None, None);
        scenes::scene_leftbar(&mut state);
        let mut rt = runtime(state, 1280.0, 800.0);
        assert!(rt.find("clipboard-item-clip-4").is_some());
        click(&mut rt, "leftbar-clipboard-search-toggle");
        assert!(rt.state.clipboard.search_open);
        assert_eq!(
            focused_key(&rt).as_deref(),
            Some("leftbar-clipboard-search-input")
        );
        press(&mut rt, rune::Key::Text("Alpha".into()));
        assert_eq!(rt.state.clipboard.search.text, "Alpha");
        assert!(rt.find("clipboard-item-clip-1").is_some());
        assert!(rt.find("clipboard-item-clip-4").is_none());

        click(&mut rt, "leftbar-clipboard-search-toggle");
        assert!(!rt.state.clipboard.search_open);
        assert!(rt.find("clipboard-item-clip-4").is_some());
        click(&mut rt, "leftbar-clipboard-filter");
        assert!(rt.find("leftbar-clipboard-filter-menu").is_some());
        click(&mut rt, "clipboard-filter-image");
        assert_eq!(rt.state.clipboard.kind_filter, Some(ClipboardKind::Image));
        assert!(rt.find("clipboard-item-clip-2").is_some());
        assert!(rt.find("clipboard-item-clip-1").is_none());
        click(&mut rt, "clipboard-item-clip-2");
        assert!(rt.find("clipboard-viewer-root").is_some());
        assert!(rt.find("clipboard-viewer-edit").is_none());
        assert_eq!(focused_key(&rt).as_deref(), Some("clipboard-viewer-close"));
        press(&mut rt, rune::Key::Escape);
        assert!(rt.find("clipboard-viewer-root").is_none());
        assert_eq!(
            focused_key(&rt).as_deref(),
            Some("clipboard-item-clip-2"),
            "Escape closes the viewer and returns focus to the list row"
        );

        click(&mut rt, "leftbar-clipboard-filter");
        click(&mut rt, "clipboard-filter-all");
        click(&mut rt, "clipboard-item-clip-1");
        click(&mut rt, "clipboard-viewer-edit");
        assert!(rt.find("clipboard-viewer-edit-input").is_some());
        assert_eq!(rt.state.clipboard.edit_id.as_deref(), Some("clip-1"));
    }

    #[test]
    fn legacy_leftbar_sysmon_collapses_persists_and_renders_details() {
        let mut state = AppState::new(None, None);
        scenes::scene_leftbar(&mut state);
        let mut rt = runtime(state, 1280.0, 800.0);
        assert_eq!(rect(&rt, "leftbar-sysmon")[3], 73.0);
        assert!(rt.find("leftbar-sysmon-mini").is_some());
        click(&mut rt, "leftbar-sysmon-toggle");
        assert!(!rt.state.shell.sysmon_collapsed);
        for _ in 0..90 {
            rt.frame(1.0 / 60.0);
        }
        assert_eq!(rect(&rt, "leftbar-sysmon")[3], 331.0);
        assert!(rt.find("leftbar-sysmon-details").is_some());
        assert!(rt.find("leftbar-sysmon-processes-section").is_some());
        assert!(!rt.state.shell.snapshot().sysmon_collapsed);
        click(&mut rt, "leftbar-sysmon-toggle");
        assert!(rt.state.shell.sysmon_collapsed);
        for _ in 0..90 {
            rt.frame(1.0 / 60.0);
        }
        assert!(rt.find("leftbar-sysmon-mini").is_some());
    }

    #[test]
    fn r1_leftbar_actions_emit_real_backend_effects_only_with_a_server() {
        let mut state = AppState::new(Some("http://127.0.0.1:9".into()), None);
        scenes::scene_leftbar(&mut state);
        assert!(matches!(
            update(&mut state, Action::ClipboardRemove("clip-1".into())).as_slice(),
            [Effect::ClipboardRemove(id)] if id == "clip-1"
        ));
        assert!(matches!(
            update(&mut state, Action::ClipboardWrite("clip-1".into())).as_slice(),
            [Effect::ClipboardWrite(id)] if id == "clip-1"
        ));
        assert!(matches!(
            update(&mut state, Action::ClipboardClearConfirmed).as_slice(),
            [Effect::ClipboardClear]
        ));
        state.clipboard.search_open = true;
        state.clipboard.search.text = "Alpha".into();
        assert!(matches!(
            update(&mut state, Action::ClipboardClearConfirmed).as_slice(),
            [Effect::ClipboardRemove(id)] if id == "clip-1"
        ));
        let effects = update(&mut state, Action::SysmonCollapsedToggle);
        assert!(matches!(
            effects.as_slice(),
            [Effect::PersistUiState(ui_state)]
                if ui_state.shell.as_ref().is_some_and(|shell| shell["sysmonCollapsed"] == false)
        ));
        assert!(matches!(
            update(&mut state, Action::SysmonPoll).as_slice(),
            [Effect::FetchSysmon]
        ));
        state.clipboard.scroll_y = 123.0;
        assert!(matches!(
            update(&mut state, Action::PersistShell).as_slice(),
            [Effect::PersistUiState(ui_state)]
                if ui_state.shell.as_ref().is_some_and(|shell| shell["clipboardScrollY"] == 123.0)
        ));
        state.clipboard.full_images.remove("clip-2");
        assert!(matches!(
            update(&mut state, Action::ClipboardViewerOpen("clip-2".into())).as_slice(),
            [Effect::FetchClipboardImage(id)] if id == "clip-2"
        ));
        let mut offline = AppState::new(None, None);
        scenes::scene_leftbar(&mut offline);
        assert!(update(&mut offline, Action::ClipboardRemove("clip-1".into())).is_empty());
        assert!(update(&mut offline, Action::SysmonPoll).is_empty());
    }

    #[test]
    fn r1_sysmon_poll_schedule_pauses_when_unfocused_or_leftbar_collapsed() {
        let mut state = AppState::new(None, None);
        scenes::scene_leftbar(&mut state);
        let mut rt = runtime(state, 1280.0, 800.0);
        rt.update(|s, tx| {
            poll_state(s, 0.0, tx);
        });
        assert!(rt.state.sysmon.next_due.is_some());
        assert!(rt.state.sysmon.was_active);
        rt.update(|s, tx| {
            s.sysmon.window_focused = false;
            poll_state(s, 0.0, tx);
        });
        assert!(rt.state.sysmon.next_due.is_none());
        assert!(!rt.state.sysmon.was_active);
        rt.update(|s, tx| {
            s.sysmon.window_focused = true;
            s.shell.left_collapsed = true;
            poll_state(s, 0.0, tx);
        });
        assert!(rt.state.sysmon.next_due.is_none());
        rt.update(|s, tx| {
            s.shell.left_collapsed = false;
            poll_state(s, 0.0, tx);
        });
        assert!(rt.state.sysmon.next_due.is_some());
    }

    #[test]
    fn r1_clipboard_image_pixels_load_and_zoom_controls_change_the_view() {
        let mut state = AppState::new(None, None);
        scenes::scene_leftbar(&mut state);
        let mut rt = runtime(state, 1280.0, 800.0);
        click(&mut rt, "clipboard-item-clip-2");
        assert!(rt.find("clipboard-image-viewport").is_some());
        let mut png = Vec::new();
        image::DynamicImage::ImageRgb8(image::RgbImage::from_fn(40, 30, |x, y| {
            image::Rgb([(x * 4) as u8, (y * 4) as u8, 120])
        }))
        .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
        .unwrap();
        rt.update(|s, _| {
            update(
                s,
                Action::ClipboardThumbLoaded {
                    id: "clip-2".into(),
                    bytes: png.clone(),
                },
            );
            update(
                s,
                Action::ClipboardImageLoaded {
                    id: "clip-2".into(),
                    bytes: png.clone(),
                },
            );
        });
        rt.frame(0.0);
        assert!(rt.state.clipboard.thumbnails.contains_key("clip-2"));
        assert!(rt.state.clipboard.full_images.contains_key("clip-2"));
        assert!(rt.find("clipboard-image-viewport").is_some());
        assert!(rt.find("clipboard-image-canvas").is_some());
        click(&mut rt, "clipboard-image-zoom-in");
        assert!((rt.state.clipboard.image_zoom - 1.25).abs() < 0.001);
        click(&mut rt, "clipboard-image-fit");
        assert_eq!(rt.state.clipboard.image_zoom, 1.0);
        click(&mut rt, "clipboard-image-zoom-out");
        assert!((rt.state.clipboard.image_zoom - 0.8).abs() < 0.001);
    }

    #[test]
    fn r1_clipboard_viewer_edit_undo_restores_the_previous_draft() {
        let mut state = AppState::new(None, None);
        scenes::scene_leftbar(&mut state);
        let mut rt = runtime(state, 1280.0, 800.0);
        click(&mut rt, "clipboard-item-clip-1");
        click(&mut rt, "clipboard-viewer-edit");
        assert_eq!(
            focused_key(&rt).as_deref(),
            Some("clipboard-viewer-edit-input")
        );
        let original = rt.state.clipboard.edit_draft.text.clone();
        press(&mut rt, rune::Key::Text("X".into()));
        assert_ne!(rt.state.clipboard.edit_draft.text, original);
        click(&mut rt, "clipboard-viewer-undo");
        assert_eq!(rt.state.clipboard.edit_draft.text, original);
    }

    #[test]
    fn r2_files_tree_expands_locally_selects_files_and_keeps_editor_pending_visible() {
        let mut state = AppState::new(None, None);
        scenes::scene_files(&mut state);
        let mut rt = runtime(state, 1280.0, 800.0);
        assert!(rt.find("files-panel").is_some());
        assert!(rt.find("files-empty").is_none());
        assert!(rt.find("file-node-src").is_some());
        assert!(rt.find("file-node-tests").is_some());
        assert!(rt.find("file-node-src:main.rs").is_none());
        click(&mut rt, "file-node-src");
        assert!(rt.state.files.expanded.contains("src"));
        assert!(rt.find("file-node-src:main.rs").is_some());
        click(&mut rt, "file-node-README.md");
        assert_eq!(rt.state.files.selected.as_deref(), Some("README.md"));
        assert!(rt.find("files-selection").is_some());
        assert!(rt.find("files-editor-footer").is_some());
        click(&mut rt, "file-node-src");
        assert!(!rt.state.files.expanded.contains("src"));
        assert!(rt.find("file-node-src:main.rs").is_none());
    }

    #[test]
    fn r2_workspace_actions_emit_real_backend_effects_with_server_and_require_it() {
        let mut state = AppState::new(Some("http://127.0.0.1:9".into()), None);
        scenes::scene_files(&mut state);
        assert!(matches!(
            update(&mut state, Action::WorkspaceOpen("E:/workspaces/other".into())).as_slice(),
            [Effect::WorkspaceOpen(path)] if path == "E:/workspaces/other"
        ));
        assert!(matches!(
            update(&mut state, Action::WorkspaceRefresh).as_slice(),
            [Effect::FetchWorkspace]
        ));
        assert!(matches!(
            update(&mut state, Action::WorkspaceNodeToggle("tests".into())).as_slice(),
            [Effect::WorkspaceTree { relative_path: Some(path) }] if path == "tests"
        ));
        let effects = update(
            &mut state,
            Action::WorkspaceTreeFailed {
                relative_path: Some("tests".into()),
                message: "offline".into(),
            },
        );
        assert!(effects.is_empty());
        assert!(!state.files.expanded.contains("tests"));
        assert_eq!(state.files.tree_error.as_deref(), Some("offline"));

        let mut offline = AppState::new(None, None);
        scenes::scene_files(&mut offline);
        assert!(
            update(
                &mut offline,
                Action::WorkspaceOpen("E:/workspaces/x".into())
            )
            .is_empty()
        );
        assert!(offline.files.error.is_some());
        assert!(update(&mut offline, Action::WorkspaceRefresh).is_empty());
    }

    #[test]
    fn r2b_search_operations_outline_and_events_dispatch_real_effects() {
        let mut state = AppState::new(Some("http://127.0.0.1:9".into()), None);
        scenes::scene_files(&mut state);
        state.files.selected = Some("src/main.rs".into());
        state.files.search = rune::TextEdit::new("main");
        assert!(matches!(
            update(&mut state, Action::WorkspaceSearchSubmitted).as_slice(),
            [Effect::WorkspaceSearch { request, mode: FilesSearchMode::FileNames, .. }]
                if request.query == "main" && !request.match_case
        ));
        let generation = state.files.search_generation;
        assert!(matches!(
            update(
                &mut state,
                Action::WorkspaceFileNameSearchLoaded {
                    response: WorkspaceFileNameSearchResponse {
                        hits: vec![WorkspaceFileNameHit {
                            path: "src/main.rs".into(),
                            name: "main.rs".into(),
                        }],
                        has_more: false,
                    },
                    generation,
                }
            )
            .as_slice(),
            []
        ));
        assert!(state.files.name_hits.is_some());
        update(
            &mut state,
            Action::WorkspaceSearchModeSelected(FilesSearchMode::Content),
        );
        update(&mut state, Action::WorkspaceSearchMatchCaseToggle);
        update(&mut state, Action::WorkspaceSearchWholeWordToggle);
        update(&mut state, Action::WorkspaceSearchUseRegexToggle);
        assert!(matches!(
            update(&mut state, Action::WorkspaceSearchSubmitted).as_slice(),
            [Effect::WorkspaceSearch { request, mode: FilesSearchMode::Content, .. }]
                if request.match_case && request.whole_word && request.use_regex
        ));
        let generation = state.files.search_generation;
        update(
            &mut state,
            Action::WorkspaceContentSearchLoaded {
                response: WorkspaceSearchResponse {
                    hits: vec![WorkspaceSearchHit {
                        path: "src/main.rs".into(),
                        line: 1,
                        preview: "fn main() {}".into(),
                    }],
                    has_more: false,
                },
                generation,
            },
        );
        assert!(state.files.content_hits.is_some());

        update(&mut state, Action::WorkspaceOpOpen(FileOpKind::NewFile));
        state.files.op.as_mut().unwrap().input = rune::TextEdit::new("docs/new.md");
        assert!(matches!(
            update(&mut state, Action::WorkspaceOpSubmit).as_slice(),
            [Effect::WorkspaceMutation(WorkspaceMutation::CreateFile { relative_path })]
                if relative_path == "docs/new.md"
        ));
        assert!(state.files.op_busy);
        assert!(matches!(
            update(
                &mut state,
                Action::WorkspaceOpSucceeded {
                    path: Some("docs/new.md".into())
                }
            )
            .as_slice(),
            [Effect::FetchWorkspace]
        ));
        assert!(state.files.op.is_none() && !state.files.op_busy);

        state.files.selected = Some("src/main.rs".into());
        update(&mut state, Action::WorkspaceOpOpen(FileOpKind::Rename));
        state.files.op.as_mut().unwrap().input = rune::TextEdit::new("lib.rs");
        assert!(matches!(
            update(&mut state, Action::WorkspaceOpSubmit).as_slice(),
            [Effect::WorkspaceMutation(WorkspaceMutation::Rename { relative_path, new_name })]
                if relative_path == "src/main.rs" && new_name == "lib.rs"
        ));
        update(&mut state, Action::WorkspaceOpCancel);
        assert!(state.files.op.is_none());

        assert!(matches!(
            update(
                &mut state,
                Action::WorkspaceOutlineRequest("src/main.rs".into())
            )
            .as_slice(),
            [Effect::WorkspaceOutline(path)] if path == "src/main.rs"
        ));
        update(
            &mut state,
            Action::WorkspaceOutlineLoaded {
                path: "src/main.rs".into(),
                items: vec![WorkspaceOutlineItem {
                    id: "line-1".into(),
                    label: "main".into(),
                    kind: "function".into(),
                    line: 1,
                }],
            },
        );
        assert!(state.files.outline.is_some());

        let event = adlo_protocol::EventEnvelope::new(
            "workspace.file.changed",
            serde_json::json!({"operation": "updated", "path": "src/main.rs"}),
        );
        let effects = update(&mut state, Action::ServerEvent(event));
        assert!(matches!(
            effects.first(),
            Some(Effect::WorkspaceTree {
                relative_path: None
            })
        ));
        assert!(
            effects
                .iter()
                .any(|effect| matches!(effect, Effect::ChangesStatus { .. }))
        );
        assert!(matches!(
            update(
                &mut state,
                Action::WorkspaceFileLoaded(WorkspaceFileDocument {
                    path: "src/main.rs".into(),
                    content: "fn main() {}".into(),
                    last_modified_at: 1,
                })
            )
            .as_slice(),
            []
        ));
        assert_eq!(
            state.files.document.as_ref().unwrap().content,
            "fn main() {}"
        );

        let mut offline = AppState::new(None, None);
        scenes::scene_files(&mut offline);
        offline.files.search = rune::TextEdit::new("main");
        assert!(update(&mut offline, Action::WorkspaceSearchSubmitted).is_empty());
        assert!(offline.files.search_error.is_some());
        offline.files.selected = Some("README.md".into());
        update(&mut offline, Action::WorkspaceOpOpen(FileOpKind::Delete));
        assert!(update(&mut offline, Action::WorkspaceOpSubmit).is_empty());
        assert!(offline.files.op.as_ref().unwrap().error.is_some());
    }

    #[test]
    fn r2b_files_panel_renders_search_results_outline_preview_and_op_forms() {
        let mut state = AppState::new(None, None);
        scenes::scene_files(&mut state);
        let mut rt = runtime(state, 1280.0, 800.0);
        assert!(rt.find("files-search-toggle").is_some());
        assert!(rt.find("files-action-new-file").is_some());
        assert!(rt.find("files-action-rename").is_some());
        assert!(rt.find("files-action-outline").is_some());
        click(&mut rt, "files-search-toggle");
        assert!(rt.find("files-search-input").is_some());
        assert!(rt.find("files-search-submit").is_some());

        rt.update(|s, _| {
            s.files.name_hits = Some(WorkspaceFileNameSearchResponse {
                hits: vec![WorkspaceFileNameHit {
                    path: "src/main.rs".into(),
                    name: "main.rs".into(),
                }],
                has_more: true,
            });
        });
        rt.frame(0.0);
        assert!(rt.find("files-search-hit-0").is_some());
        assert!(rt.find("files-search-more").is_some());
        assert!(rt.find("files-search-load-more").is_some());

        rt.update(|s, _| {
            s.files.name_hits = None;
            s.files.content_hits = Some(WorkspaceSearchResponse {
                hits: vec![WorkspaceSearchHit {
                    path: "src/main.rs".into(),
                    line: 1,
                    preview: "fn main() {}".into(),
                }],
                has_more: false,
            });
        });
        rt.frame(0.0);
        assert!(rt.find("files-search-hit-0").is_some());

        click(&mut rt, "files-search-toggle");
        rt.update(|s, _| {
            s.files.content_hits = None;
            s.files.outline = Some((
                "src/main.rs".into(),
                vec![WorkspaceOutlineItem {
                    id: "line-1".into(),
                    label: "main".into(),
                    kind: "function".into(),
                    line: 1,
                }],
            ));
        });
        rt.frame(0.0);
        assert!(rt.find("files-outline").is_some());
        assert!(rt.find("files-outline-line-1").is_some());

        rt.update(|s, _| {
            s.files.outline = None;
            let document = WorkspaceFileDocument {
                path: "src/main.rs".into(),
                content: "fn main() {}".into(),
                last_modified_at: 1,
            };
            s.files.editor = Some(FileEditor::from_document(&document));
            s.files.document = Some(document);
        });
        rt.frame(0.0);
        assert!(rt.find("files-detail").is_some());
        assert!(rt.find("files-editor-input").is_some());
        assert!(rt.find("files-editor-save").is_some());
        assert!(rt.find("files-editor-footer").is_some());

        rt.update(|s, _| {
            s.files.selected = Some("README.md".into());
            s.files.open_op(FileOpKind::Rename).unwrap();
        });
        rt.frame(0.0);
        assert!(rt.find("files-op-form").is_some());
        assert!(rt.find("files-op-input").is_some());
        assert!(rt.find("files-op-confirm").is_some());
        assert!(rt.find("files-op-cancel").is_some());
        for _ in 0..15 {
            rt.frame(1.0 / 60.0);
        }
        click(&mut rt, "files-op-cancel");
        assert!(rt.state.files.op.is_none());
        rt.update(|s, _| {
            s.files.selected = Some("README.md".into());
            s.files.open_op(FileOpKind::Rename).unwrap();
        });
        rt.frame(0.0);
        for _ in 0..15 {
            rt.frame(1.0 / 60.0);
        }
        click(&mut rt, "files-op-confirm");
        assert!(rt.state.files.op.as_ref().unwrap().error.is_some());
    }

    #[test]
    fn r2c_editor_save_conflict_autosave_switch_and_reload_are_safe() {
        let mut state = AppState::new(Some("http://127.0.0.1:9".into()), None);
        scenes::scene_files_preview(&mut state);
        assert!(!state.files.editor.as_ref().unwrap().dirty);
        let edited = "fn main() { changed }\n";
        state.files.editor.as_mut().unwrap().text.text = edited.into();
        assert!(update(&mut state, Action::WorkspaceEditorChanged).is_empty());
        assert!(state.files.editor.as_ref().unwrap().dirty);
        assert!(matches!(
            update(&mut state, Action::WorkspaceEditorSave).as_slice(),
            [Effect::WorkspaceSaveFile { relative_path, content, expected_modified_at }]
                if relative_path == "src/main.rs"
                    && content == edited
                    && *expected_modified_at == 1
        ));
        assert!(state.files.editor.as_ref().unwrap().saving);

        update(
            &mut state,
            Action::WorkspaceEditorConflict("conflict: file was modified on disk".into()),
        );
        let editor = state.files.editor.as_ref().unwrap();
        assert!(editor.conflict && editor.dirty && !editor.saving);
        assert_eq!(editor.text.text, edited);
        assert!(editor.error.is_some());

        let effects = update(&mut state, Action::WorkspaceNodeSelect("README.md".into()));
        assert!(matches!(
            effects.as_slice(),
            [Effect::WorkspaceSaveFile { relative_path, .. }] if relative_path == "src/main.rs"
        ));
        assert_eq!(state.files.pending_open.as_deref(), Some("README.md"));
        assert_eq!(state.files.selected.as_deref(), Some("src/main.rs"));

        let effects = update(
            &mut state,
            Action::WorkspaceEditorSaved(WorkspaceFileDocument {
                path: "src/main.rs".into(),
                content: edited.into(),
                last_modified_at: 2,
            }),
        );
        assert!(
            matches!(effects.first(), Some(Effect::WorkspaceRead(path)) if path == "README.md")
        );
        assert_eq!(state.files.selected.as_deref(), Some("README.md"));
        assert!(state.files.editor.is_none());

        update(
            &mut state,
            Action::WorkspaceFileLoaded(WorkspaceFileDocument {
                path: "README.md".into(),
                content: "# readme".into(),
                last_modified_at: 3,
            }),
        );
        assert!(!state.files.editor.as_ref().unwrap().dirty);
        assert!(matches!(
            update(
                &mut state,
                Action::WorkspaceNodeSelect("src/main.rs".into())
            )
            .as_slice(),
            [Effect::WorkspaceRead(path)] if path == "src/main.rs"
        ));
        update(
            &mut state,
            Action::WorkspaceFileLoaded(WorkspaceFileDocument {
                path: "src/main.rs".into(),
                content: "fn main() {}\n".into(),
                last_modified_at: 4,
            }),
        );
        let event = adlo_protocol::EventEnvelope::new(
            "workspace.file.changed",
            serde_json::json!({"operation": "updated", "path": "src/main.rs"}),
        );
        let effects = update(&mut state, Action::ServerEvent(event));
        assert!(matches!(
            effects.first(),
            Some(Effect::WorkspaceTree {
                relative_path: None
            })
        ));
        assert!(
            effects
                .iter()
                .any(|effect| matches!(effect, Effect::ChangesStatus { .. }))
        );
        assert!(state.files.editor.is_some());
        assert_eq!(state.files.selected.as_deref(), Some("src/main.rs"));
        let external_event = adlo_protocol::EventEnvelope::new(
            "workspace.file.changed",
            serde_json::json!({
                "operation": "external",
                "kind": "updated",
                "path": "src/main.rs"
            }),
        );
        let effects = update(&mut state, Action::ServerEvent(external_event));
        assert!(matches!(
            effects.first(),
            Some(Effect::WorkspaceTree {
                relative_path: None
            })
        ));
        assert!(
            effects
                .iter()
                .any(|effect| matches!(effect, Effect::ChangesStatus { .. }))
        );
        assert!(state.files.editor.as_ref().unwrap().external_change);
        state.files.editor.as_mut().unwrap().text.text = "draft".into();
        update(&mut state, Action::WorkspaceEditorChanged);
        assert!(update(&mut state, Action::WorkspaceOpOpen(FileOpKind::NewFile)).is_empty());
        assert!(state.files.op.is_none());
        assert!(state.files.action_error.is_some());
        assert_eq!(state.files.editor.as_ref().unwrap().text.text, "draft");

        let effects = update(&mut state, Action::WorkspaceEditorReload);
        assert!(matches!(
            effects.as_slice(),
            [Effect::WorkspaceRead(path)] if path == "src/main.rs"
        ));
        assert!(state.files.editor.is_none());
    }

    #[test]
    fn r2c_editor_renders_dirty_marker_save_button_and_offline_error() {
        let mut state = AppState::new(None, None);
        scenes::scene_files_preview(&mut state);
        let mut rt = runtime(state, 1280.0, 800.0);
        assert!(rt.find("files-editor-input").is_some());
        assert!(rt.find("files-editor-save").is_some());
        assert!(rt.find("files-editor-footer").is_some());
        assert!(rt.find("files-editor-dirty").is_none());

        rt.update(|s, _| {
            s.files.editor.as_mut().unwrap().text.text = "fn main() { edited }\n".into();
            let _ = update(s, Action::WorkspaceEditorChanged);
        });
        rt.frame(0.0);
        assert!(rt.find("files-editor-dirty").is_some());

        rt.update(|s, _| {
            let _ = update(s, Action::WorkspaceEditorSave);
        });
        rt.frame(0.0);
        assert!(rt.find("files-editor-error").is_some());
        assert!(rt.find("files-editor-reload").is_some());
        assert!(rt.state.files.editor.as_ref().unwrap().error.is_some());
        assert!(rt.state.files.editor.as_ref().unwrap().dirty);
        rt.update(|s, _| {
            s.files.editor.as_mut().unwrap().external_change = true;
        });
        rt.frame(0.0);
        assert!(rt.find("files-editor-external").is_some());
    }

    #[test]
    fn r2c2_old_files_header_toggles_navigator_search_and_primary_preview() {
        let mut state = AppState::new(None, None);
        scenes::scene_files_preview(&mut state);
        let mut rt = runtime(state, 1280.0, 800.0);
        assert!(rt.find("files-nav-toggle").is_some());
        assert!(rt.find("files-search-toggle").is_some());
        assert!(rt.find("files-history-back").is_some());
        assert!(rt.find("files-history-forward").is_some());
        assert!(rt.find("files-preview-toggle").is_some());
        assert!(rt.find("files-navigator").is_some());
        assert!(rt.find("files-navigator-header").is_some());
        assert!(rt.find("files-workspace-name").is_some());
        assert!(rt.find("files-refresh").is_some());
        assert!(rt.find("files-open-folder").is_some());
        assert!(rt.find("files-primary").is_some());
        let navigator = rect(&rt, "files-navigator");
        assert!(
            (navigator[2] - 180.0).abs() < 0.01,
            "navigator width: {navigator:?}"
        );
        let open_primary = rect(&rt, "files-primary");
        assert!(
            open_primary[2] >= 190.0,
            "editor should fill remaining Files panel width: {open_primary:?}"
        );

        click(&mut rt, "files-nav-toggle");
        assert!(rt.find("files-navigator").is_none());
        for _ in 0..20 {
            rt.frame(1.0 / 60.0);
        }
        let collapsed_primary = rect(&rt, "files-primary");
        assert!(
            collapsed_primary[2] > open_primary[2] + 100.0,
            "collapsing navigator must give width to editor: open={open_primary:?} collapsed={collapsed_primary:?}"
        );
        click(&mut rt, "files-nav-toggle");
        assert!(rt.find("files-navigator").is_some());

        click(&mut rt, "files-search-toggle");
        assert!(rt.find("files-search-input").is_some());
        assert!(rt.find("file-tree").is_none());
        click(&mut rt, "files-search-toggle");
        assert!(rt.find("file-tree").is_some());

        assert!(rt.find("files-editor-input").is_some());
        click(&mut rt, "files-preview-toggle");
        assert!(rt.find("files-preview-text").is_some());
        assert!(rt.find("files-preview-content").is_some());
        assert!(rt.find("files-editor-input").is_none());
        click(&mut rt, "files-preview-toggle");
        assert!(rt.find("files-editor-input").is_some());
        rt.update(|s, _| {
            s.files.editor.as_mut().unwrap().path = "photo.png".into();
            s.files.preview_mode = true;
        });
        rt.frame(0.0);
        assert!(rt.find("files-preview-unsupported").is_some());
    }

    #[test]
    fn r2c2_file_history_records_truncates_and_autosaves_before_navigation() {
        let mut state = AppState::new(Some("http://127.0.0.1:9".into()), None);
        scenes::scene_files(&mut state);
        let open = |state: &mut AppState, path: &str| {
            assert!(matches!(
                update(state, Action::WorkspaceNodeSelect(path.into())).as_slice(),
                [Effect::WorkspaceRead(read)] if read == path
            ));
            let document = WorkspaceFileDocument {
                path: path.into(),
                content: format!("// {path}\n"),
                last_modified_at: 1,
            };
            update(state, Action::WorkspaceFileLoaded(document));
        };
        open(&mut state, "src/main.rs");
        assert_eq!(state.files.file_history, vec!["src/main.rs".to_string()]);
        assert_eq!(state.files.history_index, Some(0));
        open(&mut state, "README.md");
        assert_eq!(
            state.files.file_history,
            vec!["src/main.rs".to_string(), "README.md".to_string()]
        );
        assert_eq!(state.files.history_index, Some(1));

        assert!(matches!(
            update(&mut state, Action::WorkspaceHistoryBack).as_slice(),
            [Effect::WorkspaceRead(path)] if path == "src/main.rs"
        ));
        update(
            &mut state,
            Action::WorkspaceFileLoaded(WorkspaceFileDocument {
                path: "src/main.rs".into(),
                content: "// src/main.rs\n".into(),
                last_modified_at: 1,
            }),
        );
        assert_eq!(state.files.history_index, Some(0));
        assert!(matches!(
            update(&mut state, Action::WorkspaceHistoryForward).as_slice(),
            [Effect::WorkspaceRead(path)] if path == "README.md"
        ));
        update(
            &mut state,
            Action::WorkspaceFileLoaded(WorkspaceFileDocument {
                path: "README.md".into(),
                content: "// README.md\n".into(),
                last_modified_at: 1,
            }),
        );
        assert_eq!(state.files.history_index, Some(1));

        update(&mut state, Action::WorkspaceHistoryBack);
        update(
            &mut state,
            Action::WorkspaceFileLoaded(WorkspaceFileDocument {
                path: "src/main.rs".into(),
                content: "// src/main.rs\n".into(),
                last_modified_at: 1,
            }),
        );
        open(&mut state, "src/lib.rs");
        assert_eq!(
            state.files.file_history,
            vec!["src/main.rs".to_string(), "src/lib.rs".to_string()]
        );
        assert_eq!(state.files.history_index, Some(1));

        state.files.editor.as_mut().unwrap().text.text = "draft lib".into();
        update(&mut state, Action::WorkspaceEditorChanged);
        assert!(matches!(
            update(&mut state, Action::WorkspaceHistoryBack).as_slice(),
            [Effect::WorkspaceSaveFile { relative_path, content, .. }]
                if relative_path == "src/lib.rs" && content == "draft lib"
        ));
        assert_eq!(state.files.pending_open.as_deref(), Some("src/main.rs"));
        assert!(!state.files.pending_history_record);
        assert_eq!(state.files.pending_history_index, Some(0));
        let effects = update(
            &mut state,
            Action::WorkspaceEditorSaved(WorkspaceFileDocument {
                path: "src/lib.rs".into(),
                content: "draft lib".into(),
                last_modified_at: 2,
            }),
        );
        assert!(
            matches!(effects.first(), Some(Effect::WorkspaceRead(path)) if path == "src/main.rs")
        );
        update(
            &mut state,
            Action::WorkspaceFileLoaded(WorkspaceFileDocument {
                path: "src/main.rs".into(),
                content: "// src/main.rs\n".into(),
                last_modified_at: 1,
            }),
        );
        assert_eq!(
            state.files.file_history,
            vec!["src/main.rs".to_string(), "src/lib.rs".to_string()]
        );
        assert_eq!(state.files.history_index, Some(0));
    }

    #[test]
    fn r2c2c_image_selection_uses_media_route_decodes_and_renders_preview() {
        let mut state = AppState::new(Some("http://127.0.0.1:9".into()), None);
        scenes::scene_files(&mut state);
        assert!(matches!(
            update(&mut state, Action::WorkspaceNodeSelect("pixel.png".into())).as_slice(),
            [Effect::WorkspaceMedia(path)] if path == "pixel.png"
        ));
        assert!(state.files.media_loading);
        assert!(state.files.preview_mode);
        assert!(state.files.editor.is_none());
        let mut png = Vec::new();
        image::DynamicImage::ImageRgb8(image::RgbImage::from_fn(40, 30, |x, y| {
            image::Rgb([(x * 5) as u8, (y * 7) as u8, 140])
        }))
        .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
        .unwrap();
        update(
            &mut state,
            Action::WorkspaceMediaLoaded {
                path: "pixel.png".into(),
                bytes: png,
            },
        );
        assert!(!state.files.media_loading);
        assert!(state.files.media_preview.is_some());
        assert_eq!(state.files.file_history, vec!["pixel.png".to_string()]);
        assert_eq!(state.files.history_index, Some(0));
        assert!(state.files.preview_mode);

        let mut rt = runtime(state, 1280.0, 800.0);
        assert!(rt.find("files-preview-image").is_some());
        assert!(rt.find("files-preview-image-canvas").is_some());
        assert!(rt.find("files-preview-toggle").is_some());
        assert!(update(&mut rt.state, Action::WorkspacePreviewToggle).is_empty());
        assert!(rt.state.files.preview_mode);
    }

    #[test]
    fn r2c2d_search_load_more_appends_pages_and_requests_next_offset() {
        let mut state = AppState::new(Some("http://127.0.0.1:9".into()), None);
        scenes::scene_files(&mut state);
        state.files.search = rune::TextEdit::new("main");
        state.files.search_exclude = rune::TextEdit::new("vendor, build");
        update(
            &mut state,
            Action::WorkspaceSearchModeSelected(FilesSearchMode::Content),
        );
        assert!(matches!(
            update(&mut state, Action::WorkspaceSearchSubmitted).as_slice(),
            [Effect::WorkspaceSearch { request, mode: FilesSearchMode::Content, .. }]
                if request.offset.is_none()
                    && request.excluded_paths == vec!["vendor".to_string(), "build".to_string()]
        ));
        let generation = state.files.search_generation;
        update(
            &mut state,
            Action::WorkspaceContentSearchLoaded {
                response: WorkspaceSearchResponse {
                    hits: vec![WorkspaceSearchHit {
                        path: "src/main.rs".into(),
                        line: 1,
                        preview: "fn main() {}".into(),
                    }],
                    has_more: true,
                },
                generation,
            },
        );
        assert_eq!(state.files.content_hits.as_ref().unwrap().hits.len(), 1);
        let generation = state.files.search_generation;
        assert!(matches!(
            update(&mut state, Action::WorkspaceSearchMore).as_slice(),
            [Effect::WorkspaceSearch { request, mode: FilesSearchMode::Content, .. }]
                if request.query == "main" && request.offset == Some(1)
        ));
        assert!(state.files.search_loading);
        update(
            &mut state,
            Action::WorkspaceContentSearchMoreLoaded {
                response: WorkspaceSearchResponse {
                    hits: vec![WorkspaceSearchHit {
                        path: "src/lib.rs".into(),
                        line: 7,
                        preview: "pub fn main_entry() {}".into(),
                    }],
                    has_more: false,
                },
                generation,
            },
        );
        let content = state.files.content_hits.as_ref().unwrap();
        assert_eq!(content.hits.len(), 2);
        assert_eq!(content.hits[1].path, "src/lib.rs");
        assert!(!content.has_more);
        assert!(!state.files.search_loading);
        assert!(update(&mut state, Action::WorkspaceSearchMore).is_empty());

        let stale_generation = state.files.search_generation;
        state.files.search_loading = true;
        update(&mut state, Action::WorkspaceSearchCancel);
        assert!(!state.files.search_loading);
        assert!(state.files.content_hits.is_none());
        assert_ne!(state.files.search_generation, stale_generation);
        update(
            &mut state,
            Action::WorkspaceContentSearchLoaded {
                response: WorkspaceSearchResponse {
                    hits: vec![WorkspaceSearchHit {
                        path: "stale.txt".into(),
                        line: 1,
                        preview: "stale".into(),
                    }],
                    has_more: false,
                },
                generation: stale_generation,
            },
        );
        assert!(state.files.content_hits.is_none());
    }

    #[test]
    fn r2c2d_files_context_menu_copies_paths_and_toggles_word_wrap() {
        let mut state = AppState::new(None, None);
        scenes::scene_files_preview(&mut state);
        let mut rt = runtime(state, 1280.0, 800.0);
        let board = rune::clipboard::memory();
        rt.use_clipboard(&board);
        rt.frame(0.0);
        assert!(rt.find("files-context-menu").is_some());

        click(&mut rt, "files-context-menu");
        assert!(rt.popup_menu().is_some());
        rt.resolve_popup(Some("copy-relative")).unwrap();
        rt.frame(0.0);
        assert_eq!(board.content().unwrap().text(), "src/main.rs");

        for _ in 0..5 {
            rt.frame(1.0 / 60.0);
        }
        click(&mut rt, "files-context-menu");
        rt.resolve_popup(Some("copy-full")).unwrap();
        rt.frame(0.0);
        let full = board.content().unwrap().text().to_string();
        assert!(
            full.ends_with("src\\main.rs") || full.ends_with("src/main.rs"),
            "full path should include the workspace-relative tail: {full}"
        );

        assert!(!rt.state.files.editor.as_ref().unwrap().word_wrap);
        assert!(update(&mut rt.state, Action::WorkspaceWordWrapToggle).is_empty());
        rt.frame(0.0);
        assert!(rt.state.files.editor.as_ref().unwrap().word_wrap);
        assert!(rt.find("files-editor-input").is_some());
        assert!(rt.state.files.editor.as_ref().unwrap().show_line_numbers);
        assert!(rt.find("files-editor-gutter").is_some());
        assert!(rt.find("files-editor-line-1").is_some());
        rt.update(|s, _| {
            assert!(update(s, Action::WorkspaceLineNumbersToggle).is_empty());
        });
        rt.frame(0.0);
        assert!(!rt.state.files.editor.as_ref().unwrap().show_line_numbers);
        assert!(rt.find("files-editor-gutter").is_none());
    }

    #[test]
    fn r2c2d_workspace_switcher_lists_registered_workspaces_and_opens_selected() {
        let mut state = AppState::new(None, None);
        scenes::scene_files_preview(&mut state);
        let current = state.files.current.clone().unwrap();
        let other = WorkspaceMeta {
            id: "workspace-other".into(),
            path: "E:/workspaces/other".into(),
            root_path: "E:/workspaces/other".into(),
            name: "other".into(),
            created_at: 1,
            updated_at: 1,
            last_opened_at: 1,
        };
        assert!(
            update(
                &mut state,
                Action::WorkspaceListLoaded(vec![current, other])
            )
            .is_empty()
        );
        assert_eq!(state.files.workspaces.len(), 2);

        let mut rt = runtime(state, 1280.0, 800.0);
        assert!(rt.find("files-workspace-switcher").is_some());
        assert!(rt.find("files-workspace-name").is_some());
        assert!(rt.find("files-workspace-sidebar").is_some());
        assert!(rt.find("files-workspace-row-workspace-other").is_some());
        click(&mut rt, "files-workspace-switcher");
        assert!(rt.popup_menu().is_some());
        rt.resolve_popup(Some("workspace-other")).unwrap();
        rt.frame(0.0);
        assert!(rt.state.files.error.is_some());
        assert!(!rt.state.files.opening);
    }

    #[test]
    fn r2c2d_editor_find_selects_next_match_and_font_zoom_clamps() {
        let mut state = AppState::new(None, None);
        scenes::scene_files_preview(&mut state);
        {
            let editor = state.files.editor.as_mut().unwrap();
            editor.text.text = "alpha beta alpha".into();
            editor.find_query = rune::TextEdit::new("alpha");
            editor.text.set_caret(0);
        }
        update(&mut state, Action::WorkspaceEditorFindNext);
        assert_eq!(state.files.editor.as_ref().unwrap().text.range(), (0, 5));
        update(&mut state, Action::WorkspaceEditorFindNext);
        assert_eq!(state.files.editor.as_ref().unwrap().text.range(), (11, 16));
        update(&mut state, Action::WorkspaceEditorFindToggle);
        assert!(state.files.editor.as_ref().unwrap().find_open);
        let mut rt = runtime(state, 1280.0, 800.0);
        assert!(rt.find("files-editor-find-input").is_some());
        assert!(rt.find("files-editor-find-next").is_some());
        assert!(rt.find("files-editor-find-close").is_some());

        assert!(update(&mut rt.state, Action::WorkspaceEditorFontIncrease).is_empty());
        assert_eq!(rt.state.files.editor.as_ref().unwrap().font_size, 13.0);
        assert!(update(&mut rt.state, Action::WorkspaceEditorFontDecrease).is_empty());
        assert_eq!(rt.state.files.editor.as_ref().unwrap().font_size, 12.0);
        rt.state.files.editor.as_mut().unwrap().font_size = 24.0;
        update(&mut rt.state, Action::WorkspaceEditorFontIncrease);
        assert_eq!(rt.state.files.editor.as_ref().unwrap().font_size, 24.0);
        rt.state.files.editor.as_mut().unwrap().font_size = 9.0;
        update(&mut rt.state, Action::WorkspaceEditorFontDecrease);
        assert_eq!(rt.state.files.editor.as_ref().unwrap().font_size, 9.0);
    }

    #[test]
    fn r2c2d_cross_workspace_operation_form_selects_target_workspace() {
        let mut state = AppState::new(None, None);
        scenes::scene_files_preview(&mut state);
        let current = state.files.current.clone().unwrap();
        let other = WorkspaceMeta {
            id: "workspace-other".into(),
            path: "E:/workspaces/other".into(),
            root_path: "E:/workspaces/other".into(),
            name: "other".into(),
            created_at: 1,
            updated_at: 1,
            last_opened_at: 1,
        };
        update(
            &mut state,
            Action::WorkspaceListLoaded(vec![current, other]),
        );
        state.files.selected = Some("src/main.rs".into());
        state.files.open_op(FileOpKind::Duplicate).unwrap();
        let mut rt = runtime(state, 1280.0, 800.0);
        assert!(rt.find("files-op-target").is_some());
        click(&mut rt, "files-op-target");
        assert!(rt.popup_menu().is_some());
        rt.resolve_popup(Some("workspace-other")).unwrap();
        rt.frame(0.0);
        let form = rt.state.files.op.as_ref().unwrap();
        assert_eq!(form.target_workspace_id.as_deref(), Some("workspace-other"));
        assert_eq!(
            rt.state.files.target_workspace_path().as_deref(),
            Some("E:/workspaces/other")
        );
    }

    fn r3_changes_snapshot(is_repo: bool) -> GitSnapshot {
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

    fn r3_changes_workspace() -> WorkspaceMeta {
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

    #[test]
    fn r3_changes_navigator_filters_modes_collapse_and_select_files() {
        let mut state = AppState::new(None, None);
        scenes::scene_changes(&mut state);
        assert_eq!(state.changes.counts().total, 7);
        assert_eq!(state.changes.visible_entries().len(), 6);
        let mut rt = runtime(state, 1280.0, 800.0);
        for key in [
            "changes-panel",
            "changes-toolbar",
            "changes-nav-toggle",
            "changes-layout-inline",
            "changes-layout-side-by-side",
            "changes-preview-toggle",
            "changes-more",
            "changes-navigator",
            "changes-refresh",
            "changes-mode-tree",
            "changes-mode-list",
            "changes-mode-outline",
            "changes-git-visualization",
            "changes-filter-staged",
            "changes-filter-modified",
            "changes-filter-untracked",
            "changes-tree",
            "change-node-src",
            "change-node-src:main.rs",
            "change-node-notes:todo.md",
            "change-badge-Cargo.lock",
            "changes-no-selection",
        ] {
            assert!(rt.find(key).is_some(), "changes key missing: {key}");
        }

        click(&mut rt, "changes-structure-toggle");
        assert!(rt.state.changes.expanded.is_empty());
        assert!(rt.find("change-node-src:main.rs").is_none());
        click(&mut rt, "changes-structure-toggle");
        assert_eq!(rt.state.changes.expanded.len(), 2);
        assert!(rt.find("change-node-src:main.rs").is_some());

        click(&mut rt, "changes-mode-list");
        assert_eq!(rt.state.changes.mode, ChangesMode::List);
        assert!(rt.find("change-node-src").is_none());
        assert!(rt.find("change-node-src:main.rs").is_some());
        click(&mut rt, "change-node-src:main.rs");
        assert_eq!(rt.state.changes.selected.as_deref(), Some("src/main.rs"));
        assert!(rt.find("changes-detail-header").is_some());
        assert!(rt.find("changes-detail-path").is_some());
        assert!(rt.find("changes-preview-error").is_some());
        assert!(rt.find("changes-preview-retry").is_some());

        click(&mut rt, "changes-filter-staged");
        assert!(rt.state.changes.filters.contains(&ChangeState::Staged));
        assert_eq!(rt.state.changes.visible_entries().len(), 2);
        click(&mut rt, "changes-filter-staged");
        assert!(rt.state.changes.filters.is_empty());
        assert_eq!(rt.state.changes.visible_entries().len(), 6);

        click(&mut rt, "changes-nav-toggle");
        assert!(rt.state.changes.navigator_collapsed);
        assert!(rt.find("changes-navigator").is_none());
        assert!(rt.find("changes-toolbar").is_some());
        click(&mut rt, "changes-nav-toggle");
        assert!(rt.find("changes-navigator").is_some());
    }

    #[test]
    fn r3_changes_non_repo_clean_error_loading_and_no_workspace_states_render() {
        let mut state = AppState::new(None, None);
        scenes::scene_changes(&mut state);
        let generation = state.changes.generation;
        let non_repo = r3_changes_snapshot(false);
        assert!(state.changes.apply_status(non_repo, generation));
        let mut rt = runtime(state, 1280.0, 800.0);
        assert!(rt.find("changes-non-repo").is_some());
        assert!(rt.find("changes-non-repo-title").is_some());
        assert!(rt.find("changes-init-repo").is_some());
        assert!(!rt.state.changes.init_busy);
        click(&mut rt, "changes-init-repo");
        assert!(!rt.state.changes.init_busy);
        assert!(rt.state.changes.init_error.is_none());

        let generation = rt.state.changes.generation;
        let clean = r3_changes_snapshot(true);
        rt.update(|s, _| {
            assert!(s.changes.apply_status(clean, generation));
        });
        rt.frame(0.0);
        assert!(rt.find("changes-clean").is_some());
        assert!(rt.find("changes-empty").is_some());
        assert!(rt.find("changes-branch-text").is_some());

        rt.update(|s, _| {
            s.changes.snapshot = None;
            s.changes.loading = false;
            s.changes.error = Some("git status failed".into());
        });
        rt.frame(0.0);
        assert!(rt.find("changes-error").is_some());
        assert!(rt.find("changes-error-note").is_some());
        assert!(rt.find("changes-retry").is_some());

        rt.update(|s, _| {
            s.changes.error = None;
            s.changes.snapshot = None;
            s.changes.loading = true;
        });
        rt.frame(0.0);
        assert!(rt.find("changes-loading").is_some());
        assert!(rt.find("changes-primary-loading").is_some());

        rt.update(|s, _| {
            s.files.current = None;
            s.changes.loading = false;
            s.changes.snapshot = None;
            s.changes.error = None;
        });
        rt.frame(0.0);
        assert!(rt.find("changes-no-workspace").is_some());
        assert!(rt.find("changes-open-workspace").is_some());
        assert!(rt.find("changes-navigator-no-workspace").is_some());
    }

    #[test]
    fn r3_changes_workspace_lifecycle_refresh_and_init_dispatch_real_effects() {
        let mut state = AppState::new(Some("http://127.0.0.1:1".into()), None);
        let workspace = r3_changes_workspace();
        state.files.current = Some(workspace.clone());
        let effects = update(&mut state, Action::WorkspaceLoaded(Some(workspace.clone())));
        assert!(matches!(
            effects.first(),
            Some(Effect::WorkspaceTree {
                relative_path: None
            })
        ));
        let generation = match effects.get(1) {
            Some(Effect::ChangesStatus {
                workspace_path,
                generation,
            }) => {
                assert_eq!(workspace_path, &workspace.root_path);
                *generation
            }
            other => panic!("missing changes status effect: {other:?}"),
        };
        assert!(state.changes.loading);

        let mut snapshot = r3_changes_snapshot(true);
        snapshot.staged = vec!["a.rs".into()];
        update(
            &mut state,
            Action::ChangesStatusLoaded {
                snapshot: snapshot.clone(),
                generation,
            },
        );
        assert_eq!(state.changes.snapshot, Some(snapshot.clone()));
        assert!(!state.changes.loading);

        let effects = update(&mut state, Action::ChangesRefresh);
        let new_generation = match effects.as_slice() {
            [Effect::ChangesStatus { generation, .. }] => *generation,
            other => panic!("missing refresh effect: {other:?}"),
        };
        assert_ne!(new_generation, generation);
        assert!(state.changes.refreshing);
        update(
            &mut state,
            Action::ChangesStatusLoaded {
                snapshot: r3_changes_snapshot(true),
                generation,
            },
        );
        assert_eq!(
            state.changes.snapshot.as_ref().unwrap().staged,
            ["a.rs"],
            "stale status must not replace the newer snapshot"
        );
        update(
            &mut state,
            Action::ChangesStatusFailed {
                message: "boom".into(),
                generation: new_generation,
            },
        );
        assert_eq!(state.changes.error.as_deref(), Some("boom"));
        assert!(!state.changes.refreshing);

        let generation = state.changes.generation;
        state.changes.error = None;
        assert!(
            state
                .changes
                .apply_status(r3_changes_snapshot(false), generation)
        );
        let effects = update(&mut state, Action::ChangesInitRepository);
        let init_generation = match effects.as_slice() {
            [
                Effect::ChangesInit {
                    workspace_path,
                    generation,
                },
            ] => {
                assert_eq!(workspace_path, &workspace.root_path);
                *generation
            }
            other => panic!("missing init effect: {other:?}"),
        };
        assert!(state.changes.init_busy);
        update(
            &mut state,
            Action::ChangesInitFailed {
                message: "init denied".into(),
                generation: init_generation,
            },
        );
        assert_eq!(state.changes.init_error.as_deref(), Some("init denied"));
        assert!(!state.changes.init_busy);
        assert!(!state.changes.snapshot.as_ref().unwrap().is_repo);

        let effects = update(&mut state, Action::ChangesInitRepository);
        let init_generation = match effects.as_slice() {
            [Effect::ChangesInit { generation, .. }] => *generation,
            other => panic!("missing retry init effect: {other:?}"),
        };
        let repo = r3_changes_snapshot(true);
        update(
            &mut state,
            Action::ChangesInitSucceeded {
                snapshot: repo.clone(),
                generation: init_generation,
            },
        );
        assert_eq!(state.changes.snapshot, Some(repo));
        assert!(!state.changes.init_busy);
        assert!(
            update(&mut state, Action::ChangesInitRepository).is_empty(),
            "init is only offered for a non-repository snapshot"
        );
    }

    fn r3b_preview_fixture() -> WorkspaceChangePreview {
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

    fn r3b_changes_state_with_preview() -> AppState {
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

    #[test]
    fn r3b_changes_renders_inline_side_by_side_diff_and_markdown_preview() {
        let mut rt = runtime(r3b_changes_state_with_preview(), 1280.0, 800.0);
        assert!(rt.state.changes.line_numbers);
        assert!(rt.state.changes.word_wrap);
        assert!(rt.find("changes-detail-header").is_some());
        assert!(rt.find("changes-detail-kind").is_some());
        assert!(rt.find("changes-diff-inline").is_some());
        assert!(rt.find("change-diff-line-0").is_some());
        assert!(rt.find("change-diff-old-0").is_some());
        assert!(rt.find("change-diff-new-0").is_some());
        assert!(rt.find("changes-preview-pending").is_none());

        click(&mut rt, "changes-layout-side-by-side");
        assert_eq!(rt.state.changes.diff_layout, DiffLayout::SideBySide);
        assert!(rt.find("changes-diff-side-header").is_some());
        assert!(rt.find("changes-diff-side-base").is_some());
        assert!(rt.find("changes-diff-side-working").is_some());
        assert!(rt.find("change-side-row-0").is_some());
        assert!(rt.find("change-side-left-0").is_some());
        assert!(rt.find("change-side-right-0").is_some());
        assert!(rt.find("changes-diff-inline").is_none());

        click(&mut rt, "changes-layout-inline");
        assert_eq!(rt.state.changes.diff_layout, DiffLayout::Inline);
        assert!(rt.find("changes-diff-inline").is_some());

        click(&mut rt, "changes-preview-toggle");
        assert!(rt.state.changes.preview_mode);
        assert!(rt.find("changes-preview-render").is_some());
        assert!(rt.find("files-preview-markdown").is_some());
        assert!(rt.find("changes-diff-inline").is_none());
        click(&mut rt, "changes-preview-toggle");
        assert!(!rt.state.changes.preview_mode);
        assert!(rt.find("changes-diff-inline").is_some());
    }

    #[test]
    fn r3b_changes_more_menu_copies_paths_and_toggles_display_options() {
        let mut rt = runtime(r3b_changes_state_with_preview(), 1280.0, 800.0);
        let board = rune::clipboard::memory();
        rt.use_clipboard(&board);
        rt.frame(0.0);
        click(&mut rt, "changes-more");
        assert!(rt.popup_menu().is_some());
        rt.resolve_popup(Some("copy-relative")).unwrap();
        rt.frame(0.0);
        assert_eq!(board.content().unwrap().text(), "README.md");
        for _ in 0..5 {
            rt.frame(1.0 / 60.0);
        }
        click(&mut rt, "changes-more");
        rt.resolve_popup(Some("copy-full")).unwrap();
        rt.frame(0.0);
        let full = board.content().unwrap().text().to_string();
        assert!(
            full.ends_with("README.md") && (full.contains('\\') || full.contains('/')),
            "full path should include the workspace root: {full}"
        );
    }

    #[test]
    fn r3b_changes_more_menu_toggles_line_numbers_and_word_wrap() {
        let mut rt = runtime(r3b_changes_state_with_preview(), 1280.0, 800.0);
        assert!(rt.find("change-diff-old-0").is_some());
        click(&mut rt, "changes-more");
        rt.resolve_popup(Some("line-numbers")).unwrap();
        rt.frame(0.0);
        assert!(!rt.state.changes.line_numbers);
        assert!(rt.find("change-diff-old-0").is_none());
        for _ in 0..5 {
            rt.frame(1.0 / 60.0);
        }
        assert!(rt.state.changes.word_wrap);
        click(&mut rt, "changes-more");
        rt.resolve_popup(Some("word-wrap")).unwrap();
        rt.frame(0.0);
        assert!(!rt.state.changes.word_wrap);

        rt.update(|s, _| {
            assert!(update(s, Action::ChangesLineNumbersToggle).is_empty());
            assert!(update(s, Action::ChangesWordWrapToggle).is_empty());
            assert!(update(s, Action::ChangesFontIncrease).is_empty());
        });
        rt.frame(0.0);
        assert!(rt.state.changes.line_numbers);
        assert!(rt.state.changes.word_wrap);
        assert_eq!(rt.state.changes.font_size, 13.0);
        for _ in 0..20 {
            update(&mut rt.state, Action::ChangesFontDecrease);
        }
        assert_eq!(rt.state.changes.font_size, 9.0);
        for _ in 0..20 {
            update(&mut rt.state, Action::ChangesFontIncrease);
        }
        assert_eq!(rt.state.changes.font_size, 24.0);
    }

    #[test]
    fn r3b_changes_preview_effects_guard_stale_responses_and_refresh_after_status() {
        let mut state = AppState::new(Some("http://127.0.0.1:1".into()), None);
        scenes::scene_changes(&mut state);
        let effects = update(&mut state, Action::ChangesNodeSelect("README.md".into()));
        let generation = match effects.as_slice() {
            [
                Effect::ChangesPreview {
                    workspace_path,
                    relative_path,
                    generation,
                },
            ] => {
                assert_eq!(workspace_path, "E:/workspaces/adlo-demo");
                assert_eq!(relative_path, "README.md");
                *generation
            }
            other => panic!("missing preview effect: {other:?}"),
        };
        assert!(state.changes.preview_loading);
        assert!(state.changes.preview.is_none());
        assert_eq!(state.changes.selected.as_deref(), Some("README.md"));

        update(
            &mut state,
            Action::ChangesPreviewLoaded {
                preview: r3b_preview_fixture(),
                generation,
            },
        );
        assert!(state.changes.preview.is_some());
        assert!(!state.changes.preview_loading);

        let effects = update(&mut state, Action::ChangesRefresh);
        let status_generation = match effects.as_slice() {
            [Effect::ChangesStatus { generation, .. }] => *generation,
            other => panic!("missing status effect: {other:?}"),
        };
        let mut snapshot = state.changes.snapshot.clone().unwrap();
        snapshot.untracked.push("fresh.txt".into());
        let effects = update(
            &mut state,
            Action::ChangesStatusLoaded {
                snapshot,
                generation: status_generation,
            },
        );
        let preview_generation = match effects.as_slice() {
            [
                Effect::ChangesPreview {
                    relative_path,
                    generation,
                    ..
                },
            ] => {
                assert_eq!(relative_path, "README.md");
                *generation
            }
            other => panic!("status refresh must refresh the selected preview: {other:?}"),
        };
        assert!(state.changes.preview_loading);
        assert!(state.changes.preview.is_some());
        update(
            &mut state,
            Action::ChangesPreviewFailed {
                message: "stale".into(),
                generation,
            },
        );
        assert!(state.changes.preview_error.is_none());
        update(
            &mut state,
            Action::ChangesPreviewFailed {
                message: "failed".into(),
                generation: preview_generation,
            },
        );
        assert_eq!(state.changes.preview_error.as_deref(), Some("failed"));
        assert!(state.changes.preview.is_none());
        assert!(!state.changes.preview_loading);
    }

    #[test]
    fn r3c_changes_workspace_menu_opens_commit_and_discard_all_dialogs() {
        let mut state = AppState::new(None, None);
        scenes::scene_changes(&mut state);
        let mut rt = runtime(state, 1280.0, 800.0);
        click(&mut rt, "changes-workspace-more");
        assert!(rt.popup_menu().is_some());
        rt.resolve_popup(Some("commit")).unwrap();
        rt.frame(0.0);
        assert!(rt.state.changes.commit_open);
        for key in [
            "changes-commit-dialog",
            "changes-commit-input",
            "changes-commit-stage-all",
            "changes-commit-submit",
            "changes-commit-cancel",
            "changes-commit-scrim",
        ] {
            assert!(rt.find(key).is_some(), "missing commit dialog key: {key}");
        }
        click(&mut rt, "changes-commit-cancel");
        assert!(!rt.state.changes.commit_open);
        assert!(rt.find("changes-commit-dialog").is_none());

        for _ in 0..5 {
            rt.frame(1.0 / 60.0);
        }
        click(&mut rt, "changes-workspace-more");
        assert!(rt.popup_menu().is_some());
        rt.resolve_popup(Some("discard-all")).unwrap();
        rt.frame(0.0);
        assert!(rt.state.changes.discard_all_confirm);
        for key in [
            "changes-discard-all-dialog",
            "changes-discard-all-message",
            "changes-discard-all-confirm",
            "changes-discard-all-cancel",
            "changes-discard-all-scrim",
        ] {
            assert!(rt.find(key).is_some(), "missing discard-all key: {key}");
        }
        click(&mut rt, "changes-discard-all-cancel");
        assert!(!rt.state.changes.discard_all_confirm);
        assert!(rt.find("changes-discard-all-dialog").is_none());
    }

    #[test]
    fn r3c_changes_file_discard_dialog_and_commit_validation_render() {
        let mut state = AppState::new(None, None);
        scenes::scene_changes(&mut state);
        let mut rt = runtime(state, 1280.0, 800.0);
        rt.update(|s, _| {
            assert!(update(s, Action::ChangesDiscardFileRequest("README.md".into())).is_empty());
        });
        rt.frame(0.0);
        assert_eq!(
            rt.state.changes.discard_file_confirm.as_deref(),
            Some("README.md")
        );
        for key in [
            "changes-discard-file-dialog",
            "changes-discard-file-path",
            "changes-discard-file-message",
            "changes-discard-file-confirm",
            "changes-discard-file-cancel",
            "changes-discard-file-scrim",
        ] {
            assert!(rt.find(key).is_some(), "missing discard-file key: {key}");
        }
        click(&mut rt, "changes-discard-file-cancel");
        assert!(rt.state.changes.discard_file_confirm.is_none());
        assert!(rt.find("changes-discard-file-dialog").is_none());

        rt.update(|s, _| {
            assert!(update(s, Action::ChangesCommitDialogOpen).is_empty());
        });
        rt.frame(0.0);
        assert!(rt.state.changes.commit_open);
        rt.update(|s, _| s.changes.commit_message.text = "   ".into());
        rt.frame(0.0);
        click(&mut rt, "changes-commit-submit");
        rt.frame(0.0);
        assert!(rt.state.changes.commit_open);
        assert!(
            rt.state
                .changes
                .commit_error
                .as_deref()
                .is_some_and(|error| error.contains("提交信息"))
        );
        assert!(rt.find("changes-commit-error").is_some());

        rt.update(|s, _| s.changes.commit_message.text = "fix: adlo changes".into());
        rt.frame(0.0);
        click(&mut rt, "changes-commit-stage-all");
        assert!(rt.state.changes.commit_stage_all);
        click(&mut rt, "changes-commit-submit");
        rt.frame(0.0);
        assert!(rt.state.changes.commit_open);
        assert!(rt.state.changes.commit_error.is_some());
        assert!(!rt.state.changes.git_busy);
    }

    #[test]
    fn r3c_changes_git_actions_emit_real_effects_guard_busy_and_refresh_preview() {
        let mut state = AppState::new(Some("http://127.0.0.1:1".into()), None);
        scenes::scene_changes(&mut state);
        let original = state.changes.snapshot.clone().unwrap();

        let effects = update(&mut state, Action::ChangesStageFile("README.md".into()));
        let (operation, generation) = match effects.as_slice() {
            [
                Effect::ChangesGit {
                    workspace_path,
                    action,
                    generation,
                },
            ] => {
                assert_eq!(workspace_path, "E:/workspaces/adlo-demo");
                assert!(matches!(
                    action,
                    GitAction::StageFile { relative_path } if relative_path == "README.md"
                ));
                (action.clone(), *generation)
            }
            other => panic!("missing stage effect: {other:?}"),
        };
        assert!(state.changes.git_busy);
        assert!(update(&mut state, Action::ChangesStageAll).is_empty());
        assert!(update(&mut state, Action::ChangesRefresh).is_empty());
        update(
            &mut state,
            Action::ChangesOperationFailed {
                message: "denied".into(),
                operation,
                generation,
            },
        );
        assert!(!state.changes.git_busy);
        assert_eq!(state.changes.action_error.as_deref(), Some("denied"));
        assert_eq!(state.changes.snapshot, Some(original.clone()));

        let effects = update(&mut state, Action::ChangesStageAll);
        let (operation, generation) = match effects.as_slice() {
            [
                Effect::ChangesGit {
                    action, generation, ..
                },
            ] => {
                assert!(matches!(action, GitAction::StageAll));
                (action.clone(), *generation)
            }
            other => panic!("missing stage-all effect: {other:?}"),
        };
        let mut staged = original.clone();
        staged.staged = vec!["README.md".into()];
        staged.unstaged.clear();
        staged.untracked.clear();
        staged.conflicts.clear();
        assert!(
            update(
                &mut state,
                Action::ChangesOperationSucceeded {
                    snapshot: staged.clone(),
                    operation,
                    generation,
                }
            )
            .is_empty()
        );
        assert!(!state.changes.git_busy);
        assert!(state.changes.action_error.is_none());
        assert_eq!(state.changes.snapshot, Some(staged.clone()));

        let effects = update(&mut state, Action::ChangesUnstageAll);
        let (operation, generation) = match effects.as_slice() {
            [
                Effect::ChangesGit {
                    action, generation, ..
                },
            ] => {
                assert!(matches!(action, GitAction::UnstageAll));
                (action.clone(), *generation)
            }
            other => panic!("missing unstage-all effect: {other:?}"),
        };
        update(
            &mut state,
            Action::ChangesOperationFailed {
                message: "unstage failed".into(),
                operation,
                generation,
            },
        );
        assert_eq!(
            state.changes.action_error.as_deref(),
            Some("unstage failed")
        );

        assert!(update(&mut state, Action::ChangesCommitDialogOpen).is_empty());
        state.changes.commit_message.text = "  fix: adlo changes  ".into();
        let effects = update(&mut state, Action::ChangesCommitSubmit);
        let (operation, generation) = match effects.as_slice() {
            [
                Effect::ChangesGit {
                    action, generation, ..
                },
            ] => {
                assert!(matches!(
                    action,
                    GitAction::Commit { message, stage_all }
                        if message == "fix: adlo changes" && !stage_all
                ));
                (action.clone(), *generation)
            }
            other => panic!("missing commit effect: {other:?}"),
        };
        let mut clean = staged.clone();
        clean.staged.clear();
        let follow = update(
            &mut state,
            Action::ChangesOperationSucceeded {
                snapshot: clean.clone(),
                operation,
                generation,
            },
        );
        assert!(follow.is_empty());
        assert!(!state.changes.commit_open);
        assert_eq!(state.changes.snapshot, Some(clean));

        let generation = state.changes.begin_status_request();
        assert!(state.changes.apply_status(original.clone(), generation));
        assert!(
            update(
                &mut state,
                Action::ChangesDiscardFileRequest("src/main.rs".into())
            )
            .is_empty()
        );
        let effects = update(&mut state, Action::ChangesDiscardFileConfirmed);
        let (operation, generation) = match effects.as_slice() {
            [
                Effect::ChangesGit {
                    action, generation, ..
                },
            ] => {
                assert!(matches!(
                    action,
                    GitAction::DiscardFile { relative_path } if relative_path == "src/main.rs"
                ));
                (action.clone(), *generation)
            }
            other => panic!("missing discard-file effect: {other:?}"),
        };
        update(
            &mut state,
            Action::ChangesOperationFailed {
                message: "discard failed".into(),
                operation,
                generation,
            },
        );
        assert_eq!(
            state.changes.discard_file_confirm.as_deref(),
            Some("src/main.rs")
        );
        assert!(update(&mut state, Action::ChangesDiscardFileCancelled).is_empty());

        let generation = state.changes.begin_status_request();
        assert!(state.changes.apply_status(original.clone(), generation));
        assert!(update(&mut state, Action::ChangesDiscardAllRequest).is_empty());
        assert!(state.changes.discard_all_confirm);
        let effects = update(&mut state, Action::ChangesDiscardAllConfirmed);
        let (operation, generation) = match effects.as_slice() {
            [
                Effect::ChangesGit {
                    action, generation, ..
                },
            ] => {
                assert!(matches!(action, GitAction::DiscardAll));
                (action.clone(), *generation)
            }
            other => panic!("missing discard-all effect: {other:?}"),
        };
        let mut empty = original;
        empty.staged.clear();
        empty.unstaged.clear();
        empty.untracked.clear();
        empty.conflicts.clear();
        assert!(
            update(
                &mut state,
                Action::ChangesOperationSucceeded {
                    snapshot: empty.clone(),
                    operation,
                    generation,
                }
            )
            .is_empty()
        );
        assert!(!state.changes.discard_all_confirm);
        assert!(!state.changes.git_busy);
        assert_eq!(state.changes.snapshot, Some(empty));
    }

    #[test]
    fn r4a_terminal_session_actions_poll_input_kill_and_recovery() {
        let mut state = AppState::new(Some("http://127.0.0.1:1".into()), None);
        state.shell.active_tool = ToolId::Terminal;
        let workspace = r3_changes_workspace();
        state.files.current = Some(workspace.clone());
        let effects = update(&mut state, Action::TerminalEnsureSession);
        assert!(matches!(
            effects.as_slice(),
            [Effect::TerminalCreate { cwd: Some(cwd), cols: 48, rows: 32, .. }]
                if cwd == &workspace.root_path
        ));
        assert!(state.terminal.creating);
        assert!(state.terminal.auto_started);
        assert!(update(&mut state, Action::TerminalEnsureSession).is_empty());

        let info = TerminalSessionInfo {
            session_id: "term-test".into(),
            shell: "cmd".into(),
            cwd: workspace.root_path.clone(),
            cols: 80,
            rows: 24,
            running: true,
            exit_code: None,
        };
        let effects = update(&mut state, Action::TerminalSessionCreated(info));
        assert!(matches!(
            effects.first(),
            Some(Effect::TerminalSnapshot { session_id }) if session_id == "term-test"
        ));
        assert!(
            effects
                .iter()
                .any(|effect| matches!(effect, Effect::PersistUiState(_)))
        );
        assert!(!state.terminal.creating);
        assert_eq!(state.terminal.session_id(), Some("term-test"));

        let snapshot = TerminalSnapshot {
            session_id: "term-test".into(),
            revision: 2,
            running: true,
            exit_code: None,
            cols: 80,
            rows: 24,
            lines: vec!["hello".into()],
            scrollback: Vec::new(),
            cursor_row: 0,
            cursor_col: 5,
            ..Default::default()
        };
        update(&mut state, Action::TerminalSnapshotLoaded(snapshot.clone()));
        assert_eq!(state.terminal.snapshots.get("term-test"), Some(&snapshot));
        assert!(state.terminal.running());

        state.terminal.input.text = "echo hello".into();
        let effects = update(&mut state, Action::TerminalInputSubmit);
        assert!(matches!(
            effects.as_slice(),
            [Effect::TerminalInput { session_id, data }]
                if session_id == "term-test" && data == "echo hello\r"
        ));
        assert!(state.terminal.sending);
        assert!(state.terminal.input.text.is_empty());
        assert!(update(&mut state, Action::TerminalInputSubmit).is_empty());
        update(
            &mut state,
            Action::TerminalInputFailed("network down".into()),
        );
        assert!(!state.terminal.sending);
        assert_eq!(state.terminal.input.text, "echo hello");
        assert_eq!(state.terminal.error.as_deref(), Some("network down"));
        let effects = update(&mut state, Action::TerminalInputSubmit);
        assert_eq!(effects.len(), 1);
        update(&mut state, Action::TerminalInputSent);
        assert!(!state.terminal.sending);
        assert!(state.terminal.error.is_none());

        let effects = update(&mut state, Action::TerminalKill);
        assert!(matches!(
            effects.as_slice(),
            [Effect::TerminalKill { session_id }] if session_id == "term-test"
        ));
        update(
            &mut state,
            Action::TerminalKillResult {
                session_id: "term-test".into(),
                ok: true,
            },
        );
        assert!(!state.terminal.running());
        assert!(!state.terminal.snapshots.get("term-test").unwrap().running);
        let effects = update(&mut state, Action::TerminalNewSession);
        assert!(matches!(
            effects.as_slice(),
            [Effect::TerminalCreate { .. }]
        ));
        assert_eq!(state.terminal.sessions.len(), 1);
        assert!(!state.terminal.sessions[0].running);
        assert!(state.terminal.creating);

        let mut offline = AppState::new(None, None);
        assert!(update(&mut offline, Action::TerminalEnsureSession).is_empty());
        assert!(offline.terminal.auto_started);
        assert!(offline.terminal.error.is_some());
        assert!(!offline.terminal.creating);
    }

    #[test]
    fn r4a_terminal_scene_renders_screen_input_and_controls() {
        let mut state = AppState::new(None, None);
        scenes::scene_terminal(&mut state);
        let mut rt = runtime(state, 1280.0, 800.0);
        rt.frame(0.0);
        let measured = crate::features::terminal::view::grid_for_rect(rect(&rt, "terminal-screen"));
        assert_eq!(rt.state.terminal.viewport, Some(measured));
        for key in [
            "tool-tab-terminal",
            "terminal-panel",
            "terminal-toolbar",
            "terminal-shell-pill",
            "terminal-new",
            "terminal-shell-toggle",
            "terminal-layout-toggle",
            "terminal-layout-equal",
            "terminal-layout-free",
            "terminal-auto-layout",
            "terminal-add-pane",
            "terminal-custom-layout",
            "terminal-more",
            "terminal-navigator",
            "terminal-navigator-title",
            "terminal-navigator-count",
            "terminal-group-0",
            "terminal-group-toggle-0",
            "terminal-group-toggle-1",
            "terminal-group-new-0",
            "terminal-group-new-1",
            "terminal-screen",
            "terminal-line-0",
            "terminal-tabs",
            "terminal-tab-0",
            "terminal-tab-1",
            "terminal-tab-close-0",
            "terminal-tab-center-0",
            "terminal-group-clear-0",
            "terminal-group-clear-1",
            "terminal-clear-all",
            "terminal-input",
            "terminal-send",
            "terminal-region-actions",
            "terminal-maximize",
            "terminal-kill",
        ] {
            assert!(rt.find(key).is_some(), "terminal key missing: {key}");
        }
        click(&mut rt, "terminal-navigator-toggle");
        assert!(rt.find("terminal-navigator").is_none());
        rt.frame(0.0);
        assert!(
            rt.state.terminal.viewport.expect("viewport").0 > measured.0,
            "collapsing the terminal navigator must widen the measured terminal"
        );
        click(&mut rt, "terminal-navigator-toggle");
        rt.frame(0.0);
        assert!(rt.find("terminal-navigator").is_some());
        assert_eq!(rt.state.terminal.viewport, Some(measured));
        assert!(rt.find("terminal-tab-0").is_some());
        click(&mut rt, "terminal-group-toggle-1");
        assert!(rt.state.terminal.collapsed_groups.contains("adlo-demo"));
        assert!(rt.find("terminal-tab-0").is_none());
        click(&mut rt, "terminal-group-toggle-1");
        assert!(rt.find("terminal-tab-0").is_some());
    }

    #[test]
    fn r4b_terminal_scrollback_scene_prepends_history_before_screen_lines() {
        let mut state = AppState::new(None, None);
        scenes::scene_terminal_scrollback(&mut state);
        let rt = runtime(state, 1280.0, 800.0);
        let elements = rt.elements();
        let line_text = |key: &str| {
            elements
                .iter()
                .find(|element| element.key.as_deref() == Some(key))
                .and_then(|element| element.text.clone())
        };
        assert_eq!(
            line_text("terminal-line-0").as_deref(),
            Some("history line 01")
        );
        assert_eq!(
            line_text("terminal-line-39").as_deref(),
            Some("history line 40")
        );
        assert_eq!(
            line_text("terminal-line-40").as_deref(),
            Some("Adlo Terminal")
        );
        assert_eq!(
            line_text("terminal-line-46").as_deref(),
            Some("PS E:\\workspaces\\adlo-demo> ")
        );
        assert!(rt.find("terminal-line-71").is_some());
        assert!(rt.find("terminal-line-72").is_none());
        assert_eq!(
            rt.state.terminal.snapshots["term-fixture"].scrollback.len(),
            40
        );
    }

    #[test]
    fn r4b_terminal_search_matching_handles_case_unicode_and_scrollback() {
        use crate::features::terminal::{find_line_matches, search_snapshot};

        assert_eq!(
            find_line_matches("AbABab", "ab"),
            vec![(0, 2), (2, 4), (4, 6)]
        );
        assert_eq!(find_line_matches("aaaa", "aa"), vec![(0, 2), (2, 4)]);
        assert!(find_line_matches("anything", "   ").is_empty());
        assert!(find_line_matches("anything", "").is_empty());
        assert_eq!(find_line_matches("Äpfel äpfel", "ÄP"), vec![(0, 2), (6, 8)]);
        let snapshot = TerminalSnapshot {
            session_id: "search".into(),
            revision: 1,
            running: true,
            exit_code: None,
            cols: 20,
            rows: 2,
            scrollback: vec!["first HELLO".into(), "between".into()],
            lines: vec!["hello hello".into(), "nothing".into()],
            cursor_row: 1,
            cursor_col: 0,
            ..Default::default()
        };
        let matches = search_snapshot(&snapshot, "hello");
        assert_eq!(
            matches
                .iter()
                .map(|matched| (matched.line, matched.start, matched.end))
                .collect::<Vec<_>>(),
            vec![(0, 6, 11), (2, 0, 5), (2, 6, 11)]
        );
    }

    #[test]
    fn r4b_terminal_search_scene_highlights_navigates_wraps_and_closes() {
        let mut state = AppState::new(None, None);
        scenes::scene_terminal_search(&mut state);
        let mut rt = runtime(state, 1280.0, 800.0);
        rt.frame(0.0);
        let count_text = |rt: &rune::Runtime<AppState>| {
            rt.elements()
                .into_iter()
                .find(|element| element.key.as_deref() == Some("terminal-search-count"))
                .and_then(|element| element.text)
        };
        assert!(rt.find("terminal-search").is_some());
        assert!(rt.find("terminal-search-input").is_some());
        assert_eq!(count_text(&rt).as_deref(), Some("5/6"));
        assert_eq!(
            focused_key(&rt).as_deref(),
            Some("terminal-search-input"),
            "opening the search bar focuses its input"
        );
        assert_eq!(rt.state.terminal.search_matches().len(), 6);
        let _ = rect(&rt, "terminal-search");

        press(&mut rt, rune::Key::Enter);
        assert_eq!(rt.state.terminal.search_current, 5);
        assert_eq!(count_text(&rt).as_deref(), Some("6/6"));
        press(&mut rt, rune::Key::Enter);
        assert_eq!(rt.state.terminal.search_current, 0);
        assert_eq!(count_text(&rt).as_deref(), Some("1/6"));
        rt.key(rune::KeyEvent {
            key: rune::Key::Enter,
            mods: rune::Mods {
                shift: true,
                ..Default::default()
            },
        });
        rt.frame(0.0);
        assert_eq!(rt.state.terminal.search_current, 5);
        assert_eq!(count_text(&rt).as_deref(), Some("6/6"));

        rt.update(|state, _| {
            state.terminal.search_input.text = "no such text".into();
            update(state, Action::TerminalSearchQueryChanged);
        });
        rt.frame(0.0);
        assert_eq!(count_text(&rt).as_deref(), Some("0/0"));
        press(&mut rt, rune::Key::Enter);
        assert_eq!(rt.state.terminal.search_current, 0);
        assert!(rt.state.terminal.search_open);

        rt.update(|state, _| {
            state.terminal.search_input.text = "search target".into();
            update(state, Action::TerminalSearchQueryChanged);
        });
        rt.frame(0.0);
        assert_eq!(count_text(&rt).as_deref(), Some("1/6"));
        rt.key(rune::KeyEvent {
            key: rune::Key::Escape,
            mods: rune::Mods::default(),
        });
        rt.frame(0.0);
        assert!(!rt.state.terminal.search_open);
        assert!(rt.find("terminal-search").is_none());
        assert_eq!(focused_key(&rt).as_deref(), Some("terminal-input"));
    }

    #[test]
    fn r4b_terminal_search_shortcut_targets_active_host_and_closes_on_navigation() {
        let mut state = AppState::new(None, None);
        scenes::scene_terminal_scrollback(&mut state);
        if let Some(snapshot) = state.terminal.snapshots.get_mut("term-fixture") {
            snapshot.lines[0] = "Hello hello".into();
        }
        let mut rt = runtime(state, 1280.0, 800.0);
        focus(&mut rt, "terminal-input");
        rt.key(rune::KeyEvent {
            key: rune::Key::Text("f".into()),
            mods: rune::Mods {
                cmd: true,
                alt: true,
                ..Default::default()
            },
        });
        rt.frame(0.0);
        assert!(rt.state.terminal.search_open_for("terminal"));
        assert_eq!(focused_key(&rt).as_deref(), Some("terminal-search-input"));
        // Cmd/Ctrl+Alt+F toggles the same bar closed again.
        rt.key(rune::KeyEvent {
            key: rune::Key::Command('f'),
            mods: rune::Mods {
                cmd: true,
                alt: true,
                ..Default::default()
            },
        });
        rt.frame(0.0);
        assert!(!rt.state.terminal.search_open);

        let mut state = AppState::new(None, None);
        scenes::scene_center_terminal(&mut state);
        let mut rt = runtime(state, 1280.0, 800.0);
        rt.update(|state, _| {
            update(
                state,
                Action::TerminalToggleSearch {
                    prefix: Some("center-terminal".into()),
                },
            );
        });
        rt.frame(0.0);
        assert!(rt.find("center-terminal-search").is_some());
        assert!(rt.find("terminal-search").is_none());
        assert_eq!(
            focused_key(&rt).as_deref(),
            Some("center-terminal-search-input")
        );
        click(&mut rt, "tool-tab-files");
        assert!(!rt.state.terminal.search_open);
    }

    #[test]
    fn r4b_terminal_more_menu_scene_toggles_font_and_closes_on_actions() {
        let mut state = AppState::new(None, None);
        scenes::scene_terminal_more_menu(&mut state);
        let mut rt = runtime(state, 1280.0, 800.0);
        rt.frame(0.0);
        for key in [
            "terminal-more",
            "terminal-more-menu",
            "terminal-more-menu-scrim",
            "terminal-more-pane-borders",
            "terminal-more-active-highlight",
            "terminal-more-font-increase",
            "terminal-more-font-decrease",
            "terminal-more-font-reset",
            "terminal-more-kill",
        ] {
            assert!(rt.find(key).is_some(), "more menu key missing: {key}");
        }
        let initial_line_height = rect(&rt, "terminal-line-0")[3];
        let initial_grid =
            crate::features::terminal::view::grid_for_rect(rect(&rt, "terminal-screen"));
        assert_eq!(rt.state.terminal.viewport, Some(initial_grid));

        click(&mut rt, "terminal-more-font-reset");
        assert_eq!(rt.state.terminal.display.font_size, 13);
        assert!(rt.find("terminal-more-menu").is_some());

        click(&mut rt, "terminal-more-pane-borders");
        assert!(!rt.state.terminal.display.show_pane_borders);
        assert!(rt.find("terminal-more-menu").is_some());

        click(&mut rt, "terminal-more-active-highlight");
        assert!(rt.state.terminal.display.show_active_highlight);
        assert!(rt.find("terminal-more-menu").is_some());
        rt.frame(0.016);
        assert!(rt.find("terminal-active-frame").is_some());

        click(&mut rt, "terminal-more-font-increase");
        rt.frame(0.0);
        rt.frame(0.016);
        assert_eq!(rt.state.terminal.display.font_size, 14);
        assert!(rt.find("terminal-more-menu").is_some());
        let expected_grid = crate::features::terminal::view::grid_for_rect_with_font(
            rect(&rt, "terminal-screen"),
            14,
        );
        assert_eq!(rt.state.terminal.viewport, Some(expected_grid));
        let raised_line_height = rect(&rt, "terminal-line-0")[3];
        assert!(
            raised_line_height > initial_line_height,
            "font increase must grow terminal rows: before={initial_line_height}, after={raised_line_height}, font={}",
            rt.state.terminal.display.font_size
        );

        click(&mut rt, "terminal-more-font-reset");
        rt.frame(0.0);
        assert_eq!(rt.state.terminal.display.font_size, 13);
        assert_eq!(rt.state.terminal.viewport, Some(initial_grid));

        click(&mut rt, "terminal-more-menu-scrim");
        assert!(!rt.state.terminal.more_menu_open);
        assert!(rt.find("terminal-more-menu").is_none());

        click(&mut rt, "terminal-more");
        assert!(rt.find("terminal-more-menu").is_some());
        click(&mut rt, "terminal-more-kill");
        assert!(!rt.state.terminal.more_menu_open);
        assert!(rt.state.terminal.error.is_some());
    }

    #[test]
    fn r4b_terminal_more_menu_belongs_to_one_host_and_center_menu_closes() {
        let mut state = AppState::new(None, None);
        scenes::scene_center_terminal(&mut state);
        state.shell.active_tool = ToolId::Files;
        update(
            &mut state,
            Action::TerminalToggleMoreMenu {
                prefix: "terminal".into(),
            },
        );
        assert!(state.terminal.more_menu_open_for("terminal"));
        update(
            &mut state,
            Action::TerminalToggleMoreMenu {
                prefix: "center-terminal".into(),
            },
        );
        assert!(state.terminal.more_menu_open_for("center-terminal"));
        assert!(!state.terminal.more_menu_open_for("terminal"));

        let mut rt = runtime(state, 1280.0, 800.0);
        assert!(rt.find("center-terminal-more-menu").is_some());
        assert!(rt.find("center-terminal-more-menu-scrim").is_some());
        assert!(rt.find("terminal-more-menu").is_none());
        for key in [
            "center-terminal-more-pane-borders",
            "center-terminal-more-active-highlight",
            "center-terminal-more-font-increase",
            "center-terminal-more-font-decrease",
            "center-terminal-more-font-reset",
            "center-terminal-more-kill",
        ] {
            assert!(rt.find(key).is_some(), "center more key missing: {key}");
        }
        click(&mut rt, "center-terminal-more-menu-scrim");
        assert!(!rt.state.terminal.more_menu_open);
        assert!(rt.find("center-terminal-more-menu").is_none());
    }

    #[test]
    fn r4b_terminal_viewport_resize_dedupes_tracks_pending_and_follows_session_changes() {
        let mut state = AppState::new(Some("http://127.0.0.1:1".into()), None);
        scenes::scene_terminal(&mut state);
        assert!(state.terminal.viewport.is_none());

        let effects = update(
            &mut state,
            Action::TerminalViewportResized { cols: 60, rows: 40 },
        );
        assert!(matches!(
            effects.as_slice(),
            [Effect::TerminalResize { session_id, cols: 60, rows: 40 }]
                if session_id == "term-fixture"
        ));
        assert_eq!(state.terminal.viewport, Some((60, 40)));
        assert!(
            state
                .terminal
                .resize_pending
                .as_ref()
                .is_some_and(|pending| pending.session_id == "term-fixture"
                    && pending.cols == 60
                    && pending.rows == 40)
        );
        assert!(
            update(
                &mut state,
                Action::TerminalViewportResized { cols: 60, rows: 40 }
            )
            .is_empty()
        );

        let effects = update(
            &mut state,
            Action::TerminalResizeResult {
                session_id: "term-fixture".into(),
                cols: 60,
                rows: 40,
                ok: true,
            },
        );
        assert!(effects.is_empty());
        assert!(state.terminal.resize_pending.is_none());
        let active = state.terminal.active_session().expect("active session");
        assert_eq!((active.cols, active.rows), (60, 40));
        let snapshot = state.terminal.active_snapshot().expect("active snapshot");
        assert_eq!((snapshot.cols, snapshot.rows), (60, 40));
        assert!(state.terminal.next_poll_at.is_none());

        let effects = update(
            &mut state,
            Action::TerminalViewportResized { cols: 70, rows: 44 },
        );
        assert!(matches!(
            effects.as_slice(),
            [Effect::TerminalResize { session_id, cols: 70, rows: 44 }]
                if session_id == "term-fixture"
        ));
        update(
            &mut state,
            Action::TerminalResizeFailed {
                session_id: "term-fixture".into(),
                message: "resize denied".into(),
            },
        );
        assert!(state.terminal.resize_pending.is_none());
        assert_eq!(state.terminal.error.as_deref(), Some("resize denied"));
        let active = state.terminal.active_session().expect("active session");
        assert_eq!((active.cols, active.rows), (60, 40));

        state.terminal.error = None;
        let effects = update(
            &mut state,
            Action::TerminalSelectSession("term-fixture-2".into()),
        );
        assert!(matches!(
            effects.first(),
            Some(Effect::TerminalResize { session_id, cols: 70, rows: 44 })
                if session_id == "term-fixture-2"
        ));
        assert!(
            effects
                .iter()
                .any(|effect| matches!(effect, Effect::PersistUiState(_))),
            "selecting a terminal tab saves the active root for restart restoration"
        );
        assert!(
            state
                .terminal
                .resize_pending
                .as_ref()
                .is_some_and(|pending| pending.session_id == "term-fixture-2")
        );

        let effects = update(
            &mut state,
            Action::TerminalViewportResized { cols: 1, rows: 1 },
        );
        assert_eq!(state.terminal.viewport, Some((20, 4)));
        assert!(matches!(
            effects.as_slice(),
            [Effect::TerminalResize { session_id, cols: 20, rows: 4 }]
                if session_id == "term-fixture-2"
        ));
        let effects = update(
            &mut state,
            Action::TerminalCloseSession("term-fixture-2".into()),
        );
        assert!(
            effects
                .iter()
                .any(|effect| matches!(effect, Effect::TerminalKill { session_id } if session_id == "term-fixture-2")),
            "closing the session must still kill its real PTY"
        );
        assert!(
            effects
                .iter()
                .any(|effect| matches!(effect, Effect::TerminalResize { session_id, cols: 20, rows: 4 } if session_id == "term-fixture")),
            "the remaining active session must inherit the measured viewport"
        );
        assert_eq!(
            state
                .terminal
                .resize_pending
                .as_ref()
                .map(|pending| pending.session_id.as_str()),
            Some("term-fixture")
        );
    }

    #[test]
    fn r4b_terminal_more_menu_persists_display_toggles_and_reflows_font() {
        let mut state = AppState::new(Some("http://127.0.0.1:1".into()), None);
        scenes::scene_terminal(&mut state);
        assert!(
            update(
                &mut state,
                Action::TerminalToggleMoreMenu {
                    prefix: "terminal".into()
                }
            )
            .is_empty()
        );
        assert!(state.terminal.more_menu_open_for("terminal"));
        update(
            &mut state,
            Action::TerminalToggleMoreMenu {
                prefix: "center-terminal".into(),
            },
        );
        assert!(state.terminal.more_menu_open_for("center-terminal"));
        assert!(!state.terminal.more_menu_open_for("terminal"));
        update(
            &mut state,
            Action::TerminalToggleMoreMenu {
                prefix: "center-terminal".into(),
            },
        );
        assert!(!state.terminal.more_menu_open);

        let effects = update(&mut state, Action::TerminalTogglePaneBorders);
        assert!(!state.terminal.display.show_pane_borders);
        assert!(matches!(effects.as_slice(), [Effect::PersistUiState(_)]));
        let Effect::PersistUiState(ui) = &effects[0] else {
            unreachable!()
        };
        let terminal_prefs = &ui.shell.as_ref().expect("shell snapshot")["terminal"];
        assert_eq!(terminal_prefs["fontSize"], 13);
        assert_eq!(terminal_prefs["showPaneBorders"], false);
        assert_eq!(terminal_prefs["showActiveHighlight"], false);

        let effects = update(&mut state, Action::TerminalToggleActiveHighlight);
        assert!(state.terminal.display.show_active_highlight);
        let Effect::PersistUiState(ui) = &effects[0] else {
            panic!("toggle must persist UI state");
        };
        let terminal_prefs = &ui.shell.as_ref().expect("shell snapshot")["terminal"];
        assert_eq!(terminal_prefs["showPaneBorders"], false);
        assert_eq!(terminal_prefs["showActiveHighlight"], true);

        let measured = [0.0, 0.0, 600.0, 500.0];
        let base_grid = crate::features::terminal::view::grid_for_rect_with_font(measured, 13);
        assert_ne!(
            base_grid,
            (48, 32),
            "fixture rect must differ from PTY size"
        );
        let effects = update(
            &mut state,
            Action::TerminalLayoutMeasured { rect: measured },
        );
        assert_eq!(state.terminal.viewport, Some(base_grid));
        let Effect::TerminalResize {
            session_id,
            cols,
            rows,
        } = &effects[0]
        else {
            panic!("measured layout must resize the active PTY");
        };
        assert_eq!(session_id, "term-fixture");
        assert_eq!((*cols, *rows), base_grid);
        assert!(
            state
                .terminal
                .resize_pending
                .as_ref()
                .is_some_and(|pending| pending.session_id == "term-fixture"
                    && (pending.cols, pending.rows) == base_grid)
        );

        let effects = update(&mut state, Action::TerminalFontIncrease);
        assert_eq!(state.terminal.display.font_size, 14);
        assert!(matches!(effects.first(), Some(Effect::PersistUiState(_))));
        let raised_grid = crate::features::terminal::view::grid_for_rect_with_font(measured, 14);
        assert_eq!(state.terminal.viewport, Some(raised_grid));
        let Effect::TerminalResize {
            session_id,
            cols,
            rows,
        } = &effects[1]
        else {
            panic!("font increase must resize the PTY with new cell metrics");
        };
        assert_eq!(session_id, "term-fixture");
        assert_eq!((*cols, *rows), raised_grid);
        assert!(
            state
                .terminal
                .resize_pending
                .as_ref()
                .is_some_and(|pending| pending.session_id == "term-fixture"
                    && (pending.cols, pending.rows) == raised_grid)
        );

        let effects = update(
            &mut state,
            Action::TerminalResizeResult {
                session_id: "term-fixture".into(),
                cols: base_grid.0,
                rows: base_grid.1,
                ok: true,
            },
        );
        assert!(effects.is_empty());
        assert!(
            state
                .terminal
                .resize_pending
                .as_ref()
                .is_some_and(|pending| (pending.cols, pending.rows) == raised_grid),
            "an older in-flight resize must not clear the newer pending request"
        );
        let active = state.terminal.active_session().expect("active session");
        assert_eq!((active.cols, active.rows), (48, 32));

        let effects = update(
            &mut state,
            Action::TerminalResizeResult {
                session_id: "term-fixture".into(),
                cols: raised_grid.0,
                rows: raised_grid.1,
                ok: true,
            },
        );
        assert!(effects.is_empty());
        assert!(state.terminal.resize_pending.is_none());
        let active = state.terminal.active_session().expect("active session");
        assert_eq!((active.cols, active.rows), raised_grid);
        let snapshot = state.terminal.active_snapshot().expect("active snapshot");
        assert_eq!((snapshot.cols, snapshot.rows), raised_grid);
        assert!(state.terminal.next_poll_at.is_none());

        state.terminal.display.font_size = 24;
        assert!(update(&mut state, Action::TerminalFontIncrease).is_empty());
        assert_eq!(state.terminal.display.font_size, 24);
        let effects = update(&mut state, Action::TerminalFontReset);
        assert_eq!(state.terminal.display.font_size, 13);
        assert_eq!(state.terminal.viewport, Some(base_grid));
        let Effect::TerminalResize { cols, rows, .. } = &effects[1] else {
            panic!("font reset must resize back to the base grid");
        };
        assert_eq!((*cols, *rows), base_grid);

        state.terminal.display.font_size = 10;
        assert!(update(&mut state, Action::TerminalFontDecrease).is_empty());
        assert_eq!(state.terminal.display.font_size, 10);
        state.terminal.resize_pending = None;
        assert!(update(&mut state, Action::TerminalFontReset).len() == 2);
        assert!(update(&mut state, Action::TerminalFontReset).is_empty());

        state
            .terminal
            .restore_preferences(crate::features::terminal::TerminalPreferences {
                display: crate::features::terminal::TerminalDisplayPreferences {
                    font_size: 99,
                    show_pane_borders: false,
                    show_active_highlight: true,
                },
                ..Default::default()
            });
        assert_eq!(state.terminal.display.font_size, 24);
        assert!(!state.terminal.display.show_pane_borders);
        assert!(state.terminal.display.show_active_highlight);
    }

    #[test]
    fn r4b_terminal_more_menu_restart_replaces_active_pty_and_keeps_title() {
        let mut state = AppState::new(Some("http://127.0.0.1:1".into()), None);
        scenes::scene_terminal(&mut state);
        state
            .terminal
            .session_titles
            .insert("term-fixture".into(), "Build shell".into());
        update(
            &mut state,
            Action::TerminalToggleMoreMenu {
                prefix: "terminal".into(),
            },
        );
        let effects = update(&mut state, Action::TerminalRestartSession);
        assert!(!state.terminal.more_menu_open);
        assert_eq!(effects.len(), 2);
        let Effect::TerminalKill { session_id } = &effects[0] else {
            panic!("restart must stop the old PTY first");
        };
        assert_eq!(session_id, "term-fixture");
        let Effect::TerminalCreate {
            shell,
            cwd,
            cols,
            rows,
        } = &effects[1]
        else {
            panic!("restart must create a replacement PTY");
        };
        assert_eq!(shell.as_deref(), Some("powershell"));
        assert_eq!(cwd.as_deref(), Some("E:/workspaces/adlo-demo"));
        assert_eq!((*cols, *rows), (48, 32));
        assert!(state.terminal.creating);
        assert!(state.terminal.loading);
        assert!(
            state
                .terminal
                .restarting
                .as_ref()
                .is_some_and(|pending| pending.old_session_id == "term-fixture"
                    && pending.title.as_deref() == Some("Build shell"))
        );
        assert!(!state.terminal.snapshots.contains_key("term-fixture"));
        assert!(
            !state
                .terminal
                .sessions
                .iter()
                .find(|session| session.session_id == "term-fixture")
                .expect("old session placeholder")
                .running
        );

        let replacement = TerminalSessionInfo {
            session_id: "term-restarted".into(),
            shell: "powershell".into(),
            cwd: "E:/workspaces/adlo-demo".into(),
            cols: 48,
            rows: 32,
            running: true,
            exit_code: None,
        };
        let effects = update(&mut state, Action::TerminalSessionCreated(replacement));
        assert!(matches!(
            effects.first(),
            Some(Effect::TerminalSnapshot { session_id }) if session_id == "term-restarted"
        ));
        assert!(state.terminal.restarting.is_none());
        assert!(!state.terminal.discard_next_create);
        assert!(!state.terminal.creating);
        assert!(state.terminal.loading);
        assert_eq!(state.terminal.sessions.len(), 2);
        assert!(
            !state
                .terminal
                .sessions
                .iter()
                .any(|session| session.session_id == "term-fixture")
        );
        assert_eq!(
            state.terminal.active_session_id.as_deref(),
            Some("term-restarted")
        );
        assert_eq!(
            state.terminal.session_label("term-restarted").as_deref(),
            Some("Build shell")
        );
        assert!(!state.terminal.session_titles.contains_key("term-fixture"));
    }

    #[test]
    fn r4b_terminal_more_menu_close_all_discards_an_inflight_restart() {
        let mut state = AppState::new(Some("http://127.0.0.1:1".into()), None);
        scenes::scene_terminal(&mut state);
        update(&mut state, Action::TerminalRestartSession);
        assert!(state.terminal.restarting.is_some());
        let effects = update(&mut state, Action::TerminalCloseAll);
        assert!(
            effects
                .iter()
                .any(|effect| matches!(effect, Effect::TerminalKill { session_id } if session_id == "term-fixture-2")),
            "close all must still kill the other running PTY"
        );
        assert!(state.terminal.sessions.is_empty());
        assert!(state.terminal.restarting.is_none());
        assert!(state.terminal.discard_next_create);

        let replacement = TerminalSessionInfo {
            session_id: "term-orphan".into(),
            shell: "powershell".into(),
            cwd: "E:/workspaces/adlo-demo".into(),
            cols: 48,
            rows: 32,
            running: true,
            exit_code: None,
        };
        let effects = update(&mut state, Action::TerminalSessionCreated(replacement));
        assert!(matches!(
            effects.as_slice(),
            [Effect::TerminalKill { session_id }] if session_id == "term-orphan"
        ));
        assert!(state.terminal.sessions.is_empty());
        assert!(!state.terminal.creating);
        assert!(!state.terminal.loading);
        assert!(!state.terminal.discard_next_create);
        assert!(state.terminal.restarting.is_none());
    }

    #[test]
    fn r4b_center_open_terminal_converts_launcher_and_shares_session_views() {
        let mut state = AppState::new(Some("http://127.0.0.1:1".into()), None);
        scenes::scene_shell(&mut state);
        let effects = update(&mut state, Action::CenterOpenTerminal);
        assert!(
            effects
                .iter()
                .any(|effect| matches!(effect, Effect::PersistUiState(_)))
        );
        let tab = state
            .shell
            .active_center_tab()
            .expect("active center tab")
            .clone();
        assert_eq!(tab.kind, CenterTabKind::Terminal);
        assert!(tab.ref_id.is_none());
        assert!(state.terminal.center_chooser_open);

        let effects = update(&mut state, Action::TerminalCenterCreate);
        assert!(matches!(
            effects.as_slice(),
            [Effect::TerminalCreate { .. }]
        ));
        assert!(!state.terminal.center_chooser_open);
        let info = TerminalSessionInfo {
            session_id: "term-center".into(),
            shell: "cmd".into(),
            cwd: "E:/workspaces/adlo-demo".into(),
            cols: 48,
            rows: 32,
            running: true,
            exit_code: None,
        };
        let effects = update(&mut state, Action::TerminalSessionCreated(info));
        assert!(matches!(
            effects.first(),
            Some(Effect::TerminalSnapshot { session_id }) if session_id == "term-center"
        ));
        assert!(
            effects
                .iter()
                .any(|effect| matches!(effect, Effect::PersistUiState(_)))
        );
        assert_eq!(
            state
                .shell
                .active_center_tab()
                .and_then(|tab| tab.ref_id.as_deref()),
            Some("term-center")
        );
        assert!(state.terminal.center_sessions.contains("term-center"));
        assert!(state.terminal.active_session().is_none());
        let snapshot = TerminalSnapshot {
            session_id: "term-center".into(),
            revision: 2,
            running: true,
            exit_code: None,
            cols: 48,
            rows: 32,
            lines: vec!["shared terminal".into()],
            scrollback: Vec::new(),
            cursor_row: 0,
            cursor_col: 16,
            ..Default::default()
        };
        update(&mut state, Action::TerminalSnapshotLoaded(snapshot));
        state.shell.active_tool = ToolId::Terminal;
        let mut rt = runtime(state, 1280.0, 800.0);
        for key in [
            "center-terminal-panel",
            "center-terminal-toolbar",
            "center-terminal-layout-toggle",
            "center-terminal-layout-equal",
            "center-terminal-layout-free",
            "center-terminal-auto-layout",
            "center-terminal-add-pane",
            "center-terminal-custom-layout",
            "center-terminal-more",
            "center-terminal-screen",
            "center-terminal-input",
            "center-terminal-send",
            "center-terminal-region-actions",
            "center-terminal-maximize",
            "center-terminal-kill",
            "terminal-panel",
            "terminal-navigator",
            "terminal-empty",
        ] {
            assert!(rt.find(key).is_some(), "shared terminal key missing: {key}");
        }
        assert!(rt.find("terminal-screen").is_none());
        assert!(rt.find("terminal-input").is_none());
        assert!(rt.find("center-terminal-navigator").is_none());
        assert!(rt.find("terminal-navigator").is_some());
        rt.frame(0.0);
        let center_grid =
            crate::features::terminal::view::grid_for_rect(rect(&rt, "center-terminal-screen"));
        assert_eq!(rt.state.terminal.viewport, Some(center_grid));
    }

    #[test]
    fn r4b_terminal_tabs_create_switch_preserve_and_close_sessions() {
        let mut state = AppState::new(Some("http://127.0.0.1:1".into()), None);
        scenes::scene_shell(&mut state);
        let effects = update(&mut state, Action::TerminalEnsureSession);
        assert!(matches!(
            effects.as_slice(),
            [Effect::TerminalCreate { .. }]
        ));
        let first = TerminalSessionInfo {
            session_id: "term-one".into(),
            shell: "powershell".into(),
            cwd: "E:/workspaces/adlo-demo".into(),
            cols: 48,
            rows: 32,
            running: true,
            exit_code: None,
        };
        update(&mut state, Action::TerminalSessionCreated(first));
        update(
            &mut state,
            Action::TerminalSnapshotLoaded(TerminalSnapshot {
                session_id: "term-one".into(),
                revision: 1,
                running: true,
                exit_code: None,
                cols: 48,
                rows: 32,
                lines: vec!["first session".into()],
                scrollback: Vec::new(),
                cursor_row: 0,
                cursor_col: 13,
                ..Default::default()
            }),
        );

        let effects = update(&mut state, Action::TerminalNewSession);
        assert!(matches!(
            effects.as_slice(),
            [Effect::TerminalCreate { .. }]
        ));
        assert_eq!(state.terminal.sessions.len(), 1);
        assert_eq!(
            state.terminal.active_session_id.as_deref(),
            Some("term-one")
        );
        let second = TerminalSessionInfo {
            session_id: "term-two".into(),
            shell: "cmd".into(),
            cwd: "E:/workspaces/adlo-demo".into(),
            cols: 48,
            rows: 32,
            running: true,
            exit_code: None,
        };
        let effects = update(&mut state, Action::TerminalSessionCreated(second));
        assert!(matches!(
            effects.first(),
            Some(Effect::TerminalSnapshot { session_id }) if session_id == "term-two"
        ));
        assert!(
            effects
                .iter()
                .any(|effect| matches!(effect, Effect::PersistUiState(_)))
        );
        assert_eq!(state.terminal.sessions.len(), 2);
        assert_eq!(
            state.terminal.active_session_id.as_deref(),
            Some("term-two")
        );
        update(
            &mut state,
            Action::TerminalSnapshotLoaded(TerminalSnapshot {
                session_id: "term-two".into(),
                revision: 1,
                running: true,
                exit_code: None,
                cols: 48,
                rows: 32,
                lines: vec!["second session".into()],
                scrollback: Vec::new(),
                cursor_row: 0,
                cursor_col: 14,
                ..Default::default()
            }),
        );
        let effects = update(&mut state, Action::TerminalPoll);
        assert_eq!(effects.len(), 2);
        for id in ["term-one", "term-two"] {
            assert!(
                effects
                    .iter()
                    .any(|effect| matches!(effect, Effect::TerminalSnapshot { session_id } if session_id == id)),
                "poll must cover session {id}"
            );
        }

        state.terminal.input.text = "draft for two".into();
        let effects = update(&mut state, Action::TerminalSelectSession("term-one".into()));
        assert!(matches!(effects.as_slice(), [Effect::PersistUiState(_)]));
        assert_eq!(
            state.terminal.active_session_id.as_deref(),
            Some("term-one")
        );
        assert!(state.terminal.input.text.is_empty());
        assert_eq!(
            state
                .terminal
                .active_snapshot()
                .and_then(|snapshot| snapshot.lines.first().map(String::as_str)),
            Some("first session")
        );
        assert!(state.terminal.snapshots.contains_key("term-two"));

        let effects = update(&mut state, Action::TerminalCloseSession("term-two".into()));
        assert!(matches!(
            effects.first(),
            Some(Effect::TerminalKill { session_id }) if session_id == "term-two"
        ));
        assert!(
            effects
                .iter()
                .any(|effect| matches!(effect, Effect::PersistUiState(_)))
        );
        assert_eq!(state.terminal.sessions.len(), 1);
        assert!(!state.terminal.snapshots.contains_key("term-two"));
        assert_eq!(
            state.terminal.active_session_id.as_deref(),
            Some("term-one")
        );
        assert_eq!(update(&mut state, Action::TerminalPoll).len(), 1);

        let effects = update(&mut state, Action::TerminalCloseSession("term-one".into()));
        assert!(matches!(
            effects.first(),
            Some(Effect::TerminalKill { session_id }) if session_id == "term-one"
        ));
        assert!(
            effects
                .iter()
                .any(|effect| matches!(effect, Effect::PersistUiState(_)))
        );
        assert!(state.terminal.sessions.is_empty());
        assert!(state.terminal.snapshots.is_empty());
        assert!(state.terminal.active_session_id.is_none());
        assert!(!state.terminal.any_running());
    }

    #[test]
    fn r4b_terminal_selector_drives_real_create_shell_workspace_and_collapse() {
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

        update(&mut state, Action::TerminalToggleNavigator);
        assert!(state.terminal.navigator_collapsed);
        update(&mut state, Action::TerminalToggleNavigator);
        assert!(!state.terminal.navigator_collapsed);

        let (profile, _) = *crate::features::terminal::shell_profiles()
            .last()
            .expect("at least one shell profile");
        update(&mut state, Action::TerminalToggleSelectorMenu);
        assert!(state.terminal.selector_menu_open);
        update(
            &mut state,
            Action::TerminalSelectPreferredShell(profile.to_string()),
        );
        assert_eq!(state.terminal.preferred_shell.as_deref(), Some(profile));
        assert!(!state.terminal.selector_menu_open);

        update(&mut state, Action::TerminalToggleSelectorMenu);
        update(
            &mut state,
            Action::TerminalSelectPreferredWorkspace(second.id.clone()),
        );
        assert_eq!(
            state.terminal.preferred_workspace.as_deref(),
            Some(second.id.as_str())
        );
        assert!(!state.terminal.selector_menu_open);
        let effects = update(&mut state, Action::TerminalNewSession);
        assert!(matches!(
            effects.as_slice(),
            [Effect::TerminalCreate {
                shell: Some(shell),
                cwd: Some(cwd),
                ..
            }] if shell == profile && cwd == &second.root_path
        ));
    }

    #[test]
    fn r4b_terminal_selector_menu_renders_profiles_workspaces_and_clicks() {
        let mut state = AppState::new(Some("http://127.0.0.1:1".into()), None);
        scenes::scene_terminal(&mut state);
        let current = state.files.current.clone().expect("current workspace");
        let mut second = current.clone();
        second.id = "workspace-second".into();
        second.name = "second".into();
        second.root_path = "E:/workspaces/second".into();
        state.files.workspaces = vec![current, second.clone()];
        let mut rt = runtime(state, 1280.0, 800.0);
        click(&mut rt, "terminal-shell-toggle");
        assert!(rt.find("terminal-shell-menu").is_some());
        let (profile, _) = *crate::features::terminal::shell_profiles()
            .last()
            .expect("at least one shell profile");
        assert!(
            rt.find(&format!("terminal-shell-option-{profile}"))
                .is_some()
        );
        assert!(rt.find("terminal-workspace-option-0").is_some());
        assert!(rt.find("terminal-workspace-option-1").is_some());
        click(&mut rt, "terminal-workspace-option-1");
        assert_eq!(
            rt.state.terminal.preferred_workspace.as_deref(),
            Some(second.id.as_str())
        );
        assert!(rt.find("terminal-shell-menu").is_none());
        click(&mut rt, "terminal-shell-toggle");
        click(&mut rt, &format!("terminal-shell-option-{profile}"));
        assert_eq!(rt.state.terminal.preferred_shell.as_deref(), Some(profile));
        assert!(rt.find("terminal-shell-menu").is_none());
    }

    #[test]
    fn r4b_terminal_profiles_load_dynamic_choices_and_fallback_on_failure() {
        let mut state = AppState::new(Some("http://127.0.0.1:1".into()), None);
        scenes::scene_terminal(&mut state);
        state.terminal.preferred_shell = Some("powershell".into());
        let effects = update(&mut state, Action::TerminalProfilesRequest);
        assert!(matches!(effects.as_slice(), [Effect::TerminalProfiles]));
        assert!(state.terminal.profiles_loading);
        assert!(update(&mut state, Action::TerminalProfilesRequest).is_empty());

        let effects = update(
            &mut state,
            Action::TerminalProfilesLoaded(vec!["pwsh".into(), "cmd".into(), "bogus".into()]),
        );
        assert!(
            effects
                .iter()
                .any(|effect| matches!(effect, Effect::PersistUiState(_)))
        );
        assert!(state.terminal.profiles_loaded);
        assert!(!state.terminal.profiles_loading);
        assert_eq!(
            state.terminal.available_profiles,
            vec!["pwsh".to_string(), "cmd".to_string()]
        );
        assert!(state.terminal.preferred_shell.is_none());
        assert!(state.terminal.profile_available("pwsh"));
        assert!(!state.terminal.profile_available("powershell"));
        assert!(
            update(
                &mut state,
                Action::TerminalSelectPreferredShell("powershell".into())
            )
            .is_empty()
        );
        let effects = update(
            &mut state,
            Action::TerminalSelectPreferredShell("pwsh".into()),
        );
        assert!(matches!(effects.as_slice(), [Effect::PersistUiState(_)]));
        assert_eq!(state.terminal.preferred_shell.as_deref(), Some("pwsh"));

        let mut failed = AppState::new(Some("http://127.0.0.1:1".into()), None);
        scenes::scene_terminal(&mut failed);
        let effects = update(&mut failed, Action::TerminalProfilesRequest);
        assert!(matches!(effects.as_slice(), [Effect::TerminalProfiles]));
        update(
            &mut failed,
            Action::TerminalProfilesFailed("network down".into()),
        );
        assert!(!failed.terminal.profiles_loaded);
        assert!(!failed.terminal.profiles_loading);
        assert_eq!(
            failed.terminal.profiles_error.as_deref(),
            Some("network down")
        );
        let fallback: Vec<String> = crate::features::terminal::shell_profiles()
            .iter()
            .map(|(profile, _)| (*profile).to_string())
            .collect();
        assert_eq!(failed.terminal.profile_ids(), fallback);
    }

    #[test]
    fn r4b_terminal_profile_menu_renders_detected_options_only() {
        let mut state = AppState::new(Some("http://127.0.0.1:1".into()), None);
        scenes::scene_terminal(&mut state);
        state.terminal.profiles_loaded = true;
        state.terminal.available_profiles = vec!["pwsh".into(), "cmd".into()];
        state.terminal.preferred_shell = None;
        let mut rt = runtime(state, 1280.0, 800.0);
        click(&mut rt, "terminal-shell-toggle");
        assert!(rt.find("terminal-shell-option-pwsh").is_some());
        assert!(rt.find("terminal-shell-option-cmd").is_some());
        assert!(rt.find("terminal-shell-option-powershell").is_none());
        assert!(rt.find("terminal-shell-option-bash").is_none());
        click(&mut rt, "terminal-shell-option-pwsh");
        assert_eq!(rt.state.terminal.preferred_shell.as_deref(), Some("pwsh"));
        assert!(rt.find("terminal-shell-menu").is_none());
    }

    fn wsl_distro(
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

    #[test]
    fn r4b_terminal_wsl_profiles_require_manual_injection_and_probe_before_create() {
        let mut state = AppState::new(Some("http://127.0.0.1:1".into()), None);
        scenes::scene_terminal(&mut state);
        update(
            &mut state,
            Action::TerminalProfilesLoaded(vec![
                "powershell".into(),
                "wsl:Ubuntu-26.04".into(),
                "bogus".into(),
            ]),
        );
        assert!(state.terminal.profiles_loaded);
        assert_eq!(
            state.terminal.profile_choices(),
            vec![("powershell".to_string(), "PowerShell".to_string())]
        );
        assert!(!state.terminal.profile_available("wsl:Ubuntu-26.04"));

        let effects = update(
            &mut state,
            Action::TerminalWslToggleInjected {
                name: "Ubuntu-26.04".into(),
                version: Some(2),
            },
        );
        assert!(matches!(effects.as_slice(), [Effect::PersistUiState(_)]));
        assert_eq!(
            state.terminal.wsl_entry("Ubuntu-26.04"),
            Some(&InjectedWslProfile {
                name: "Ubuntu-26.04".into(),
                version: Some(2),
                status: WslProfileStatus::Active,
                in_menus: true,
            })
        );
        assert_eq!(
            state.terminal.profile_choices(),
            vec![
                ("powershell".to_string(), "PowerShell".to_string()),
                ("wsl:Ubuntu-26.04".to_string(), "Ubuntu-26.04".to_string()),
            ]
        );

        let effects = update(
            &mut state,
            Action::TerminalSelectPreferredShell("wsl:Ubuntu-26.04".into()),
        );
        let request_id = match effects.as_slice() {
            [Effect::TerminalWslProbe { request_id, name }] if name == "Ubuntu-26.04" => {
                *request_id
            }
            other => panic!("expected WSL probe, got {other:?}"),
        };
        assert!(state.terminal.preferred_shell.is_none());
        let pending = state.terminal.wsl_probe.as_ref().expect("pending probe");
        assert_eq!(pending.context, WslProbeContext::Select);
        assert_eq!(
            pending.intent,
            WslProbeIntent::SelectPreferred {
                shell: "wsl:Ubuntu-26.04".into()
            }
        );
        let detected = WslDetectionResult {
            supported: true,
            distros: vec![wsl_distro("Ubuntu-26.04", 2, true, 1)],
        };
        let effects = update(
            &mut state,
            Action::TerminalWslProbeLoaded {
                request_id,
                name: "Ubuntu-26.04".into(),
                result: detected.clone(),
            },
        );
        assert!(matches!(effects.as_slice(), [Effect::PersistUiState(_)]));
        assert_eq!(
            state.terminal.preferred_shell.as_deref(),
            Some("wsl:Ubuntu-26.04")
        );
        assert!(state.terminal.wsl_probe.is_none());
        assert!(state.toasts.is_empty());

        let effects = update(&mut state, Action::TerminalNewSession);
        let request_id = match effects.as_slice() {
            [Effect::TerminalWslProbe { request_id, name }] if name == "Ubuntu-26.04" => {
                *request_id
            }
            other => panic!("expected WSL probe before create, got {other:?}"),
        };
        assert!(!state.terminal.creating);
        assert!(matches!(
            state
                .terminal
                .wsl_probe
                .as_ref()
                .map(|pending| &pending.intent),
            Some(WslProbeIntent::Create { .. })
        ));
        let effects = update(
            &mut state,
            Action::TerminalWslProbeLoaded {
                request_id,
                name: "Ubuntu-26.04".into(),
                result: detected,
            },
        );
        assert!(matches!(
            effects.as_slice(),
            [Effect::TerminalCreate { shell: Some(shell), .. }]
                if shell == "wsl:Ubuntu-26.04"
        ));
        assert!(state.terminal.creating);

        let mut restored = AppState::new(Some("http://127.0.0.1:1".into()), None);
        scenes::scene_terminal(&mut restored);
        restored.terminal.restore_preferences(TerminalPreferences {
            preferred_shell: Some("wsl:Ubuntu-26.04".into()),
            injected_wsl_profiles: vec![InjectedWslProfile {
                name: "Ubuntu-26.04".into(),
                version: Some(2),
                status: WslProfileStatus::Active,
                in_menus: true,
            }],
            ..Default::default()
        });
        assert_eq!(
            restored.terminal.preferred_shell.as_deref(),
            Some("wsl:Ubuntu-26.04")
        );
        let effects = update(&mut restored, Action::TerminalNewSession);
        assert!(matches!(
            effects.as_slice(),
            [Effect::TerminalWslProbe { name, .. }] if name == "Ubuntu-26.04"
        ));
        assert!(!restored.terminal.creating);

        let effects = update(
            &mut state,
            Action::TerminalProfilesLoaded(vec!["powershell".into()]),
        );
        assert!(effects.is_empty());
        assert_eq!(
            state.terminal.preferred_shell.as_deref(),
            Some("wsl:Ubuntu-26.04")
        );
        assert!(state.terminal.profile_available("wsl:Ubuntu-26.04"));

        update(
            &mut state,
            Action::TerminalWslToggleInjected {
                name: "Ubuntu-26.04".into(),
                version: Some(2),
            },
        );
        assert!(state.terminal.preferred_shell.is_none());
        assert!(!state.terminal.profile_available("wsl:Ubuntu-26.04"));
        assert_eq!(
            crate::features::terminal::shell_display_name("wsl:Ubuntu-26.04"),
            "Ubuntu-26.04"
        );
    }

    #[test]
    fn r4b_terminal_wsl_guard_blocks_stale_select_open_and_restart_without_fallback() {
        let mut state = AppState::new(Some("http://127.0.0.1:1".into()), None);
        scenes::scene_terminal(&mut state);
        update(
            &mut state,
            Action::TerminalProfilesLoaded(vec!["powershell".into()]),
        );
        update(
            &mut state,
            Action::TerminalWslToggleInjected {
                name: "Ubuntu-26.04".into(),
                version: Some(2),
            },
        );
        update(
            &mut state,
            Action::TerminalWslToggleInjected {
                name: "Legacy".into(),
                version: Some(1),
            },
        );
        let effects = update(&mut state, Action::TerminalWslDetectRequested);
        let generation = match effects.as_slice() {
            [Effect::TerminalWslDetect { generation }] => *generation,
            other => panic!("expected detection effect, got {other:?}"),
        };
        assert!(state.terminal.wsl_detecting);
        let effects = update(
            &mut state,
            Action::TerminalWslDetected {
                generation,
                result: WslDetectionResult {
                    supported: true,
                    distros: vec![wsl_distro("Ubuntu 24.04", 2, true, 1)],
                },
            },
        );
        assert!(matches!(effects.as_slice(), [Effect::PersistUiState(_)]));
        assert!(!state.terminal.wsl_entry_is_active("Ubuntu-26.04"));
        assert!(!state.terminal.wsl_entry_is_active("Legacy"));
        let rows = state.terminal.wsl_settings_rows();
        let legacy = rows
            .iter()
            .find(|row| row.name == "Legacy")
            .expect("stale row remains visible");
        assert_eq!(legacy.stale_status, Some(WslProfileStatus::Deleted));
        assert!(!legacy.injected);
        assert!(state.terminal.profile_available("wsl:Legacy"));

        let effects = update(
            &mut state,
            Action::TerminalSelectPreferredShell("wsl:Legacy".into()),
        );
        assert!(matches!(effects.as_slice(), [Effect::PersistUiState(_)]));
        assert!(state.terminal.preferred_shell.is_none());
        assert!(!state.terminal.wsl_entry_is_active("Legacy"));
        let legacy = state.terminal.wsl_entry("Legacy").expect("stale entry");
        assert!(!legacy.in_menus);
        let language = state.language;
        let reason = crate::i18n::t(language, "terminal.wsl.reasonDeleted");
        let expected_select = crate::i18n::format_t(
            language,
            "terminal.wsl.selectGoneTitle",
            &[("name", "Legacy"), ("reason", reason)],
        );
        let toast = state.toasts.last().expect("guard toast");
        assert_eq!(toast.kind, crate::app::state::ToastKind::Warning);
        assert!(toast.text.starts_with(&expected_select));

        state.terminal.preferred_shell = Some("wsl:Legacy".into());
        let effects = update(&mut state, Action::TerminalNewSession);
        assert!(matches!(effects.as_slice(), [Effect::PersistUiState(_)]));
        assert!(!state.terminal.creating);
        assert!(state.terminal.wsl_probe.is_none());
        let expected_open = crate::i18n::format_t(
            language,
            "terminal.wsl.openGoneTitle",
            &[("name", "Legacy"), ("reason", reason)],
        );
        assert!(
            state
                .toasts
                .last()
                .expect("guard toast")
                .text
                .starts_with(&expected_open)
        );

        let active_id = state.terminal.sessions[0].session_id.clone();
        state.terminal.sessions[0].shell = "wsl:Legacy".into();
        state.terminal.sessions[0].running = true;
        let effects = update(&mut state, Action::TerminalRestartSession);
        assert!(matches!(effects.as_slice(), [Effect::PersistUiState(_)]));
        assert!(state.terminal.restarting.is_none());
        assert_eq!(state.terminal.sessions[0].session_id, active_id);
        assert!(matches!(
            state.terminal.sessions[0].shell.as_str(),
            "wsl:Legacy"
        ));
        assert!(
            state
                .toasts
                .last()
                .expect("guard toast")
                .text
                .starts_with(&expected_open)
        );

        update(
            &mut state,
            Action::TerminalWslRemoveInjected("Legacy".into()),
        );
        assert!(state.terminal.wsl_entry("Legacy").is_none());
        assert!(!state.terminal.profile_available("wsl:Legacy"));
        update(&mut state, Action::TerminalWslReset);
        assert!(state.terminal.wsl_injected_profiles.is_empty());
        assert!(state.terminal.wsl_detection_result.is_none());
        assert!(state.terminal.preferred_shell.is_none());
    }

    #[test]
    fn r4b_terminal_wsl_probe_failure_and_midflight_missing_never_fall_back() {
        let mut state = AppState::new(Some("http://127.0.0.1:1".into()), None);
        scenes::scene_terminal(&mut state);
        update(
            &mut state,
            Action::TerminalProfilesLoaded(vec!["powershell".into()]),
        );
        update(
            &mut state,
            Action::TerminalWslToggleInjected {
                name: "Ubuntu-26.04".into(),
                version: Some(2),
            },
        );
        let effects = update(
            &mut state,
            Action::TerminalSelectPreferredShell("wsl:Ubuntu-26.04".into()),
        );
        let request_id = match effects.as_slice() {
            [Effect::TerminalWslProbe { request_id, .. }] => *request_id,
            other => panic!("expected probe, got {other:?}"),
        };
        let effects = update(
            &mut state,
            Action::TerminalWslProbeLoaded {
                request_id,
                name: "Ubuntu-26.04".into(),
                result: WslDetectionResult {
                    supported: true,
                    distros: vec![wsl_distro("Ubuntu 24.04", 2, true, 1)],
                },
            },
        );
        assert!(matches!(effects.as_slice(), [Effect::PersistUiState(_)]));
        assert!(state.terminal.preferred_shell.is_none());
        assert!(!state.terminal.wsl_entry_is_active("Ubuntu-26.04"));
        assert!(!state.terminal.profile_available("wsl:Ubuntu-26.04"));
        let toast = state.toasts.last().expect("missing distro toast");
        assert_eq!(toast.kind, crate::app::state::ToastKind::Warning);
        assert!(toast.text.contains("Ubuntu-26.04"));

        update(
            &mut state,
            Action::TerminalWslToggleInjected {
                name: "Ubuntu-26.04".into(),
                version: Some(2),
            },
        );
        assert!(state.terminal.wsl_entry_is_active("Ubuntu-26.04"));
        let effects = update(
            &mut state,
            Action::TerminalSelectPreferredShell("wsl:Ubuntu-26.04".into()),
        );
        let request_id = match effects.as_slice() {
            [Effect::TerminalWslProbe { request_id, .. }] => *request_id,
            other => panic!("expected probe, got {other:?}"),
        };
        let effects = update(
            &mut state,
            Action::TerminalWslProbeFailed {
                request_id,
                message: "bridge offline".into(),
            },
        );
        assert!(effects.is_empty());
        assert!(state.terminal.preferred_shell.is_none());
        assert!(state.terminal.wsl_entry_is_active("Ubuntu-26.04"));
        assert!(state.terminal.profile_available("wsl:Ubuntu-26.04"));
        assert!(state.terminal.wsl_probe.is_none());
        let toast = state.toasts.last().expect("probe failure toast");
        assert_eq!(toast.kind, crate::app::state::ToastKind::Error);
        assert_eq!(
            toast.text,
            crate::i18n::t(state.language, "terminal.wsl.probeFailed")
        );

        state.terminal.preferred_shell = Some("wsl:Ubuntu-26.04".into());
        let effects = update(&mut state, Action::TerminalNewSession);
        let request_id = match effects.as_slice() {
            [Effect::TerminalWslProbe { request_id, .. }] => *request_id,
            other => panic!("expected probe, got {other:?}"),
        };
        assert!(matches!(
            state
                .terminal
                .wsl_probe
                .as_ref()
                .map(|pending| &pending.intent),
            Some(WslProbeIntent::Create { .. })
        ));
        let effects = update(
            &mut state,
            Action::TerminalWslProbeFailed {
                request_id,
                message: "bridge offline".into(),
            },
        );
        assert!(effects.is_empty());
        assert!(!state.terminal.creating);
        assert_eq!(
            state.terminal.preferred_shell.as_deref(),
            Some("wsl:Ubuntu-26.04")
        );
        assert!(state.terminal.wsl_entry_is_active("Ubuntu-26.04"));
    }

    #[test]
    fn r4b_terminal_wsl_detection_guards_generations_offline_and_failure() {
        let mut offline = AppState::new(None, None);
        scenes::scene_settings_terminal_wsl(&mut offline);
        let effects = update(&mut offline, Action::TerminalWslDetectRequested);
        assert!(effects.is_empty());
        assert!(offline.terminal.wsl_detection_failed);
        assert!(offline.terminal.wsl_detection_error.is_some());
        assert!(!offline.terminal.wsl_detecting);
        assert_eq!(
            offline.toasts.last().map(|toast| toast.kind),
            Some(crate::app::state::ToastKind::Error)
        );

        let mut state = AppState::new(Some("http://127.0.0.1:1".into()), None);
        scenes::scene_settings_terminal_wsl(&mut state);
        let effects = update(&mut state, Action::TerminalWslDetectRequested);
        let generation = match effects.as_slice() {
            [Effect::TerminalWslDetect { generation }] => *generation,
            other => panic!("expected detection effect, got {other:?}"),
        };
        assert!(update(&mut state, Action::TerminalWslDetectRequested).is_empty());
        assert!(state.terminal.wsl_detecting);
        let stale = update(
            &mut state,
            Action::TerminalWslDetected {
                generation: generation.wrapping_add(1),
                result: WslDetectionResult {
                    supported: true,
                    distros: Vec::new(),
                },
            },
        );
        assert!(stale.is_empty());
        assert!(state.terminal.wsl_detecting);
        let effects = update(
            &mut state,
            Action::TerminalWslDetected {
                generation,
                result: WslDetectionResult {
                    supported: false,
                    distros: Vec::new(),
                },
            },
        );
        assert!(matches!(effects.as_slice(), [Effect::PersistUiState(_)]));
        assert!(!state.terminal.wsl_detecting);
        assert_eq!(
            state.toasts.last().map(|toast| toast.kind),
            Some(crate::app::state::ToastKind::Warning)
        );
        assert_eq!(
            state.toasts.last().map(|toast| toast.text.as_str()),
            Some(crate::i18n::t(
                state.language,
                "terminal.wsl.detectUnsupportedToast"
            ))
        );
        assert_eq!(
            state.terminal.wsl_detection_result.as_ref(),
            Some(&WslDetectionResult {
                supported: false,
                distros: Vec::new()
            })
        );

        let effects = update(&mut state, Action::TerminalWslDetectRequested);
        let generation = match effects.as_slice() {
            [Effect::TerminalWslDetect { generation }] => *generation,
            other => panic!("expected detection effect, got {other:?}"),
        };
        let effects = update(
            &mut state,
            Action::TerminalWslDetectFailed {
                generation,
                message: "bridge offline".into(),
            },
        );
        assert!(effects.is_empty());
        assert!(!state.terminal.wsl_detecting);
        assert!(state.terminal.wsl_detection_failed);
        assert_eq!(
            state.terminal.wsl_detection_error.as_deref(),
            Some("bridge offline")
        );
        assert_eq!(
            state.toasts.last().map(|toast| toast.kind),
            Some(crate::app::state::ToastKind::Error)
        );
    }

    #[test]
    fn r4b_terminal_wsl_settings_scene_renders_rows_and_dispatches_controls() {
        let mut state = AppState::new(Some("http://127.0.0.1:1".into()), None);
        scenes::scene_settings_terminal_wsl(&mut state);
        let mut rt = runtime(state, 1280.0, 800.0);
        for key in [
            "settings-terminal-wsl",
            "terminal-wsl-detect",
            "terminal-wsl-reset",
            "terminal-wsl-table",
            "terminal-wsl-row-Ubuntu 24.04",
            "terminal-wsl-row-Ubuntu-22.04",
            "terminal-wsl-row-Legacy",
            "terminal-wsl-row-Debian",
            "terminal-wsl-toggle-Ubuntu 24.04",
            "terminal-wsl-remove-Debian",
        ] {
            assert!(rt.find(key).is_some(), "missing WSL settings key {key}");
        }
        let tree = rt.accessibility_tree();
        assert_eq!(
            a11y_node(&tree, "terminal-wsl-toggle-Ubuntu 24.04").toggled(),
            Some(Toggled::True)
        );
        assert_eq!(
            a11y_node(&tree, "terminal-wsl-toggle-Ubuntu-22.04").toggled(),
            Some(Toggled::False)
        );
        // The 280px settings content is horizontally scrollable in the 220px host,
        // matching the legacy page; scroll right so the trailing switch is reachable.
        rt.wheel_xy(1120.0, 200.0, -200.0, 0.0);
        rt.frame(0.016);

        click(&mut rt, "terminal-wsl-toggle-Ubuntu 24.04");
        assert!(!rt.state.terminal.wsl_entry_is_active("Ubuntu 24.04"));
        assert!(!rt.state.terminal.profile_available("wsl:Ubuntu 24.04"));
        click(&mut rt, "terminal-wsl-remove-Debian");
        assert!(rt.state.terminal.wsl_entry("Debian").is_none());
        rt.wheel_xy(1120.0, 200.0, 200.0, 0.0);
        rt.frame(0.016);
        click(&mut rt, "terminal-wsl-detect");
        assert!(rt.state.terminal.wsl_detecting);
        click(&mut rt, "terminal-wsl-reset");
        assert!(rt.state.terminal.wsl_injected_profiles.is_empty());
        assert!(rt.state.terminal.wsl_detection_result.is_none());

        let mut empty = AppState::new(Some("http://127.0.0.1:1".into()), None);
        scenes::scene_settings_terminal_wsl_empty(&mut empty);
        let rt = runtime(empty, 1280.0, 800.0);
        for key in [
            "settings-terminal-wsl",
            "terminal-wsl-not-detected",
            "terminal-wsl-detect",
            "terminal-wsl-reset",
        ] {
            assert!(rt.find(key).is_some(), "missing empty WSL key {key}");
        }
        assert!(rt.find("terminal-wsl-table").is_none());
        assert!(rt.find("terminal-wsl-row-Debian").is_none());
    }

    #[test]
    fn r4b_terminal_rename_commits_trims_cancels_and_cleans_closed_session() {
        let mut state = AppState::new(None, None);
        scenes::scene_terminal(&mut state);
        assert_eq!(
            state.terminal.session_label("term-fixture").as_deref(),
            Some("PowerShell")
        );
        update(
            &mut state,
            Action::TerminalBeginRename("term-fixture".into()),
        );
        assert_eq!(
            state.terminal.renaming_session_id.as_deref(),
            Some("term-fixture")
        );
        assert_eq!(state.terminal.rename_input.text, "PowerShell");
        state.terminal.rename_input.text = "  Build Shell  ".into();
        update(&mut state, Action::TerminalRenameSubmit);
        assert_eq!(
            state.terminal.session_label("term-fixture").as_deref(),
            Some("Build Shell")
        );
        assert!(state.terminal.renaming_session_id.is_none());

        update(
            &mut state,
            Action::TerminalBeginRename("term-fixture-2".into()),
        );
        state.terminal.rename_input.text = "   ".into();
        update(&mut state, Action::TerminalRenameSubmit);
        assert_eq!(
            state.terminal.session_label("term-fixture-2").as_deref(),
            Some("PowerShell 2")
        );

        update(
            &mut state,
            Action::TerminalBeginRename("term-fixture".into()),
        );
        assert_eq!(state.terminal.rename_input.text, "Build Shell");
        state.terminal.rename_input.text = "Other".into();
        update(&mut state, Action::TerminalRenameCancel);
        assert_eq!(
            state.terminal.session_label("term-fixture").as_deref(),
            Some("Build Shell")
        );
        assert!(state.terminal.renaming_session_id.is_none());

        update(
            &mut state,
            Action::TerminalCloseSession("term-fixture".into()),
        );
        assert!(!state.terminal.session_titles.contains_key("term-fixture"));
        assert_eq!(
            state.terminal.active_session_id.as_deref(),
            Some("term-fixture-2")
        );
    }

    #[test]
    fn r4b_terminal_rename_scene_renders_inline_input_without_close_button() {
        let mut state = AppState::new(None, None);
        scenes::scene_terminal_rename(&mut state);
        let rt = runtime(state, 1280.0, 800.0);
        assert!(rt.find("terminal-tab-0").is_some());
        assert!(rt.find("terminal-rename-input").is_some());
        assert!(rt.find("terminal-tab-1").is_some());
        assert!(rt.find("terminal-tab-center-0").is_none());
        assert!(rt.find("terminal-tab-close-0").is_none());
    }

    fn right_click(rt: &mut rune::Runtime<AppState>, key: &str) {
        let (x, y) = rt.find(key).unwrap_or_else(|| panic!("missing key {key}"));
        rt.secondary_down(x, y);
        rt.secondary_up(x, y);
        rt.frame(0.0);
    }

    #[test]
    fn r4b_terminal_tab_menu_moves_to_center_and_rename_stays_panel_only() {
        let mut state = AppState::new(Some("http://127.0.0.1:1".into()), None);
        scenes::scene_terminal(&mut state);
        let mut rt = runtime(state, 1280.0, 800.0);
        let expected = {
            let (x, y) = rt.find("terminal-tab-0").expect("tab");
            [x, y]
        };
        right_click(&mut rt, "terminal-tab-0");
        let menu = rt.state.terminal.tab_menu.clone().expect("tab menu");
        assert_eq!(menu.session_id, "term-fixture");
        assert_eq!((menu.x, menu.y), (expected[0], expected[1]));
        for key in [
            "terminal-tab-menu",
            "terminal-tab-menu-scrim",
            "terminal-tab-menu-rename",
            "terminal-tab-menu-center",
            "terminal-tab-menu-delete",
        ] {
            assert!(rt.find(key).is_some(), "tab menu key missing: {key}");
        }
        // "Show in middle area" moves ownership to the center strip and clamps
        // the panel active tab to the remaining panel session.
        click(&mut rt, "terminal-tab-menu-center");
        assert!(rt.find("terminal-tab-menu").is_none());
        assert_eq!(rt.state.terminal.sessions.len(), 2);
        assert!(rt.state.terminal.center_sessions.contains("term-fixture"));
        assert_eq!(
            rt.state
                .shell
                .active_center_tab()
                .and_then(|tab| tab.ref_id.as_deref()),
            Some("term-fixture")
        );
        assert_eq!(
            rt.state.terminal.active_session_id.as_deref(),
            Some("term-fixture-2")
        );
        assert!(rt.find("terminal-tab-0").is_some());
        assert_eq!(rt.find("terminal-tab-1"), None);

        right_click(&mut rt, "terminal-tab-0");
        click(&mut rt, "terminal-tab-menu-rename");
        assert!(rt.state.terminal.tab_menu.is_none());
        assert_eq!(
            rt.state.terminal.renaming_session_id.as_deref(),
            Some("term-fixture-2")
        );
        assert_eq!(focused_key(&rt).as_deref(), Some("terminal-rename-input"));
    }

    #[test]
    fn r4b_terminal_tab_menu_targets_inactive_tab_and_delete_uses_close_flow() {
        let mut state = AppState::new(Some("http://127.0.0.1:1".into()), None);
        scenes::scene_terminal(&mut state);
        let mut rt = runtime(state, 1280.0, 800.0);
        right_click(&mut rt, "terminal-tab-1");
        assert_eq!(
            rt.state
                .terminal
                .tab_menu
                .as_ref()
                .map(|menu| menu.session_id.as_str()),
            Some("term-fixture-2")
        );
        assert_eq!(
            rt.state.terminal.active_session_id.as_deref(),
            Some("term-fixture")
        );
        click(&mut rt, "terminal-tab-menu-delete");
        assert!(rt.state.terminal.tab_menu.is_none());
        assert_eq!(rt.state.terminal.sessions.len(), 1);
        assert_eq!(
            rt.state.terminal.sessions[0].session_id.as_str(),
            "term-fixture"
        );
        assert!(rt.find("terminal-tab-menu").is_none());
        assert!(rt.find("terminal-tab-1").is_none());
    }

    #[test]
    fn r4b_terminal_tab_menu_closes_from_scrim_and_other_terminal_menus() {
        let mut state = AppState::new(None, None);
        scenes::scene_terminal(&mut state);
        update(
            &mut state,
            Action::TerminalOpenTabMenu {
                session_id: "term-fixture-2".into(),
                x: 920.0,
                y: 210.0,
            },
        );
        update(
            &mut state,
            Action::TerminalOpenTabMenu {
                session_id: "missing".into(),
                x: 0.0,
                y: 0.0,
            },
        );
        assert_eq!(
            state
                .terminal
                .tab_menu
                .as_ref()
                .map(|menu| menu.session_id.as_str()),
            Some("term-fixture-2")
        );
        update(
            &mut state,
            Action::TerminalToggleMoreMenu {
                prefix: "terminal".into(),
            },
        );
        assert!(state.terminal.tab_menu.is_none());
        assert!(state.terminal.more_menu_open);
        update(
            &mut state,
            Action::TerminalOpenTabMenu {
                session_id: "term-fixture".into(),
                x: 920.0,
                y: 170.0,
            },
        );
        assert!(!state.terminal.more_menu_open);
        assert!(state.terminal.tab_menu.is_some());
        update(&mut state, Action::TerminalToggleSelectorMenu);
        assert!(state.terminal.tab_menu.is_none());
        assert!(state.terminal.selector_menu_open);
        update(
            &mut state,
            Action::TerminalOpenTabMenu {
                session_id: "term-fixture".into(),
                x: 920.0,
                y: 170.0,
            },
        );
        update(
            &mut state,
            Action::TerminalBeginRename("term-fixture".into()),
        );
        assert!(state.terminal.tab_menu.is_none());

        let mut fresh = AppState::new(Some("http://127.0.0.1:1".into()), None);
        scenes::scene_terminal(&mut fresh);
        let mut rt = runtime(fresh, 1280.0, 800.0);
        right_click(&mut rt, "terminal-tab-0");
        assert!(rt.find("terminal-tab-menu").is_some());
        click(&mut rt, "terminal-tab-menu-scrim");
        assert!(rt.state.terminal.tab_menu.is_none());
        assert!(rt.find("terminal-tab-menu").is_none());
    }

    #[test]
    fn r4b_terminal_close_all_kills_only_panel_sessions_and_preserves_center_tab() {
        let mut state = AppState::new(Some("http://127.0.0.1:1".into()), None);
        scenes::scene_center_terminal(&mut state);
        assert_eq!(state.terminal.sessions.len(), 3);
        let effects = update(&mut state, Action::TerminalCloseAll);
        assert_eq!(effects.len(), 3);
        assert_eq!(
            effects
                .iter()
                .filter(|effect| matches!(effect, Effect::TerminalKill { .. }))
                .count(),
            2
        );
        assert!(
            effects
                .iter()
                .any(|effect| matches!(effect, Effect::PersistUiState(_)))
        );
        assert_eq!(state.terminal.sessions.len(), 1);
        assert_eq!(state.terminal.sessions[0].session_id, "term-center-fixture");
        assert!(state.terminal.snapshots.contains_key("term-center-fixture"));
        assert_eq!(state.terminal.snapshots.len(), 1);
        assert!(
            state
                .terminal
                .center_sessions
                .contains("term-center-fixture")
        );
        assert!(state.terminal.active_session_id.is_none());
        assert!(state.terminal.active_session().is_none());
        assert_eq!(
            state
                .shell
                .active_center_tab()
                .and_then(|tab| tab.ref_id.as_deref()),
            Some("term-center-fixture")
        );
        let mut state = state;
        state.shell.active_tool = ToolId::Terminal;
        let rt = runtime(state, 1280.0, 800.0);
        assert!(rt.find("center-terminal-screen").is_some());
        assert!(rt.find("terminal-empty").is_some());
        assert!(rt.find("terminal-screen").is_none());
    }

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
    fn r4b_navigator_group_header_selects_toggles_persists_and_clears_outside() {
        let mut state = AppState::new(Some("http://127.0.0.1:1".into()), None);
        scenes::scene_terminal(&mut state);
        let effects = update(
            &mut state,
            Action::TerminalClickGroupHeader {
                group: "adlo-demo".into(),
                workspace_id: Some("workspace-demo".into()),
            },
        );
        let ui = effects
            .iter()
            .find_map(|effect| match effect {
                Effect::PersistUiState(ui) => Some(ui.clone()),
                _ => None,
            })
            .expect("selecting a directory group persists");
        assert_eq!(
            ui.shell.as_ref().unwrap()["terminal"]["navigatorActiveWorkspace"],
            "workspace-demo"
        );
        assert_eq!(
            state.terminal.navigator_active_workspace.as_deref(),
            Some("workspace-demo")
        );
        assert!(state.terminal.collapsed_groups.contains("adlo-demo"));
        update(
            &mut state,
            Action::TerminalClickGroupHeader {
                group: "adlo-demo".into(),
                workspace_id: Some("workspace-demo".into()),
            },
        );
        assert!(!state.terminal.collapsed_groups.contains("adlo-demo"));
        let effects = update(&mut state, Action::TerminalClearNavigatorActiveWorkspace);
        assert!(state.terminal.navigator_active_workspace.is_none());
        assert!(
            effects
                .iter()
                .any(|effect| matches!(effect, Effect::PersistUiState(_)))
        );
        assert!(update(&mut state, Action::TerminalClearNavigatorActiveWorkspace).is_empty());

        let restored = crate::features::terminal::TerminalPreferences {
            navigator_active_workspace: Some("workspace-demo".into()),
            ..Default::default()
        };
        state.terminal.restore_preferences(restored);
        assert_eq!(
            state.terminal.navigator_active_workspace.as_deref(),
            Some("workspace-demo")
        );

        let mut fresh = AppState::new(Some("http://127.0.0.1:1".into()), None);
        scenes::scene_terminal(&mut fresh);
        let mut rt = runtime(fresh, 1280.0, 800.0);
        let header = rect(&rt, "terminal-group-1");
        assert_eq!(header[3], 34.0, "legacy group header height");
        let clear = rect(&rt, "terminal-group-clear-1");
        let new = rect(&rt, "terminal-group-new-1");
        let more = rect(&rt, "terminal-group-more-1");
        for button in [clear, new, more] {
            assert_eq!(button[2], 22.0);
            assert_eq!(button[3], 22.0);
            assert!((button[1] - (header[1] + 6.0)).abs() < 0.01);
        }
        assert!((new[0] - (clear[0] + 24.0)).abs() < 0.01);
        assert!((more[0] - (new[0] + 24.0)).abs() < 0.01);
        assert!(rt.find("terminal-tab-rename-0").is_none());
        assert!(rt.find("terminal-tab-center-0").is_some());
        let tab = rect(&rt, "terminal-tab-0");
        assert_eq!(tab[3], 28.0);
        assert!((tab[1] - (header[1] + 34.0)).abs() < 0.01);
        assert!((tab[0] - header[0]).abs() < 0.01);
        let tab2 = rect(&rt, "terminal-tab-1");
        assert!((tab2[1] - (tab[1] + 29.0)).abs() < 0.01);

        let name_x = header[0] + 50.0;
        let name_y = header[1] + header[3] / 2.0;
        rt.pointer_down(name_x, name_y);
        rt.pointer_up(name_x, name_y);
        rt.frame(0.0);
        assert_eq!(
            rt.state.terminal.navigator_active_workspace.as_deref(),
            Some("workspace-demo")
        );
        assert!(rt.state.terminal.collapsed_groups.contains("adlo-demo"));
        assert!(rt.find("terminal-group-current-1").is_some());
        assert!(rt.find("terminal-tab-0").is_none());
        click(&mut rt, "terminal-group-toggle-1");
        rt.frame(0.0);
        assert!(rt.find("terminal-tab-0").is_some());
        assert_eq!(
            rt.state.terminal.navigator_active_workspace.as_deref(),
            Some("workspace-demo"),
            "expanding a group does not change the selected folder"
        );
        let default_header = rect(&rt, "terminal-group-0");
        let default_x = default_header[0] + 50.0;
        let default_y = default_header[1] + default_header[3] / 2.0;
        rt.pointer_down(default_x, default_y);
        rt.pointer_up(default_x, default_y);
        rt.frame(0.0);
        assert_eq!(
            rt.state.terminal.navigator_active_workspace.as_deref(),
            Some("__independent__")
        );
        assert!(rt.state.terminal.collapsed_groups.contains("默认终端目录"));
        rt.pointer_down(default_x, default_y);
        rt.pointer_up(default_x, default_y);
        rt.frame(0.0);
        assert!(rt.find("terminal-group-empty-0").is_some());
        click(&mut rt, "leftbar");
        rt.frame(0.0);
        assert!(rt.state.terminal.navigator_active_workspace.is_none());
        assert!(rt.find("terminal-group-current-1").is_none());
    }

    #[test]
    fn r4b_navigator_group_context_menu_uses_pointer_and_submenu_delays_close() {
        let mut state = AppState::new(Some("http://127.0.0.1:1".into()), None);
        scenes::scene_terminal(&mut state);
        let mut rt = runtime(state, 1280.0, 800.0);
        right_click(&mut rt, "terminal-group-name-1");
        let menu = rt.state.terminal.group_menu.clone().expect("group menu");
        assert_eq!(menu.group, "adlo-demo");
        assert_eq!(menu.workspace_id.as_deref(), Some("workspace-demo"));
        let pointer = menu.pointer.expect("context menu keeps the pointer anchor");
        let menu_rect = rect(&rt, "terminal-group-menu");
        assert!((menu_rect[0] - (pointer.0 + 4.0)).abs() < 0.51);
        assert!((menu_rect[1] - pointer.1).abs() < 0.51);
        assert!(rt.find("terminal-group-menu-profiles").is_none());

        let (default_x, default_y) = rt
            .find("terminal-group-menu-default")
            .expect("default profile row");
        rt.pointer_move(default_x, default_y);
        rt.frame(0.0);
        let opened = rt.state.terminal.group_menu.clone().expect("group menu");
        assert!(opened.default_submenu_open);
        assert!(opened.default_submenu_hide_at.is_none());
        assert!(rt.find("terminal-group-menu-profiles").is_some());

        rt.pointer_move(10.0, 400.0);
        rt.frame(0.0);
        let left = rt.state.terminal.group_menu.clone().expect("group menu");
        assert!(
            left.default_submenu_open,
            "delayed leave keeps the submenu open"
        );
        let due = left.default_submenu_hide_at.expect("150ms hide deadline");
        update(
            &mut rt.state,
            Action::TerminalGroupMenuDefaultHideDue { clock: due - 0.01 },
        );
        assert!(
            rt.state
                .terminal
                .group_menu
                .as_ref()
                .unwrap()
                .default_submenu_open
        );
        update(
            &mut rt.state,
            Action::TerminalGroupMenuDefaultHideDue { clock: due },
        );
        assert!(
            !rt.state
                .terminal
                .group_menu
                .as_ref()
                .unwrap()
                .default_submenu_open
        );
        assert!(
            rt.state
                .terminal
                .group_menu
                .as_ref()
                .unwrap()
                .default_submenu_hide_at
                .is_none()
        );
        rt.pointer_move(12.0, 401.0);
        rt.frame(0.0);
        assert!(rt.find("terminal-group-menu-profiles").is_none());
        assert!(rt.find("terminal-group-menu").is_some());

        update(&mut rt.state, Action::TerminalGroupMenuDefaultHover(true));
        update(
            &mut rt.state,
            Action::TerminalGroupMenuDefaultLeave { due: 2.0 },
        );
        assert!(
            rt.state
                .terminal
                .group_menu
                .as_ref()
                .unwrap()
                .default_submenu_open
        );
        update(&mut rt.state, Action::TerminalGroupMenuDefaultHover(true));
        assert!(
            rt.state
                .terminal
                .group_menu
                .as_ref()
                .unwrap()
                .default_submenu_hide_at
                .is_none()
        );

        click(&mut rt, "terminal-group-menu-scrim");
        rt.frame(0.0);
        assert!(rt.state.terminal.group_menu.is_none());
    }

    #[test]
    fn r4b_navigator_header_actions_create_and_clear_and_tab_center_action() {
        let mut state = AppState::new(Some("http://127.0.0.1:1".into()), None);
        scenes::scene_terminal(&mut state);
        if let Some(current) = state.files.current.clone() {
            state.files.workspaces = vec![current];
        }
        let mut rt = runtime(state, 1280.0, 800.0);
        click(&mut rt, "terminal-group-new-1");
        rt.frame(0.0);
        assert!(rt.state.terminal.creating);
        assert_eq!(
            rt.state.terminal.preferred_workspace.as_deref(),
            Some("workspace-demo")
        );
        assert!(rt.state.terminal.split_pending.is_none());

        let mut state = AppState::new(Some("http://127.0.0.1:1".into()), None);
        scenes::scene_terminal(&mut state);
        let mut rt = runtime(state, 1280.0, 800.0);
        click(&mut rt, "terminal-group-clear-1");
        rt.frame(0.0);
        assert!(rt.state.terminal.sessions.is_empty());
        assert!(rt.state.terminal.active_session_id.is_none());

        let mut state = AppState::new(Some("http://127.0.0.1:1".into()), None);
        scenes::scene_terminal(&mut state);
        let mut rt = runtime(state, 1280.0, 800.0);
        click(&mut rt, "terminal-tab-center-0");
        rt.frame(0.0);
        assert!(rt.state.terminal.center_sessions.contains("term-fixture"));
        assert_eq!(
            rt.state.terminal.active_session_id.as_deref(),
            Some("term-fixture-2")
        );
    }

    #[test]
    fn r4b_terminal_group_menu_opens_profiles_and_clears_workspace_sessions() {
        let mut state = AppState::new(Some("http://127.0.0.1:1".into()), None);
        scenes::scene_terminal(&mut state);
        update(
            &mut state,
            Action::TerminalProfilesLoaded(vec!["powershell".into(), "pwsh".into(), "cmd".into()]),
        );
        let mut rt = runtime(state, 1280.0, 800.0);
        assert!(rt.find("terminal-group-more-0").is_some());
        click(&mut rt, "terminal-group-more-1");
        let menu = rt.state.terminal.group_menu.clone().expect("group menu");
        assert_eq!(menu.group, "adlo-demo");
        assert_eq!(menu.workspace_id.as_deref(), Some("workspace-demo"));
        assert_eq!(menu.anchor, "terminal-group-more-1");
        for key in [
            "terminal-group-menu",
            "terminal-group-menu-scrim",
            "terminal-group-menu-remove",
            "terminal-group-menu-clear",
            "terminal-group-menu-new",
            "terminal-group-menu-default",
        ] {
            assert!(rt.find(key).is_some(), "group menu key missing: {key}");
        }
        let more_rect = rect(&rt, "terminal-group-more-1");
        let menu_rect = rect(&rt, "terminal-group-menu");
        // The empty default group now renders its launcher row above this
        // workspace group's header.
        assert_eq!(more_rect, [1053.0, 244.0, 22.0, 22.0]);
        assert_eq!(menu_rect[1], more_rect[1]);
        assert!(menu_rect[2] >= 200.0);
        assert!((more_rect[0] - (menu_rect[0] + menu_rect[2]) - 4.0).abs() < 0.01);
        assert_eq!(menu_rect[3], 137.0);
        assert!(rt.find("terminal-group-menu-profiles").is_none());

        click(&mut rt, "terminal-group-menu-remove");
        assert!(rt.find("terminal-group-menu").is_none());
        assert!(rt.find("workspace-remove-dialog").is_some());
        assert_eq!(
            focused_key(&rt).as_deref(),
            Some("workspace-remove-confirm")
        );
        click(&mut rt, "workspace-remove-cancel");
        assert!(rt.find("workspace-remove-dialog").is_none());
        assert_eq!(rt.state.terminal.sessions.len(), 2);

        click(&mut rt, "terminal-group-more-1");
        click(&mut rt, "terminal-group-menu-default");
        let menu = rt
            .state
            .terminal
            .group_menu
            .as_ref()
            .expect("group menu stays open");
        assert!(menu.default_submenu_open);
        assert!(rt.find("terminal-group-menu-profiles").is_some());
        let submenu = rect(&rt, "terminal-group-menu-profiles");
        let default_row = rect(&rt, "terminal-group-menu-default");
        assert_eq!(default_row[3], 30.0);
        assert_eq!(submenu[1], default_row[1]);
        assert_eq!(submenu[0], default_row[0] + default_row[2] + 6.0);
        assert_eq!(submenu[2], 120.0);
        assert_eq!(submenu[3], 98.0);
        for profile in ["powershell", "pwsh", "cmd"] {
            assert!(
                rt.find(&format!("terminal-group-menu-profile-{profile}"))
                    .is_some(),
                "profile row missing: {profile}"
            );
        }
        let scrim = rect(&rt, "terminal-group-menu-scrim");
        let (scrim_x, scrim_y) = (scrim[0] + 4.0, scrim[1] + scrim[3] - 4.0);
        rt.pointer_down(scrim_x, scrim_y);
        rt.pointer_up(scrim_x, scrim_y);
        rt.frame(0.0);
        assert!(rt.state.terminal.group_menu.is_none());
        assert!(rt.find("terminal-group-menu").is_none());

        click(&mut rt, "terminal-group-more-1");
        click(&mut rt, "terminal-group-menu-clear");
        assert!(rt.state.terminal.group_menu.is_none());
        assert!(rt.state.terminal.sessions.is_empty());
        assert!(rt.state.terminal.active_session_id.is_none());
        assert!(rt.find("terminal-group-menu").is_none());
    }

    #[test]
    fn r4b_terminal_group_menu_scene_uses_legacy_metrics_and_flips_at_viewport_edge() {
        let mut state = AppState::new(Some("http://127.0.0.1:1".into()), None);
        scenes::scene_terminal_group_menu(&mut state);
        let rt = runtime(state, 1280.0, 800.0);
        let more = rect(&rt, "terminal-group-more-1");
        let menu = rect(&rt, "terminal-group-menu");
        let default_row = rect(&rt, "terminal-group-menu-default");
        let submenu = rect(&rt, "terminal-group-menu-profiles");
        // The long localized default label grows the 176px minimum content width,
        // so the side menu flips left of the trigger while the submenu still fits right.
        assert!(
            menu[2] >= 200.0,
            "menu should fit the full default label: {menu:?}"
        );
        assert_eq!(menu[1], more[1]);
        assert!((more[0] - (menu[0] + menu[2]) - 4.0).abs() < 0.01);
        assert_eq!(default_row[3], 30.0);
        assert_eq!(submenu[1], default_row[1]);
        assert!((submenu[0] - (default_row[0] + default_row[2] + 6.0)).abs() < 0.01);
        assert_eq!(submenu[2], 120.0);
        assert_eq!(submenu[3], 128.0);
        assert!(submenu[0] + submenu[2] <= 1272.0);
        assert!(menu[0] + menu[2] <= 1272.0);
    }

    #[test]
    fn r4b_terminal_group_default_profiles_persist_and_drive_group_creation() {
        let mut state = AppState::new(Some("http://127.0.0.1:1".into()), None);
        scenes::scene_terminal(&mut state);
        let current = state.files.current.clone().expect("workspace fixture");
        state.files.workspaces = vec![current];
        update(
            &mut state,
            Action::TerminalProfilesLoaded(vec!["powershell".into(), "pwsh".into(), "cmd".into()]),
        );

        let effects = update(
            &mut state,
            Action::TerminalSelectGroupDefaultProfile {
                workspace_id: None,
                profile: "pwsh".into(),
            },
        );
        let ui_state = effects
            .iter()
            .find_map(|effect| match effect {
                Effect::PersistUiState(ui) => Some(ui.clone()),
                _ => None,
            })
            .expect("global default persists");
        assert_eq!(
            ui_state.shell.as_ref().unwrap()["terminal"]["defaultTerminalProfile"],
            "pwsh"
        );
        let effects = update(
            &mut state,
            Action::TerminalSelectGroupDefaultProfile {
                workspace_id: Some("workspace-demo".into()),
                profile: "cmd".into(),
            },
        );
        let ui_state = effects
            .iter()
            .find_map(|effect| match effect {
                Effect::PersistUiState(ui) => Some(ui.clone()),
                _ => None,
            })
            .expect("workspace default persists");
        assert_eq!(
            ui_state.shell.as_ref().unwrap()["terminal"]["workspaceDefaultProfiles"]["workspace-demo"],
            "cmd"
        );
        assert_eq!(state.terminal.group_menu, None);

        let mut restored = AppState::new(Some("http://127.0.0.1:1".into()), None);
        let data = crate::app::state::BootstrapData {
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
                wizard: Default::default(),
            },
            ui_state,
        };
        update(&mut restored, Action::BootstrapLoaded(data));
        assert_eq!(
            restored.terminal.default_terminal_profile.as_deref(),
            Some("pwsh")
        );
        assert_eq!(
            restored
                .terminal
                .workspace_default_profiles
                .get("workspace-demo")
                .map(String::as_str),
            Some("cmd")
        );

        let effects = update(
            &mut state,
            Action::TerminalNewSessionInGroup(Some("workspace-demo".into())),
        );
        assert!(
            effects.iter().any(|effect| matches!(
                effect,
                Effect::TerminalCreate {
                    shell: Some(shell),
                    cwd: Some(cwd),
                    ..
                } if shell == "cmd" && cwd == "E:/workspaces/adlo-demo"
            )),
            "workspace group uses its own default profile: {effects:?}"
        );
        assert_eq!(state.terminal.preferred_shell, None);
        state.terminal.creating = false;
        let effects = update(&mut state, Action::TerminalNewSessionInGroup(None));
        assert!(
            effects.iter().any(|effect| matches!(
                effect,
                Effect::TerminalCreate {
                    shell: Some(shell),
                    cwd: None,
                    ..
                } if shell == "pwsh"
            )),
            "default group inherits the global default profile: {effects:?}"
        );
        state.terminal.creating = false;
        update(
            &mut state,
            Action::TerminalSelectPreferredShell("cmd".into()),
        );
        let effects = update(&mut state, Action::TerminalNewSession);
        assert!(
            effects.iter().any(|effect| matches!(
                effect,
                Effect::TerminalCreate {
                    shell: Some(shell),
                    ..
                } if shell == "cmd"
            )),
            "the toolbar shell selector stays independent of group defaults: {effects:?}"
        );
    }

    #[test]
    fn r4b_terminal_group_default_wsl_requires_probe_and_blocks_stale_without_fallback() {
        let mut state = AppState::new(Some("http://127.0.0.1:1".into()), None);
        scenes::scene_terminal(&mut state);
        let current = state.files.current.clone().expect("workspace fixture");
        state.files.workspaces = vec![current];
        update(
            &mut state,
            Action::TerminalProfilesLoaded(vec!["powershell".into()]),
        );
        update(
            &mut state,
            Action::TerminalWslToggleInjected {
                name: "Ubuntu-26.04".into(),
                version: Some(2),
            },
        );
        let effects = update(
            &mut state,
            Action::TerminalSelectGroupDefaultProfile {
                workspace_id: Some("workspace-demo".into()),
                profile: "wsl:Ubuntu-26.04".into(),
            },
        );
        let request_id = match effects.as_slice() {
            [Effect::TerminalWslProbe { request_id, name }] if name == "Ubuntu-26.04" => {
                *request_id
            }
            other => panic!("expected a WSL probe before saving the default, got {other:?}"),
        };
        assert!(
            !state
                .terminal
                .workspace_default_profiles
                .contains_key("workspace-demo")
        );
        assert!(state.terminal.group_menu.is_none());
        let effects = update(
            &mut state,
            Action::TerminalWslProbeLoaded {
                request_id,
                name: "Ubuntu-26.04".into(),
                result: WslDetectionResult {
                    supported: true,
                    distros: vec![wsl_distro("Ubuntu-26.04", 2, false, 1)],
                },
            },
        );
        assert!(matches!(effects.as_slice(), [Effect::PersistUiState(_)]));
        assert_eq!(
            state
                .terminal
                .workspace_default_profiles
                .get("workspace-demo")
                .map(String::as_str),
            Some("wsl:Ubuntu-26.04")
        );

        let effects = update(
            &mut state,
            Action::TerminalNewSessionInGroup(Some("workspace-demo".into())),
        );
        let request_id = effects
            .iter()
            .find_map(|effect| match effect {
                Effect::TerminalWslProbe { request_id, name } if name == "Ubuntu-26.04" => {
                    Some(*request_id)
                }
                _ => None,
            })
            .unwrap_or_else(|| panic!("expected a group-create WSL probe, got {effects:?}"));
        assert!(
            !effects
                .iter()
                .any(|effect| matches!(effect, Effect::TerminalCreate { .. }))
        );
        let effects = update(
            &mut state,
            Action::TerminalWslProbeLoaded {
                request_id,
                name: "Ubuntu-26.04".into(),
                result: WslDetectionResult {
                    supported: true,
                    distros: vec![wsl_distro("Ubuntu-26.04", 2, false, 1)],
                },
            },
        );
        assert!(
            effects.iter().any(|effect| matches!(
                effect,
                Effect::TerminalCreate {
                    shell: Some(shell),
                    cwd: Some(cwd),
                    ..
                } if shell == "wsl:Ubuntu-26.04" && cwd == "E:/workspaces/adlo-demo"
            )),
            "group default WSL session uses the verified distro: {effects:?}"
        );

        state.terminal.creating = false;
        if let Some(entry) = state
            .terminal
            .wsl_injected_profiles
            .iter_mut()
            .find(|entry| entry.name == "Ubuntu-26.04")
        {
            entry.status = crate::features::terminal::WslProfileStatus::Deleted;
            entry.in_menus = true;
        }
        let effects = update(
            &mut state,
            Action::TerminalNewSessionInGroup(Some("workspace-demo".into())),
        );
        assert!(
            !effects
                .iter()
                .any(|effect| matches!(effect, Effect::TerminalCreate { .. })),
            "stale group default must not fall back to another shell: {effects:?}"
        );
        assert!(!state.terminal.creating);
        assert_eq!(
            state.toasts.last().map(|toast| toast.kind),
            Some(crate::app::state::ToastKind::Warning)
        );
        assert!(
            state
                .toasts
                .last()
                .expect("missing-distro warning")
                .text
                .contains("Ubuntu-26.04")
        );

        update(
            &mut state,
            Action::TerminalWslRemoveInjected("Ubuntu-26.04".into()),
        );
        assert!(
            !state
                .terminal
                .workspace_default_profiles
                .contains_key("workspace-demo")
        );
    }

    #[test]
    fn r4b_terminal_preferences_persist_in_ui_state_and_restore() {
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
        let (profile, _) = *crate::features::terminal::shell_profiles()
            .last()
            .expect("at least one shell profile");

        let mut ui_state = None;
        for action in [
            Action::TerminalSelectPreferredShell(profile.to_string()),
            Action::TerminalSelectPreferredWorkspace(second.id.clone()),
            Action::TerminalToggleNavigator,
            Action::TerminalToggleGroup("adlo-changes".into()),
        ] {
            let effects = update(&mut state, action);
            if let Some(Effect::PersistUiState(ui)) = effects
                .iter()
                .find(|effect| matches!(effect, Effect::PersistUiState(_)))
            {
                ui_state = Some(ui.clone());
            }
        }
        let ui_state = ui_state.expect("terminal preference persist effect");
        let shell = ui_state.shell.as_ref().expect("shell snapshot");
        assert_eq!(shell["terminal"]["preferredShell"], profile);
        assert_eq!(shell["terminal"]["preferredWorkspace"], second.id);
        assert_eq!(shell["terminal"]["navigatorCollapsed"], true);
        assert_eq!(shell["terminal"]["collapsedGroups"][0], "adlo-changes");

        let mut restored = AppState::new(Some("http://127.0.0.1:1".into()), None);
        let data = crate::app::state::BootstrapData {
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
                wizard: Default::default(),
            },
            ui_state,
        };
        update(&mut restored, Action::BootstrapLoaded(data));
        assert_eq!(restored.terminal.preferred_shell.as_deref(), Some(profile));
        assert_eq!(
            restored.terminal.preferred_workspace.as_deref(),
            Some(second.id.as_str())
        );
        assert!(restored.terminal.navigator_collapsed);
        assert!(restored.terminal.collapsed_groups.contains("adlo-changes"));
    }

    #[test]
    fn r4b_entry_terminal_button_is_enabled_and_converts_active_tab() {
        let mut state = AppState::new(None, None);
        scenes::scene_shell(&mut state);
        let mut rt = runtime(state, 1280.0, 800.0);
        click(&mut rt, "entry-open-terminal");
        assert_eq!(
            rt.state.shell.active_center_tab().map(|tab| tab.kind),
            Some(CenterTabKind::Terminal)
        );
        assert!(rt.state.terminal.center_chooser_open);
        assert!(rt.find("center-terminal-panel").is_some());
        assert!(rt.find("center-terminal-chooser-card").is_some());
        assert!(rt.find("center-terminal-return-entry").is_some());
        assert!(rt.find("center-terminal-type").is_some());
        assert!(rt.find("center-terminal-workspace").is_some());
        assert!(rt.find("center-terminal-create").is_some());
        assert!(rt.find("center-terminal-toolbar").is_none());
        assert!(rt.find("center-terminal-empty").is_none());
        assert!(rt.find("center-tab-placeholder").is_none());
        click(&mut rt, "center-terminal-return-entry");
        assert!(!rt.state.terminal.center_chooser_open);
        assert_eq!(
            rt.state.shell.active_center_tab().map(|tab| tab.kind),
            Some(CenterTabKind::Launcher)
        );
        assert!(rt.find("center-entry-page").is_some());
    }

    #[test]
    fn r4b_center_chooser_create_and_return_entry_use_real_preferences() {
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
        let (profile, _) = *crate::features::terminal::shell_profiles()
            .last()
            .expect("at least one shell profile");
        update(
            &mut state,
            Action::TerminalSelectCenterShell(profile.to_string()),
        );
        update(
            &mut state,
            Action::TerminalSelectCenterWorkspace(second.id.clone()),
        );
        assert!(state.terminal.preferred_shell.is_none());
        assert!(state.terminal.preferred_workspace.is_none());
        assert_eq!(
            state.terminal.center_terminal_profile.as_deref(),
            Some(profile)
        );
        assert_eq!(
            state.terminal.center_workspace_id.as_deref(),
            Some(second.id.as_str())
        );
        let effects = update(&mut state, Action::CenterOpenTerminal);
        assert!(
            effects
                .iter()
                .any(|effect| matches!(effect, Effect::PersistUiState(_)))
        );
        assert!(state.terminal.center_chooser_open);
        assert!(
            state
                .shell
                .active_center_tab()
                .is_some_and(|tab| tab.kind == CenterTabKind::Terminal && tab.ref_id.is_none())
        );

        let effects = update(&mut state, Action::TerminalCenterCreate);
        assert!(matches!(
            effects.as_slice(),
            [Effect::TerminalCreate {
                shell: Some(shell),
                cwd: Some(cwd),
                ..
            }] if shell == profile && cwd == &second.root_path
        ));
        assert!(!state.terminal.center_chooser_open);
        assert!(state.terminal.creating);

        let info = TerminalSessionInfo {
            session_id: "term-center-chooser".into(),
            shell: profile.into(),
            cwd: second.root_path.clone(),
            cols: 48,
            rows: 32,
            running: true,
            exit_code: None,
        };
        update(&mut state, Action::TerminalSessionCreated(info));
        let center_tab_id = state
            .shell
            .active_center_tab()
            .map(|tab| tab.id.clone())
            .expect("center tab");
        assert_eq!(
            state
                .shell
                .active_center_tab()
                .and_then(|tab| tab.ref_id.as_deref()),
            Some("term-center-chooser")
        );
        let rt = runtime(state, 1280.0, 800.0);
        assert!(rt.find("center-terminal-toolbar").is_some());
        assert!(rt.find("center-terminal-chooser-card").is_none());
        assert!(
            rt.find(&format!("center-tab-return-{center_tab_id}"))
                .is_some(),
            "a bound center terminal tab exposes show-in-right-panel"
        );

        let mut state = rt.state;
        let effects = update(
            &mut state,
            Action::TerminalCenterReturnToPanel(center_tab_id.clone()),
        );
        assert!(
            effects
                .iter()
                .any(|effect| matches!(effect, Effect::PersistUiState(_)))
        );
        assert!(!state.terminal.center_chooser_open);
        assert_eq!(
            state.terminal.active_session_id.as_deref(),
            Some("term-center-chooser")
        );
        assert!(
            !state
                .terminal
                .center_sessions
                .contains("term-center-chooser")
        );
        assert_eq!(state.terminal.sessions.len(), 1);
        assert!(
            state
                .shell
                .active_center_tab()
                .is_some_and(|tab| tab.kind == CenterTabKind::Launcher && tab.ref_id.is_none())
        );
        let rt = runtime(state, 1280.0, 800.0);
        assert!(rt.find("center-entry-page").is_some());
        assert!(rt.find("center-terminal-chooser-card").is_none());
    }

    #[test]
    fn r4b_center_session_drafts_snapshots_and_kill_are_host_scoped() {
        let mut state = AppState::new(Some("http://127.0.0.1:1".into()), None);
        scenes::scene_center_terminal(&mut state);
        assert_eq!(state.terminal.sessions.len(), 3);
        assert_eq!(state.terminal.panel_sessions().count(), 2);
        assert_eq!(
            state
                .terminal
                .active_session()
                .map(|s| s.session_id.as_str()),
            Some("term-fixture")
        );
        assert_eq!(
            crate::features::terminal::view::host_snapshot(&state, "center-terminal")
                .map(|snapshot| snapshot.lines[0].as_str()),
            Some("Adlo Center Terminal")
        );
        assert_eq!(
            crate::features::terminal::view::host_snapshot(&state, "terminal")
                .map(|snapshot| snapshot.lines[0].as_str()),
            Some("Adlo Terminal")
        );

        state.terminal.loading = true;
        let panel_snapshot = state
            .terminal
            .snapshots
            .get("term-fixture")
            .cloned()
            .expect("panel snapshot");
        update(&mut state, Action::TerminalSnapshotLoaded(panel_snapshot));
        assert!(
            state.terminal.loading,
            "a panel snapshot must not settle the visible center host"
        );
        let center_snapshot = state
            .terminal
            .snapshots
            .get("term-center-fixture")
            .cloned()
            .expect("center snapshot");
        update(&mut state, Action::TerminalSnapshotLoaded(center_snapshot));
        assert!(!state.terminal.loading);

        state.terminal.input = rune::TextEdit::new("panel draft");
        state.terminal.center_input = rune::TextEdit::new("center draft");
        let effects = update(&mut state, Action::TerminalCenterInputSubmit);
        assert!(matches!(
            effects.as_slice(),
            [Effect::TerminalInput { session_id, data }]
                if session_id == "term-center-fixture" && data == "center draft\r"
        ));
        assert_eq!(state.terminal.input.text, "panel draft");
        assert!(state.terminal.center_input.text.is_empty());
        assert!(state.terminal.pending_input_center);
        update(
            &mut state,
            Action::TerminalInputFailed("network down".into()),
        );
        assert_eq!(state.terminal.center_input.text, "center draft");
        assert_eq!(state.terminal.input.text, "panel draft");
        assert!(!state.terminal.pending_input_center);

        state.terminal.center_input = rune::TextEdit::new("second center draft");
        update(&mut state, Action::TerminalCenterInputSubmit);
        update(&mut state, Action::TerminalInputSent);
        assert!(!state.terminal.sending);
        assert_eq!(state.terminal.input.text, "panel draft");

        let effects = update(&mut state, Action::TerminalKill);
        assert!(matches!(
            effects.as_slice(),
            [Effect::TerminalKill { session_id }] if session_id == "term-center-fixture"
        ));
        // Both hosts are visible at once; the right panel's own kill and
        // restart controls must stay scoped to the right panel session even
        // though keyboard focus prioritizes the center terminal.
        let effects = update(&mut state, Action::TerminalKillAt("terminal".into()));
        assert!(matches!(
            effects.as_slice(),
            [Effect::TerminalKill { session_id }] if session_id == "term-fixture"
        ));

        let mut restart = AppState::new(Some("http://127.0.0.1:1".into()), None);
        scenes::scene_center_terminal(&mut restart);
        let effects = update(
            &mut restart,
            Action::TerminalRestartSessionAt("center-terminal".into()),
        );
        assert!(matches!(
            effects.first(),
            Some(Effect::TerminalKill { session_id }) if session_id == "term-center-fixture"
        ));
        assert!(
            effects
                .iter()
                .any(|effect| matches!(effect, Effect::TerminalCreate { .. }))
        );
        assert!(
            restart
                .terminal
                .restarting
                .as_ref()
                .is_some_and(|pending| pending.center)
        );
        assert_eq!(
            restart.terminal.active_session_id.as_deref(),
            Some("term-fixture")
        );
    }

    #[test]
    fn r4b_center_close_return_and_tab_title_are_independent_from_panel() {
        let mut state = AppState::new(Some("http://127.0.0.1:1".into()), None);
        scenes::scene_center_terminal(&mut state);
        let effects = update(&mut state, Action::CenterTabClose("center-terminal".into()));
        assert!(
            effects
                .iter()
                .any(|effect| matches!(effect, Effect::TerminalKill { session_id } if session_id == "term-center-fixture"))
        );
        assert_eq!(state.terminal.sessions.len(), 2);
        assert!(!state.terminal.snapshots.contains_key("term-center-fixture"));
        assert!(state.terminal.center_sessions.is_empty());
        assert_eq!(
            state.terminal.active_session_id.as_deref(),
            Some("term-fixture")
        );
        assert_eq!(
            state.shell.active_center_tab().map(|tab| tab.kind),
            Some(CenterTabKind::Launcher)
        );

        let mut returned = AppState::new(Some("http://127.0.0.1:1".into()), None);
        scenes::scene_center_terminal(&mut returned);
        let effects = update(
            &mut returned,
            Action::TerminalCenterReturnToPanel("center-terminal".into()),
        );
        assert!(
            !effects
                .iter()
                .any(|effect| matches!(effect, Effect::TerminalKill { .. }))
        );
        assert_eq!(returned.terminal.sessions.len(), 3);
        assert!(
            !returned
                .terminal
                .center_sessions
                .contains("term-center-fixture")
        );
        assert_eq!(
            returned.terminal.active_session_id.as_deref(),
            Some("term-center-fixture")
        );
        assert_eq!(
            returned.shell.active_center_tab().map(|tab| tab.kind),
            Some(CenterTabKind::Launcher)
        );

        let mut titled = AppState::new(Some("http://127.0.0.1:1".into()), None);
        scenes::scene_center_terminal(&mut titled);
        titled.shell.center_tabs.push(crate::app::state::CenterTab {
            id: "center-empty".into(),
            kind: CenterTabKind::Terminal,
            ref_id: None,
        });
        titled.shell.center_active_tab_id = Some("center-empty".into());
        titled.terminal.center_chooser_open = false;
        titled.shell.active_tool = ToolId::Terminal;
        let rt = runtime(titled, 1280.0, 800.0);
        let center_title = rt.state.terminal.session_label("term-center-fixture");
        assert!(
            center_title
                .as_deref()
                .is_some_and(|label| label.starts_with("PowerShell")),
            "center title must come from the bound session: {center_title:?}"
        );
        let language = rt.state.language;
        let tree = rt.accessibility_tree();
        let tab = rect(&rt, "center-tab-center-terminal");
        assert!(
            (tab[0] - 44.0).abs() < 0.01
                && (tab[1] - 4.5).abs() < 0.01
                && (tab[2] - 180.0).abs() < 0.01
                && (tab[3] - 26.0).abs() < 0.01,
            "legacy center tab geometry: {tab:?}"
        );
        let return_button = rect(&rt, "center-tab-return-center-terminal");
        assert!(
            (return_button[0] - 172.0).abs() < 0.01
                && (return_button[1] - 6.5).abs() < 0.01
                && (return_button[2] - 22.0).abs() < 0.01
                && (return_button[3] - 22.0).abs() < 0.01,
            "legacy center tab return button geometry: {return_button:?}"
        );
        let close_button = rect(&rt, "center-tab-close-center-terminal");
        assert!(
            (close_button[0] - 196.0).abs() < 0.01
                && (close_button[1] - 6.5).abs() < 0.01
                && (close_button[2] - 22.0).abs() < 0.01
                && (close_button[3] - 22.0).abs() < 0.01,
            "legacy center tab close button geometry: {close_button:?}"
        );
        assert_eq!(
            a11y_node(&tree, "center-tab-center-empty").label(),
            Some(crate::i18n::t(language, "center.tab.terminal"))
        );
        assert_eq!(
            a11y_node(&tree, "center-tab-center-terminal").label(),
            Some(center_title.as_deref().unwrap())
        );
        assert_eq!(
            a11y_node(&tree, "center-tab-return-center-terminal").label(),
            Some(crate::i18n::t(language, "center.tab.showInRightPanel"))
        );
        assert!(rt.find("center-tab-return-center-empty").is_none());
        for key in ["terminal-tab-0", "terminal-tab-1"] {
            assert!(rt.find(key).is_some(), "panel navigator missing {key}");
        }
        assert!(rt.find("terminal-tab-2").is_none());
    }

    #[test]
    fn legacy_overlay_geometry_initial_state() {
        let mut state = AppState::new(None, None);
        scenes::scene_shell(&mut state);
        state.shell.right_maximized = true;
        let rt = runtime(state, 1280.0, 800.0);
        let full = rect(&rt, "rightpanel");
        assert!(full[2] > 700.0, "initial overlay geometry: {full:?}");
        assert!(
            (full[0] - 180.0).abs() < 0.01,
            "overlay anchors after leftbar: {full:?}"
        );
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
            effects.iter().any(
                |effect| matches!(effect, Effect::WorkspaceRemove(id) if id == "workspace-demo")
            )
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
            effects.iter().any(
                |effect| matches!(effect, Effect::WorkspaceRemove(id) if id == "workspace-demo")
            )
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

    fn begin_panel_split_fixture(state: &mut AppState, new_id: &str) {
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

    #[test]
    fn r4b_terminal_split_creates_independent_pane_and_routes_focus_input_resize() {
        let mut state = AppState::new(Some("http://127.0.0.1:1".into()), None);
        scenes::scene_terminal(&mut state);
        begin_panel_split_fixture(&mut state, "term-split-new");
        assert_eq!(
            state.terminal.tab_panes.get("term-fixture"),
            Some(&vec![
                "term-fixture".to_string(),
                "term-split-new".to_string()
            ])
        );
        assert_eq!(
            state
                .terminal
                .pane_active
                .get("term-fixture")
                .map(String::as_str),
            Some("term-split-new")
        );
        assert_eq!(
            state.terminal.active_session_id.as_deref(),
            Some("term-split-new")
        );
        assert!(matches!(
            state.terminal.tab_layouts.get("term-fixture"),
            Some(crate::features::terminal::PaneNode::Split {
                orientation: crate::features::terminal::PaneOrientation::Row,
                ..
            })
        ));
        assert_eq!(state.terminal.panel_sessions().count(), 2);

        let effects = update(
            &mut state,
            Action::TerminalFocusPane {
                session_id: "term-fixture".into(),
                center: false,
            },
        );
        assert_eq!(
            state.terminal.active_session_id.as_deref(),
            Some("term-fixture")
        );
        assert!(
            effects
                .iter()
                .all(|effect| !matches!(effect, Effect::TerminalSnapshot { .. }))
        );
        state.terminal.input.text = "left pane".into();
        let effects = update(&mut state, Action::TerminalInputSubmit);
        assert!(matches!(
            effects.as_slice(),
            [Effect::TerminalInput { session_id, data }]
                if session_id == "term-fixture" && data == "left pane\r"
        ));
        update(&mut state, Action::TerminalInputSent);
        update(
            &mut state,
            Action::TerminalFocusPane {
                session_id: "term-split-new".into(),
                center: false,
            },
        );
        state.terminal.input.text = "right pane".into();
        let effects = update(&mut state, Action::TerminalInputSubmit);
        assert!(matches!(
            effects.as_slice(),
            [Effect::TerminalInput { session_id, data }]
                if session_id == "term-split-new" && data == "right pane\r"
        ));

        let effects = update(
            &mut state,
            Action::TerminalPaneLayoutMeasured {
                session_id: "term-split-new".into(),
                rect: [300.0, 0.0, 320.0, 360.0],
            },
        );
        assert!(matches!(
            effects.as_slice(),
            [Effect::TerminalResize { session_id, .. }] if session_id == "term-split-new"
        ));
        let (cols, rows) = state.terminal.pane_viewports["term-split-new"];
        update(
            &mut state,
            Action::TerminalResizeResult {
                session_id: "term-split-new".into(),
                cols,
                rows,
                ok: true,
            },
        );
        assert_ne!(
            state.terminal.sessions[0].cols,
            state.terminal.sessions[2].cols
        );
        update(
            &mut state,
            Action::TerminalTogglePaneMaximized("term-split-new".into()),
        );
        assert_eq!(
            state.terminal.maximized_pane.as_deref(),
            Some("term-split-new")
        );
        update(
            &mut state,
            Action::TerminalTogglePaneMaximized("term-split-new".into()),
        );
        assert!(state.terminal.maximized_pane.is_none());
    }

    #[test]
    fn r4b_terminal_split_close_promotes_root_pane_and_kills_only_that_session() {
        let mut state = AppState::new(Some("http://127.0.0.1:1".into()), None);
        scenes::scene_terminal(&mut state);
        begin_panel_split_fixture(&mut state, "term-split-new");
        let effects = update(&mut state, Action::TerminalClosePane("term-fixture".into()));
        assert!(effects.iter().any(
            |effect| matches!(effect, Effect::TerminalKill { session_id } if session_id == "term-fixture")
        ));
        assert!(
            !state
                .terminal
                .sessions
                .iter()
                .any(|session| session.session_id == "term-fixture")
        );
        assert_eq!(
            state.terminal.tab_id_for_session("term-split-new"),
            "term-split-new"
        );
        assert_eq!(
            state.terminal.pane_ids("term-split-new"),
            vec!["term-split-new"]
        );
        assert_eq!(
            state.terminal.active_session_id.as_deref(),
            Some("term-split-new")
        );
        assert!(state.terminal.tab_panes.is_empty());
        assert!(state.terminal.tab_layouts.is_empty());
        let effects = update(
            &mut state,
            Action::TerminalClosePane("term-split-new".into()),
        );
        assert!(matches!(
            effects.first(),
            Some(Effect::TerminalKill { session_id }) if session_id == "term-split-new"
        ));
        assert!(
            effects
                .iter()
                .any(|effect| matches!(effect, Effect::PersistUiState(_)))
        );
        assert_eq!(state.terminal.sessions.len(), 1);
        assert_eq!(state.terminal.sessions[0].session_id, "term-fixture-2");
        assert_eq!(
            state.terminal.active_session_id.as_deref(),
            Some("term-fixture-2")
        );
    }

    #[test]
    fn r4b_center_terminal_split_keeps_panel_tabs_and_host_input_independent() {
        let mut state = AppState::new(Some("http://127.0.0.1:1".into()), None);
        scenes::scene_terminal_split(&mut state);
        let host = crate::features::terminal::view::host_session(&state, "center-terminal")
            .expect("center active pane");
        assert_eq!(host.session_id, "term-split-fixture-2");
        assert_eq!(state.terminal.panel_sessions().count(), 2);
        assert_eq!(
            state.terminal.active_session_id.as_deref(),
            Some("term-fixture")
        );
        state.terminal.input.text = "panel draft".into();
        state.terminal.center_input.text = "center right pane".into();
        let effects = update(&mut state, Action::TerminalCenterInputSubmit);
        assert!(matches!(
            effects.as_slice(),
            [Effect::TerminalInput { session_id, data }]
                if session_id == "term-split-fixture-2" && data == "center right pane\r"
        ));
        update(&mut state, Action::TerminalInputSent);
        assert_eq!(state.terminal.input.text, "panel draft");
        let effects = update(
            &mut state,
            Action::TerminalFocusPane {
                session_id: "term-center-fixture".into(),
                center: true,
            },
        );
        assert_eq!(
            state
                .terminal
                .pane_active
                .get("term-center-fixture")
                .map(String::as_str),
            Some("term-center-fixture")
        );
        assert!(
            effects
                .iter()
                .all(|effect| !matches!(effect, Effect::TerminalInput { .. }))
        );
        assert_eq!(
            state.terminal.active_session_id.as_deref(),
            Some("term-fixture")
        );
        let effects = update(
            &mut state,
            Action::TerminalClosePane("term-split-fixture-2".into()),
        );
        assert!(effects.iter().any(
            |effect| matches!(effect, Effect::TerminalKill { session_id } if session_id == "term-split-fixture-2")
        ));
        let tab = state
            .shell
            .center_tabs
            .iter()
            .find(|tab| tab.id == "center-terminal")
            .expect("center tab");
        assert_eq!(tab.ref_id.as_deref(), Some("term-center-fixture"));
        assert_eq!(state.terminal.panel_sessions().count(), 2);
        assert_eq!(state.terminal.sessions.len(), 3);
        assert_eq!(
            state.terminal.active_session_id.as_deref(),
            Some("term-fixture")
        );
    }

    #[test]
    fn r4b_terminal_split_scene_renders_two_panes_and_measures_resize() {
        let mut state = AppState::new(None, None);
        scenes::scene_terminal_split(&mut state);
        let mut rt = runtime(state, 1280.0, 800.0);
        for key in [
            "center-terminal-split-body",
            "center-terminal-pane-term-center-fixture",
            "center-terminal-pane-term-center-fixture-screen",
            "center-terminal-pane-term-center-fixture-line-0",
            "center-terminal-pane-term-center-fixture-maximize",
            "center-terminal-pane-term-center-fixture-close",
            "center-terminal-pane-term-split-fixture-2",
            "center-terminal-pane-term-split-fixture-2-screen",
            "center-terminal-pane-term-split-fixture-2-line-1",
            "center-terminal-pane-term-split-fixture-2-maximize",
            "center-terminal-pane-term-split-fixture-2-close",
            "center-terminal-input",
            "center-terminal-send",
        ] {
            assert!(rt.find(key).is_some(), "split scene key missing: {key}");
        }
        assert!(rt.find("center-terminal-screen").is_none());
        rt.frame(0.0);
        let left = rect(&rt, "center-terminal-pane-term-center-fixture-screen");
        let right = rect(&rt, "center-terminal-pane-term-split-fixture-2-screen");
        assert!(left[0] < right[0], "left pane precedes right pane");
        assert!((left[2] - right[2]).abs() < 2.0, "equal split widths");
        assert!((left[1] - right[1]).abs() < 2.0, "aligned split tops");
        assert!(
            rt.state
                .terminal
                .pane_rects
                .contains_key("term-center-fixture")
        );
        assert!(
            rt.state
                .terminal
                .pane_rects
                .contains_key("term-split-fixture-2")
        );
        assert!(
            rt.state
                .terminal
                .pane_viewports
                .contains_key("term-split-fixture-2")
        );
        assert!(rt.state.terminal.pane_viewports["term-center-fixture"].0 != 48);
    }

    #[test]
    fn r4b_terminal_free_layout_drag_clamps_and_preserves_other_panes_on_split() {
        let mut state = AppState::new(Some("http://127.0.0.1:1".into()), None);
        scenes::scene_terminal_split(&mut state);
        let tab = "term-center-fixture";
        update(
            &mut state,
            Action::TerminalSetLayoutMode {
                tab_id: tab.into(),
                mode: PaneLayoutMode::Free,
            },
        );
        assert_eq!(state.terminal.layout_mode(tab), PaneLayoutMode::Free);
        let rects = state.terminal.free_rects_for_tab(tab);
        assert!((rects["term-center-fixture"].w - 0.5).abs() < 0.001);
        assert!((rects["term-split-fixture-2"].x - 0.5).abs() < 0.001);
        update(
            &mut state,
            Action::TerminalSplitLayoutMeasured {
                tab_id: tab.into(),
                rect: [0.0, 0.0, 800.0, 400.0],
            },
        );
        // Move the right pane left: clamped inside the host, left pane untouched.
        update(
            &mut state,
            Action::TerminalFreeDragStart {
                tab_id: tab.into(),
                pane_id: "term-split-fixture-2".into(),
                edge: "move".into(),
            },
        );
        update(
            &mut state,
            Action::TerminalFreeDragMove { dx: -80.0, dy: 0.0 },
        );
        update(&mut state, Action::TerminalFreeDragEnd);
        let rects = state.terminal.free_rects_for_tab(tab);
        assert!((rects["term-split-fixture-2"].x - 0.4).abs() < 0.001);
        assert!((rects["term-center-fixture"].x).abs() < 0.001);
        // West edge + east overflow clamps width to the 200px minimum and keeps
        // the right edge anchored while the left edge moves with the pointer.
        update(
            &mut state,
            Action::TerminalFreeDragStart {
                tab_id: tab.into(),
                pane_id: "term-split-fixture-2".into(),
                edge: "w".into(),
            },
        );
        update(
            &mut state,
            Action::TerminalFreeDragMove { dx: 400.0, dy: 0.0 },
        );
        let rects = state.terminal.free_rects_for_tab(tab);
        let right = rects["term-split-fixture-2"];
        assert!((right.w - 0.25).abs() < 0.001, "{right:?}");
        assert!((right.x - 0.65).abs() < 0.001, "{right:?}");
        // North edge clamps height to 120px and cannot leave the host.
        update(
            &mut state,
            Action::TerminalFreeDragStart {
                tab_id: tab.into(),
                pane_id: "term-split-fixture-2".into(),
                edge: "n".into(),
            },
        );
        update(
            &mut state,
            Action::TerminalFreeDragMove {
                dx: 0.0,
                dy: 1000.0,
            },
        );
        let rects = state.terminal.free_rects_for_tab(tab);
        let right = rects["term-split-fixture-2"];
        assert!((right.h - 0.3).abs() < 0.001, "{right:?}");
        assert!((right.y - 0.7).abs() < 0.001, "{right:?}");
        update(&mut state, Action::TerminalFreeDragEnd);
        // Free-mode split only halves the focused pane; its neighbor keeps its
        // geometry and the new PTY session becomes the focused center pane.
        update(
            &mut state,
            Action::TerminalAutoLayout { tab_id: tab.into() },
        );
        update(
            &mut state,
            Action::TerminalSetLayoutMode {
                tab_id: tab.into(),
                mode: PaneLayoutMode::Free,
            },
        );
        update(
            &mut state,
            Action::TerminalSplitSession {
                direction: "right".into(),
            },
        );
        update(
            &mut state,
            Action::TerminalSessionCreated(TerminalSessionInfo {
                session_id: "term-free-new".into(),
                shell: "powershell".into(),
                cwd: "E:/workspaces/adlo-demo".into(),
                cols: 48,
                rows: 32,
                running: true,
                exit_code: None,
            }),
        );
        assert_eq!(state.terminal.active_pane_for_tab(tab), "term-free-new");
        let rects = state.terminal.free_rects_for_tab(tab);
        assert!(
            (rects["term-center-fixture"].x).abs() < 0.001
                && (rects["term-center-fixture"].w - 0.5).abs() < 0.001
        );
        assert!((rects["term-split-fixture-2"].x - 0.5).abs() < 0.001);
        assert!((rects["term-split-fixture-2"].w - 0.25).abs() < 0.001);
        assert!((rects["term-free-new"].x - 0.75).abs() < 0.001);
        assert!((rects["term-free-new"].w - 0.25).abs() < 0.001);
    }

    #[test]
    fn r4b_terminal_equal_divider_drag_clamps_nested_ratios_and_auto_resets() {
        let mut state = AppState::new(Some("http://127.0.0.1:1".into()), None);
        scenes::scene_terminal_split(&mut state);
        let tab = "term-center-fixture";
        update(
            &mut state,
            Action::TerminalSplitLayoutMeasured {
                tab_id: tab.into(),
                rect: [0.0, 0.0, 800.0, 400.0],
            },
        );
        update(
            &mut state,
            Action::TerminalSetSplitRatio {
                tab_id: tab.into(),
                path: String::new(),
                ratio: 0.9,
            },
        );
        let PaneNode::Split { ratio, .. } = state.terminal.tab_layouts[tab].clone() else {
            panic!("expected split layout");
        };
        assert!((ratio - 0.75).abs() < 0.001, "clamped to max {ratio}");
        update(
            &mut state,
            Action::TerminalSetSplitRatio {
                tab_id: tab.into(),
                path: String::new(),
                ratio: 0.01,
            },
        );
        let PaneNode::Split { ratio, .. } = state.terminal.tab_layouts[tab].clone() else {
            panic!("expected split layout");
        };
        assert!((ratio - 0.25).abs() < 0.001, "clamped to min {ratio}");

        let nested = PaneNode::Split {
            orientation: PaneOrientation::Row,
            ratio: 0.4,
            first: Box::new(PaneNode::Leaf("term-center-fixture".into())),
            second: Box::new(PaneNode::Split {
                orientation: PaneOrientation::Column,
                ratio: 0.5,
                first: Box::new(PaneNode::Leaf("nested-a".into())),
                second: Box::new(PaneNode::Leaf("nested-b".into())),
            }),
        };
        state.terminal.tab_layouts.insert(tab.into(), nested);
        update(
            &mut state,
            Action::TerminalSetSplitRatio {
                tab_id: tab.into(),
                path: "1".into(),
                ratio: 0.99,
            },
        );
        let Some(PaneNode::Split { second, .. }) = state.terminal.tab_layouts.get(tab) else {
            panic!("expected split layout");
        };
        let PaneNode::Split { ratio, .. } = **second else {
            panic!("expected nested split");
        };
        assert!((ratio - 0.7).abs() < 0.001, "column clamp {ratio}");
        // Free rect edits disappear when auto layout restores an even tree.
        update(
            &mut state,
            Action::TerminalSetLayoutMode {
                tab_id: tab.into(),
                mode: PaneLayoutMode::Free,
            },
        );
        assert!(state.terminal.free_pane_rects.contains_key(tab));
        update(
            &mut state,
            Action::TerminalAutoLayout { tab_id: tab.into() },
        );
        assert_eq!(state.terminal.layout_mode(tab), PaneLayoutMode::Equal);
        assert!(!state.terminal.free_pane_rects.contains_key(tab));
        let Some(PaneNode::Split { ratio, second, .. }) = state.terminal.tab_layouts.get(tab)
        else {
            panic!("expected split layout");
        };
        assert!((*ratio - 0.5).abs() < 0.001);
        let PaneNode::Split { ratio, .. } = **second else {
            panic!("expected nested split");
        };
        assert!((ratio - 0.5).abs() < 0.001);
    }

    #[test]
    fn r4b_terminal_layout_controls_switch_modes_and_drag_real_dividers_and_handles() {
        let mut state = AppState::new(None, None);
        scenes::scene_terminal_split(&mut state);
        let tab = "term-center-fixture";
        let mut rt = runtime(state, 1280.0, 800.0);
        rt.frame(0.0);
        assert!(rt.find("center-terminal-layout-free").is_some());
        assert!(rt.find("center-terminal-auto-layout").is_some());
        assert!(rt.find("center-terminal-divider-root").is_some());
        let (x, y) = rt
            .find("center-terminal-divider-root")
            .expect("root divider");
        let before = rt.state.terminal.tab_layouts[tab].clone();
        rt.pointer_down(x, y);
        rt.pointer_move(x + 48.0, y);
        rt.pointer_up(x + 48.0, y);
        rt.frame(0.0);
        let PaneNode::Split { ratio, .. } = rt.state.terminal.tab_layouts[tab].clone() else {
            panic!("expected split layout");
        };
        assert!(ratio > 0.5, "divider drag changed ratio: {before:?}");
        click(&mut rt, "center-terminal-layout-free");
        rt.frame(0.0);
        assert_eq!(rt.state.terminal.layout_mode(tab), PaneLayoutMode::Free);
        assert!(rt.find("center-terminal-split-dividers").is_none());
        for suffix in [
            "move-handle",
            "resize-n",
            "resize-s",
            "resize-e",
            "resize-w",
            "resize-nw",
            "resize-ne",
            "resize-sw",
            "resize-se",
        ] {
            assert!(
                rt.find(&format!(
                    "center-terminal-pane-term-split-fixture-2-{suffix}"
                ))
                .is_some(),
                "free handle missing: {suffix}"
            );
        }
        assert!(
            rt.state
                .terminal
                .split_rects
                .get(tab)
                .is_some_and(|rect| rect[2] > 100.0 && rect[3] > 100.0)
        );
        let before = rect(&rt, "center-terminal-pane-term-split-fixture-2");
        let (hx, hy) = rt
            .find("center-terminal-pane-term-split-fixture-2-move-handle")
            .expect("move handle");
        rt.pointer_down(hx, hy);
        rt.pointer_move(hx - 100.0, hy);
        rt.pointer_up(hx - 100.0, hy);
        rt.frame(0.0);
        let after = rect(&rt, "center-terminal-pane-term-split-fixture-2");
        assert!(
            (after[0] - (before[0] - 100.0)).abs() < 2.0,
            "pane moved in free layout: {before:?} -> {after:?}"
        );
        click(&mut rt, "center-terminal-auto-layout");
        rt.frame(0.0);
        assert_eq!(rt.state.terminal.layout_mode(tab), PaneLayoutMode::Equal);
        assert!(rt.find("center-terminal-divider-root").is_some());
        assert!(
            rt.find("center-terminal-pane-term-split-fixture-2-move-handle")
                .is_none()
        );
        click(&mut rt, "center-terminal-more");
        rt.frame(0.0);
        assert!(rt.find("center-terminal-more-menu").is_some());
        click(&mut rt, "center-terminal-more-pane-borders");
        rt.frame(0.0);
        assert!(!rt.state.terminal.display.show_pane_borders);
        assert!(rt.find("center-terminal-divider-root").is_none());
        click(&mut rt, "center-terminal-more-pane-borders");
        rt.frame(0.0);
        assert!(rt.state.terminal.display.show_pane_borders);
        assert!(rt.find("center-terminal-divider-root").is_some());
    }

    #[test]
    fn r4b_add_pane_button_hover_tooltip_pointer_quadrants_and_explicit_host() {
        let mut state = AppState::new(Some("http://127.0.0.1:1".into()), None);
        scenes::scene_terminal_split(&mut state);
        let mut rt = runtime(state, 1280.0, 800.0);
        let [bx, by, bw, bh] = rect(&rt, "center-terminal-add-pane");
        assert_eq!(
            crate::features::terminal::view::split_direction_at(bw * 0.5, bh * 0.5, bw, bh),
            "right",
            "the dead-center of the add-pane button falls back to a right split"
        );
        assert_eq!(
            crate::features::terminal::view::split_direction_at(
                bw * 0.5 - 4.0,
                bh * 0.5 - 4.0,
                bw,
                bh
            ),
            "left",
            "horizontal and vertical offsets tie toward the horizontal direction"
        );
        rt.pointer_move(bx + bw * 0.15, by + bh * 0.5);
        rt.frame(0.0);
        assert_eq!(
            rt.state
                .terminal
                .add_pane_hover
                .as_ref()
                .map(|(prefix, direction, _)| (prefix.as_str(), direction.as_str())),
            Some(("center-terminal", "left"))
        );
        let tooltip = rt.find("center-terminal-add-pane-tooltip");
        assert!(
            tooltip.is_some(),
            "left hover should show the split tooltip"
        );
        rt.pointer_move(10.0, 300.0);
        rt.frame(0.0);
        assert!(rt.state.terminal.add_pane_hover.is_none());
        assert!(rt.find("center-terminal-add-pane-tooltip").is_none());

        let px = bx + bw * 0.85;
        let py = by + bh * 0.5;
        rt.pointer_down(px, py);
        rt.pointer_up(px, py);
        rt.frame(0.0);
        let pending = rt
            .state
            .terminal
            .split_pending
            .as_ref()
            .expect("pointer click should start a split");
        assert_eq!(pending.host, "center-terminal");
        assert_eq!(pending.direction, "right");
        assert_eq!(pending.tab_id, "term-center-fixture");
        assert!(rt.state.terminal.creating);
        assert!(!rt.state.terminal.center_create_pending);
        assert!(rt.find("center-terminal-add-pane-menu").is_none());

        let effects = update(
            &mut rt.state,
            Action::TerminalSessionCreated(TerminalSessionInfo {
                session_id: "term-four-dir".into(),
                shell: "powershell".into(),
                cwd: "E:/workspaces/adlo-demo".into(),
                cols: 48,
                rows: 32,
                running: true,
                exit_code: None,
            }),
        );
        assert!(effects.iter().any(
            |effect| matches!(effect, Effect::TerminalSnapshot { session_id } if session_id == "term-four-dir")
        ));
        assert_eq!(
            rt.state.terminal.tab_panes.get("term-center-fixture"),
            Some(&vec![
                "term-center-fixture".to_string(),
                "term-split-fixture-2".to_string(),
                "term-four-dir".to_string()
            ])
        );
        assert_eq!(
            rt.state
                .terminal
                .pane_active
                .get("term-center-fixture")
                .map(String::as_str),
            Some("term-four-dir")
        );

        let mut state = AppState::new(Some("http://127.0.0.1:1".into()), None);
        scenes::scene_terminal_split(&mut state);
        let effects = update(
            &mut state,
            Action::TerminalSplitSessionAt {
                direction: "down".into(),
                center: false,
            },
        );
        assert!(matches!(
            effects.as_slice(),
            [Effect::TerminalCreate { shell: Some(shell), .. }] if shell == "powershell"
        ));
        let pending = state.terminal.split_pending.as_ref().unwrap();
        assert_eq!(pending.host, "terminal");
        assert_eq!(pending.direction, "down");
        assert!(pending.tab_id.starts_with("term-fixture"));
        assert!(!state.terminal.center_create_pending);
        assert!(
            update(
                &mut state,
                Action::TerminalSplitSessionAt {
                    direction: "down".into(),
                    center: true,
                }
            )
            .is_empty()
        );
    }

    #[test]
    fn r4b_add_pane_menu_keyboard_cycle_activate_escape_and_pointer_item() {
        let mut state = AppState::new(Some("http://127.0.0.1:1".into()), None);
        scenes::scene_terminal_split(&mut state);
        let mut rt = runtime(state, 1280.0, 800.0);
        focus(&mut rt, "center-terminal-add-pane");
        press(&mut rt, rune::Key::Enter);
        assert!(rt.find("center-terminal-add-pane-menu").is_some());
        for direction in ["up", "down", "left", "right"] {
            assert!(
                rt.find(&format!("center-terminal-add-pane-{direction}"))
                    .is_some()
            );
        }
        assert_eq!(
            focused_key(&rt).as_deref(),
            Some("center-terminal-add-pane-up")
        );
        press(&mut rt, rune::Key::Down);
        assert_eq!(
            focused_key(&rt).as_deref(),
            Some("center-terminal-add-pane-down")
        );
        press(&mut rt, rune::Key::Down);
        assert_eq!(
            focused_key(&rt).as_deref(),
            Some("center-terminal-add-pane-left")
        );
        press(&mut rt, rune::Key::Escape);
        assert!(rt.find("center-terminal-add-pane-menu").is_none());
        assert_eq!(
            focused_key(&rt).as_deref(),
            Some("center-terminal-add-pane")
        );
        assert!(rt.state.terminal.split_pending.is_none());

        press(&mut rt, rune::Key::Enter);
        press(&mut rt, rune::Key::Down);
        press(&mut rt, rune::Key::Enter);
        let pending = rt
            .state
            .terminal
            .split_pending
            .as_ref()
            .expect("Enter on a menu item should split");
        assert_eq!(pending.host, "center-terminal");
        assert_eq!(pending.direction, "down");
        assert!(rt.find("center-terminal-add-pane-menu").is_none());
        // Live Pane creation resolves over later frames; keep the trigger
        // focused across that idle stretch before the PTY arrives.
        rt.frame(0.0);
        rt.frame(0.0);
        assert_eq!(
            focused_key(&rt).as_deref(),
            Some("center-terminal-add-pane"),
            "focus stays on the trigger while the new pane is starting"
        );
        update(
            &mut rt.state,
            Action::TerminalSessionCreated(TerminalSessionInfo {
                session_id: "term-menu-down".into(),
                shell: "powershell".into(),
                cwd: "E:/workspaces/adlo-demo".into(),
                cols: 48,
                rows: 32,
                running: true,
                exit_code: None,
            }),
        );
        rt.frame(0.0);
        rt.frame(0.0);
        assert_eq!(
            focused_key(&rt).as_deref(),
            Some("center-terminal-add-pane"),
            "after the new pane mounts, focus returns to the add-pane button"
        );
        assert!(rt.state.terminal.add_pane_focus_pending.is_none());

        let mut state = AppState::new(Some("http://127.0.0.1:1".into()), None);
        scenes::scene_terminal_split(&mut state);
        let mut rt = runtime(state, 1280.0, 800.0);
        focus(&mut rt, "center-terminal-add-pane");
        press(&mut rt, rune::Key::Enter);
        click(&mut rt, "center-terminal-add-pane-left");
        let pending = rt.state.terminal.split_pending.as_ref().unwrap();
        assert_eq!(pending.host, "center-terminal");
        assert_eq!(pending.direction, "left");
        assert!(rt.find("center-terminal-add-pane-menu").is_none());
    }

    #[test]
    fn r4b_add_pane_shortcuts_require_terminal_focus_and_skip_composer() {
        let mut state = AppState::new(Some("http://127.0.0.1:1".into()), None);
        scenes::scene_terminal_split(&mut state);
        let mut rt = runtime(state, 1280.0, 800.0);
        click(&mut rt, "center-terminal-pane-term-split-fixture-2-screen");
        assert_eq!(
            focused_key(&rt).as_deref(),
            Some("center-terminal-pane-term-split-fixture-2-screen")
        );
        rt.key(rune::KeyEvent {
            key: rune::Key::Left,
            mods: rune::Mods {
                alt: true,
                shift: true,
                ..Default::default()
            },
        });
        rt.frame(0.0);
        let pending = rt
            .state
            .terminal
            .split_pending
            .as_ref()
            .expect("Alt+Shift+Left should split from a focused terminal pane");
        assert_eq!(pending.host, "center-terminal");
        assert_eq!(pending.direction, "left");
        assert_eq!(pending.active_pane, "term-split-fixture-2");

        let mut state = AppState::new(Some("http://127.0.0.1:1".into()), None);
        scenes::scene_terminal_split(&mut state);
        let mut rt = runtime(state, 1280.0, 800.0);
        click(&mut rt, "center-terminal-input");
        rt.key(rune::KeyEvent {
            key: rune::Key::Left,
            mods: rune::Mods {
                alt: true,
                shift: true,
                ..Default::default()
            },
        });
        rt.frame(0.0);
        assert!(
            rt.state.terminal.split_pending.is_none(),
            "the composer must receive Alt+Shift+Left without splitting"
        );
        assert!(!rt.state.terminal.creating);

        let mut state = AppState::new(Some("http://127.0.0.1:1".into()), None);
        scenes::scene_terminal_split(&mut state);
        let mut rt = runtime(state, 1280.0, 800.0);
        focus(&mut rt, "center-terminal-add-pane");
        press(&mut rt, rune::Key::Up);
        let pending = rt
            .state
            .terminal
            .split_pending
            .as_ref()
            .expect("ArrowUp on the focused add-pane button should split directly");
        assert_eq!(pending.direction, "up");
        assert_eq!(pending.host, "center-terminal");
        assert!(rt.find("center-terminal-add-pane-menu").is_none());
    }

    #[test]
    fn r4b_layout_card_modes_select_swap_revert_and_auto_close() {
        let mut state = AppState::new(None, None);
        scenes::scene_terminal_split(&mut state);
        let tab = "term-center-fixture";
        let mut rt = runtime(state, 1280.0, 800.0);

        assert!(rt.find("center-terminal-custom-layout").is_some());
        assert!(rt.find("center-terminal-layout-card").is_none());
        click(&mut rt, "center-terminal-custom-layout");
        rt.frame(0.0);

        assert!(rt.state.terminal.layout_card.open_center);
        assert!(rt.find("center-terminal-layout-card").is_some());
        assert!(rt.find("center-terminal-layout-card-minimap").is_some());
        assert!(rt.find("center-terminal-layout-card-swap").is_some());
        assert!(rt.find("center-terminal-layout-card-close").is_some());
        assert!(
            rt.find("center-terminal-layout-card-tile-term-center-fixture")
                .is_some()
        );
        assert!(
            rt.find("center-terminal-layout-card-tile-term-split-fixture-2")
                .is_some()
        );
        assert!(rt.find("center-terminal-layout-card-actions").is_none());
        assert!(rt.find("center-terminal-layout-card-confirm").is_none());

        let minimap = rect(&rt, "center-terminal-layout-card-minimap");
        assert_eq!(
            rt.state.terminal.layout_card.rect.map(|rect| (
                rect[0].round(),
                rect[1].round(),
                rect[2].round(),
                rect[3].round()
            )),
            Some((
                minimap[0].round(),
                minimap[1].round(),
                minimap[2].round(),
                minimap[3].round()
            ))
        );
        assert!(
            (minimap[2] - 194.0).abs() <= 1.5,
            "minimap width {minimap:?}"
        );
        let card = rect(&rt, "center-terminal-layout-card");
        let toolbar = rect(&rt, "center-terminal-toolbar");
        assert!(
            (card[0] - toolbar[0]).abs() <= 1.5,
            "the center card anchors to the toolbar left edge: card {card:?}, toolbar {toolbar:?}"
        );
        assert!(
            card[1] >= toolbar[1] + toolbar[3],
            "card sits below the toolbar"
        );

        click(&mut rt, "center-terminal-layout-card-swap");
        rt.frame(0.0);
        assert!(rt.state.terminal.layout_card.swap_mode);
        assert!(rt.find("center-terminal-layout-card-actions").is_some());
        assert!(rt.find("center-terminal-layout-card-confirm").is_some());
        assert!(rt.find("center-terminal-layout-card-revert").is_some());
        assert!(rt.find("center-terminal-layout-card-cancel").is_some());
        assert!(rt.find("center-terminal-layout-card-swap").is_none());

        let tile_key = "center-terminal-layout-card-tile-term-split-fixture-2";
        let tile_fill = rt
            .elements()
            .into_iter()
            .find(|element| element.key.as_deref() == Some(tile_key))
            .and_then(|element| element.effective_fill)
            .expect("the second tile paints its pane identity color");
        click(
            &mut rt,
            "center-terminal-layout-card-tile-term-center-fixture",
        );
        click(
            &mut rt,
            "center-terminal-layout-card-tile-term-split-fixture-2",
        );
        assert_eq!(
            rt.elements()
                .into_iter()
                .find(|element| element.key.as_deref() == Some(tile_key))
                .and_then(|element| element.effective_fill),
            Some(tile_fill),
            "hovering or selecting a tile keeps its pane identity color"
        );
        assert_eq!(
            rt.state.terminal.layout_card.selected,
            vec![
                "term-center-fixture".to_string(),
                "term-split-fixture-2".to_string()
            ]
        );
        click(&mut rt, "center-terminal-layout-card-confirm");
        rt.frame(0.0);
        match rt.state.terminal.tab_layouts.get(tab) {
            Some(PaneNode::Split { first, second, .. }) => {
                assert_eq!(
                    first.as_ref(),
                    &PaneNode::Leaf("term-split-fixture-2".into())
                );
                assert_eq!(
                    second.as_ref(),
                    &PaneNode::Leaf("term-center-fixture".into())
                );
            }
            other => panic!("expected swapped equal tree, got {other:?}"),
        }
        assert_eq!(
            rt.state.terminal.tab_panes.get(tab),
            Some(&vec![
                "term-split-fixture-2".to_string(),
                "term-center-fixture".to_string()
            ])
        );
        assert_eq!(rt.state.terminal.layout_card.history.len(), 1);
        assert!(rt.state.terminal.layout_card.selected.is_empty());

        click(&mut rt, "center-terminal-layout-card-revert");
        rt.frame(0.0);
        match rt.state.terminal.tab_layouts.get(tab) {
            Some(PaneNode::Split { first, second, .. }) => {
                assert_eq!(
                    first.as_ref(),
                    &PaneNode::Leaf("term-center-fixture".into())
                );
                assert_eq!(
                    second.as_ref(),
                    &PaneNode::Leaf("term-split-fixture-2".into())
                );
            }
            other => panic!("expected reverted equal tree, got {other:?}"),
        }
        assert!(rt.state.terminal.layout_card.history.is_empty());

        click(&mut rt, "center-terminal-layout-card-cancel");
        rt.frame(0.0);
        assert!(!rt.state.terminal.layout_card.swap_mode);
        assert!(rt.find("center-terminal-layout-card-actions").is_none());
        assert!(rt.find("center-terminal-layout-card-swap").is_some());
        assert!(rt.state.terminal.layout_card.open_center);

        click(&mut rt, "center-terminal-layout-card-close");
        rt.frame(0.0);
        assert!(!rt.state.terminal.layout_card.open_center);
        assert!(rt.find("center-terminal-layout-card").is_none());

        click(&mut rt, "center-terminal-layout-free");
        rt.frame(0.0);
        assert_eq!(rt.state.terminal.layout_mode(tab), PaneLayoutMode::Free);
        assert!(!rt.state.terminal.layout_card.open_center);
        assert!(rt.find("center-terminal-layout-card").is_none());
        assert!(rt.find("center-terminal-custom-layout").is_none());
        assert!(
            rt.find("center-terminal-pane-term-center-fixture-move-handle")
                .is_some()
        );

        click(&mut rt, "center-terminal-auto-layout");
        rt.frame(0.0);
        assert_eq!(rt.state.terminal.layout_mode(tab), PaneLayoutMode::Equal);
        assert!(rt.find("center-terminal-custom-layout").is_some());
        assert!(rt.find("center-terminal-layout-card").is_none());
        assert!(
            rt.find("center-terminal-pane-term-center-fixture-move-handle")
                .is_none()
        );

        click(&mut rt, "center-terminal-custom-layout");
        rt.frame(0.0);
        assert!(rt.state.terminal.layout_card.open_center);
        click(&mut rt, "center-terminal-layout-card-scrim");
        rt.frame(0.0);
        assert!(
            !rt.state.terminal.layout_card.open_center,
            "clicking the scrim outside the card closes it"
        );
        assert!(rt.find("center-terminal-layout-card").is_none());
    }

    #[test]
    fn r4b_layout_card_opens_from_the_panel_toolbar_and_closes_on_scrim() {
        let mut state = AppState::new(None, None);
        scenes::scene_terminal_split(&mut state);
        state.shell.active_tool = ToolId::Terminal;
        state.terminal.active_session_id = Some("term-fixture".into());
        let mut rt = runtime(state, 1280.0, 800.0);

        assert!(rt.find("terminal-custom-layout").is_some());
        click(&mut rt, "terminal-custom-layout");
        rt.frame(0.0);
        assert!(rt.state.terminal.layout_card.open_panel);
        assert!(!rt.state.terminal.layout_card.open_center);
        assert!(rt.find("terminal-layout-card").is_some());
        assert!(rt.find("terminal-layout-card-minimap").is_some());
        assert!(
            rt.find("terminal-layout-card-close").is_some(),
            "panel card has its close action"
        );
        let minimap = rect(&rt, "terminal-layout-card-minimap");
        let toolbar = rect(&rt, "terminal-toolbar");
        let card = rect(&rt, "terminal-layout-card");
        assert!(
            (minimap[2] - 194.0).abs() <= 1.5,
            "panel minimap {minimap:?}"
        );
        assert!(
            (card[0] + card[2] - (toolbar[0] + toolbar[2])).abs() <= 1.5,
            "the panel card anchors to the toolbar right edge: card {card:?}, toolbar {toolbar:?}"
        );
        click(&mut rt, "terminal-layout-card-scrim");
        rt.frame(0.0);
        assert!(!rt.state.terminal.layout_card.open_panel);
        assert!(rt.find("terminal-layout-card").is_none());
    }

    #[test]
    fn r4b_layout_card_drag_swaps_and_click_is_suppressed() {
        let mut state = AppState::new(None, None);
        scenes::scene_terminal_split(&mut state);
        let tab = "term-center-fixture";
        let mut rt = runtime(state, 1280.0, 800.0);
        click(&mut rt, "center-terminal-custom-layout");
        rt.frame(0.0);

        let (x1, y1) = rt
            .find("center-terminal-layout-card-tile-term-center-fixture")
            .expect("first tile");
        let (x2, y2) = rt
            .find("center-terminal-layout-card-tile-term-split-fixture-2")
            .expect("second tile");
        rt.pointer_down(x1, y1);
        rt.pointer_move(x2, y2);
        rt.frame(0.0);
        let drag = rt
            .state
            .terminal
            .layout_card
            .drag
            .as_ref()
            .expect("card drag tracks the pointer while moving");
        assert!(drag.active, "drag should cross the four pixel threshold");
        assert_eq!(
            rt.state.terminal.layout_card.drop_target.as_deref(),
            Some("term-split-fixture-2")
        );
        rt.pointer_up(x2, y2);
        rt.frame(0.0);
        match rt.state.terminal.tab_layouts.get(tab) {
            Some(PaneNode::Split { first, second, .. }) => {
                assert_eq!(
                    first.as_ref(),
                    &PaneNode::Leaf("term-split-fixture-2".into())
                );
                assert_eq!(
                    second.as_ref(),
                    &PaneNode::Leaf("term-center-fixture".into())
                );
            }
            other => panic!("expected dragged tile swap, got {other:?}"),
        }
        assert_eq!(rt.state.terminal.layout_card.history.len(), 1);
        assert!(rt.state.terminal.layout_card.selected.is_empty());
        assert!(rt.state.terminal.layout_card.drag.is_none());
        assert!(rt.state.terminal.layout_card.drop_target.is_none());

        // A drag must not also act as a tile click in swap mode.
        click(&mut rt, "center-terminal-layout-card-swap");
        rt.frame(0.0);
        assert!(
            rt.state.terminal.layout_card.history.is_empty(),
            "entering swap mode starts a new swap history"
        );
        let (x1, y1) = rt
            .find("center-terminal-layout-card-tile-term-center-fixture")
            .expect("first tile after swap");
        let (x2, y2) = rt
            .find("center-terminal-layout-card-tile-term-split-fixture-2")
            .expect("second tile after swap");
        rt.pointer_down(x1, y1);
        rt.pointer_move(x2, y2);
        rt.frame(0.0);
        rt.pointer_up(x2, y2);
        rt.frame(0.0);
        assert_eq!(
            rt.state.terminal.layout_card.history.len(),
            0,
            "dragging in swap mode does not perform a second swap"
        );
        match rt.state.terminal.tab_layouts.get(tab) {
            Some(PaneNode::Split { first, second, .. }) => {
                assert_eq!(
                    first.as_ref(),
                    &PaneNode::Leaf("term-split-fixture-2".into())
                );
                assert_eq!(
                    second.as_ref(),
                    &PaneNode::Leaf("term-center-fixture".into())
                );
            }
            other => panic!("expected single dragged tile swap, got {other:?}"),
        }
    }

    #[test]
    fn r4b_layout_card_labels_commit_clamp_cancel_and_close() {
        let mut state = AppState::new(None, None);
        scenes::scene_terminal_split(&mut state);
        let mut rt = runtime(state, 1280.0, 800.0);
        click(&mut rt, "center-terminal-custom-layout");
        rt.frame(0.0);

        let double_click = |rt: &mut rune::Runtime<AppState>, key: &str| {
            let (x, y) = rt.find(key).unwrap_or_else(|| panic!("missing key {key}"));
            rt.pointer_down(x, y);
            rt.pointer_up(x, y);
            rt.pointer_down(x, y);
            rt.pointer_up(x, y);
            rt.frame(0.0);
        };

        double_click(
            &mut rt,
            "center-terminal-layout-card-tile-term-center-fixture",
        );
        assert_eq!(
            rt.state.terminal.layout_card.editing.as_deref(),
            Some("term-center-fixture")
        );
        assert!(rt.find("center-terminal-layout-card-label-input").is_some());
        rt.update(|state, _| {
            state.terminal.layout_card.label = rune::TextEdit::new("Alpha");
        });
        focus(&mut rt, "center-terminal-layout-card-label-input");
        press(&mut rt, rune::Key::Enter);
        rt.frame(0.0);
        assert_eq!(
            rt.state.terminal.pane_label("term-center-fixture"),
            Some("A")
        );
        assert!(rt.state.terminal.layout_card.editing.is_none());
        assert!(rt.find("center-terminal-layout-card-label-input").is_none());

        double_click(
            &mut rt,
            "center-terminal-layout-card-tile-term-center-fixture",
        );
        rt.update(|state, _| {
            state.terminal.layout_card.label = rune::TextEdit::new("终B");
        });
        focus(&mut rt, "center-terminal-layout-card-label-input");
        press(&mut rt, rune::Key::Enter);
        rt.frame(0.0);
        assert_eq!(
            rt.state.terminal.pane_label("term-center-fixture"),
            Some("终")
        );

        double_click(
            &mut rt,
            "center-terminal-layout-card-tile-term-split-fixture-2",
        );
        assert_eq!(
            rt.state.terminal.layout_card.editing.as_deref(),
            Some("term-split-fixture-2")
        );
        rt.update(|state, _| {
            state.terminal.layout_card.label = rune::TextEdit::new("Ignored");
        });
        focus(&mut rt, "center-terminal-layout-card-label-input");
        assert_eq!(
            focused_key(&rt).as_deref(),
            Some("center-terminal-layout-card-label-input"),
            "the label input takes focus for keyboard editing"
        );
        press(&mut rt, rune::Key::Escape);
        rt.frame(0.0);
        assert!(
            rt.state.terminal.layout_card.editing.is_none(),
            "Escape cancels editing (open={}, focus={:?})",
            rt.state.terminal.layout_card.open_center,
            focused_key(&rt)
        );
        assert_eq!(rt.state.terminal.pane_label("term-split-fixture-2"), None);
        assert!(
            rt.state.terminal.layout_card.open_center,
            "Escape from the label input cancels editing without closing the card"
        );

        double_click(
            &mut rt,
            "center-terminal-layout-card-tile-term-split-fixture-2",
        );
        rt.update(|state, _| {
            state.terminal.layout_card.label = rune::TextEdit::new("Zed");
        });
        focus(&mut rt, "center-terminal-layout-card-label-input");
        click(&mut rt, "center-terminal-layout-card-close");
        rt.frame(0.0);
        assert_eq!(
            rt.state.terminal.pane_label("term-split-fixture-2"),
            Some("Z")
        );
        assert!(!rt.state.terminal.layout_card.open_center);
        assert!(rt.find("center-terminal-layout-card").is_none());
    }

    fn pane_layout_ui_state(state: &mut AppState) -> adlo_protocol::UiState {
        let effects = update(state, Action::TerminalPersistPaneLayout);
        effects
            .into_iter()
            .find_map(|effect| match effect {
                Effect::PersistUiState(ui) => Some(ui),
                _ => None,
            })
            .expect("layout change should persist the UI state")
    }

    fn restore_ui_state(ui: adlo_protocol::UiState) -> AppState {
        restore_ui_state_with_effects(ui).0
    }

    fn restore_ui_state_with_effects(ui: adlo_protocol::UiState) -> (AppState, Vec<Effect>) {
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

    fn session_fixture(id: &str) -> TerminalSessionInfo {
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

    #[test]
    fn r4b_pane_layouts_persist_equal_ratio_and_free_rects_and_hydrate() {
        let tab = "term-center-fixture";
        let second = "term-split-fixture-2";
        let mut state = AppState::new(Some("http://127.0.0.1:1".into()), None);
        scenes::scene_terminal_split(&mut state);
        update(
            &mut state,
            Action::TerminalSetSplitRatio {
                tab_id: tab.into(),
                path: String::new(),
                ratio: 0.4,
            },
        );
        let ui = pane_layout_ui_state(&mut state);
        let saved = &ui.shell.as_ref().unwrap()["terminal"]["paneLayouts"][tab];
        assert_eq!(saved["mode"], "equal");
        assert_eq!(saved["tree"]["kind"], "split");
        assert_eq!(saved["tree"]["orientation"], "row");
        assert!(saved["tree"]["ratio"].as_f64().unwrap() > 0.39);
        assert_eq!(saved["tree"]["first"]["paneId"], tab);
        assert_eq!(saved["tree"]["second"]["paneId"], second);
        assert_eq!(saved["freeRects"], serde_json::json!({}));

        let mut restored = restore_ui_state(ui);
        assert!(restored.terminal.tab_layouts.is_empty());
        restored
            .terminal
            .tab_panes
            .insert(tab.into(), vec![tab.to_string(), second.to_string()]);
        restored.terminal.hydrate_pane_layout(tab);
        assert_eq!(restored.terminal.layout_mode(tab), PaneLayoutMode::Equal);
        let PaneNode::Split { ratio, .. } = restored.terminal.tab_layouts[tab].clone() else {
            panic!("equal layout tree should hydrate");
        };
        assert!((ratio - 0.4).abs() < 0.001, "ratio restored: {ratio}");

        let mut free = AppState::new(Some("http://127.0.0.1:1".into()), None);
        scenes::scene_terminal_split(&mut free);
        update(
            &mut free,
            Action::TerminalSetSplitRatio {
                tab_id: tab.into(),
                path: String::new(),
                ratio: 0.4,
            },
        );
        update(
            &mut free,
            Action::TerminalSetLayoutMode {
                tab_id: tab.into(),
                mode: PaneLayoutMode::Free,
            },
        );
        free.terminal.free_pane_rects.insert(
            tab.into(),
            std::collections::BTreeMap::from([
                (
                    tab.to_string(),
                    crate::features::terminal::PaneRect {
                        x: 0.1,
                        y: 0.2,
                        w: 0.3,
                        h: 0.4,
                    },
                ),
                (
                    second.to_string(),
                    crate::features::terminal::PaneRect {
                        x: 0.4,
                        y: 0.6,
                        w: 0.5,
                        h: 0.4,
                    },
                ),
            ]),
        );
        let ui = pane_layout_ui_state(&mut free);
        let saved = &ui.shell.as_ref().unwrap()["terminal"]["paneLayouts"][tab];
        assert_eq!(saved["mode"], "free");
        assert_eq!(saved["tree"]["kind"], "split");
        assert!((saved["freeRects"][tab]["x"].as_f64().unwrap() - 0.1).abs() < 1e-5);
        assert!((saved["freeRects"][second]["y"].as_f64().unwrap() - 0.6).abs() < 1e-5);

        let mut restored = restore_ui_state(ui);
        restored
            .terminal
            .tab_panes
            .insert(tab.into(), vec![tab.to_string(), second.to_string()]);
        restored.terminal.hydrate_pane_layout(tab);
        assert_eq!(restored.terminal.layout_mode(tab), PaneLayoutMode::Free);
        let rects = restored.terminal.free_rects_for_tab(tab);
        assert_eq!(
            rects[tab],
            crate::features::terminal::PaneRect {
                x: 0.1,
                y: 0.2,
                w: 0.3,
                h: 0.4
            }
        );
        assert_eq!(
            rects[second],
            crate::features::terminal::PaneRect {
                x: 0.4,
                y: 0.6,
                w: 0.5,
                h: 0.4
            }
        );
        let PaneNode::Split { ratio, .. } = restored.terminal.tab_layouts[tab].clone() else {
            panic!("free layout keeps its equal tree");
        };
        assert!((ratio - 0.4).abs() < 0.001);
    }

    #[test]
    fn r4b_pane_layout_auto_grid_fallback_and_invalid_entries_are_filtered() {
        let raw = serde_json::json!({
            "paneLayouts": {
                "good": {"mode": "free", "tree": {"kind": "leaf", "paneId": "good"}, "freeRects": {"good": {"x": 0.1, "y": 0.1, "w": 0.5, "h": 0.5}}},
                "badValue": 7,
                "missingTree": {"mode": "equal"},
                "badRect": {"mode": "free", "tree": {"kind": "leaf", "paneId": "badRect"}, "freeRects": {"badRect": {"x": -0.1, "y": 0, "w": 1, "h": 1}}},
                "badTree": {"mode": "equal", "tree": {"kind": "split", "orientation": "row", "ratio": 2, "first": {"kind": "leaf", "paneId": "badTree"}, "second": {"kind": "leaf", "paneId": "x"}}, "freeRects": {}}
            }
        });
        let prefs: crate::features::terminal::TerminalPreferences =
            serde_json::from_value(raw).expect("paneLayouts deserialize");
        assert_eq!(prefs.pane_layouts.len(), 3);
        assert!(!prefs.pane_layouts.contains_key("badValue"));
        assert!(!prefs.pane_layouts.contains_key("missingTree"));
        assert!(prefs.pane_layouts.contains_key("badRect"));
        assert!(
            !prefs.pane_layouts["badRect"]
                .free_rects
                .contains_key("badRect")
        );
        assert!(prefs.pane_layouts["badTree"].tree.is_none());
        let mut state = AppState::new(None, None);
        state.terminal.restore_preferences(prefs);
        assert!(!state.terminal.saved_pane_layouts.contains_key("badValue"));
        assert!(
            !state
                .terminal
                .saved_pane_layouts
                .contains_key("missingTree")
        );
        assert!(state.terminal.saved_pane_layouts.contains_key("badRect"));
        assert!(state.terminal.saved_pane_layouts["badTree"].tree.is_none());
    }

    #[test]
    fn r4b_pane_layout_actions_persist_and_single_pane_hydrates_on_session_created() {
        let tab = "term-center-fixture";
        let mut state = AppState::new(Some("http://127.0.0.1:1".into()), None);
        scenes::scene_terminal_split(&mut state);
        let effects = update(
            &mut state,
            Action::TerminalSetLayoutMode {
                tab_id: tab.into(),
                mode: PaneLayoutMode::Free,
            },
        );
        let ui = effects
            .into_iter()
            .find_map(|effect| match effect {
                Effect::PersistUiState(ui) => Some(ui),
                _ => None,
            })
            .expect("switching to free layout persists");
        let saved = &ui.shell.as_ref().unwrap()["terminal"]["paneLayouts"][tab];
        assert_eq!(saved["mode"], "free");
        assert!(saved["freeRects"].get(tab).is_some());
        assert!(saved["freeRects"].get("term-split-fixture-2").is_some());

        let effects = update(
            &mut state,
            Action::TerminalAutoLayout { tab_id: tab.into() },
        );
        let ui = effects
            .into_iter()
            .find_map(|effect| match effect {
                Effect::PersistUiState(ui) => Some(ui),
                _ => None,
            })
            .expect("restoring the auto layout persists");
        let saved = &ui.shell.as_ref().unwrap()["terminal"]["paneLayouts"][tab];
        assert_eq!(saved["mode"], "equal");
        assert_eq!(saved["freeRects"], serde_json::json!({}));

        let mut single = AppState::new(Some("http://127.0.0.1:1".into()), None);
        scenes::scene_terminal(&mut single);
        let root = "term-fixture";
        update(
            &mut single,
            Action::TerminalSetLayoutMode {
                tab_id: root.into(),
                mode: PaneLayoutMode::Free,
            },
        );
        single.terminal.free_pane_rects.insert(
            root.into(),
            std::collections::BTreeMap::from([(
                root.to_string(),
                crate::features::terminal::PaneRect {
                    x: 0.25,
                    y: 0.25,
                    w: 0.75,
                    h: 0.75,
                },
            )]),
        );
        let ui = pane_layout_ui_state(&mut single);
        let mut restored = restore_ui_state(ui);
        update(
            &mut restored,
            Action::TerminalSessionCreated(session_fixture(root)),
        );
        assert_eq!(restored.terminal.layout_mode(root), PaneLayoutMode::Free);
        let rect = restored.terminal.free_rects_for_tab(root)[root];
        assert_eq!(
            rect,
            crate::features::terminal::PaneRect {
                x: 0.25,
                y: 0.25,
                w: 0.75,
                h: 0.75,
            }
        );
    }

    #[test]
    fn r4b_empty_directory_group_launcher_creates_in_the_group_workspace() {
        let mut offline = AppState::new(None, None);
        scenes::scene_terminal(&mut offline);
        let mut rt = runtime(offline, 1280.0, 800.0);
        let launcher = rect(&rt, "terminal-group-empty-0");
        let header = rect(&rt, "terminal-group-0");
        let tree = rect(&rt, "terminal-tabs");
        assert!((launcher[2] - tree[2]).abs() <= 1.0, "full-width launcher");
        assert!(
            (launcher[3] - 28.0).abs() <= 1.0,
            "launcher height {launcher:?}"
        );
        assert!(
            (launcher[1] - (header[1] + header[3])).abs() <= 1.0,
            "launcher sits directly under its header: header {header:?}, launcher {launcher:?}"
        );
        click(&mut rt, "terminal-group-empty-0");
        rt.frame(0.0);
        assert!(
            !rt.state.terminal.creating,
            "offline fixtures keep the launcher disabled instead of faking a session"
        );
        assert!(rt.state.terminal.sessions.len() == 2);

        let mut online = AppState::new(Some("http://127.0.0.1:1".into()), None);
        scenes::scene_terminal(&mut online);
        let mut rt = runtime(online, 1280.0, 800.0);
        click(&mut rt, "terminal-group-toggle-0");
        rt.frame(0.0);
        assert!(rt.state.terminal.collapsed_groups.contains("默认终端目录"));
        assert!(rt.find("terminal-group-empty-0").is_none());
        click(&mut rt, "terminal-group-toggle-0");
        rt.frame(0.0);
        assert!(rt.find("terminal-group-empty-0").is_some());

        click(&mut rt, "terminal-group-empty-0");
        rt.frame(0.0);
        assert!(
            rt.state.terminal.creating,
            "clicking the empty default group starts a terminal in its directory"
        );
        assert!(rt.state.terminal.split_pending.is_none());
        assert!(rt.state.terminal.preferred_workspace.is_none());
        assert!(
            !rt.state.terminal.collapsed_groups.contains("默认终端目录"),
            "creating expands the default group"
        );
        assert!(rt.find("terminal-rename-input").is_none());

        let second = WorkspaceMeta {
            id: "workspace-second".into(),
            path: "E:/workspaces/second".into(),
            root_path: "E:/workspaces/second".into(),
            name: "second".into(),
            created_at: 1,
            updated_at: 1,
            last_opened_at: 1,
        };
        let mut state = AppState::new(Some("http://127.0.0.1:1".into()), None);
        scenes::scene_terminal(&mut state);
        let demo = state.files.current.clone().expect("demo workspace");
        state.files.current = Some(second.clone());
        state.files.workspaces = vec![demo, second];
        let mut rt = runtime(state, 1280.0, 800.0);
        assert!(rt.find("terminal-group-empty-2").is_some());
        click(&mut rt, "terminal-group-empty-2");
        rt.frame(0.0);
        assert!(rt.state.terminal.creating);
        assert_eq!(
            rt.state.terminal.preferred_workspace.as_deref(),
            Some("workspace-second"),
            "a workspace group launcher starts in that workspace's directory"
        );
        assert!(rt.state.terminal.split_pending.is_none());
    }

    #[test]
    fn r4b_recent_clicked_pane_drives_kill_target_and_action_buttons_do_not_activate() {
        let mut state = AppState::new(Some("http://127.0.0.1:1".into()), None);
        scenes::scene_terminal_split(&mut state);
        let mut rt = runtime(state, 1280.0, 800.0);
        let tab = "term-center-fixture";
        assert_eq!(
            rt.state.terminal.pane_active.get(tab).map(String::as_str),
            Some("term-split-fixture-2"),
            "the split fixture starts with the right pane active"
        );

        click(&mut rt, "center-terminal-pane-term-center-fixture-maximize");
        rt.frame(0.0);
        assert_eq!(
            rt.state.terminal.maximized_pane.as_deref(),
            Some("term-center-fixture")
        );
        assert_eq!(
            rt.state.terminal.pane_active.get(tab).map(String::as_str),
            Some("term-split-fixture-2"),
            "maximizing another pane must not make it the kill target"
        );
        click(&mut rt, "center-terminal-pane-term-center-fixture-maximize");
        rt.frame(0.0);
        assert!(rt.state.terminal.maximized_pane.is_none());
        click(&mut rt, "center-terminal-pane-term-center-fixture-actions");
        rt.frame(0.0);
        assert_eq!(
            rt.state.terminal.pane_active.get(tab).map(String::as_str),
            Some("term-split-fixture-2"),
            "the pane action overlay is excluded from activation like the legacy capture handler"
        );

        click(&mut rt, "center-terminal-pane-term-center-fixture-screen");
        rt.frame(0.0);
        assert_eq!(
            rt.state.terminal.pane_active.get(tab).map(String::as_str),
            Some("term-center-fixture"),
            "clicking the other pane makes it the most recently clicked pane"
        );

        click(&mut rt, "center-terminal-more");
        rt.frame(0.0);
        assert!(rt.find("center-terminal-more-menu").is_some());
        click(&mut rt, "center-terminal-more-kill");
        rt.frame(0.0);
        let pending = rt
            .state
            .terminal
            .restarting
            .as_ref()
            .expect("kill process restarts the most recently clicked pane");
        assert_eq!(pending.old_session_id, "term-center-fixture");
        assert!(pending.center);
        assert!(
            rt.state.terminal.creating,
            "the kill action immediately starts the replacement shell"
        );
    }

    #[test]
    fn r4b_clicking_an_exited_pane_focuses_and_respawns_the_same_pane() {
        let mut state = AppState::new(Some("http://127.0.0.1:1".into()), None);
        scenes::scene_terminal_split(&mut state);
        if let Some(session) = state
            .terminal
            .sessions
            .iter_mut()
            .find(|session| session.session_id == "term-center-fixture")
        {
            session.running = false;
            session.exit_code = Some(1);
        }
        if let Some(snapshot) = state.terminal.snapshots.get_mut("term-center-fixture") {
            snapshot.running = false;
            snapshot.exit_code = Some(1);
        }
        let mut rt = runtime(state, 1280.0, 800.0);
        let tab = "term-center-fixture";
        assert!(
            rt.find("center-terminal-pane-term-center-fixture-exited")
                .is_some()
        );
        click(&mut rt, "center-terminal-pane-term-center-fixture-exited");
        rt.frame(0.0);
        assert_eq!(
            rt.state.terminal.pane_active.get(tab).map(String::as_str),
            Some("term-center-fixture")
        );
        let pending = rt
            .state
            .terminal
            .restarting
            .as_ref()
            .expect("clicking an exited pane creates a replacement shell");
        assert_eq!(pending.old_session_id, "term-center-fixture");
        assert!(pending.center);
        assert!(rt.state.terminal.creating);
        let effects = update(
            &mut rt.state,
            Action::TerminalSessionCreated(TerminalSessionInfo {
                session_id: "term-respawn".into(),
                shell: "powershell".into(),
                cwd: "E:/workspaces/adlo-demo".into(),
                cols: 48,
                rows: 32,
                running: true,
                exit_code: None,
            }),
        );
        assert!(
            effects
                .iter()
                .all(|effect| !matches!(effect, Effect::TerminalKill { .. })),
            "an already exited pane should not be killed again"
        );
        let respawned_tab = "term-respawn";
        assert_eq!(
            rt.state.terminal.tab_panes.get(respawned_tab),
            Some(&vec![
                "term-respawn".to_string(),
                "term-split-fixture-2".to_string()
            ]),
            "the replacement keeps the pane's position in the layout"
        );
        assert_eq!(
            rt.state
                .terminal
                .pane_active
                .get(respawned_tab)
                .map(String::as_str),
            Some("term-respawn")
        );
        assert_eq!(
            rt.state
                .shell
                .center_tabs
                .iter()
                .find(|tab| tab.id == "center-terminal")
                .and_then(|tab| tab.ref_id.as_deref()),
            Some("term-respawn"),
            "the center tab follows the renamed root pane"
        );
        assert!(!rt.state.terminal.creating);
        assert!(rt.state.terminal.restarting.is_none());

        let mut state = AppState::new(Some("http://127.0.0.1:1".into()), None);
        scenes::scene_terminal(&mut state);
        begin_panel_split_fixture(&mut state, "term-panel-exited");
        if let Some(session) = state
            .terminal
            .sessions
            .iter_mut()
            .find(|session| session.session_id == "term-panel-exited")
        {
            session.running = false;
            session.exit_code = Some(1);
        }
        if let Some(snapshot) = state.terminal.snapshots.get_mut("term-panel-exited") {
            snapshot.running = false;
            snapshot.exit_code = Some(1);
        }
        let mut rt = runtime(state, 1280.0, 800.0);
        assert!(rt.find("terminal-pane-term-panel-exited-exited").is_some());
        click(&mut rt, "terminal-pane-term-panel-exited-exited");
        rt.frame(0.0);
        assert_eq!(
            rt.state.terminal.active_session_id.as_deref(),
            Some("term-panel-exited")
        );
        let pending = rt
            .state
            .terminal
            .restarting
            .as_ref()
            .expect("the right panel respawns an exited pane on click");
        assert_eq!(pending.old_session_id, "term-panel-exited");
        assert!(!pending.center);
        assert!(rt.state.terminal.creating);
    }

    #[test]
    fn r4b_saved_terminal_tabs_restore_panel_and_center_with_layout_metadata() {
        let panel = "term-fixture";
        let panel_second = "term-fixture-2";
        let center = "term-center-fixture";
        let center_second = "term-split-fixture-2";
        let mut state = AppState::new(Some("http://127.0.0.1:1".into()), None);
        scenes::scene_terminal_split(&mut state);
        state
            .terminal
            .sessions
            .insert(2, session_fixture("term-third"));
        state.terminal.tab_panes.insert(
            panel.into(),
            vec![panel.to_string(), panel_second.to_string()],
        );
        state
            .terminal
            .pane_active
            .insert(panel.into(), panel_second.to_string());
        state.terminal.tab_layouts.insert(
            panel.into(),
            PaneNode::Split {
                orientation: PaneOrientation::Row,
                ratio: 0.5,
                first: Box::new(PaneNode::Leaf(panel.into())),
                second: Box::new(PaneNode::Leaf(panel_second.into())),
            },
        );
        state.terminal.active_session_id = Some(panel_second.into());
        state
            .terminal
            .session_titles
            .insert(panel.into(), "Build".into());
        state
            .terminal
            .session_titles
            .insert(center.into(), "Center".into());
        state
            .terminal
            .pane_labels
            .insert(panel_second.into(), "R".into());
        state.terminal.pane_labels.insert(center.into(), "C".into());
        state.terminal.pane_colors.insert(panel.into(), 2);
        state.terminal.pane_colors.insert(panel_second.into(), 5);
        state.terminal.pane_colors.insert(center.into(), 1);
        state.terminal.pane_colors.insert(center_second.into(), 4);
        update(
            &mut state,
            Action::TerminalSetSplitRatio {
                tab_id: panel.into(),
                path: String::new(),
                ratio: 0.35,
            },
        );
        update(
            &mut state,
            Action::TerminalSetSplitRatio {
                tab_id: center.into(),
                path: String::new(),
                ratio: 0.6,
            },
        );
        let ui = pane_layout_ui_state(&mut state);

        let terminal = &ui.shell.as_ref().unwrap()["terminal"];
        assert_eq!(terminal["activePanelRoot"], panel);
        assert_eq!(terminal["activeCenterRoot"], center);
        let tabs = terminal["savedTabs"].as_array().unwrap();
        assert_eq!(tabs.len(), 3, "two panel tabs and one center tab");
        let panel_tab = tabs.iter().find(|tab| tab["rootId"] == panel).unwrap();
        assert_eq!(panel_tab["location"], "panel");
        assert_eq!(panel_tab["activePane"], panel_second);
        let panes = panel_tab["panes"].as_array().unwrap();
        assert_eq!(panes.len(), 2);
        assert_eq!(panes[0]["id"], panel);
        assert_eq!(panes[0]["shell"], "powershell");
        assert_eq!(panes[0]["cwd"], "E:/workspaces/adlo-demo");
        assert_eq!(panes[0]["title"], "Build");
        assert_eq!(panes[0]["color"], 2);
        assert_eq!(panes[1]["id"], panel_second);
        assert_eq!(panes[1]["label"], "R");
        assert_eq!(panes[1]["color"], 5);
        let center_tab = tabs.iter().find(|tab| tab["rootId"] == center).unwrap();
        assert_eq!(center_tab["location"], "center");
        assert_eq!(center_tab["activePane"], center_second);
        assert_eq!(center_tab["panes"][0]["title"], "Center");
        assert_eq!(center_tab["panes"][0]["label"], "C");
        assert_eq!(center_tab["panes"][0]["color"], 1);
        assert_eq!(center_tab["panes"][1]["color"], 4);

        let (mut restored, effects) = restore_ui_state_with_effects(ui);
        assert_eq!(restored.terminal.saved_tabs.len(), 3);
        assert!(restored.terminal.sessions.is_empty());
        assert!(restored.terminal.creating);
        assert!(matches!(
            effects.as_slice(),
            [Effect::TerminalCreate {
                shell: Some(shell),
                cwd: Some(cwd),
                ..
            }] if shell == "powershell" && cwd == "E:/workspaces/adlo-demo"
        ));

        let effects = update(
            &mut restored,
            Action::TerminalSessionCreated(session_fixture("new-panel-1")),
        );
        assert!(effects.iter().any(
            |effect| matches!(effect, Effect::TerminalSnapshot { session_id } if session_id == "new-panel-1")
        ));
        assert!(effects.iter().any(|effect| matches!(
            effect,
            Effect::TerminalCreate { shell: Some(shell), .. } if shell == "powershell"
        )));
        assert!(restored.terminal.creating);
        assert_eq!(restored.terminal.restore_active.as_ref().unwrap().next, 1);

        let effects = update(
            &mut restored,
            Action::TerminalSessionCreated(session_fixture("new-panel-2")),
        );
        assert!(matches!(
            effects
                .iter()
                .find(|effect| matches!(effect, Effect::TerminalCreate { .. })),
            Some(Effect::TerminalCreate {
                shell: Some(shell),
                cwd: Some(cwd),
                ..
            }) if shell == "powershell" && cwd == "E:/workspaces/adlo-demo"
        ));
        assert_eq!(
            restored.terminal.tab_panes.get("new-panel-1"),
            Some(&vec!["new-panel-1".to_string(), "new-panel-2".to_string()])
        );
        assert_eq!(
            restored
                .terminal
                .pane_active
                .get("new-panel-1")
                .map(String::as_str),
            Some("new-panel-2")
        );
        match restored.terminal.tab_layouts.get("new-panel-1") {
            Some(PaneNode::Split {
                orientation: PaneOrientation::Row,
                ratio,
                first,
                second,
            }) => {
                assert!((ratio - 0.35).abs() < 0.001);
                assert_eq!(first.as_ref(), &PaneNode::Leaf("new-panel-1".into()));
                assert_eq!(second.as_ref(), &PaneNode::Leaf("new-panel-2".into()));
            }
            other => panic!("expected remapped equal split, got {other:?}"),
        }
        assert_eq!(
            restored
                .terminal
                .session_titles
                .get("new-panel-1")
                .map(String::as_str),
            Some("Build")
        );
        assert_eq!(
            restored
                .terminal
                .pane_labels
                .get("new-panel-2")
                .map(String::as_str),
            Some("R")
        );
        assert_eq!(restored.terminal.pane_colors.get("new-panel-1"), Some(&2));
        assert_eq!(restored.terminal.pane_colors.get("new-panel-2"), Some(&5));
        assert_eq!(
            restored.terminal.active_session_id.as_deref(),
            Some("new-panel-1")
        );

        let effects = update(
            &mut restored,
            Action::TerminalSessionCreated(session_fixture("new-panel-single")),
        );
        assert!(matches!(
            effects
                .iter()
                .find(|effect| matches!(effect, Effect::TerminalCreate { .. })),
            Some(Effect::TerminalCreate {
                shell: Some(shell),
                cwd: Some(cwd),
                ..
            }) if shell == "powershell" && cwd == "E:/workspaces/adlo-demo"
        ));

        update(
            &mut restored,
            Action::TerminalSessionCreated(session_fixture("new-center-1")),
        );
        update(
            &mut restored,
            Action::TerminalSessionCreated(session_fixture("new-center-2")),
        );
        assert!(restored.terminal.restore_active.is_none());
        assert!(restored.terminal.restore_queue.is_empty());
        assert!(!restored.terminal.creating);
        assert!(restored.terminal.saved_tabs.is_empty());
        assert!(restored.terminal.saved_active_panel_root.is_none());
        assert!(restored.terminal.saved_active_center_root.is_none());
        assert!(restored.terminal.restore_target_panel.is_none());
        assert!(restored.terminal.restore_target_center.is_none());
        assert_eq!(restored.terminal.sessions.len(), 5);
        assert_eq!(
            restored.terminal.center_sessions,
            ["new-center-1".to_string(), "new-center-2".to_string()]
                .into_iter()
                .collect()
        );
        let center_tab = restored
            .shell
            .center_tabs
            .iter()
            .find(|tab| {
                tab.kind == CenterTabKind::Terminal && tab.ref_id.as_deref() == Some("new-center-1")
            })
            .expect("the restored center terminal owns a center tab");
        assert_eq!(center_tab.id, "center-terminal-new-center-1");
        assert_eq!(
            restored.shell.center_active_tab_id.as_deref(),
            Some("center-terminal-new-center-1")
        );
        assert_eq!(
            restored.terminal.tab_panes.get("new-center-1"),
            Some(&vec![
                "new-center-1".to_string(),
                "new-center-2".to_string()
            ])
        );
        assert_eq!(
            restored
                .terminal
                .pane_active
                .get("new-center-1")
                .map(String::as_str),
            Some("new-center-2")
        );
        match restored.terminal.tab_layouts.get("new-center-1") {
            Some(PaneNode::Split {
                orientation: PaneOrientation::Row,
                ratio,
                first,
                second,
            }) => {
                assert!((ratio - 0.6).abs() < 0.001);
                assert_eq!(first.as_ref(), &PaneNode::Leaf("new-center-1".into()));
                assert_eq!(second.as_ref(), &PaneNode::Leaf("new-center-2".into()));
            }
            other => panic!("expected remapped center split, got {other:?}"),
        }
        assert_eq!(
            restored
                .terminal
                .session_titles
                .get("new-center-1")
                .map(String::as_str),
            Some("Center")
        );
        assert_eq!(
            restored
                .terminal
                .pane_labels
                .get("new-center-1")
                .map(String::as_str),
            Some("C")
        );
        assert_eq!(restored.terminal.pane_colors.get("new-center-1"), Some(&1));
        assert_eq!(restored.terminal.pane_colors.get("new-center-2"), Some(&4));

        let ui = pane_layout_ui_state(&mut restored);
        let terminal = &ui.shell.as_ref().unwrap()["terminal"];
        let tabs = terminal["savedTabs"].as_array().unwrap();
        assert_eq!(tabs.len(), 3, "restored live tabs persist under new roots");
        let panel_tab = tabs
            .iter()
            .find(|tab| tab["rootId"] == "new-panel-1")
            .unwrap();
        assert_eq!(panel_tab["activePane"], "new-panel-2");
        assert_eq!(panel_tab["panes"][0]["title"], "Build");
        assert_eq!(panel_tab["panes"][1]["label"], "R");
        assert_eq!(panel_tab["panes"][1]["color"], 5);
        assert_eq!(terminal["activePanelRoot"], "new-panel-1");
        assert_eq!(terminal["activeCenterRoot"], "new-center-1");
        assert!(terminal["paneLayouts"].get("new-panel-1").is_some());
        assert!(terminal["paneLayouts"].get("new-center-1").is_some());
    }

    #[test]
    fn r4b_saved_terminal_tabs_filter_invalid_entries_and_skip_unavailable_profiles() {
        let ui = adlo_protocol::UiState {
            revision: 7,
            shell: Some(serde_json::json!({
                "terminal": {
                    "savedTabs": [
                        {
                            "rootId": "old-valid",
                            "location": "panel",
                            "activePane": "old-valid-2",
                            "panes": [
                                {"id": "old-valid", "shell": "powershell", "cwd": "E:/work/a", "title": "Main"},
                                {"id": "old-valid-2", "shell": "powershell", "cwd": "E:/work/a", "title": "Side", "label": "S", "color": 3}
                            ]
                        },
                        {
                            "rootId": "old-valid",
                            "location": "panel",
                            "panes": [{"id": "old-valid", "shell": "powershell"}]
                        },
                        {
                            "rootId": "mismatch",
                            "panes": [{"id": "other", "shell": "powershell"}]
                        },
                        {
                            "rootId": "bad-color",
                            "panes": [{"id": "bad-color", "shell": "powershell", "color": 8}]
                        },
                        {
                            "rootId": "dup-pane",
                            "panes": [
                                {"id": "dup-pane", "shell": "powershell"},
                                {"id": "dup-pane", "shell": "powershell"}
                            ]
                        },
                        {"rootId": "empty", "panes": []},
                        {"rootId": "missing-shell", "panes": [{"id": "missing-shell"}]},
                        {
                            "rootId": "old-wsl",
                            "location": "panel",
                            "panes": [{"id": "old-wsl", "shell": "wsl:Missing-Distro"}]
                        },
                        {
                            "rootId": "old-unknown",
                            "location": "center",
                            "panes": [{"id": "old-unknown", "shell": "unknown-shell"}]
                        },
                        {
                            "rootId": "old-valid-2",
                            "location": "panel",
                            "activePane": "wrong-pane",
                            "panes": [{"id": "old-valid-2", "shell": "powershell", "cwd": "E:/work/b"}]
                        }
                    ],
                    "activePanelRoot": "old-valid",
                    "activeCenterRoot": null,
                    "paneLayouts": {
                        "old-valid": {
                            "mode": "equal",
                            "tree": {
                                "kind": "split",
                                "orientation": "row",
                                "ratio": 0.42,
                                "first": {"kind": "leaf", "paneId": "old-valid"},
                                "second": {"kind": "leaf", "paneId": "old-valid-2"}
                            },
                            "freeRects": {}
                        }
                    }
                }
            })),
        };
        let (mut restored, effects) = restore_ui_state_with_effects(ui);
        assert_eq!(
            restored
                .terminal
                .saved_tabs
                .iter()
                .map(|tab| tab.root_id.as_str())
                .collect::<Vec<_>>(),
            vec!["old-valid", "old-wsl", "old-unknown", "old-valid-2"]
        );
        assert!(matches!(
            effects.as_slice(),
            [Effect::TerminalCreate {
                shell: Some(shell),
                cwd: Some(cwd),
                ..
            }] if shell == "powershell" && cwd == "E:/work/a"
        ));
        assert_eq!(
            restored.terminal.saved_tabs.last().unwrap().active_pane,
            None,
            "an active pane that is not in the tab is dropped"
        );

        update(
            &mut restored,
            Action::TerminalSessionCreated(session_fixture("new-valid-1")),
        );
        let effects = update(
            &mut restored,
            Action::TerminalSessionCreated(session_fixture("new-valid-2")),
        );
        assert!(matches!(
            effects
                .iter()
                .find(|effect| matches!(effect, Effect::TerminalCreate { .. })),
            Some(Effect::TerminalCreate {
                shell: Some(shell),
                cwd: Some(cwd),
                ..
            }) if shell == "powershell" && cwd == "E:/work/b"
        ));
        assert!(restored.terminal.center_sessions.is_empty());
        assert_eq!(
            restored.terminal.tab_panes.get("new-valid-1"),
            Some(&vec!["new-valid-1".to_string(), "new-valid-2".to_string()])
        );
        match restored.terminal.tab_layouts.get("new-valid-1") {
            Some(PaneNode::Split {
                orientation: PaneOrientation::Row,
                ratio,
                first,
                second,
            }) => {
                assert!((ratio - 0.42).abs() < 0.001);
                assert_eq!(first.as_ref(), &PaneNode::Leaf("new-valid-1".into()));
                assert_eq!(second.as_ref(), &PaneNode::Leaf("new-valid-2".into()));
            }
            other => panic!("expected remapped split, got {other:?}"),
        }
        assert_eq!(
            restored
                .terminal
                .session_titles
                .get("new-valid-1")
                .map(String::as_str),
            Some("Main")
        );
        assert_eq!(
            restored
                .terminal
                .pane_labels
                .get("new-valid-2")
                .map(String::as_str),
            Some("S")
        );
        assert_eq!(restored.terminal.pane_colors.get("new-valid-2"), Some(&3));

        update(
            &mut restored,
            Action::TerminalSessionCreated(session_fixture("new-valid-3")),
        );
        assert_eq!(restored.terminal.sessions.len(), 3);
        assert_eq!(
            restored
                .terminal
                .sessions
                .iter()
                .map(|session| session.session_id.as_str())
                .collect::<Vec<_>>(),
            vec!["new-valid-1", "new-valid-2", "new-valid-3"]
        );
        assert!(restored.terminal.restore_active.is_none());
        assert!(restored.terminal.restore_queue.is_empty());
        assert!(restored.terminal.saved_tabs.is_empty());
        assert!(!restored.terminal.creating);
        assert_eq!(
            restored.terminal.active_session_id.as_deref(),
            Some("new-valid-1")
        );
        assert!(!restored.terminal.tab_panes.contains_key("new-valid-3"));
    }

    #[test]
    fn r4b_saved_terminal_tab_restore_failure_kills_partial_sessions_and_clears_plan() {
        let ui = adlo_protocol::UiState {
            revision: 3,
            shell: Some(serde_json::json!({
                "terminal": {
                    "savedTabs": [
                        {
                            "rootId": "old-a",
                            "location": "panel",
                            "panes": [
                                {"id": "old-a", "shell": "powershell"},
                                {"id": "old-b", "shell": "powershell"}
                            ]
                        },
                        {
                            "rootId": "old-c",
                            "location": "panel",
                            "panes": [{"id": "old-c", "shell": "powershell"}]
                        }
                    ],
                    "activePanelRoot": "old-a",
                    "paneLayouts": {
                        "old-a": {
                            "mode": "equal",
                            "tree": {
                                "kind": "split",
                                "orientation": "row",
                                "ratio": 0.5,
                                "first": {"kind": "leaf", "paneId": "old-a"},
                                "second": {"kind": "leaf", "paneId": "old-b"}
                            },
                            "freeRects": {}
                        }
                    }
                }
            })),
        };
        let (mut restored, effects) = restore_ui_state_with_effects(ui);
        assert!(restored.terminal.restore_active.is_some());
        assert!(matches!(
            effects.as_slice(),
            [Effect::TerminalCreate { .. }]
        ));
        update(
            &mut restored,
            Action::TerminalSessionCreated(session_fixture("new-a")),
        );
        assert_eq!(restored.terminal.sessions.len(), 1);
        let effects = update(
            &mut restored,
            Action::TerminalCreateFailed("network down".into()),
        );
        assert!(effects.iter().any(
            |effect| matches!(effect, Effect::TerminalKill { session_id } if session_id == "new-a")
        ));
        let saved = effects
            .iter()
            .find_map(|effect| match effect {
                Effect::PersistUiState(ui) => Some(ui),
                _ => None,
            })
            .expect("aborting a restore persists the cleared plan");
        assert_eq!(
            saved.shell.as_ref().unwrap()["terminal"]["savedTabs"],
            serde_json::json!([])
        );
        assert!(restored.terminal.sessions.is_empty());
        assert!(restored.terminal.tab_panes.is_empty());
        assert!(restored.terminal.tab_layouts.is_empty());
        assert!(restored.terminal.saved_pane_layouts.is_empty());
        assert!(restored.terminal.saved_tabs.is_empty());
        assert!(restored.terminal.restore_active.is_none());
        assert!(restored.terminal.restore_queue.is_empty());
        assert!(restored.terminal.restore_target_panel.is_none());
        assert!(!restored.terminal.creating);
        assert!(!restored.terminal.loading);
        assert!(restored.terminal.auto_started);
        assert_eq!(restored.terminal.error.as_deref(), Some("network down"));
    }

    #[test]
    fn r4b_terminal_paste_action_targets_running_sessions_and_keeps_composer() {
        let mut state = AppState::new(Some("http://127.0.0.1:1".into()), None);
        scenes::scene_terminal_split(&mut state);
        state.terminal.center_input = rune::TextEdit::new("draft");
        let effects = update(
            &mut state,
            Action::TerminalPaste {
                session_id: "term-split-fixture-2".into(),
                text: "echo pasted\r".into(),
                has_media: false,
            },
        );
        assert!(matches!(
            effects.as_slice(),
            [Effect::TerminalInput { session_id, data }]
                if session_id == "term-split-fixture-2" && data == "echo pasted\r"
        ));
        assert_eq!(state.terminal.center_input.text, "draft");
        assert!(state.terminal.error.is_none());

        let effects = update(
            &mut state,
            Action::TerminalPaste {
                session_id: "term-center-fixture".into(),
                text: String::new(),
                has_media: true,
            },
        );
        assert!(matches!(
            effects.as_slice(),
            [Effect::TerminalInput { session_id, data }]
                if session_id == "term-center-fixture" && data == "\u{16}"
        ));
        assert!(
            update(
                &mut state,
                Action::TerminalPaste {
                    session_id: "term-center-fixture".into(),
                    text: String::new(),
                    has_media: false,
                },
            )
            .is_empty(),
            "an empty clipboard without media does nothing"
        );
        assert!(
            update(
                &mut state,
                Action::TerminalPaste {
                    session_id: "missing-session".into(),
                    text: "ignored".into(),
                    has_media: false,
                },
            )
            .is_empty()
        );
        if let Some(session) = state
            .terminal
            .sessions
            .iter_mut()
            .find(|session| session.session_id == "term-center-fixture")
        {
            session.running = false;
        }
        if let Some(snapshot) = state.terminal.snapshots.get_mut("term-center-fixture") {
            snapshot.running = false;
        }
        assert!(
            update(
                &mut state,
                Action::TerminalPaste {
                    session_id: "term-center-fixture".into(),
                    text: "ignored".into(),
                    has_media: false,
                },
            )
            .is_empty(),
            "paste is not sent to an exited pane"
        );

        let mut offline = AppState::new(None, None);
        scenes::scene_terminal_split(&mut offline);
        let effects = update(
            &mut offline,
            Action::TerminalPaste {
                session_id: "term-center-fixture".into(),
                text: "offline".into(),
                has_media: false,
            },
        );
        assert!(effects.is_empty());
        assert_eq!(
            offline.terminal.error.as_deref(),
            Some(crate::i18n::t(offline.language, "workspace.offline"))
        );
    }

    #[test]
    fn r4b_terminal_native_selection_copies_only_selected_rows_with_trimmed_ends() {
        let mut state = AppState::new(None, None);
        scenes::scene_terminal_split(&mut state);
        let mut lines = vec!["  LEFT_ONE    ".to_string(), "  LEFT_TWO    ".to_string()];
        while lines.len() < 32 {
            lines.push(String::new());
        }
        state.terminal.snapshots.insert(
            "term-center-fixture".into(),
            TerminalSnapshot {
                session_id: "term-center-fixture".into(),
                revision: 2,
                running: true,
                exit_code: None,
                cols: 48,
                rows: 32,
                lines,
                scrollback: Vec::new(),
                cursor_row: 1,
                cursor_col: 0,
                ..Default::default()
            },
        );
        let mut rt = runtime(state, 1280.0, 800.0);
        let board = rune::clipboard::memory();
        rt.use_clipboard(&board);
        rt.frame(0.0);
        let first = rect(&rt, "center-terminal-pane-term-center-fixture-line-0");
        let second = rect(&rt, "center-terminal-pane-term-center-fixture-line-1");
        let (x0, y0) = (first[0] + 0.5, first[1] + first[3] / 2.0);
        let (x1, y1) = (second[0] + 230.0, second[1] + second[3] / 2.0);
        rt.pointer_move(x0, y0);
        rt.pointer_down(x0, y0);
        rt.frame(1.0 / 60.0);
        for step in 1..=6 {
            let t = step as f32 / 6.0;
            rt.pointer_move(x0 + (x1 - x0) * t, y0 + (y1 - y0) * t);
            rt.frame(1.0 / 60.0);
        }
        rt.pointer_up(x1, y1);
        rt.frame(1.0 / 60.0);
        let selected = rt
            .selected_text()
            .expect("dragging across the terminal rows selects text");
        assert!(
            selected.contains("LEFT_ONE") && selected.contains("LEFT_TWO"),
            "the selection spans both rows: {selected:?}"
        );
        rt.key(rune::KeyEvent {
            key: rune::Key::Command('c'),
            mods: rune::Mods {
                cmd: true,
                ..Default::default()
            },
        });
        rt.frame(0.0);
        let copied = board
            .content()
            .expect("Cmd/Ctrl+C writes the selection to the clipboard");
        assert_eq!(copied.text(), "  LEFT_ONE\n  LEFT_TWO");
        assert_eq!(
            rt.state
                .terminal
                .pane_active
                .get("term-center-fixture")
                .map(String::as_str),
            Some("term-center-fixture"),
            "dragging a selection in the other pane activates that pane"
        );
    }

    #[test]
    fn r4b_terminal_root_paste_routes_only_from_a_focused_screen() {
        let mut state = AppState::new(None, None);
        scenes::scene_terminal_split(&mut state);
        let mut rt = runtime(state, 1280.0, 800.0);
        let board = rune::clipboard::memory();
        rt.use_clipboard(&board);
        rt.frame(0.0);
        board.set_text("from clipboard");

        focus(&mut rt, "center-terminal-pane-term-split-fixture-2-screen");
        rt.update(|_, tx| tx.request_paste());
        rt.frame(0.0);
        assert_eq!(
            rt.state.terminal.error.as_deref(),
            Some(crate::i18n::t(rt.state.language, "workspace.offline")),
            "the terminal screen's paste reaches the paste action"
        );

        rt.state.terminal.error = None;
        focus(&mut rt, "center-terminal-input");
        rt.update(|_, tx| tx.request_paste());
        rt.frame(0.0);
        assert!(
            rt.state.terminal.error.is_none(),
            "a focused composer owns paste and must not fall through to the screen"
        );
    }

    #[test]
    fn r4b_terminal_selection_colors_match_the_legacy_editor_selection_rgba() {
        let dark =
            crate::features::terminal::view::terminal_selection_color(crate::design::tokens(true));
        let light =
            crate::features::terminal::view::terminal_selection_color(crate::design::tokens(false));
        assert_eq!(
            dark,
            rune::Color::srgb(0x60a5fa).alpha(0.22),
            "dark terminal selection is rgba(96, 165, 250, 0.22)"
        );
        assert_eq!(
            light,
            rune::Color::srgb(0x2563eb).alpha(0.18),
            "light terminal selection is rgba(37, 99, 235, 0.18)"
        );
    }

    #[test]
    fn r4b_terminal_ansi_spans_use_ghostty_palette_byte_ranges_and_attributes() {
        use crate::features::terminal::view::{terminal_ansi_color, terminal_style_spans};
        use adlo_protocol::{TerminalColor, TerminalStyleRun, TerminalStyledLine};

        let tokens = crate::design::tokens(true);
        assert_eq!(
            terminal_ansi_color(TerminalColor::Indexed { index: 1 }, tokens),
            rune::Color::srgb(0xcc6666)
        );
        assert_eq!(
            terminal_ansi_color(TerminalColor::Indexed { index: 15 }, tokens),
            rune::Color::srgb(0xeaeaea)
        );
        assert_eq!(
            terminal_ansi_color(TerminalColor::Indexed { index: 196 }, tokens),
            rune::Color::srgb(0xff0000)
        );
        assert_eq!(
            terminal_ansi_color(TerminalColor::Indexed { index: 232 }, tokens),
            rune::Color::srgb(0x080808)
        );
        assert_eq!(
            terminal_ansi_color(TerminalColor::Rgb { r: 1, g: 2, b: 3 }, tokens),
            rune::Color::srgb(0x010203)
        );

        let styled = TerminalStyledLine {
            runs: vec![TerminalStyleRun {
                start: 1,
                length: 2,
                foreground: Some(TerminalColor::Indexed { index: 1 }),
                background: Some(TerminalColor::Indexed { index: 4 }),
                bold: true,
                dim: false,
                italic: true,
                underline: true,
                inverse: false,
            }],
        };
        let spans = terminal_style_spans("héllo", Some(&styled), tokens);
        assert_eq!(spans.len(), 1);
        let span = &spans[0];
        assert_eq!((span.start, span.end), (1, 4));
        assert_eq!(span.color, Some(rune::Color::srgb(0xcc6666)));
        assert_eq!(span.bg, Some(rune::Color::srgb(0x81a2be)));
        assert_eq!(span.weight, Some(700.0));
        assert!(span.italic);
        assert_eq!(span.underline, Some(rune::Color::srgb(0xcc6666)));
        assert!(terminal_style_spans("abc", None, tokens).is_empty());
    }

    #[test]
    fn r4b_terminal_weblinks_detect_lowercase_http_ranges_in_utf8_bytes() {
        use crate::features::terminal::terminal_url_links;

        let line = "见 https://例子.test/路径 \"x\"; http://a.test/b, tail";
        let links = terminal_url_links(line);
        assert_eq!(links.len(), 2);
        assert_eq!(links[0].1, "https://例子.test/路径");
        assert_eq!(&line[links[0].0.clone()], links[0].1);
        assert_eq!(links[1].1, "http://a.test/b,");
        assert_eq!(&line[links[1].0.clone()], links[1].1);
        assert!(
            terminal_url_links("HTTPS://EXAMPLE.COM and ftp://example.com").is_empty(),
            "only lowercase http(s) links match the legacy WebLinks pattern"
        );
        assert_eq!(
            terminal_url_links("xhttp://").len(),
            1,
            "a scheme may start mid-token like the legacy global regexp"
        );
    }

    #[test]
    fn r4b_terminal_weblinks_open_on_plain_click_not_drag_or_scrollback() {
        let mut state = AppState::new(None, None);
        scenes::scene_terminal_split(&mut state);
        let mut lines = vec![
            "open https://example.com/x now".to_string(),
            "docs <https://example.org/a>".to_string(),
        ];
        while lines.len() < 32 {
            lines.push(String::new());
        }
        state.terminal.snapshots.insert(
            "term-center-fixture".into(),
            TerminalSnapshot {
                session_id: "term-center-fixture".into(),
                revision: 2,
                running: true,
                exit_code: None,
                cols: 48,
                rows: 32,
                lines,
                scrollback: vec!["history https://history.example/x".into()],
                cursor_row: 1,
                cursor_col: 0,
                ..Default::default()
            },
        );
        let mut rt = runtime(state, 1280.0, 800.0);
        rt.frame(0.0);
        let (x, y) = rt
            .find("https://example.com/x")
            .expect("visible rows expose their WebLinks");
        assert!(
            rt.find("https://history.example/x").is_none(),
            "scrollback rows are not WebLinks"
        );
        assert!(
            rt.find("https://example.org/a").is_some(),
            "angle brackets end a link in the visible screen"
        );

        rt.pointer_move(x, y);
        rt.frame(0.0);
        assert_eq!(rt.cursor(), rune::Cursor::Pointer);

        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.0);
        assert_eq!(
            rt.take_url_requests(),
            ["https://example.com/x"],
            "a plain single click asks the system handler to open the link"
        );
        assert_eq!(
            rt.state
                .terminal
                .pane_active
                .get("term-center-fixture")
                .map(String::as_str),
            Some("term-center-fixture"),
            "clicking a link also activates its pane"
        );

        let (x, y) = rt
            .find("https://example.com/x")
            .expect("the link remains after focusing its pane");
        rt.pointer_down(x, y);
        for step in 1..=6 {
            rt.pointer_move(x + 120.0 * step as f32 / 6.0, y);
            rt.frame(1.0 / 60.0);
        }
        rt.pointer_up(x + 120.0, y);
        rt.frame(0.0);
        assert!(
            rt.take_url_requests().is_empty(),
            "dragging from a link selects text instead of opening it"
        );
        assert!(
            rt.selected_text().is_some(),
            "the drag leaves a terminal text selection"
        );

        let (x, y) = rt
            .find("https://example.org/a")
            .expect("the second link remains after the drag selection");
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.0);
        assert_eq!(
            rt.take_url_requests(),
            ["https://example.org/a"],
            "a single click opens one request and clears the drag selection"
        );
        assert!(rt.selected_text().is_none());
    }

    #[test]
    fn r4b_terminal_cursor_theme_position_focus_visibility_and_blink() {
        let mut state = AppState::new(None, None);
        scenes::scene_terminal(&mut state);
        if let Some(snapshot) = state.terminal.snapshots.get_mut("term-fixture") {
            snapshot.cursor_row = 1;
            snapshot.cursor_col = 4;
            snapshot.cursor_visible = true;
            snapshot.cursor_style = TerminalCursorStyle::Block;
            snapshot.cursor_blinking = true;
        }
        let cursor_present = |rt: &rune::Runtime<AppState>| rt.find("terminal-cursor").is_some();
        let redraw = |rt: &mut rune::Runtime<AppState>| {
            rt.pointer_move(950.0, 255.0);
            rt.frame(0.0);
            rt.pointer_move(1100.0, 400.0);
            rt.frame(0.0);
        };
        let mut rt = runtime(state, 1280.0, 800.0);
        let screen = rect(&rt, "terminal-screen");
        let cursor = rect(&rt, "terminal-cursor");
        assert!(
            (cursor[0] - (screen[0] + 8.0 + 4.0 * 6.9)).abs() < 0.6,
            "cursor x aligns with the cell grid: {cursor:?} vs {screen:?}"
        );
        assert!(
            (cursor[1] - (screen[1] + 8.0 + 16.0)).abs() < 0.6,
            "cursor y aligns with the row grid: {cursor:?} vs {screen:?}"
        );
        assert!((cursor[2] - 6.9).abs() < 0.1);
        assert!((cursor[3] - 16.0).abs() < 0.1);
        assert!(rt.find("terminal-cursor-shape-block-hollow").is_some());
        assert_eq!(rt.state.terminal.cursor_focus, None);

        // Unfocused screens keep the hollow block visible even during blink-off.
        rt.state.terminal.cursor_blink_hidden = true;
        redraw(&mut rt);
        assert!(cursor_present(&rt));

        // Clicking the screen focuses it; focused blinking hides on the off phase.
        click(&mut rt, "terminal-screen");
        rt.frame(0.0);
        redraw(&mut rt);
        assert_eq!(
            rt.state.terminal.cursor_focus.as_deref(),
            Some("terminal-screen")
        );
        assert!(cursor_present(&rt));
        assert!(rt.find("terminal-cursor-shape-block").is_some());
        rt.state.terminal.cursor_blink_hidden = true;
        redraw(&mut rt);
        assert!(
            !cursor_present(&rt),
            "focused blinking cursor hides on the blink-off phase"
        );
        rt.state.terminal.cursor_blink_hidden = false;
        redraw(&mut rt);
        assert!(cursor_present(&rt));

        // DECTCEM hidden removes the cursor in both focus states.
        if let Some(snapshot) = rt.state.terminal.snapshots.get_mut("term-fixture") {
            snapshot.cursor_visible = false;
        }
        redraw(&mut rt);
        assert!(!cursor_present(&rt));
        if let Some(snapshot) = rt.state.terminal.snapshots.get_mut("term-fixture") {
            snapshot.cursor_visible = true;
            snapshot.cursor_style = TerminalCursorStyle::Bar;
            snapshot.cursor_blinking = false;
        }
        rt.state.terminal.cursor_blink_hidden = false;
        redraw(&mut rt);
        assert!(cursor_present(&rt));
        let bar = rect(&rt, "terminal-cursor-shape-bar");
        assert!((bar[2] - 1.0).abs() < 0.01, "bar cursor rect: {bar:?}");
        assert!((bar[3] - 16.0).abs() < 0.1);
        assert!(rt.find("terminal-cursor-shape-block").is_none());

        // Moving the cursor moves the live-offset wrapper.
        if let Some(snapshot) = rt.state.terminal.snapshots.get_mut("term-fixture") {
            snapshot.cursor_row = 2;
            snapshot.cursor_col = 5;
        }
        redraw(&mut rt);
        let moved = rect(&rt, "terminal-cursor");
        assert!(
            (moved[0] - (screen[0] + 8.0 + 5.0 * 6.9)).abs() < 0.6,
            "moved cursor x: {moved:?}"
        );
        assert!(
            (moved[1] - (screen[1] + 8.0 + 2.0 * 16.0)).abs() < 0.6,
            "moved cursor y: {moved:?}"
        );

        // Losing focus returns to the hollow block even with a bar style.
        update(
            &mut rt.state,
            Action::TerminalScreenFocus {
                key: "terminal-screen".into(),
                focused: false,
                clock: 0.0,
            },
        );
        redraw(&mut rt);
        assert!(rt.state.terminal.cursor_focus.is_none());
        assert!(cursor_present(&rt));
        let hollow = rect(&rt, "terminal-cursor-shape-block-hollow");
        assert!((hollow[2] - 6.9).abs() < 0.1);
        assert!((hollow[3] - 16.0).abs() < 0.1);

        // Legacy terminal canvas background tokens.
        let light = crate::design::theme::tokens(false);
        let dark = crate::design::theme::tokens(true);
        assert_eq!(light.terminal_bg, rune::Color::srgb(0xf8f8f8));
        assert_eq!(dark.terminal_bg, rune::Color::srgb(0x0c0c0c));
    }
}
