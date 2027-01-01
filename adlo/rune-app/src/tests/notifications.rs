use super::support::*;
use crate::app::scenes;
use crate::app::state::{AppState, SettingsGroup};
use crate::app::update::{Action, Effect, update};
use crate::features::notifications::{
    NotificationKind, UpdatePhase, format_relative_time, remove_conflict_notifications,
};
use crate::features::settings::model::AboutDialogKind;
use adlo_protocol::{
    GitSnapshot, Language, Preferences, UpdateCheckResult, UpdateDecision, UpdateSourceResult,
    UpdateSourceStateKind,
};

fn state_with_language(online: bool, language: Language) -> AppState {
    let mut state = AppState::new(
        if online {
            Some("http://127.0.0.1:9".into())
        } else {
            None
        },
        None,
    );
    state.language = language;
    state
}

fn result_with(
    decision: UpdateDecision,
    version: Option<&str>,
    notes: Option<&str>,
    error: Option<&str>,
    checked_at: u64,
) -> UpdateCheckResult {
    UpdateCheckResult {
        current_version: "0.3.0".into(),
        decision,
        newest_version: version.map(str::to_string),
        notes: notes.map(str::to_string),
        download_url: version
            .map(|value| format!("https://example.test/Adlo_{value}_x64-setup.exe")),
        source: version.map(|_| "https://gitee.example/latest.json".into()),
        sources: vec![UpdateSourceResult {
            source: "https://gitee.example/latest.json".into(),
            state: match decision {
                UpdateDecision::UpdateAvailable => UpdateSourceStateKind::Update,
                UpdateDecision::UpToDate => UpdateSourceStateKind::UpToDate,
                UpdateDecision::Unavailable => UpdateSourceStateKind::Unavailable,
            },
            version: version.map(str::to_string),
            error: error.map(str::to_string),
        }],
        error: error.map(str::to_string),
        checked_at,
    }
}

fn conflict_snapshot(conflicts: &[&str]) -> GitSnapshot {
    let mut snapshot = r3_changes_snapshot(true);
    snapshot.branch = Some("feature/login".into());
    snapshot.conflicts = conflicts.iter().map(|path| (*path).to_string()).collect();
    snapshot
}

fn apply_status(state: &mut AppState, snapshot: GitSnapshot) {
    let generation = state.changes.begin_status_request();
    update(
        state,
        Action::ChangesStatusLoaded {
            snapshot,
            generation,
        },
    );
}

#[test]
fn notification_store_unread_read_expand_remove_clear_and_relative_time() {
    let mut state = state_with_language(false, Language::EnUs);
    state.notifications.now_ms = 1_000_000_000;
    let first = state.notifications.push_new(
        NotificationKind::Conflict,
        "Merge conflict".into(),
        "summary one".into(),
        "full info one".into(),
        1_000_000_000 - 120_000,
    );
    let second = state.notifications.push_new(
        NotificationKind::Conflict,
        "Merge conflict".into(),
        "summary two".into(),
        "full info two".into(),
        1_000_000_000,
    );
    // Newest first.
    assert_eq!(state.notifications.items[0].id, second);
    assert_eq!(state.notifications.items[1].id, first);
    assert_eq!(state.notifications.unread_count(), 2);
    assert_eq!(state.notifications.badge_text().as_deref(), Some("2"));
    // Relative time formatting matches legacy buckets.
    assert_eq!(
        format_relative_time(
            state.notifications.items[1].timestamp,
            state.notifications.now_ms,
            Language::EnUs
        ),
        "2 min ago"
    );
    assert_eq!(
        format_relative_time(
            state.notifications.items[0].timestamp,
            state.notifications.now_ms,
            Language::EnUs
        ),
        "Just now"
    );
    assert_eq!(
        format_relative_time(
            state.notifications.now_ms - 2 * 86_400_000,
            state.notifications.now_ms,
            Language::ZhCn
        ),
        "2 天前"
    );

    // mark read / expand / remove / clear.
    let newest = state.notifications.items[0].id.clone();
    update(&mut state, Action::NotificationMarkRead(newest.clone()));
    assert!(state.notifications.items[0].read);
    assert_eq!(state.notifications.unread_count(), 1);
    update(&mut state, Action::NotificationToggleExpand(newest.clone()));
    assert!(state.notifications.items[0].expanded);
    update(&mut state, Action::NotificationToggleExpand(newest));
    assert!(!state.notifications.items[0].expanded);
    let id = state.notifications.items[1].id.clone();
    update(&mut state, Action::NotificationClose(id));
    assert_eq!(state.notifications.items.len(), 1);
    update(&mut state, Action::NotificationsMarkAllRead);
    assert_eq!(state.notifications.unread_count(), 0);
    assert!(state.notifications.badge_text().is_none());
    update(&mut state, Action::NotificationsClearAll);
    assert!(state.notifications.items.is_empty());

    // Copy action uses the existing clipboard effect and marks the card read.
    let id = state.notifications.push_new(
        NotificationKind::Conflict,
        "Merge conflict".into(),
        "summary".into(),
        "conflict details".into(),
        10,
    );
    let effects = update(&mut state, Action::NotificationCopy(id.clone()));
    assert!(
        matches!(effects.as_slice(), [Effect::BrowserCopyText { text }] if text == "conflict details")
    );
    assert!(state.notifications.get(&id).unwrap().read);
    assert!(
        state
            .toasts
            .iter()
            .any(|toast| toast.text == "Notification details copied")
    );

    // The 100-item cap and 99+ badge.
    let mut state = state_with_language(false, Language::EnUs);
    for index in 0..105 {
        state.notifications.push_new(
            NotificationKind::Conflict,
            "Merge conflict".into(),
            format!("summary {index}"),
            "details".into(),
            index,
        );
    }
    assert_eq!(state.notifications.items.len(), 100);
    assert_eq!(state.notifications.unread_count(), 100);
    assert_eq!(state.notifications.badge_text().as_deref(), Some("99+"));
}

#[test]
fn titlebar_bell_dropdown_empty_conflict_card_and_actions() {
    let mut state = state_with_language(false, Language::EnUs);
    scenes::scene_shell(&mut state);
    let mut rt = runtime(state, 1280.0, 800.0);
    let tree = rt.accessibility_tree();
    assert!(!a11y_node(&tree, "titlebar-notifications").is_disabled());
    assert!(rt.find("titlebar-notifications-count").is_none());

    // Open empty panel.
    click(&mut rt, "titlebar-notifications");
    assert!(rt.state.notifications.panel_open);
    assert!(rt.find("notifications-panel").is_some());
    assert!(rt.find("notifications-empty").is_some());
    assert!(rt.find("notifications-mark-all-read").is_some());
    assert!(rt.find("notifications-clear-all").is_some());
    assert!(rt.find("notifications-check-update").is_some());
    // Escape closes the panel.
    press(&mut rt, rune::Key::Escape);
    assert!(!rt.state.notifications.panel_open);
    assert!(rt.find("notifications-panel").is_none());

    // Add a conflict notification and verify badge + card actions.
    let mut id = String::new();
    rt.update(|s, _| {
        let now = s.notifications.now_ms;
        id = s.notifications.push_new(
            NotificationKind::Conflict,
            "Merge conflict".into(),
            "Merge conflicts detected in 2 files".into(),
            "Current branch: main\nConflicted files:\n  - a.rs\n  - b.rs".into(),
            now,
        );
    });
    rt.frame(0.0);
    assert!(rt.find("titlebar-notifications-count").is_some());
    click(&mut rt, "titlebar-notifications");
    assert!(rt.find(&format!("notification-{id}")).is_some());
    assert!(rt.find(&format!("notification-expand-{id}")).is_some());
    assert!(rt.find(&format!("notification-copy-{id}")).is_some());
    assert!(rt.find(&format!("notification-close-{id}")).is_some());
    assert!(rt.find(&format!("notification-details-{id}")).is_none());
    click(&mut rt, &format!("notification-expand-{id}"));
    assert!(rt.state.notifications.get(&id).unwrap().expanded);
    assert!(rt.find(&format!("notification-details-{id}")).is_some());
    // Card press marks read.
    click(&mut rt, &format!("notification-{id}"));
    assert!(rt.state.notifications.get(&id).unwrap().read);
    click(&mut rt, &format!("notification-close-{id}"));
    assert!(rt.state.notifications.get(&id).is_none());
    assert!(rt.find("notifications-empty").is_some());

    // Mark all read clears the badge without closing card list.
    let mut id = String::new();
    rt.update(|s, _| {
        id = s.notifications.push_new(
            NotificationKind::Conflict,
            "Merge conflict".into(),
            "summary".into(),
            "details".into(),
            1,
        );
    });
    rt.frame(0.0);
    assert!(rt.find("titlebar-notifications-count").is_some());
    let reopened = !rt.state.notifications.panel_open;
    if reopened {
        click(&mut rt, "titlebar-notifications");
    }
    click(&mut rt, "notifications-mark-all-read");
    assert_eq!(rt.state.notifications.unread_count(), 0);
    assert!(rt.find("titlebar-notifications-count").is_none());
    click(&mut rt, "notifications-clear-all");
    assert!(rt.state.notifications.get(&id).is_none());
    assert!(rt.find("notifications-empty").is_some());
}

#[test]
fn conflict_notifications_follow_real_status_dedupe_and_clear() {
    let mut state = state_with_language(false, Language::EnUs);
    state.notifications.now_ms = 1000;
    apply_status(
        &mut state,
        conflict_snapshot(&["src/b.rs", "src/a.rs", "src/a.rs"]),
    );
    let conflicts: Vec<_> = state
        .notifications
        .items
        .iter()
        .filter(|item| item.kind == NotificationKind::Conflict)
        .collect();
    assert_eq!(conflicts.len(), 1);
    assert!(conflicts[0].summary.contains('2'));
    assert!(conflicts[0].full_info.contains("feature/login"));
    assert!(conflicts[0].full_info.contains("src/a.rs"));
    assert!(conflicts[0].full_info.contains("src/b.rs"));
    assert_eq!(state.notifications.unread_count(), 1);
    let first_id = conflicts[0].id.clone();
    let first_timestamp = conflicts[0].timestamp;

    // Repeated refresh of the same conflict set must not duplicate.
    apply_status(&mut state, conflict_snapshot(&["src/a.rs", "src/b.rs"]));
    assert_eq!(
        state
            .notifications
            .items
            .iter()
            .filter(|item| item.kind == NotificationKind::Conflict)
            .count(),
        1
    );
    assert_eq!(
        state.notifications.get(&first_id).unwrap().timestamp,
        first_timestamp
    );

    // Different conflict set replaces the old notification.
    apply_status(&mut state, conflict_snapshot(&["src/c.rs"]));
    assert_eq!(
        state
            .notifications
            .items
            .iter()
            .filter(|item| item.kind == NotificationKind::Conflict)
            .count(),
        1
    );
    assert!(state.notifications.items[0].summary.contains('1'));
    assert!(state.notifications.items[0].full_info.contains("src/c.rs"));

    // Resolving conflicts removes the stale card.
    apply_status(&mut state, r3_changes_snapshot(true));
    assert!(
        state
            .notifications
            .items
            .iter()
            .all(|item| item.kind != NotificationKind::Conflict)
    );
    assert!(state.notifications.conflict_signature.is_none());

    // Clear-all preserves the signature so the same unresolved conflict does
    // not pop back on the next refresh; a changed conflict still notifies.
    apply_status(&mut state, conflict_snapshot(&["src/d.rs"]));
    assert_eq!(state.notifications.items.len(), 1);
    update(&mut state, Action::NotificationsClearAll);
    assert!(state.notifications.items.is_empty());
    apply_status(&mut state, conflict_snapshot(&["src/d.rs"]));
    assert!(state.notifications.items.is_empty());
    apply_status(&mut state, conflict_snapshot(&["src/e.rs"]));
    assert_eq!(state.notifications.items.len(), 1);
    assert!(state.notifications.items[0].full_info.contains("src/e.rs"));

    // Direct removal helper resets conflict dedupe state.
    assert_eq!(remove_conflict_notifications(&mut state.notifications), 1);
    assert!(state.notifications.conflict_signature.is_none());

    // Non-repo/empty snapshots never fake a conflict notification.
    let mut clean = state_with_language(false, Language::EnUs);
    apply_status(&mut clean, r3_changes_snapshot(false));
    assert!(clean.notifications.items.is_empty());
}

#[test]
fn update_check_result_creates_notification_persists_and_honors_skip() {
    let mut state = state_with_language(true, Language::EnUs);
    let effects = update(&mut state, Action::UpdateCheckRequested { manual: false });
    assert!(matches!(
        effects.as_slice(),
        [Effect::CheckUpdate { current_version, language }]
            if language == "en" && !current_version.is_empty()
    ));
    assert!(state.update_check.checking);
    assert_eq!(state.update_check.phase(), UpdatePhase::Checking);
    // Re-entrant check requests are ignored while checking.
    assert!(update(&mut state, Action::UpdateCheckRequested { manual: false }).is_empty());

    let result = result_with(
        UpdateDecision::UpdateAvailable,
        Some("0.4.0"),
        Some("Fixed a crash"),
        None,
        1_700_000_000_000,
    );
    let effects = update(&mut state, Action::UpdateCheckLoaded(result.clone()));
    assert!(!state.update_check.checking);
    assert_eq!(state.update_check.phase(), UpdatePhase::Available);
    assert_eq!(state.update_check.available_version(), Some("0.4.0"));
    let patch = effects
        .iter()
        .find_map(|effect| match effect {
            Effect::PatchPreferences { patch, .. } => Some(patch),
            _ => None,
        })
        .expect("last checked persists via preferences patch");
    assert_eq!(patch.update_last_checked_at, Some(1_700_000_000_000));
    assert_eq!(
        state.preferences.update_last_checked_at,
        Some(1_700_000_000_000)
    );
    assert_eq!(state.preferences.skipped_update_version, None);
    let updates: Vec<_> = state
        .notifications
        .items
        .iter()
        .filter(|item| item.kind == NotificationKind::Update)
        .collect();
    assert_eq!(updates.len(), 1);
    assert_eq!(updates[0].id, "update-0.4.0");
    assert_eq!(updates[0].version.as_deref(), Some("0.4.0"));
    assert_eq!(updates[0].summary, "Fixed a crash");
    assert_eq!(
        updates[0].source.as_deref(),
        Some("https://gitee.example/latest.json")
    );
    assert_eq!(
        updates[0].download_url.as_deref(),
        Some("https://example.test/Adlo_0.4.0_x64-setup.exe")
    );
    assert_eq!(state.notifications.unread_count(), 1);

    // Repeating the same result updates in place without duplicates.
    update(&mut state, Action::UpdateCheckLoaded(result.clone()));
    assert_eq!(
        state
            .notifications
            .items
            .iter()
            .filter(|item| item.kind == NotificationKind::Update)
            .count(),
        1
    );

    // Skip removes the card and persists skippedUpdateVersion.
    let effects = update(&mut state, Action::NotificationSkipVersion);
    let patch = effects
        .iter()
        .find_map(|effect| match effect {
            Effect::PatchPreferences { patch, .. } => Some(patch),
            _ => None,
        })
        .expect("skip persists via preferences patch");
    assert_eq!(patch.skipped_update_version.as_deref(), Some("0.4.0"));
    assert_eq!(
        state.preferences.skipped_update_version.as_deref(),
        Some("0.4.0")
    );
    assert!(
        state
            .notifications
            .items
            .iter()
            .all(|item| item.kind != NotificationKind::Update)
    );
    assert!(state.update_check.result.is_none());

    // Automatic re-check of the skipped version does not recreate the card.
    update(&mut state, Action::UpdateCheckRequested { manual: false });
    update(&mut state, Action::UpdateCheckLoaded(result.clone()));
    assert!(
        state
            .notifications
            .items
            .iter()
            .all(|item| item.kind != NotificationKind::Update)
    );
    // Manual re-check bypasses skip and restores the card.
    update(&mut state, Action::UpdateCheckRequested { manual: true });
    update(&mut state, Action::UpdateCheckLoaded(result.clone()));
    assert_eq!(
        state
            .notifications
            .items
            .iter()
            .filter(|item| item.kind == NotificationKind::Update)
            .count(),
        1
    );

    // Up-to-date clears stale update cards; unavailable does not fake one.
    let up_to_date = result_with(
        UpdateDecision::UpToDate,
        None,
        None,
        None,
        1_700_000_001_000,
    );
    update(&mut state, Action::UpdateCheckLoaded(up_to_date));
    assert_eq!(state.update_check.phase(), UpdatePhase::UpToDate);
    assert!(
        state
            .notifications
            .items
            .iter()
            .all(|item| item.kind != NotificationKind::Update)
    );
    let unavailable = result_with(
        UpdateDecision::Unavailable,
        None,
        None,
        Some("HTTP 502"),
        1_700_000_002_000,
    );
    update(&mut state, Action::UpdateCheckLoaded(unavailable));
    assert_eq!(state.update_check.phase(), UpdatePhase::Unavailable);
    assert_eq!(
        state
            .update_check
            .result
            .as_ref()
            .and_then(|result| result.error.as_deref()),
        Some("HTTP 502")
    );
    assert!(
        state
            .notifications
            .items
            .iter()
            .all(|item| item.kind != NotificationKind::Update)
    );

    // Transport/route failure maps to the error phase.
    update(
        &mut state,
        Action::UpdateCheckFailed("connection refused".into()),
    );
    assert_eq!(state.update_check.phase(), UpdatePhase::Error);
    assert_eq!(
        state.update_check.error.as_deref(),
        Some("connection refused")
    );

    // Offline check fails truthfully without an effect.
    let mut offline = state_with_language(false, Language::EnUs);
    assert!(update(&mut offline, Action::UpdateCheckRequested { manual: true }).is_empty());
    assert_eq!(offline.update_check.phase(), UpdatePhase::Error);
    assert!(offline.update_check.error.is_some());
}

#[test]
fn update_card_titlebar_and_about_row_render_real_check_states() {
    // Update card in the notification dropdown with truthful disabled actions.
    let mut state = state_with_language(false, Language::EnUs);
    scenes::scene_shell(&mut state);
    let result = result_with(
        UpdateDecision::UpdateAvailable,
        Some("0.4.0"),
        Some("Fixed a crash"),
        None,
        1_700_000_000_000,
    );
    update(&mut state, Action::UpdateCheckLoaded(result));
    let mut rt = runtime(state, 1280.0, 800.0);
    assert!(rt.find("titlebar-notifications-count").is_some());
    click(&mut rt, "titlebar-notifications");
    assert!(rt.find("notification-update-0.4.0").is_some());
    assert!(rt.find("notification-expand-update-0.4.0").is_some());
    assert!(rt.find("notification-copy-update-0.4.0").is_some());
    assert!(rt.find("notification-skip-version").is_some());
    assert!(rt.find("notification-download").is_some());
    assert!(rt.find("notification-install").is_some());
    assert!(rt.find("notification-install-note").is_some());
    let tree = rt.accessibility_tree();
    assert!(a11y_node(&tree, "notification-download").is_disabled());
    assert!(a11y_node(&tree, "notification-install").is_disabled());
    click(&mut rt, "notification-expand-update-0.4.0");
    assert!(rt.find("notification-details-update-0.4.0").is_some());
    click(&mut rt, "notification-skip-version");
    assert!(rt.state.notifications.get("update-0.4.0").is_none());
    assert_eq!(
        rt.state.preferences.skipped_update_version.as_deref(),
        Some("0.4.0")
    );
    assert!(rt.find("notifications-empty").is_some());

    // About row: default idle/never checked, but check/download/install keys exist.
    let mut about = state_with_language(false, Language::EnUs);
    update(&mut about, Action::OpenSettingsGroup(SettingsGroup::About));
    let mut rt = runtime(about, 1280.0, 800.0);
    for key in [
        "settings-about-update",
        "settings-about-update-note",
        "settings-about-update-check",
        "settings-about-update-download",
        "settings-about-update-install",
        "settings-about-update-install-note",
    ] {
        assert!(rt.find(key).is_some(), "about update key missing: {key}");
    }
    let tree = rt.accessibility_tree();
    assert!(a11y_node(&tree, "settings-about-update-download").is_disabled());
    assert!(a11y_node(&tree, "settings-about-update-install").is_disabled());
    assert_eq!(
        a11y_node(&tree, "settings-about-update-note").label(),
        Some("Never checked")
    );

    // Checking state.
    rt.update(|s, _| {
        s.update_check.checking = true;
    });
    rt.frame(0.0);
    assert_eq!(
        a11y_node(&rt.accessibility_tree(), "settings-about-update-note").label(),
        Some("Checking…")
    );

    // Available result shows release notes, skip button, and disabled install/download.
    let available = result_with(
        UpdateDecision::UpdateAvailable,
        Some("0.4.0"),
        Some("Fixed a crash"),
        None,
        1_700_000_000_000,
    );
    rt.update(|s, _| {
        let effects = update(s, Action::UpdateCheckLoaded(available));
        assert!(effects.is_empty());
    });
    rt.frame(0.0);
    let tree = rt.accessibility_tree();
    let status = a11y_node(&tree, "settings-about-update-note")
        .label()
        .unwrap_or_default()
        .to_string();
    assert!(status.contains("0.4.0"), "status: {status}");
    assert!(rt.find("settings-about-update-notes").is_some());
    assert!(rt.find("settings-about-update-skip").is_some());
    let notes = a11y_node(&tree, "settings-about-update-notes")
        .label()
        .unwrap_or_default()
        .to_string();
    assert!(notes.contains("Fixed a crash"));

    // Skip from About clears the available state and shows skipped marker on next check.
    click(&mut rt, "settings-about-update-skip");
    assert_eq!(
        rt.state.preferences.skipped_update_version.as_deref(),
        Some("0.4.0")
    );
    assert!(rt.find("settings-about-update-skip").is_none());
    rt.update(|s, _| {
        update(
            s,
            Action::UpdateCheckLoaded(result_with(
                UpdateDecision::UpdateAvailable,
                Some("0.4.0"),
                Some("Fixed a crash"),
                None,
                1_700_000_000_001,
            )),
        );
    });
    rt.frame(0.0);
    assert!(rt.find("settings-about-update-skipped").is_some());
    assert!(rt.find("settings-about-update-skip").is_none());

    // Up-to-date / unavailable / error states.
    rt.update(|s, _| {
        update(
            s,
            Action::UpdateCheckLoaded(result_with(
                UpdateDecision::UpToDate,
                None,
                None,
                None,
                1_700_000_000_002,
            )),
        );
    });
    rt.frame(0.0);
    let label = a11y_node(&rt.accessibility_tree(), "settings-about-update-note")
        .label()
        .unwrap_or_default()
        .to_string();
    assert!(label.contains("Up to date"), "label: {label}");

    rt.update(|s, _| {
        update(
            s,
            Action::UpdateCheckLoaded(result_with(
                UpdateDecision::Unavailable,
                None,
                None,
                Some("HTTP 502"),
                1_700_000_000_003,
            )),
        );
    });
    rt.frame(0.0);
    let tree = rt.accessibility_tree();
    assert_eq!(
        a11y_node(&tree, "settings-about-update-note").label(),
        Some("Update sources unavailable")
    );
    assert_eq!(
        a11y_node(&tree, "settings-about-update-error").label(),
        Some("HTTP 502")
    );

    rt.update(|s, _| {
        update(s, Action::UpdateCheckFailed("connection refused".into()));
    });
    rt.frame(0.0);
    let tree = rt.accessibility_tree();
    assert_eq!(
        a11y_node(&tree, "settings-about-update-note").label(),
        Some("Check failed")
    );
    assert_eq!(
        a11y_node(&tree, "settings-about-update-error").label(),
        Some("connection refused")
    );
    assert_eq!(
        a11y_node(&tree, "settings-about-update-check").label(),
        Some("Retry")
    );

    // Check button dispatches the real update check effect.
    let mut online = state_with_language(true, Language::EnUs);
    update(&mut online, Action::OpenSettingsGroup(SettingsGroup::About));
    let mut rt = runtime(online, 1280.0, 800.0);
    click(&mut rt, "settings-about-update-check");
    assert!(rt.state.update_check.checking);
    assert!(rt.state.update_check.manual_requested);
}

#[test]
fn preferences_persist_skip_and_last_checked_through_bootstrap_and_patch() {
    let mut state = state_with_language(false, Language::EnUs);
    update(
        &mut state,
        Action::BootstrapLoaded(crate::app::state::BootstrapData {
            health: adlo_protocol::HealthResponse {
                ok: true,
                protocol_version: adlo_protocol::PROTOCOL_VERSION,
                version: "0.3.0".into(),
                port: 9,
                data_dir: "fixture".into(),
            },
            preferences: Preferences {
                skipped_update_version: Some("0.4.0".into()),
                update_last_checked_at: Some(1_699_000_000_000),
                ..Preferences::default()
            },
            env: adlo_protocol::EnvStatusResponse {
                deps: Vec::new(),
                tasks: Vec::new(),
                wizard: adlo_protocol::WizardState::default(),
            },
            ui_state: adlo_protocol::UiState::default(),
        }),
    );
    assert_eq!(
        state.preferences.skipped_update_version.as_deref(),
        Some("0.4.0")
    );
    assert_eq!(
        state.preferences.update_last_checked_at,
        Some(1_699_000_000_000)
    );
    // Bootstrapped skip suppresses the auto-check card for that version.
    update(
        &mut state,
        Action::UpdateCheckLoaded(result_with(
            UpdateDecision::UpdateAvailable,
            Some("0.4.0"),
            Some("notes"),
            None,
            1_700_000_000_000,
        )),
    );
    assert!(
        state
            .notifications
            .items
            .iter()
            .all(|item| item.kind != NotificationKind::Update)
    );
    assert_eq!(
        state.preferences.update_last_checked_at,
        Some(1_700_000_000_000)
    );

    // About dialog keys remain unaffected by the update row changes.
    update(&mut state, Action::OpenSettingsGroup(SettingsGroup::About));
    assert_eq!(state.settings_ui.about_dialog, None);
    update(
        &mut state,
        Action::SettingsAboutDialogOpen(AboutDialogKind::Notices),
    );
    assert_eq!(
        state.settings_ui.about_dialog,
        Some(AboutDialogKind::Notices)
    );
}
