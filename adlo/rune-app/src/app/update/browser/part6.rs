#![allow(clippy::redundant_closure_call, unreachable_patterns)]
use super::*;

// Mechanical partition of reduce() match arms; behavior is unchanged.
pub(super) fn reduce_part6(
    state: &mut AppState,
    action: Option<Action>,
) -> (Vec<Effect>, Option<Action>) {
    let Some(action) = action else {
        return (Vec::new(), None);
    };
    match action {
        Action::BrowserDownloadSettingsDefaultDirPicked { path } => (
            (|| -> Vec<Effect> {
                let path = path.trim().to_string();
                if path.is_empty()
                    || path == state.browser.downloads.settings.default_dir.trim()
                    || state.browser.downloads.settings_loading
                {
                    return Vec::new();
                }
                begin_download_settings_update(
                    state,
                    BrowserDownloadSettingsRequest {
                        default_dir: Some(path),
                        ..BrowserDownloadSettingsRequest::default()
                    },
                )
            })(),
            None,
        ),
        Action::BrowserDownloadSettingsMigrateToggle => (
            (|| -> Vec<Effect> {
                if state.browser.downloads.settings_loading {
                    return Vec::new();
                }
                let next = !state.browser.downloads.settings.migrate_tracked_on_change;
                begin_download_settings_update(
                    state,
                    BrowserDownloadSettingsRequest {
                        migrate_tracked_on_change: Some(next),
                        ..BrowserDownloadSettingsRequest::default()
                    },
                )
            })(),
            None,
        ),
        Action::BrowserDownloadSettingsUpdated {
            generation,
            settings,
            downloads,
        } => (
            (|| -> Vec<Effect> {
                if state.browser.downloads.pending_settings != Some(generation) {
                    return Vec::new();
                }
                state.browser.downloads.apply_settings(settings);
                state.browser.downloads.apply_snapshot(downloads);
                Vec::new()
            })(),
            None,
        ),
        Action::BrowserDownloadSettingsUpdateFailed {
            generation,
            message,
        } => (
            (|| -> Vec<Effect> {
                if state.browser.downloads.pending_settings != Some(generation) {
                    return Vec::new();
                }
                state.browser.downloads.pending_settings = None;
                state.browser.downloads.settings_loading = false;
                state.browser.downloads.settings_error = Some(message.clone());
                toast(state, ToastKind::Error, message);
                Vec::new()
            })(),
            None,
        ),
        Action::BrowserDownloadUpdated { record, at } => (
            (|| -> Vec<Effect> {
                state.browser.downloads.upsert_record(record, at);
                Vec::new()
            })(),
            None,
        ),
        Action::BrowserDownloadOpen(id) => (
            (|| -> Vec<Effect> {
                let Some(record) = state.browser.downloads.record(&id).cloned() else {
                    return Vec::new();
                };
                if state.base_url.is_none() {
                    return download_offline_failure(state, None);
                }
                if record.state != BrowserDownloadState::Completed || record.path.trim().is_empty()
                {
                    return Vec::new();
                }
                vec![Effect::BrowserDownloadOpen { id }]
            })(),
            None,
        ),
        Action::BrowserDownloadShow(id) => (
            (|| -> Vec<Effect> {
                let Some(record) = state.browser.downloads.record(&id).cloned() else {
                    return Vec::new();
                };
                if state.base_url.is_none() {
                    return download_offline_failure(state, None);
                }
                if record.state != BrowserDownloadState::Completed || record.path.trim().is_empty()
                {
                    return Vec::new();
                }
                vec![Effect::BrowserDownloadShow { id }]
            })(),
            None,
        ),
        Action::BrowserDownloadCopyLink(id) => (
            (|| -> Vec<Effect> {
                let Some(record) = state.browser.downloads.record(&id).cloned() else {
                    return Vec::new();
                };
                if record.url.trim().is_empty() {
                    return Vec::new();
                }
                state.browser.downloads.notice =
                    Some(i18n::t(state.language, "browser.downloadCopyDone").to_string());
                vec![Effect::BrowserCopyText { text: record.url }]
            })(),
            None,
        ),
        Action::BrowserDownloadRemove(id) => (
            (|| -> Vec<Effect> {
                if state.browser.downloads.record(&id).is_none() {
                    return Vec::new();
                }
                if state.base_url.is_none() {
                    return download_offline_failure(state, Some(id));
                }
                vec![Effect::BrowserDownloadRemove { id }]
            })(),
            None,
        ),
        Action::BrowserDownloadDeleteFile(id) => (
            (|| -> Vec<Effect> {
                let Some(record) = state.browser.downloads.record(&id).cloned() else {
                    return Vec::new();
                };
                if state.base_url.is_none() {
                    return download_offline_failure(state, Some(id));
                }
                if matches!(
                    record.state,
                    BrowserDownloadState::InProgress | BrowserDownloadState::Paused
                ) {
                    return Vec::new();
                }
                vec![Effect::BrowserDownloadDeleteFile { id }]
            })(),
            None,
        ),
        Action::BrowserDownloadPause(id) => (
            (|| -> Vec<Effect> {
                let Some(record) = state.browser.downloads.record(&id).cloned() else {
                    return Vec::new();
                };
                if record.state != BrowserDownloadState::InProgress {
                    return Vec::new();
                }
                if !record.can_resume {
                    state.browser.downloads.pause_confirm = Some(id);
                    return Vec::new();
                }
                if state.base_url.is_none() {
                    return download_offline_failure(state, Some(id));
                }
                vec![Effect::BrowserDownloadPause { id }]
            })(),
            None,
        ),
        Action::BrowserDownloadPauseConfirm => (
            (|| -> Vec<Effect> {
                let Some(id) = state.browser.downloads.pause_confirm.take() else {
                    return Vec::new();
                };
                if state.base_url.is_none() {
                    return download_offline_failure(state, Some(id));
                }
                vec![Effect::BrowserDownloadPause { id }]
            })(),
            None,
        ),
        Action::BrowserDownloadPauseCancel => (
            (|| -> Vec<Effect> {
                state.browser.downloads.pause_confirm = None;
                Vec::new()
            })(),
            None,
        ),
        Action::BrowserDownloadResume(id) => (
            (|| -> Vec<Effect> {
                let Some(record) = state.browser.downloads.record(&id).cloned() else {
                    return Vec::new();
                };
                if record.state != BrowserDownloadState::Paused {
                    return Vec::new();
                }
                if state.base_url.is_none() {
                    return download_offline_failure(state, Some(id));
                }
                vec![Effect::BrowserDownloadResume { id }]
            })(),
            None,
        ),
        Action::BrowserDownloadCancel(id) => (
            (|| -> Vec<Effect> {
                let Some(record) = state.browser.downloads.record(&id).cloned() else {
                    return Vec::new();
                };
                if !matches!(
                    record.state,
                    BrowserDownloadState::InProgress | BrowserDownloadState::Paused
                ) {
                    return Vec::new();
                }
                if state.base_url.is_none() {
                    return download_offline_failure(state, Some(id));
                }
                vec![Effect::BrowserDownloadCancel { id }]
            })(),
            None,
        ),
        Action::BrowserDownloadRedownload(id) => (
            (|| -> Vec<Effect> {
                let Some(record) = state.browser.downloads.record(&id).cloned() else {
                    return Vec::new();
                };
                if record.state == BrowserDownloadState::InProgress {
                    return Vec::new();
                }
                let url = record.url.trim();
                if !(url.starts_with("http://") || url.starts_with("https://")) {
                    let message = format!(
                        "{}: non-http(s) URL",
                        i18n::t(state.language, "browser.downloadActionFailed")
                    );
                    return download_action_failed(state, Some(id), message);
                }
                if state.base_url.is_none() {
                    return download_offline_failure(state, Some(id));
                }
                state.browser.downloads.redownloading.insert(id.clone());
                vec![Effect::BrowserDownloadRedownload {
                    id,
                    tab_id: focused_tab_id(state),
                }]
            })(),
            None,
        ),
        Action::BrowserDownloadsClear => (
            (|| -> Vec<Effect> {
                if state.base_url.is_none() {
                    return download_offline_failure(state, None);
                }
                vec![Effect::BrowserDownloadClearHistory]
            })(),
            None,
        ),
        Action::BrowserDownloadsOpenFolder => (
            (|| -> Vec<Effect> {
                if state.base_url.is_none() {
                    return download_offline_failure(state, None);
                }
                vec![Effect::BrowserDownloadOpenFolder]
            })(),
            None,
        ),
        Action::BrowserDownloadActionDone { action } => (
            (|| -> Vec<Effect> {
                state.browser.downloads.action_error = None;
                let key = match action.as_str() {
                    "open" => Some("browser.downloadOpenedFile"),
                    "show" => Some("browser.downloadShownInFolder"),
                    "open-folder" => Some("browser.downloadFolderOpened"),
                    "remove" => Some("browser.downloadRemoved"),
                    "delete-file" => Some("browser.downloadFileDeleted"),
                    "clear" => Some("browser.downloadsCleared"),
                    _ => None,
                };
                if let Some(key) = key {
                    state.browser.downloads.notice = Some(i18n::t(state.language, key).to_string());
                }
                Vec::new()
            })(),
            None,
        ),
        Action::BrowserDownloadActionFailed { id, message } => (
            (|| -> Vec<Effect> { download_action_failed(state, id, message) })(),
            None,
        ),
        Action::BrowserBookmarksImportFile(path) => (
            (|| -> Vec<Effect> { vec![Effect::BrowserBookmarksImportFile { path }] })(),
            None,
        ),
        Action::BrowserBookmarksExportFile(path) => (
            (|| -> Vec<Effect> { vec![Effect::BrowserBookmarksExportFile { path }] })(),
            None,
        ),
        Action::BrowserBookmarksImportLoaded(response) => (
            (|| -> Vec<Effect> {
                state.browser.bookmarks = response.snapshot.bookmarks;
                state.browser.folders = response.snapshot.folders;
                state.browser.workspace_bookmarks = response.snapshot.workspace_bookmarks;
                state.browser.library_error = None;
                state.browser.bookmark_transfer_error = None;
                let imported = response.imported.to_string();
                let skipped = response.skipped.to_string();
                let invalid = response.invalid.to_string();
                let folders = response.folders_created.to_string();
                state.browser.bookmark_transfer_summary = Some(i18n::format_t(
                    state.language,
                    "browser.bookmarkImportDone",
                    &[
                        ("imported", &imported),
                        ("skipped", &skipped),
                        ("invalid", &invalid),
                        ("folders", &folders),
                    ],
                ));
                Vec::new()
            })(),
            None,
        ),
        Action::BrowserBookmarksExported(path, bytes) => (
            (|| -> Vec<Effect> {
                let size = bytes.to_string();
                state.browser.bookmark_transfer_error = None;
                state.browser.bookmark_transfer_summary = Some(i18n::format_t(
                    state.language,
                    "browser.bookmarkExportDone",
                    &[("path", &path), ("bytes", &size)],
                ));
                Vec::new()
            })(),
            None,
        ),
        Action::BrowserBookmarksTransferFailed(message) => (
            (|| -> Vec<Effect> {
                state.browser.bookmark_transfer_summary = None;
                state.browser.bookmark_transfer_error = Some(message);
                Vec::new()
            })(),
            None,
        ),
        Action::BrowserBookmarksTransferDismiss => (
            (|| -> Vec<Effect> {
                state.browser.bookmark_transfer_summary = None;
                state.browser.bookmark_transfer_error = None;
                Vec::new()
            })(),
            None,
        ),
        Action::BrowserAuthUrlResolved(url, mode, _tab_id) => (
            (|| -> Vec<Effect> {
                if let Some(mut saved) = state.browser.restore_active.take() {
                    saved.url = url;
                    return create_saved_browser_tab(state, saved, false);
                }
                open_url_effects_inner(state, &url, mode, false)
            })(),
            None,
        ),
        Action::BrowserScriptsLoaded(tab_id, url, scripts) => (
            (|| -> Vec<Effect> {
                let Some(tab) = state.browser.tab(&tab_id) else {
                    return Vec::new();
                };
                if tab.url != url {
                    return Vec::new();
                }
                scripts
                    .into_iter()
                    .map(|script| Effect::BrowserEvaluateScript {
                        tab_id: tab_id.clone(),
                        script: script.js,
                    })
                    .collect()
            })(),
            None,
        ),
        Action::BrowserAuthUrlFailed(message) => (
            (|| -> Vec<Effect> {
                state.browser.error = Some(message.clone());
                toast(state, ToastKind::Warning, message);
                if let Some(saved) = state.browser.restore_active.take() {
                    // Do not strand the restore queue when DSH auth refresh
                    // fails; restore the tab with its saved URL and surface
                    // the error from the server.
                    return create_saved_browser_tab(state, saved, false);
                }
                Vec::new()
            })(),
            None,
        ),
        Action::BrowserClipboardInput(input) => (
            (|| -> Vec<Effect> {
                if !page_input_allowed(state, &input.tab_id) {
                    return Vec::new();
                }
                vec![Effect::BrowserClipboardInput(input)]
            })(),
            None,
        ),
        Action::BrowserClipboardCopied(text) => (
            (|| -> Vec<Effect> {
                if text.is_empty() {
                    Vec::new()
                } else {
                    vec![Effect::BrowserCopyText { text }]
                }
            })(),
            None,
        ),
        _ => (
            (|| -> Vec<Effect> { unreachable!("browser received an action outside its domain") })(),
            None,
        ),
        other => (Vec::new(), Some(other)),
    }
}
