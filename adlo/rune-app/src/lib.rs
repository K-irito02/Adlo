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
pub mod kit;
pub mod platform;
pub mod shell;
pub mod transport;

use std::sync::OnceLock;

use adlo_protocol::ThemeMode;
use rune::{AppSpec, Cx, El, Waker, col};

use crate::app::ops;
use crate::app::state::{AppState, Screen};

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
        shell::view(state, tokens, width, height)
    }
}

/// Startup callback: worker waker, authoritative bootstrap, then the event
/// stream. Setup runs before the first frame and never inside `view`.
pub fn setup_state(state: &mut AppState, waker: Waker) {
    state.waker = Some(waker);
    ops::bootstrap(state);
}

/// Rune poll callback drains worker answers into the pure reducer.
pub fn poll_state(state: &mut AppState, _seconds: f64, _tx: &mut rune::Tx) -> bool {
    ops::poll(state)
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
        ("settings-general", app::scenes::scene_settings_general),
        (
            "settings-environment",
            app::scenes::scene_settings_environment,
        ),
        ("wizard", app::scenes::scene_wizard),
    ];
    spec.setup = Some(setup_state);
    spec.poll = Some(poll_state);
    rune::App::new(spec).args(rune_args).run();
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
    use crate::app::state::{AppState, Screen, SettingsGroup, ToolId};
    use crate::app::update::{Action, Effect, update};
    use crate::design::theme::RIGHT_MIN;
    use adlo_protocol::{Language, SourceMode, ThemeMode};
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
            "leftbar",
            "leftbar-clipboard-header",
            "leftbar-clipboard-body",
            "leftbar-sysmon",
            "center-pane",
            "rightpanel",
            "rightpanel-nav",
            "rightpanel-toolbar",
            "rightpanel-sidebar-upper",
            "rightpanel-sidebar-lower",
            "rightpanel-main",
        ] {
            assert!(rt.find(key).is_some(), "shell region key missing: {key}");
        }
        click(&mut rt, "titlebar-toggle-left");
        assert!(rt.state.shell.left_collapsed);
        assert!(rt.find("leftbar").is_none());
        click(&mut rt, "titlebar-toggle-left");
        assert!(!rt.state.shell.left_collapsed);
        click(&mut rt, "titlebar-toggle-right");
        assert!(rt.state.shell.right_collapsed);
        assert!(rt.find("rightpanel-expand").is_some());
        click(&mut rt, "rightpanel-expand");
        assert!(!rt.state.shell.right_collapsed);
        assert!(rt.find("rightpanel-main").is_some());
    }

    #[test]
    fn tools_and_settings_navigation_switch_placeholder_and_real_pages() {
        let mut state = AppState::new(None, None);
        scenes::scene_shell(&mut state);
        let mut rt = runtime(state, 1280.0, 800.0);
        click(&mut rt, "nav-changes");
        assert_eq!(rt.state.shell.active_tool, ToolId::Changes);
        assert!(rt.find("tool-placeholder-changes").is_some());
        for key in [
            "rightpanel-nav",
            "rightpanel-toolbar",
            "rightpanel-sidebar-upper",
            "rightpanel-sidebar-lower",
            "rightpanel-main",
        ] {
            assert!(
                rt.find(key).is_some(),
                "right panel framework must survive tool switch: {key}"
            );
        }
        click(&mut rt, "nav-settings");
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
        assert!(right[2] >= RIGHT_MIN && right[2] <= 320.0 + 0.01);
        assert!(
            (left[0] + left[2] - center[0]).abs() < 0.01,
            "left and center overlap"
        );
        assert!(
            (center[0] + center[2] - right[0]).abs() < 0.01,
            "center and right overlap"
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
}
