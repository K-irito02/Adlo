use super::*;

pub(super) fn download_item(
    state: &AppState,
    tokens: AdloTokens,
    record: &BrowserDownloadRecord,
) -> El {
    let language = state.language;
    let id = record.id.clone();
    let missing = record.state == BrowserDownloadState::Completed && !record.file_exists;
    let non_default = record.state == BrowserDownloadState::Completed
        && record.file_exists
        && !record.from_default_path;
    let is_active = record.state == BrowserDownloadState::InProgress;
    let is_paused = record.state == BrowserDownloadState::Paused;
    let is_completed = record.state == BrowserDownloadState::Completed;
    let is_http = is_http(&record.url);
    let progress = state.browser.downloads.progress_for(record);
    let bytes_received = record.received_bytes;
    let size_text = match record.total_bytes {
        Some(total) if total > 0 => format!(
            "{}{}{}",
            format_bytes(bytes_received),
            t(language, "browser.downloadOf"),
            format_bytes(total)
        ),
        _ => format_bytes(bytes_received),
    };
    let date_source = record.completed_at.unwrap_or(record.started_at);
    let date_text = format_timestamp(date_source);
    let status_text = download_status_text(state, record);

    let mut header = row()
        .w_full()
        .min_w(0.0)
        .gap(6.0)
        .items_center()
        .child(icon(&icons::FILE, 16.0).color(tokens.text_secondary))
        .child(
            txt(record.filename.clone(), tokens.text, 12.0, 500.0)
                .key(format!("browser-download-name-{id}"))
                .grow(1.0)
                .min_w(0.0)
                .truncate(),
        );
    if missing {
        header = header.child(
            txt(
                t(language, "browser.downloadMissingFile"),
                tokens.danger,
                10.0,
                500.0,
            )
            .key(format!("browser-download-missing-{id}")),
        );
    }
    if non_default {
        header = header.child(
            txt(
                t(language, "browser.downloadNonDefaultLocation"),
                tokens.warning,
                10.0,
                500.0,
            )
            .key(format!("browser-download-nondefault-{id}"))
            .help(record.path.clone()),
        );
    }

    let mut item = col()
        .key(format!("browser-download-{id}"))
        .role("listitem")
        .label(record.filename.clone())
        .w_full()
        .min_w(0.0)
        .padding(6.0)
        .gap(4.0)
        .radius(4.0)
        .fill(rune::Color::TRANSPARENT)
        .hover_fill(tokens.hover)
        .layer_opacity(if missing { 0.65 } else { 1.0 })
        .child(header);

    if is_active {
        let fraction = progress.unwrap_or(0.0).clamp(0.0, 1.0);
        let fill_width = 300.0 * fraction;
        item = item.child(
            row()
                .key(format!("browser-download-progress-{id}"))
                .w_full()
                .h(4.0)
                .radius(2.0)
                .fill(tokens.border_subtle)
                .child(
                    el().key(format!("browser-download-progress-fill-{id}"))
                        .h(4.0)
                        .w(fill_width.max(0.0))
                        .radius(2.0)
                        .fill(tokens.accent),
                ),
        );
    }

    let mut meta = row().w_full().min_w(0.0).gap(8.0).items_center().child(
        txt(size_text, tokens.text_secondary, 10.5, 400.0)
            .key(format!("browser-download-size-{id}")),
    );
    if let Some(status) = status_text {
        let color = if missing || record.state == BrowserDownloadState::Failed {
            tokens.danger
        } else if state.browser.downloads.redownloading.contains(&id) {
            tokens.accent
        } else {
            tokens.text_secondary
        };
        meta = meta.child(
            txt(status, color, 10.5, 400.0)
                .key(format!("browser-download-status-{id}"))
                .truncate(),
        );
    }
    if !date_text.is_empty() {
        meta = meta.child(
            txt(date_text, tokens.text_muted, 10.0, 400.0)
                .key(format!("browser-download-date-{id}")),
        );
    }
    item = item.child(meta);

    let mut actions = row()
        .key(format!("browser-download-actions-{id}"))
        .w_full()
        .gap(2.0)
        .items_center();
    if is_active {
        actions = actions
            .child(icon_action_button(
                tokens,
                format!("browser-download-pause-{id}"),
                &icons::PAUSE,
                t(language, "browser.downloadPause").to_string(),
                true,
                Action::BrowserDownloadPause(id.clone()),
            ))
            .child(icon_action_button(
                tokens,
                format!("browser-download-cancel-{id}"),
                &icons::CLOSE,
                t(language, "browser.downloadCancel").to_string(),
                true,
                Action::BrowserDownloadCancel(id.clone()),
            ));
    }
    if is_paused {
        actions = actions
            .child(icon_action_button(
                tokens,
                format!("browser-download-resume-{id}"),
                &icons::PLAY,
                t(language, "browser.downloadResume").to_string(),
                true,
                Action::BrowserDownloadResume(id.clone()),
            ))
            .child(icon_action_button(
                tokens,
                format!("browser-download-cancel-{id}"),
                &icons::CLOSE,
                t(language, "browser.downloadCancel").to_string(),
                true,
                Action::BrowserDownloadCancel(id.clone()),
            ));
    }
    if is_completed && !missing && !record.path.trim().is_empty() {
        actions = actions
            .child(icon_action_button(
                tokens,
                format!("browser-download-open-{id}"),
                &icons::DOWNLOAD,
                t(language, "browser.downloadOpenFile").to_string(),
                true,
                Action::BrowserDownloadOpen(id.clone()),
            ))
            .child(icon_action_button(
                tokens,
                format!("browser-download-show-{id}"),
                &icons::FOLDER_OPEN,
                t(language, "browser.downloadShowInFolder").to_string(),
                true,
                Action::BrowserDownloadShow(id.clone()),
            ))
            .child(icon_action_button(
                tokens,
                format!("browser-download-delete-{id}"),
                &icons::DELETE,
                t(language, "browser.downloadDeleteFile").to_string(),
                true,
                Action::BrowserDownloadDeleteFile(id.clone()),
            ));
    }
    let can_redownload = is_http
        && ((is_completed && missing)
            || record.state == BrowserDownloadState::Failed
            || record.state == BrowserDownloadState::Canceled);
    if can_redownload {
        let redownloading = state.browser.downloads.redownloading.contains(&id);
        actions = actions.child(icon_action_button(
            tokens,
            format!("browser-download-redownload-{id}"),
            &icons::REFRESH,
            t(language, "browser.downloadRedownload").to_string(),
            !redownloading,
            Action::BrowserDownloadRedownload(id.clone()),
        ));
    }
    if is_http {
        actions = actions.child(icon_action_button(
            tokens,
            format!("browser-download-copy-{id}"),
            &icons::COPY,
            t(language, "browser.downloadCopyLink").to_string(),
            true,
            Action::BrowserDownloadCopyLink(id.clone()),
        ));
    }
    actions = actions.child(icon_action_button(
        tokens,
        format!("browser-download-remove-{id}"),
        &icons::TRASH,
        t(language, "browser.downloadRemoveRecord").to_string(),
        true,
        Action::BrowserDownloadRemove(id.clone()),
    ));
    item.child(actions)
}
