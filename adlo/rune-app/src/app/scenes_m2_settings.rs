//! R5-R8 settings/harness/DSH/notification scene fixtures.

use std::collections::BTreeMap;

use crate::app::state::{AppState, SettingsGroup, ToolId};
use crate::features::browser::BrowserUiState;
use crate::features::harness::{HarnessPageUi, HarnessVersionUi};
use crate::features::notifications::{NotificationKind as NotifKind, NotificationsState};
use adlo_protocol::{
    AppInfo, AppRuntimeInfo, DownloadSourceConfig, DownloadSourceProxyHealth, DownloadSourceStatus,
    DshPortOccupant, DshPortOccupiedInfo, HarnessEffectiveSource, HarnessResolvedSources,
    HarnessRunningInfo, HarnessSourceMode, HarnessSourceStatus, HarnessVersionCatalog,
    HarnessVersionInfo, HarnessVersionSourceInfo, HarnessVersionStatus, Language, Preferences,
    StorageCategoryStatus, StorageMode, StorageStatus, WorkspaceMeta,
};

fn scene_shell(state: &mut AppState) {
    super::scenes::scene_shell(state);
}

fn settings_scene(state: &mut AppState, group: SettingsGroup) {
    scene_shell(state);
    state.shell.active_tool = ToolId::Settings;
    state.shell.settings_group = group;
    state.language = Language::EnUs;
}

fn app_info_fixture() -> AppInfo {
    AppInfo {
        app_name: "Adlo".into(),
        version: "0.3.0".into(),
        runtime: AppRuntimeInfo {
            shell: "native".into(),
            os: "windows".into(),
            arch: "x86_64".into(),
            log_dir: "E:/adlo-data/logs".into(),
        },
        data_dir: "E:/adlo-data".into(),
        current_workspace: Some(WorkspaceMeta {
            id: "ws-demo".into(),
            path: "E:/workspaces/adlo-demo".into(),
            root_path: "E:/workspaces/adlo-demo".into(),
            name: "adlo-demo".into(),
            created_at: 1,
            updated_at: 1,
            last_opened_at: 1,
        }),
        preferences: Preferences::default(),
    }
}

fn storage_fixture() -> StorageStatus {
    StorageStatus {
        mode: StorageMode::Unified,
        root: "E:/adlo-data".into(),
        default_root: "E:/adlo-data".into(),
        data_dir: "E:/adlo-data".into(),
        log_dir: "E:/adlo-data/logs".into(),
        read_only: false,
        categories: vec![
            StorageCategoryStatus {
                key: "preferences".into(),
                path: "E:/adlo-data/preferences.json".into(),
                exists: true,
                bytes: 2048,
                file_count: 1,
                foreign_files: Vec::new(),
                immutable: false,
            },
            StorageCategoryStatus {
                key: "clipboard".into(),
                path: "E:/adlo-data/clipboard".into(),
                exists: true,
                bytes: 4096,
                file_count: 2,
                foreign_files: Vec::new(),
                immutable: false,
            },
        ],
        omitted_categories: Vec::new(),
        tool_paths: Vec::new(),
    }
}

fn harness_version_status() -> HarnessVersionStatus {
    HarnessVersionStatus {
        current_selected: Some("0.2.0".into()),
        installed: vec!["0.2.0".into()],
        latest_available: Some("0.2.1".into()),
        has_update: true,
        prerelease_available: None,
        has_prerelease_update: false,
        prerelease_unknown: false,
    }
}

fn harness_catalog() -> HarnessVersionCatalog {
    HarnessVersionCatalog {
        stable: vec![
            HarnessVersionInfo {
                version: "0.2.1".into(),
                published_at: Some("2026-09-29T09:56:27.000Z".into()),
            },
            HarnessVersionInfo {
                version: "0.2.0".into(),
                published_at: Some("2026-08-01T00:00:00.000Z".into()),
            },
        ],
        prerelease: Vec::new(),
        latest_stable: Some("0.2.1".into()),
        latest_prerelease: None,
    }
}

fn harness_source(
    running: Option<HarnessRunningInfo>,
    isolated: Option<bool>,
) -> HarnessSourceStatus {
    HarnessSourceStatus {
        system: None,
        running,
        starting: false,
        version_source: HarnessVersionSourceInfo {
            mode: HarnessSourceMode::Host,
            effective: HarnessEffectiveSource::Host,
            resolved_by_mode: HarnessResolvedSources {
                auto: HarnessEffectiveSource::Host,
                system: HarnessEffectiveSource::None,
                host: HarnessEffectiveSource::Host,
            },
            host_version: Some("0.2.0".into()),
        },
        config: DownloadSourceConfig {
            version_source: HarnessSourceMode::Host,
            opencode_version_source: HarnessSourceMode::Host,
            opencode_isolated_session_db: isolated.unwrap_or(false),
            ..DownloadSourceConfig::default()
        },
        proxy_effective: None,
        isolated_session_db: isolated,
    }
}

fn harness_page(running: Option<HarnessRunningInfo>, isolated: Option<bool>) -> HarnessPageUi {
    HarnessPageUi {
        version: HarnessVersionUi {
            loaded: true,
            loading: false,
            load_generation: 1,
            error: None,
            version_failed: false,
            catalog_failed: false,
            source_failed: false,
            version_status: Some(harness_version_status()),
            catalog: Some(harness_catalog()),
            task: None,
            pending: None,
            source_saving: false,
            group_reset_busy: false,
            row_errors: BTreeMap::new(),
            open_channel: None,
            stable_choice: None,
            prerelease_choice: None,
            uninstall_armed: None,
            pending_source_mode: None,
            group_reset_rollback: None,
        },
        source_status: Some(harness_source(running, isolated)),
        isolated_pending: None,
        isolated_rollback: None,
    }
}

fn running_dsh() -> HarnessRunningInfo {
    HarnessRunningInfo {
        url: "http://127.0.0.1:3080".into(),
        port: 3080,
        managed: true,
        version: Some("0.2.0".into()),
        source: "host".into(),
    }
}

pub fn scene_settings_workspace(state: &mut AppState) {
    settings_scene(state, SettingsGroup::Workspace);
}

pub fn scene_settings_shortcuts(state: &mut AppState) {
    settings_scene(state, SettingsGroup::Shortcuts);
}

pub fn scene_settings_storage(state: &mut AppState) {
    settings_scene(state, SettingsGroup::Storage);
    state.storage.loaded = true;
    state.storage.status = Some(storage_fixture());
}

pub fn scene_settings_browser(state: &mut AppState) {
    settings_scene(state, SettingsGroup::Browser);
    state.browser_settings.default_status =
        Some(adlo_protocol::DefaultBrowserStatus::unsupported());
}

pub fn scene_settings_open_method(state: &mut AppState) {
    settings_scene(state, SettingsGroup::OpenMethod);
    state.browser_settings.default_status =
        Some(adlo_protocol::DefaultBrowserStatus::unsupported());
}

pub fn scene_settings_dsh(state: &mut AppState) {
    settings_scene(state, SettingsGroup::Dsh);
    state.harness.dsh = harness_page(Some(running_dsh()), None);
    state.dsh.loaded = true;
    state.dsh.running = Some(running_dsh());
    state.dsh.last_url = Some("http://127.0.0.1:3080/?token=fixture".into());
}

pub fn scene_settings_opencode(state: &mut AppState) {
    settings_scene(state, SettingsGroup::Opencode);
    state.harness.opencode = harness_page(None, Some(true));
}

pub fn scene_settings_network(state: &mut AppState) {
    settings_scene(state, SettingsGroup::Network);
    state.network.loaded = true;
    state.network.status = Some(DownloadSourceStatus {
        config: DownloadSourceConfig::default(),
        proxy_effective: DownloadSourceProxyHealth {
            endpoint: None,
            auto_fallback: false,
        },
    });
    state.network.seed_from_status();
}

pub fn scene_settings_about(state: &mut AppState) {
    settings_scene(state, SettingsGroup::About);
    state.app_info = Some(app_info_fixture());
}

pub fn scene_dsh_port_conflict(state: &mut AppState) {
    scene_settings_dsh(state);
    state.dsh.port_occupant = Some(DshPortOccupiedInfo {
        port: 3080,
        processes: vec![
            DshPortOccupant {
                pid: 8420,
                name: "node.exe".into(),
                cmdline: "node dsh.js --port 3080".into(),
                is_dsh: true,
            },
            DshPortOccupant {
                pid: 9124,
                name: "other-tool.exe".into(),
                cmdline: "other-tool.exe --serve".into(),
                is_dsh: false,
            },
        ],
    });
}

pub fn scene_notifications_center(state: &mut AppState) {
    scene_shell(state);
    state.shell.active_tool = ToolId::Files;
    state.language = Language::EnUs;
    let now = 1_700_000_000_000u64;
    let mut notifications = NotificationsState::default();
    notifications.now_ms = now;
    notifications.panel_open = true;
    let conflict_id = notifications.push_new(
        NotifKind::Conflict,
        "Merge conflicts".into(),
        "2 files conflict".into(),
        "Branch: feature/login\nFiles:\n  - src/main.rs\n  - src/lib.rs".into(),
        now - 120_000,
    );
    if let Some(item) = notifications.get_mut(&conflict_id) {
        item.expanded = true;
    }
    let update_id = notifications.push_new(
        NotifKind::Update,
        "v0.3.1".into(),
        "Adlo 0.3.1 is available".into(),
        "Bug fixes and browser improvements".into(),
        now - 3_600_000,
    );
    if let Some(item) = notifications.get_mut(&update_id) {
        item.version = Some("0.3.1".into());
        item.notes = Some("Bug fixes and browser improvements".into());
        item.download_url = Some("https://example.test/Adlo_0.3.1_x64-setup.exe".into());
        item.source = Some("https://example.test/latest.json".into());
    }
    let read_id = notifications.push_new(
        NotifKind::Conflict,
        "Old conflict".into(),
        "Resolved".into(),
        "Branch: old".into(),
        now - 86_400_000,
    );
    if let Some(item) = notifications.get_mut(&read_id) {
        item.read = true;
    }
    state.notifications = notifications;
    let _ = BrowserUiState::default();
}
