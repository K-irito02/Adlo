use super::support::*;
use crate::app::scenes;
use crate::app::state::{AppState, CenterTab, CenterTabKind, ToolId};
use crate::app::update::{Action, Effect, update};
use adlo_protocol::{
    BrowserDownloadMode, BrowserDownloadRecord, BrowserDownloadSettings, BrowserDownloadState,
    BrowserState, BrowserTab, EventEnvelope,
};

fn tab_fixture(id: &str, url: &str, title: &str) -> BrowserTab {
    BrowserTab {
        id: id.into(),
        engine_id: Some(1),
        url: url.into(),
        title: title.into(),
        loading: false,
        can_go_back: false,
        can_go_forward: false,
        width_pt: 800.0,
        height_pt: 600.0,
        scale: 1.0,
        favicon: None,
    }
}

fn shell_state(base_url: Option<&str>) -> AppState {
    let mut state = AppState::new(base_url.map(str::to_string), None);
    state.language = adlo_protocol::Language::EnUs;
    scenes::scene_shell(&mut state);
    state
}

fn downloads_state(base_url: Option<&str>) -> AppState {
    let mut state = shell_state(base_url);
    update(
        &mut state,
        Action::BrowserStateLoaded(BrowserState {
            connected: true,
            engine_version: Some("Chromium 158".into()),
            error: None,
            tabs: vec![tab_fixture("browser-1", "about:blank", "")],
            active_tab_id: Some("browser-1".into()),
        }),
    );
    state.shell.active_tool = ToolId::Browser;
    state
}

fn record(
    id: &str,
    filename: &str,
    state: BrowserDownloadState,
    started_at: i64,
) -> BrowserDownloadRecord {
    BrowserDownloadRecord {
        id: id.into(),
        tab_id: Some("browser-1".into()),
        url: format!("https://example.test/{filename}"),
        filename: filename.into(),
        path: format!("C:/Downloads/{filename}"),
        received_bytes: 0,
        total_bytes: None,
        state,
        started_at,
        completed_at: None,
        error: None,
        can_resume: false,
        paused: state == BrowserDownloadState::Paused,
        from_default_path: true,
        file_exists: false,
        mime_type: None,
        etag: None,
        last_modified: None,
    }
}

fn completed_record(
    id: &str,
    filename: &str,
    exists: bool,
    from_default: bool,
) -> BrowserDownloadRecord {
    let mut rec = record(id, filename, BrowserDownloadState::Completed, 100);
    rec.received_bytes = 2048;
    rec.total_bytes = Some(2048);
    rec.completed_at = Some(110);
    rec.file_exists = exists;
    rec.from_default_path = from_default;
    rec
}

fn element_text(rt: &rune::Runtime<AppState>, key: &str) -> String {
    rt.elements()
        .into_iter()
        .find(|element| element.key.as_deref() == Some(key))
        .and_then(|element| element.text)
        .unwrap_or_default()
}

#[test]
fn r5e_downloads_list_renders_statuses_progress_speed_eta_and_search() {
    let mut state = downloads_state(Some("http://127.0.0.1:1"));
    state.browser.downloads.open = true;
    state
        .browser
        .downloads
        .apply_settings(BrowserDownloadSettings {
            mode: BrowserDownloadMode::Auto,
            default_dir: "C:/Downloads".into(),
            migrate_tracked_on_change: false,
        });
    let mut active = record("d1", "big.iso", BrowserDownloadState::InProgress, 50);
    active.total_bytes = Some(900);
    active.received_bytes = 100;
    active.file_exists = true;
    let mut paused = record("d5", "paused.zip", BrowserDownloadState::Paused, 45);
    paused.received_bytes = 500;
    paused.total_bytes = Some(1000);
    paused.can_resume = true;
    let mut failed = record("d4", "bad.bin", BrowserDownloadState::Failed, 40);
    failed.error = Some("network_failed".into());
    let canceled = record("d6", "gone.bin", BrowserDownloadState::Canceled, 35);
    let missing = completed_record("d3", "missing.pdf", false, true);
    let non_default = completed_record("d2", "report.pdf", true, false);
    update(
        &mut state,
        Action::BrowserDownloadsSnapshot {
            downloads: vec![
                active.clone(),
                non_default,
                missing,
                failed,
                paused,
                canceled,
            ],
        },
    );
    // Two samples on the same in-progress record: 200 B/s and 3s ETA for the
    // remaining 600 of 900 bytes.
    active.received_bytes = 100;
    update(
        &mut state,
        Action::BrowserDownloadUpdated {
            record: active.clone(),
            at: 10.0,
        },
    );
    active.received_bytes = 300;
    update(
        &mut state,
        Action::BrowserDownloadUpdated {
            record: active,
            at: 11.0,
        },
    );
    let rate = state.browser.downloads.rate("d1").unwrap();
    assert!((rate.speed_bps - 200.0).abs() < 1e-6, "{rate:?}");
    assert!((rate.eta_seconds.unwrap() - 3.0).abs() < 1e-6, "{rate:?}");

    let rt = runtime(state, 1280.0, 800.0);
    for key in [
        "browser-downloads-button",
        "browser-downloads-menu",
        "browser-downloads-title",
        "browser-downloads-search",
        "browser-downloads-list",
        "browser-download-d1",
        "browser-download-d2",
        "browser-download-d3",
        "browser-download-d4",
        "browser-download-d5",
        "browser-download-d6",
        "browser-download-progress-d1",
        "browser-download-progress-fill-d1",
        "browser-download-status-d1",
        "browser-download-missing-d3",
        "browser-download-nondefault-d2",
        "browser-download-pause-d1",
        "browser-download-cancel-d1",
        "browser-download-resume-d5",
        "browser-download-open-d2",
        "browser-download-show-d2",
        "browser-download-delete-d2",
        "browser-download-copy-d2",
        "browser-download-remove-d2",
        "browser-download-redownload-d4",
        "browser-download-copy-d4",
        "browser-download-remove-d4",
        "browser-downloads-settings",
        "browser-downloads-clear",
        "browser-downloads-open-folder",
    ] {
        assert!(rt.find(key).is_some(), "missing key {key}");
    }
    assert!(rt.find("browser-download-open-d3").is_none());
    assert!(rt.find("browser-download-show-d3").is_none());
    assert!(rt.find("browser-download-delete-d3").is_none());
    assert!(rt.find("browser-download-redownload-d3").is_some());
    assert!(rt.find("browser-downloads-badge").is_some());

    let status = element_text(&rt, "browser-download-status-d1");
    assert!(status.contains("200 B/s"), "status: {status}");
    assert!(status.contains("3s left"), "status: {status}");
    assert_eq!(
        element_text(&rt, "browser-download-status-d4"),
        "Failed: network_failed"
    );
    assert_eq!(
        element_text(&rt, "browser-download-status-d3"),
        "File missing"
    );
    assert_eq!(
        element_text(&rt, "browser-download-nondefault-d2"),
        "Non-default location"
    );
    assert_eq!(element_text(&rt, "browser-download-status-d5"), "Paused");
    assert_eq!(element_text(&rt, "browser-download-status-d6"), "Canceled");

    // Search filters the visible list and shows no-results when nothing matches.
    let mut state = rt.state;
    state.browser.downloads.search = rune::TextEdit::new("report");
    let rt = runtime(state, 1280.0, 800.0);
    assert!(rt.find("browser-download-d2").is_some());
    assert!(rt.find("browser-download-d1").is_none());
    let mut state = rt.state;
    state.browser.downloads.search = rune::TextEdit::new("no-such-file");
    let rt = runtime(state, 1280.0, 800.0);
    assert!(rt.find("browser-downloads-no-results").is_some());
    assert!(rt.find("browser-download-d2").is_none());
}

#[test]
fn r5e_download_toggle_fetch_generations_and_events_update_state() {
    let mut state = downloads_state(Some("http://127.0.0.1:1"));
    let effects = update(&mut state, Action::BrowserDownloadsToggle);
    assert!(state.browser.downloads.open);
    let list_generation = state.browser.downloads.list_generation;
    let settings_generation = state.browser.downloads.settings_generation;
    assert_eq!(state.browser.downloads.pending_list, Some(list_generation));
    assert_eq!(
        state.browser.downloads.pending_settings,
        Some(settings_generation)
    );
    assert!(effects.iter().any(|effect| matches!(
        effect,
        Effect::BrowserDownloadsFetch { generation } if *generation == list_generation
    )));
    assert!(effects.iter().any(|effect| matches!(
        effect,
        Effect::BrowserDownloadSettingsFetch { generation } if *generation == settings_generation
    )));

    // Stale generations are ignored; matching generation applies.
    let stale = list_generation.wrapping_sub(1);
    let effects = update(
        &mut state,
        Action::BrowserDownloadsLoaded {
            generation: stale,
            downloads: vec![completed_record("stale", "stale.bin", true, true)],
        },
    );
    assert!(effects.is_empty());
    assert!(state.browser.downloads.records.is_empty());
    let done = completed_record("d1", "one.bin", true, true);
    let effects = update(
        &mut state,
        Action::BrowserDownloadsLoaded {
            generation: list_generation,
            downloads: vec![done.clone()],
        },
    );
    assert!(effects.is_empty());
    assert_eq!(state.browser.downloads.records, vec![done.clone()]);
    assert!(state.browser.downloads.loaded);
    assert!(!state.browser.downloads.loading);
    assert_eq!(state.browser.downloads.pending_list, None);

    // Settings generation guard.
    let settings = BrowserDownloadSettings {
        mode: BrowserDownloadMode::Ask,
        default_dir: "D:/downloads".into(),
        migrate_tracked_on_change: true,
    };
    update(
        &mut state,
        Action::BrowserDownloadSettingsLoaded {
            generation: settings_generation.wrapping_sub(1),
            settings: BrowserDownloadSettings::default(),
        },
    );
    assert!(!state.browser.downloads.settings_loaded);
    update(
        &mut state,
        Action::BrowserDownloadSettingsLoaded {
            generation: settings_generation,
            settings: settings.clone(),
        },
    );
    assert!(state.browser.downloads.settings_loaded);
    assert_eq!(state.browser.downloads.settings, settings);

    // Refreshing again and failing captures the error only for the active
    // generation.
    let effects = update(&mut state, Action::BrowserDownloadsFetch { generation: 0 });
    assert!(state.browser.downloads.loading);
    let generation = state.browser.downloads.pending_list.unwrap();
    assert!(matches!(
        effects.as_slice(),
        [Effect::BrowserDownloadsFetch { generation: effect_generation }]
            if *effect_generation == generation
    ));
    update(
        &mut state,
        Action::BrowserDownloadsFailed {
            generation: generation.wrapping_sub(1),
            message: "stale".into(),
        },
    );
    assert!(state.browser.downloads.error.is_none());
    update(
        &mut state,
        Action::BrowserDownloadsFailed {
            generation,
            message: "server unreachable".into(),
        },
    );
    assert_eq!(
        state.browser.downloads.error.as_deref(),
        Some("server unreachable")
    );
    assert!(state.browser.downloads.loaded);
    assert!(!state.browser.downloads.loading);

    // Engine/server events drive record upserts and list snapshots.
    let mut updated = record("d2", "event.bin", BrowserDownloadState::InProgress, 60);
    updated.received_bytes = 10;
    updated.total_bytes = Some(50);
    let effects = update(
        &mut state,
        Action::ServerEvent(EventEnvelope::new(
            "browser.download.updated",
            serde_json::to_value(&updated).unwrap(),
        )),
    );
    assert!(effects.is_empty());
    assert!(state.browser.downloads.record("d2").is_some());
    assert_eq!(
        state
            .browser
            .downloads
            .record("d1")
            .map(|record| record.id.as_str()),
        Some("d1")
    );
    updated.received_bytes = 30;
    update(
        &mut state,
        Action::ServerEvent(EventEnvelope::new(
            "browser.download.updated",
            serde_json::to_value(&updated).unwrap(),
        )),
    );
    assert_eq!(
        state.browser.downloads.record("d2").unwrap().received_bytes,
        30
    );
    let snapshot = vec![completed_record("d3", "changed.bin", true, true)];
    let effects = update(
        &mut state,
        Action::ServerEvent(EventEnvelope::new(
            "browser.downloads.changed",
            serde_json::json!({ "downloads": snapshot }),
        )),
    );
    assert!(effects.is_empty());
    assert_eq!(state.browser.downloads.records, snapshot);

    // Offline toggle still opens truthfully with an offline error.
    let mut offline = shell_state(None);
    let effects = update(&mut offline, Action::BrowserDownloadsToggle);
    assert!(effects.is_empty());
    assert!(offline.browser.downloads.open);
    assert_eq!(
        offline.browser.downloads.error.as_deref(),
        Some("Server unavailable; browser cannot open")
    );
}

#[test]
fn r5e_download_actions_dispatch_effects_and_pause_confirmation() {
    let mut state = downloads_state(Some("http://127.0.0.1:1"));
    let mut active = record("d1", "active.bin", BrowserDownloadState::InProgress, 80);
    active.received_bytes = 10;
    active.total_bytes = Some(100);
    let mut resumable = record("d7", "resume.bin", BrowserDownloadState::InProgress, 75);
    resumable.can_resume = true;
    let paused = record("d5", "paused.zip", BrowserDownloadState::Paused, 70);
    let mut failed = record("d4", "failed.bin", BrowserDownloadState::Failed, 65);
    failed.error = Some("interrupted".into());
    let completed = completed_record("d2", "done.pdf", true, true);
    let missing = completed_record("d3", "missing.pdf", false, true);
    update(
        &mut state,
        Action::BrowserDownloadsSnapshot {
            downloads: vec![
                active.clone(),
                resumable,
                paused,
                failed,
                completed.clone(),
                missing.clone(),
            ],
        },
    );

    // Non-resumable pause opens the confirmation dialog without dispatching.
    let effects = update(&mut state, Action::BrowserDownloadPause("d1".into()));
    assert!(effects.is_empty());
    assert_eq!(state.browser.downloads.pause_confirm.as_deref(), Some("d1"));
    let effects = update(&mut state, Action::BrowserDownloadPauseConfirm);
    assert!(matches!(
        effects.as_slice(),
        [Effect::BrowserDownloadPause { id }] if id == "d1"
    ));
    assert!(state.browser.downloads.pause_confirm.is_none());

    // Cancel path keeps the requested id and leaves the menu usable.
    update(&mut state, Action::BrowserDownloadPause("d1".into()));
    assert_eq!(state.browser.downloads.pause_confirm.as_deref(), Some("d1"));
    update(&mut state, Action::BrowserDownloadPauseCancel);
    assert!(state.browser.downloads.pause_confirm.is_none());

    // Resumable pause dispatches directly.
    let effects = update(&mut state, Action::BrowserDownloadPause("d7".into()));
    assert!(matches!(
        effects.as_slice(),
        [Effect::BrowserDownloadPause { id }] if id == "d7"
    ));
    assert!(state.browser.downloads.pause_confirm.is_none());

    let effects = update(&mut state, Action::BrowserDownloadResume("d5".into()));
    assert!(matches!(
        effects.as_slice(),
        [Effect::BrowserDownloadResume { id }] if id == "d5"
    ));
    let effects = update(&mut state, Action::BrowserDownloadCancel("d1".into()));
    assert!(matches!(
        effects.as_slice(),
        [Effect::BrowserDownloadCancel { id }] if id == "d1"
    ));
    let effects = update(&mut state, Action::BrowserDownloadOpen("d2".into()));
    assert!(matches!(
        effects.as_slice(),
        [Effect::BrowserDownloadOpen { id }] if id == "d2"
    ));
    let effects = update(&mut state, Action::BrowserDownloadShow("d2".into()));
    assert!(matches!(
        effects.as_slice(),
        [Effect::BrowserDownloadShow { id }] if id == "d2"
    ));
    let effects = update(&mut state, Action::BrowserDownloadDeleteFile("d2".into()));
    assert!(matches!(
        effects.as_slice(),
        [Effect::BrowserDownloadDeleteFile { id }] if id == "d2"
    ));
    let effects = update(&mut state, Action::BrowserDownloadRemove("d2".into()));
    assert!(matches!(
        effects.as_slice(),
        [Effect::BrowserDownloadRemove { id }] if id == "d2"
    ));
    let effects = update(&mut state, Action::BrowserDownloadCopyLink("d2".into()));
    assert!(matches!(
        effects.as_slice(),
        [Effect::BrowserCopyText { text }] if *text == completed.url
    ));
    assert!(state.browser.downloads.notice.is_some());

    let effects = update(&mut state, Action::BrowserDownloadRedownload("d4".into()));
    assert!(
        effects.iter().any(|effect| matches!(
            effect,
            Effect::BrowserDownloadRedownload { id, tab_id }
                if id == "d4" && tab_id.as_deref() == Some("browser-1")
        )),
        "effects: {effects:?}"
    );
    assert!(state.browser.downloads.redownloading.contains("d4"));
    // A transport failure clears the transient redownload state and surfaces
    // the error.
    update(
        &mut state,
        Action::BrowserDownloadActionFailed {
            id: Some("d4".into()),
            message: "unavailable: browser engine does not support download redownload".into(),
        },
    );
    assert!(!state.browser.downloads.redownloading.contains("d4"));
    assert!(
        state
            .browser
            .downloads
            .action_error
            .as_deref()
            .unwrap_or_default()
            .contains("redownload")
    );
    assert!(
        state
            .toasts
            .iter()
            .any(|toast| toast.text.contains("redownload"))
    );

    let effects = update(&mut state, Action::BrowserDownloadsClear);
    assert!(matches!(
        effects.as_slice(),
        [Effect::BrowserDownloadClearHistory]
    ));
    let effects = update(&mut state, Action::BrowserDownloadsOpenFolder);
    assert!(matches!(
        effects.as_slice(),
        [Effect::BrowserDownloadOpenFolder]
    ));
    let effects = update(
        &mut state,
        Action::BrowserDownloadActionDone {
            action: "delete-file".into(),
        },
    );
    assert!(effects.is_empty());
    assert!(state.browser.downloads.action_error.is_none());
    assert!(state.browser.downloads.notice.is_some());

    // Missing/non-active records do not dispatch destructive actions.
    let mut missing_only = downloads_state(Some("http://127.0.0.1:1"));
    update(
        &mut missing_only,
        Action::BrowserDownloadsSnapshot {
            downloads: vec![missing],
        },
    );
    assert!(
        update(
            &mut missing_only,
            Action::BrowserDownloadResume("d3".into())
        )
        .is_empty()
    );
    assert!(
        update(
            &mut missing_only,
            Action::BrowserDownloadCancel("d3".into())
        )
        .is_empty()
    );
    assert!(update(&mut missing_only, Action::BrowserDownloadPause("d3".into())).is_empty());

    // Offline actions fail explicitly instead of pretending success.
    let mut offline = downloads_state(None);
    update(
        &mut offline,
        Action::BrowserDownloadsSnapshot {
            downloads: vec![completed],
        },
    );
    let effects = update(&mut offline, Action::BrowserDownloadOpen("d2".into()));
    assert!(effects.is_empty());
    assert!(offline.browser.downloads.action_error.is_some());
}

#[test]
fn r5e_download_settings_mode_path_picker_and_migration_effect() {
    let mut state = downloads_state(Some("http://127.0.0.1:1"));
    state
        .browser
        .downloads
        .apply_settings(BrowserDownloadSettings {
            mode: BrowserDownloadMode::Auto,
            default_dir: "C:/old-downloads".into(),
            migrate_tracked_on_change: false,
        });
    let effects = update(&mut state, Action::BrowserDownloadSettingsDialogOpen);
    assert!(state.browser.downloads.settings_dialog_open);
    assert!(
        effects
            .iter()
            .any(|effect| matches!(effect, Effect::BrowserDownloadSettingsFetch { .. }))
    );
    let fetch_generation = state.browser.downloads.pending_settings.unwrap();
    update(
        &mut state,
        Action::BrowserDownloadSettingsLoaded {
            generation: fetch_generation,
            settings: BrowserDownloadSettings {
                mode: BrowserDownloadMode::Auto,
                default_dir: "C:/old-downloads".into(),
                migrate_tracked_on_change: false,
            },
        },
    );

    let effects = update(
        &mut state,
        Action::BrowserDownloadSettingsModeSelected(BrowserDownloadMode::Ask),
    );
    let generation = state.browser.downloads.pending_settings.unwrap();
    assert!(state.browser.downloads.settings_loading);
    assert!(effects.iter().any(|effect| match effect {
        Effect::BrowserDownloadUpdateSettings {
            request,
            generation: effect_generation,
        } => {
            *effect_generation == generation
                && request.mode == Some(BrowserDownloadMode::Ask)
                && request.default_dir.is_none()
                && request.migrate_tracked_on_change.is_none()
        }
        _ => false,
    }));
    // While a settings request is in flight, another change is ignored.
    assert!(update(&mut state, Action::BrowserDownloadSettingsMigrateToggle).is_empty());

    let migrated_record = completed_record("d1", "moved.bin", true, true);
    let updated_settings = BrowserDownloadSettings {
        mode: BrowserDownloadMode::Ask,
        default_dir: "C:/old-downloads".into(),
        migrate_tracked_on_change: false,
    };
    update(
        &mut state,
        Action::BrowserDownloadSettingsUpdated {
            generation: generation.wrapping_sub(1),
            settings: BrowserDownloadSettings::default(),
            downloads: vec![],
        },
    );
    assert_eq!(
        state.browser.downloads.settings.mode,
        BrowserDownloadMode::Auto
    );
    update(
        &mut state,
        Action::BrowserDownloadSettingsUpdated {
            generation,
            settings: updated_settings.clone(),
            downloads: vec![migrated_record.clone()],
        },
    );
    assert_eq!(
        state.browser.downloads.settings.mode,
        BrowserDownloadMode::Ask
    );
    assert!(state.browser.downloads.settings_loaded);
    assert!(!state.browser.downloads.settings_loading);
    assert_eq!(
        state.browser.downloads.records,
        vec![migrated_record.clone()]
    );

    let effects = update(&mut state, Action::BrowserDownloadSettingsMigrateToggle);
    let generation = state.browser.downloads.pending_settings.unwrap();
    assert!(effects.iter().any(|effect| match effect {
        Effect::BrowserDownloadUpdateSettings {
            request,
            generation: effect_generation,
        } => {
            *effect_generation == generation
                && request.mode.is_none()
                && request.default_dir.is_none()
                && request.migrate_tracked_on_change == Some(true)
        }
        _ => false,
    }));
    update(
        &mut state,
        Action::BrowserDownloadSettingsUpdated {
            generation,
            settings: BrowserDownloadSettings {
                mode: BrowserDownloadMode::Ask,
                default_dir: "C:/old-downloads".into(),
                migrate_tracked_on_change: true,
            },
            downloads: vec![migrated_record.clone()],
        },
    );

    // Path picker: same path is a no-op; a new path dispatches update-settings
    // and applies the migrated list returned by the server.
    let effects = update(
        &mut state,
        Action::BrowserDownloadSettingsDefaultDirPicked {
            path: "C:/old-downloads".into(),
        },
    );
    assert!(effects.is_empty());
    assert!(!state.browser.downloads.settings_loading);
    let effects = update(
        &mut state,
        Action::BrowserDownloadSettingsDefaultDirPicked {
            path: "D:/new-downloads".into(),
        },
    );
    let generation = state.browser.downloads.pending_settings.unwrap();
    assert!(effects.iter().any(|effect| match effect {
        Effect::BrowserDownloadUpdateSettings {
            request,
            generation: effect_generation,
        } => {
            *effect_generation == generation
                && request.mode.is_none()
                && request.default_dir.as_deref() == Some("D:/new-downloads")
                && request.migrate_tracked_on_change.is_none()
        }
        _ => false,
    }));
    update(
        &mut state,
        Action::BrowserDownloadSettingsUpdateFailed {
            generation,
            message: "downloads_active: active downloads must finish".into(),
        },
    );
    assert!(!state.browser.downloads.settings_loading);
    assert!(
        state
            .browser
            .downloads
            .settings_error
            .as_deref()
            .unwrap_or_default()
            .contains("downloads_active")
    );
    assert_eq!(
        state.browser.downloads.settings.default_dir,
        "C:/old-downloads"
    );

    // Settings dialog renders mode options, path picker and migrate toggle.
    state.browser.downloads.settings_error = None;
    let rt = runtime(state, 1280.0, 800.0);
    for key in [
        "browser-download-settings",
        "browser-download-settings-close",
        "browser-download-settings-mode",
        "browser-download-settings-mode-auto",
        "browser-download-settings-mode-ask",
        "browser-download-settings-path",
        "browser-download-settings-pick",
        "browser-download-settings-migrate",
        "browser-download-settings-clear",
        "browser-download-settings-done",
    ] {
        assert!(rt.find(key).is_some(), "missing key {key}");
    }
    assert!(element_text(&rt, "browser-download-settings-path").contains("C:/old-downloads"));
}

#[test]
fn r5e_download_ui_pause_dialog_toolbar_toggle_and_center_button() {
    let mut state = downloads_state(Some("http://127.0.0.1:1"));
    let mut active = record("d1", "active.bin", BrowserDownloadState::InProgress, 80);
    active.received_bytes = 10;
    active.total_bytes = Some(100);
    let mut failed = record("d4", "bad.bin", BrowserDownloadState::Failed, 70);
    failed.error = Some("network_failed".into());
    update(
        &mut state,
        Action::BrowserDownloadsSnapshot {
            downloads: vec![active, failed],
        },
    );
    let mut rt = runtime(state, 1280.0, 800.0);
    assert!(rt.find("browser-downloads-menu").is_none());
    click(&mut rt, "browser-downloads-button");
    assert!(rt.state.browser.downloads.open);
    assert!(rt.find("browser-downloads-menu").is_some());
    // Clicking the non-resumable pause button opens the dialog (no effect).
    click(&mut rt, "browser-download-pause-d1");
    assert_eq!(
        rt.state.browser.downloads.pause_confirm.as_deref(),
        Some("d1")
    );
    assert!(rt.find("browser-download-pause-dialog").is_some());
    assert!(rt.find("browser-download-pause-file").is_some());
    assert!(rt.find("browser-download-pause-confirm").is_some());
    assert!(rt.find("browser-download-pause-cancel").is_some());
    click(&mut rt, "browser-download-pause-cancel");
    assert!(rt.state.browser.downloads.pause_confirm.is_none());
    assert!(rt.find("browser-download-pause-dialog").is_none());
    assert!(rt.find("browser-downloads-menu").is_some());

    // Escape first dismisses the pause confirmation, then the popover.
    click(&mut rt, "browser-download-pause-d1");
    press(&mut rt, rune::Key::Escape);
    assert!(rt.state.browser.downloads.pause_confirm.is_none());
    assert!(rt.state.browser.downloads.open);
    press(&mut rt, rune::Key::Escape);
    assert!(!rt.state.browser.downloads.open);
    assert!(rt.find("browser-downloads-menu").is_none());

    // Center browser toolbar exposes its own prefixed download button.
    let mut center = downloads_state(Some("http://127.0.0.1:1"));
    center.shell.center_tabs = vec![CenterTab {
        id: "center-1".into(),
        kind: CenterTabKind::Browser,
        ref_id: Some("browser-1".into()),
    }];
    center.shell.center_active_tab_id = Some("center-1".into());
    center.shell.active_tool = ToolId::Files;
    let rt = runtime(center, 1280.0, 800.0);
    assert!(rt.find("center-browser-downloads-button").is_some());
    assert!(rt.find("browser-downloads-button").is_none());
}

#[test]
fn r5e_download_ui_empty_state_and_primary_actions_render() {
    let mut state = downloads_state(Some("http://127.0.0.1:1"));
    state.browser.downloads.open = true;
    let rt = runtime(state, 1280.0, 800.0);
    assert!(rt.find("browser-downloads-empty").is_some());
    assert!(rt.find("browser-downloads-clear").is_some());
    assert!(rt.find("browser-downloads-menu").is_some());

    let mut state = downloads_state(Some("http://127.0.0.1:1"));
    state.browser.downloads.open = true;
    state
        .browser
        .downloads
        .apply_settings(BrowserDownloadSettings {
            mode: BrowserDownloadMode::Ask,
            default_dir: "D:/downloads".into(),
            migrate_tracked_on_change: true,
        });
    let completed = completed_record("d2", "done.pdf", true, true);
    let mut failed = record("d4", "bad.bin", BrowserDownloadState::Failed, 70);
    failed.error = Some("network_failed".into());
    update(
        &mut state,
        Action::BrowserDownloadsSnapshot {
            downloads: vec![completed, failed],
        },
    );
    let mut rt = runtime(state, 1280.0, 800.0);
    assert!(rt.find("browser-downloads-empty").is_none());
    assert!(rt.find("browser-download-open-d2").is_some());
    assert!(rt.find("browser-download-show-d2").is_some());
    assert!(rt.find("browser-download-delete-d2").is_some());
    assert!(rt.find("browser-download-copy-d2").is_some());
    assert!(rt.find("browser-download-remove-d2").is_some());
    assert!(rt.find("browser-download-redownload-d4").is_some());
    // Popover mode toggle reflects ask mode and dispatches settings change.
    let tree = rt.accessibility_tree();
    assert_eq!(
        a11y_node(&tree, "browser-download-settings-mode-toggle").toggled(),
        Some(rune::a11y::Toggled::False)
    );
    rt.update(|state, _| {
        let _ = crate::app::update::update(
            state,
            Action::BrowserDownloadSettingsModeSelected(BrowserDownloadMode::Auto),
        );
    });
    assert!(rt.state.browser.downloads.settings_loading);

    // Open settings from the popover footer renders the settings dialog.
    let mut state = rt.state;
    state.browser.downloads.settings_loading = false;
    state.browser.downloads.open = true;
    state.browser.downloads.settings_dialog_open = true;
    let rt = runtime(state, 1280.0, 800.0);
    assert!(rt.find("browser-download-settings").is_some());
    assert!(rt.find("browser-download-settings-mode-ask").is_some());
    let tree = rt.accessibility_tree();
    assert_eq!(
        a11y_node(&tree, "browser-download-settings-migrate").toggled(),
        Some(rune::a11y::Toggled::True)
    );
}
