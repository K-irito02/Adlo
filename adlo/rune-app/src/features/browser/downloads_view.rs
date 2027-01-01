//! R5e browser downloads popover, settings dialog and pause confirmation.

use adlo_protocol::{BrowserDownloadMode, BrowserDownloadRecord, BrowserDownloadState};
use rune::{El, FileDialogOptions, Icon, ScrollSpec, TextStyle, col, el, icon, row, text_input};

use crate::app::state::{AppState, CenterTabKind, ToolId};
use crate::app::update::{Action, dispatch};
use crate::design::theme::AdloTokens;
use crate::i18n::{format_t, t};
use crate::icons;
use crate::kit::widgets::{button_sm, hint, txt};

fn format_bytes(bytes: u64) -> String {
    if bytes < 1024 {
        return format!("{bytes} B");
    }
    const UNITS: [&str; 4] = ["KB", "MB", "GB", "TB"];
    let mut value = bytes as f64 / 1024.0;
    let mut unit = 0usize;
    while value >= 1024.0 && unit + 1 < UNITS.len() {
        value /= 1024.0;
        unit += 1;
    }
    format!("{value:.1} {}", UNITS[unit])
}

fn format_eta(seconds: f64) -> String {
    let total = seconds.max(0.0).round() as u64;
    if total < 60 {
        format!("{total}s")
    } else if total < 3600 {
        format!("{}m {:02}s", total / 60, total % 60)
    } else {
        format!("{}h {:02}m", total / 3600, (total % 3600) / 60)
    }
}

fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let mut year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    if month <= 2 {
        year += 1;
    }
    (year, month, day)
}

fn format_timestamp(secs: i64) -> String {
    if secs <= 0 {
        return String::new();
    }
    let days = secs.div_euclid(86_400);
    let day_secs = secs.rem_euclid(86_400);
    let (year, month, day) = civil_from_days(days);
    format!(
        "{year:04}-{month:02}-{day:02} {:02}:{:02}",
        day_secs / 3600,
        (day_secs % 3600) / 60
    )
}

fn icon_action_button(
    tokens: AdloTokens,
    key: String,
    glyph: &'static Icon,
    label: String,
    enabled: bool,
    action: Action,
) -> El {
    let mut button = row()
        .key(key)
        .role("button")
        .label(label.clone())
        .help(label)
        .focusable(enabled)
        .disabled(!enabled)
        .size(22.0, 22.0)
        .items_center()
        .justify_center()
        .radius(3.0)
        .hover_fill(tokens.hover)
        .press_fill(tokens.pressed)
        .layer_opacity(if enabled { 1.0 } else { 0.4 })
        .child(icon(glyph, 12.0).color(tokens.text_secondary));
    if enabled {
        button = button.on_press(move |s: &mut AppState| dispatch(s, action.clone()));
    }
    button
}

fn labeled_action_button(
    tokens: AdloTokens,
    key: String,
    label: String,
    primary: bool,
    danger: bool,
    enabled: bool,
    action: Action,
) -> El {
    let fill = if danger {
        tokens.danger
    } else if primary {
        tokens.accent
    } else {
        tokens.surface
    };
    let text_color = if danger || primary {
        tokens.on_accent
    } else {
        tokens.text
    };
    let hover = if danger {
        tokens.danger
    } else if primary {
        tokens.accent_hover
    } else {
        tokens.hover
    };
    let mut button = row()
        .key(key)
        .role("button")
        .label(label.clone())
        .focusable(enabled)
        .disabled(!enabled)
        .h(30.0)
        .min_h(30.0)
        .px(10.0)
        .gap(4.0)
        .items_center()
        .justify_center()
        .radius(4.0)
        .fill(fill)
        .border(
            1.0,
            if primary || danger {
                fill
            } else {
                tokens.border
            },
        )
        .hover_fill(hover)
        .press_fill(hover)
        .layer_opacity(if enabled { 1.0 } else { 0.45 })
        .child(txt(label, text_color, 12.0, 500.0).truncate());
    if enabled {
        button = button.on_press(move |s: &mut AppState| dispatch(s, action.clone()));
    }
    button
}

fn switch_track(tokens: AdloTokens, checked: bool) -> El {
    if checked {
        row()
            .w(28.0)
            .h(16.0)
            .min_w(28.0)
            .padding(2.0)
            .items_center()
            .justify_end()
            .radius(8.0)
            .fill(tokens.accent)
            .child(el().size(12.0, 12.0).radius(6.0).fill(tokens.on_accent))
    } else {
        row()
            .w(28.0)
            .h(16.0)
            .min_w(28.0)
            .padding(2.0)
            .items_center()
            .justify_start()
            .radius(8.0)
            .fill(tokens.border_strong)
            .child(el().size(12.0, 12.0).radius(6.0).fill(tokens.surface))
    }
}

fn is_http(url: &str) -> bool {
    let lower = url.trim().to_ascii_lowercase();
    lower.starts_with("http://") || lower.starts_with("https://")
}

fn download_status_text(state: &AppState, record: &BrowserDownloadRecord) -> Option<String> {
    let language = state.language;
    let downloads = &state.browser.downloads;
    if downloads.redownloading.contains(&record.id) {
        return Some(t(language, "browser.downloadPreparing").to_string());
    }
    let missing = record.state == BrowserDownloadState::Completed && !record.file_exists;
    if missing {
        return Some(t(language, "browser.downloadMissingFile").to_string());
    }
    let rate = downloads.rate(&record.id);
    match record.state {
        BrowserDownloadState::InProgress => {
            let speed = rate.map(|rate| rate.speed_bps).unwrap_or(0.0);
            if speed > 0.0 {
                let speed_text = format_t(
                    language,
                    "browser.downloadSpeed",
                    &[("speed", &format_bytes(speed.round() as u64))],
                );
                let eta_text = rate.and_then(|rate| rate.eta_seconds).map(|eta| {
                    format_t(
                        language,
                        "browser.downloadEta",
                        &[("time", &format_eta(eta))],
                    )
                });
                Some(match eta_text {
                    Some(eta) => format!("{speed_text} · {eta}"),
                    None => speed_text,
                })
            } else {
                Some(t(language, "browser.downloadInProgress").to_string())
            }
        }
        BrowserDownloadState::Failed => {
            let reason = record.error.as_deref().unwrap_or("");
            if reason.is_empty() {
                Some(t(language, "browser.downloadFailed").to_string())
            } else {
                Some(format_t(
                    language,
                    "browser.downloadFailedReason",
                    &[("reason", reason)],
                ))
            }
        }
        BrowserDownloadState::Paused => Some(t(language, "browser.downloadPaused").to_string()),
        BrowserDownloadState::Canceled => Some(t(language, "browser.downloadCanceled").to_string()),
        BrowserDownloadState::Completed => None,
    }
}

fn download_item(state: &AppState, tokens: AdloTokens, record: &BrowserDownloadRecord) -> El {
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

fn downloads_anchor(state: &AppState) -> &'static str {
    let center_browser_active = state
        .shell
        .active_center_tab()
        .is_some_and(|tab| tab.kind == CenterTabKind::Browser);
    let panel_browser = state.shell.active_tool == ToolId::Browser && !state.shell.right_collapsed;
    if panel_browser || !center_browser_active {
        "browser-downloads-button"
    } else {
        "center-browser-downloads-button"
    }
}

fn popover(state: &AppState, tokens: AdloTokens, height: f32) -> El {
    let language = state.language;
    let downloads = &state.browser.downloads;
    let auto_save = downloads.settings.mode == BrowserDownloadMode::Auto;
    let next_mode = if auto_save {
        BrowserDownloadMode::Ask
    } else {
        BrowserDownloadMode::Auto
    };
    let mode_title = if auto_save {
        t(language, "browser.downloadAutoSave")
    } else {
        t(language, "browser.downloadAskSave")
    };
    let mode_toggle = row()
        .key("browser-download-settings-mode-toggle")
        .role("switch")
        .label(t(language, "browser.downloadSettingsMode").to_string())
        .help(mode_title.to_string())
        .checked(auto_save)
        .focusable(true)
        .gap(4.0)
        .items_center()
        .child(txt(mode_title, tokens.text_secondary, 10.5, 400.0))
        .child(switch_track(tokens, auto_save))
        .on_press(move |s: &mut AppState| {
            dispatch(s, Action::BrowserDownloadSettingsModeSelected(next_mode))
        });
    let mut panel = col()
        .key("browser-downloads-menu")
        .role("menu")
        .label(t(language, "browser.downloadTitle").to_string())
        .anchored(
            downloads_anchor(state),
            rune::Side::Bottom,
            rune::Align::End,
            2.0,
        )
        .w(360.0)
        .max_h((height - 80.0).clamp(220.0, 460.0))
        .padding(8.0)
        .gap(6.0)
        .radius(6.0)
        .fill(tokens.surface)
        .border(1.0, tokens.border)
        .shadow(10.0, 18.0, rune::Color::BLACK.alpha(0.35));

    let header = row()
        .w_full()
        .gap(8.0)
        .items_center()
        .child(
            txt(
                t(language, "browser.downloadTitle"),
                tokens.text,
                13.0,
                600.0,
            )
            .key("browser-downloads-title")
            .grow(1.0),
        )
        .child(mode_toggle);
    panel = panel.child(header);

    let search = text_input(&downloads.search, TextStyle::new(12.0, 400.0))
        .key("browser-downloads-search")
        .label(t(language, "browser.downloadSearch").to_string())
        .w_full()
        .h(26.0)
        .min_h(26.0)
        .padding(5.0)
        .radius(3.0)
        .fill(tokens.input_bg)
        .border(1.0, tokens.border)
        .color(tokens.text)
        .placeholder(t(language, "browser.downloadSearch"), tokens.text_muted)
        .on_edit(|s: &mut AppState| &mut s.browser.downloads.search);
    panel = panel.child(search);

    if let Some(error) = downloads.error.clone() {
        panel = panel.child(
            txt(error, tokens.danger, 11.0, 400.0)
                .key("browser-downloads-error")
                .wrap(),
        );
    }
    if let Some(error) = downloads.action_error.clone() {
        panel = panel.child(
            txt(error, tokens.danger, 11.0, 400.0)
                .key("browser-download-action-error")
                .wrap(),
        );
    }
    if let Some(notice) = downloads.notice.clone() {
        panel = panel.child(
            txt(notice, tokens.text_secondary, 10.5, 400.0)
                .key("browser-downloads-notice")
                .truncate(),
        );
    }

    let visible: Vec<BrowserDownloadRecord> =
        downloads.visible_records().into_iter().cloned().collect();
    if downloads.loading && visible.is_empty() {
        panel = panel.child(
            txt(
                t(language, "browser.downloadInProgress"),
                tokens.text_secondary,
                11.0,
                400.0,
            )
            .key("browser-downloads-loading"),
        );
    } else if downloads.records.is_empty() {
        panel = panel.child(
            col()
                .key("browser-downloads-empty")
                .w_full()
                .padding(18.0)
                .gap(6.0)
                .items_center()
                .justify_center()
                .child(icon(&icons::DOWNLOAD, 28.0).color(tokens.text_muted))
                .child(txt(
                    t(language, "browser.downloadNoRecords"),
                    tokens.text_muted,
                    12.0,
                    400.0,
                )),
        );
    } else if visible.is_empty() {
        panel = panel.child(
            txt(
                t(language, "browser.downloadNoResults"),
                tokens.text_muted,
                11.0,
                400.0,
            )
            .key("browser-downloads-no-results")
            .padding(12.0),
        );
    } else {
        let mut list = col()
            .key("browser-downloads-list")
            .w_full()
            .min_w(0.0)
            .min_h(0.0)
            .gap(2.0)
            .scroll(ScrollSpec::default());
        for record in &visible {
            list = list.child(download_item(state, tokens, record));
        }
        panel = panel.child(list);
    }

    let footer = row()
        .key("browser-downloads-footer")
        .w_full()
        .gap(4.0)
        .items_center()
        .flex_wrap()
        .child(button_sm::<AppState>(
            tokens,
            "browser-downloads-settings",
            t(language, "browser.downloadSettingsTitle"),
            false,
            true,
            |s: &mut AppState| dispatch(s, Action::BrowserDownloadSettingsDialogOpen),
        ))
        .child(button_sm::<AppState>(
            tokens,
            "browser-downloads-clear",
            t(language, "browser.downloadClearHistory"),
            false,
            !downloads.records.is_empty(),
            |s: &mut AppState| dispatch(s, Action::BrowserDownloadsClear),
        ))
        .child(button_sm::<AppState>(
            tokens,
            "browser-downloads-open-folder",
            t(language, "browser.downloadOpenFolder"),
            false,
            true,
            |s: &mut AppState| dispatch(s, Action::BrowserDownloadsOpenFolder),
        ));
    panel.child(footer)
}

fn open_download_dir_picker(state: &mut AppState, tx: &mut rune::Tx) {
    let language = state.language;
    let title = t(language, "browser.downloadSettingsPickTitle").to_string();
    tx.open_folder(
        FileDialogOptions {
            title,
            ..Default::default()
        },
        move |state: &mut AppState, result: rune::FileDialogResult, _tx: &mut rune::Tx| match result
        {
            Ok(Some(path)) => dispatch(
                state,
                Action::BrowserDownloadSettingsDefaultDirPicked {
                    path: path.to_string_lossy().into_owned(),
                },
            ),
            Ok(None) => {}
            Err(error) => dispatch(
                state,
                Action::BrowserDownloadActionFailed {
                    id: None,
                    message: format!(
                        "{}: {error}",
                        t(language, "browser.downloadSettingsPickFailed")
                    ),
                },
            ),
        },
    );
}

fn mode_option(
    tokens: AdloTokens,
    key: &str,
    label: String,
    selected: bool,
    mode: BrowserDownloadMode,
) -> El {
    row()
        .key(key)
        .role("radio")
        .label(label.clone())
        .a11y_selected(selected)
        .focusable(true)
        .h(26.0)
        .px(10.0)
        .items_center()
        .justify_center()
        .radius(4.0)
        .fill(if selected {
            tokens.accent_soft
        } else {
            tokens.surface
        })
        .border(
            1.0,
            if selected {
                tokens.accent
            } else {
                tokens.border
            },
        )
        .hover_fill(tokens.hover)
        .press_fill(tokens.pressed)
        .child(txt(
            label,
            if selected { tokens.accent } else { tokens.text },
            11.5,
            500.0,
        ))
        .on_press(move |s: &mut AppState| {
            dispatch(s, Action::BrowserDownloadSettingsModeSelected(mode))
        })
}

fn settings_dialog(state: &AppState, tokens: AdloTokens) -> El {
    let language = state.language;
    let downloads = &state.browser.downloads;
    let settings = &downloads.settings;
    let busy = downloads.settings_loading;
    let migrate = settings.migrate_tracked_on_change;
    let path_text = if settings.default_dir.trim().is_empty() {
        "—".to_string()
    } else {
        settings.default_dir.clone()
    };

    let mut panel = col()
        .key("browser-download-settings")
        .role("dialog")
        .label(t(language, "browser.downloadSettingsTitle").to_string())
        .w(440.0)
        .padding(16.0)
        .gap(10.0)
        .radius(8.0)
        .fill(tokens.surface)
        .border(1.0, tokens.border)
        .shadow(10.0, 24.0, rune::Color::BLACK.alpha(0.35));

    let header = row()
        .w_full()
        .gap(8.0)
        .items_center()
        .child(
            txt(
                t(language, "browser.downloadSettingsTitle"),
                tokens.text,
                13.0,
                600.0,
            )
            .grow(1.0),
        )
        .child(icon_action_button(
            tokens,
            "browser-download-settings-close".to_string(),
            &icons::CLOSE,
            "Close".to_string(),
            true,
            Action::BrowserDownloadSettingsDialogClose,
        ));
    panel = panel.child(header);

    panel = panel.child(
        col()
            .w_full()
            .gap(4.0)
            .child(txt(
                t(language, "browser.downloadSettingsMode"),
                tokens.text_secondary,
                11.0,
                500.0,
            ))
            .child(
                row()
                    .key("browser-download-settings-mode")
                    .w_full()
                    .gap(6.0)
                    .items_center()
                    .child(mode_option(
                        tokens,
                        "browser-download-settings-mode-auto",
                        t(language, "browser.downloadSettingsModeAuto").to_string(),
                        settings.mode == BrowserDownloadMode::Auto,
                        BrowserDownloadMode::Auto,
                    ))
                    .child(mode_option(
                        tokens,
                        "browser-download-settings-mode-ask",
                        t(language, "browser.downloadSettingsModeAsk").to_string(),
                        settings.mode == BrowserDownloadMode::Ask,
                        BrowserDownloadMode::Ask,
                    )),
            ),
    );

    panel = panel.child(
        col()
            .w_full()
            .gap(4.0)
            .child(txt(
                t(language, "browser.downloadSettingsPath"),
                tokens.text_secondary,
                11.0,
                500.0,
            ))
            .child(
                row()
                    .w_full()
                    .gap(6.0)
                    .items_center()
                    .child(
                        txt(path_text, tokens.text, 11.5, 400.0)
                            .key("browser-download-settings-path")
                            .grow(1.0)
                            .min_w(0.0)
                            .truncate(),
                    )
                    .child({
                        let pick = row()
                            .key("browser-download-settings-pick")
                            .role("button")
                            .label(t(language, "browser.downloadSettingsPick").to_string())
                            .focusable(!busy)
                            .disabled(busy)
                            .h(30.0)
                            .min_h(30.0)
                            .px(8.0)
                            .items_center()
                            .justify_center()
                            .radius(4.0)
                            .fill(tokens.surface)
                            .border(1.0, tokens.border)
                            .hover_fill(tokens.hover)
                            .press_fill(tokens.pressed)
                            .layer_opacity(if busy { 0.45 } else { 1.0 })
                            .child(txt(
                                t(language, "browser.downloadSettingsPick"),
                                tokens.text,
                                12.0,
                                500.0,
                            ));
                        if busy {
                            pick
                        } else {
                            pick.on_press(open_download_dir_picker)
                        }
                    }),
            )
            .child(hint(
                tokens,
                t(language, "browser.downloadSettingsPathHint"),
            )),
    );

    let migrate_toggle = row()
        .key("browser-download-settings-migrate")
        .role("switch")
        .label(t(language, "browser.downloadSettingsMigrate").to_string())
        .checked(migrate)
        .focusable(!busy)
        .disabled(busy)
        .w_full()
        .padding(4.0)
        .gap(8.0)
        .items_center()
        .radius(4.0)
        .hover_fill(tokens.hover)
        .child(
            txt(
                t(language, "browser.downloadSettingsMigrate"),
                tokens.text,
                12.0,
                400.0,
            )
            .grow(1.0),
        )
        .child(switch_track(tokens, migrate));
    let migrate_toggle = if busy {
        migrate_toggle
    } else {
        migrate_toggle
            .on_press(|s: &mut AppState| dispatch(s, Action::BrowserDownloadSettingsMigrateToggle))
    };
    panel = panel.child(migrate_toggle);

    if let Some(error) = downloads.settings_error.clone() {
        panel = panel.child(
            txt(error, tokens.danger, 11.0, 400.0)
                .key("browser-download-settings-error")
                .wrap(),
        );
    }
    if let Some(error) = downloads.action_error.clone() {
        panel = panel.child(
            txt(error, tokens.danger, 11.0, 400.0)
                .key("browser-download-settings-action-error")
                .wrap(),
        );
    }

    panel = panel.child(
        row()
            .w_full()
            .gap(6.0)
            .items_center()
            .child(button_sm::<AppState>(
                tokens,
                "browser-download-settings-clear",
                t(language, "browser.downloadClearHistory"),
                false,
                !busy && !downloads.records.is_empty(),
                |s: &mut AppState| dispatch(s, Action::BrowserDownloadsClear),
            ))
            .child(el().grow(1.0))
            .child(button_sm::<AppState>(
                tokens,
                "browser-download-settings-done",
                "OK",
                true,
                true,
                |s: &mut AppState| dispatch(s, Action::BrowserDownloadSettingsDialogClose),
            )),
    );
    panel
}

fn pause_dialog(state: &AppState, tokens: AdloTokens) -> El {
    let language = state.language;
    let filename = state
        .browser
        .downloads
        .pause_confirm
        .as_deref()
        .and_then(|id| state.browser.downloads.record(id))
        .map(|record| record.filename.clone())
        .unwrap_or_default();
    col()
        .key("browser-download-pause-dialog")
        .role("dialog")
        .label(t(language, "browser.downloadPauseDialogTitle").to_string())
        .w(380.0)
        .padding(16.0)
        .gap(10.0)
        .radius(8.0)
        .fill(tokens.surface)
        .border(1.0, tokens.border)
        .shadow(10.0, 24.0, rune::Color::BLACK.alpha(0.35))
        .on_mount(|_s: &mut AppState, tx: &mut rune::Tx| {
            tx.focus("browser-download-pause-confirm", true);
        })
        .child(txt(
            t(language, "browser.downloadPauseDialogTitle"),
            tokens.text,
            13.0,
            600.0,
        ))
        .child(
            txt(
                t(language, "browser.downloadPauseDialogDesc"),
                tokens.text_secondary,
                12.0,
                400.0,
            )
            .wrap(),
        )
        .child(
            txt(filename, tokens.text, 12.0, 500.0)
                .key("browser-download-pause-file")
                .truncate(),
        )
        .child(
            row()
                .w_full()
                .gap(8.0)
                .justify_end()
                .child(labeled_action_button(
                    tokens,
                    "browser-download-pause-cancel".to_string(),
                    t(language, "browser.downloadPauseDialogCancel").to_string(),
                    false,
                    false,
                    true,
                    Action::BrowserDownloadPauseCancel,
                ))
                .child(labeled_action_button(
                    tokens,
                    "browser-download-pause-confirm".to_string(),
                    t(language, "browser.downloadPauseDialogConfirm").to_string(),
                    false,
                    true,
                    true,
                    Action::BrowserDownloadPauseConfirm,
                )),
        )
}

fn modal_position(width: f32, height: f32, panel_width: f32, panel_height: f32) -> (f32, f32) {
    let left = ((width - panel_width) / 2.0).max(8.0);
    let top = ((height - panel_height) / 2.0).max(24.0);
    (left, top)
}

/// Window-level overlay for the downloads popover, settings dialog and pause
/// confirmation dialog. Returns `None` when none are open.
pub fn overlay(state: &AppState, tokens: AdloTokens, width: f32, height: f32) -> Option<El> {
    let downloads = &state.browser.downloads;
    if !downloads.open && !downloads.settings_dialog_open && downloads.pause_confirm.is_none() {
        return None;
    }
    let mut root = el()
        .key("browser-downloads-overlay")
        .absolute(0.0, 0.0)
        .w(width)
        .h(height);
    if downloads.open {
        root = root
            .child(
                el().key("browser-downloads-scrim")
                    .absolute(0.0, 0.0)
                    .w(width)
                    .h(height)
                    .fill(rune::Color::TRANSPARENT)
                    .on_press(|s: &mut AppState| dispatch(s, Action::BrowserDownloadsClose)),
            )
            .child(popover(state, tokens, height));
    }
    if downloads.settings_dialog_open {
        let (left, top) = modal_position(width, height, 440.0, 300.0);
        root = root
            .child(
                el().key("browser-download-settings-scrim")
                    .absolute(0.0, 0.0)
                    .w(width)
                    .h(height)
                    .fill(tokens.text.alpha(0.22))
                    .on_press(|s: &mut AppState| {
                        dispatch(s, Action::BrowserDownloadSettingsDialogClose)
                    }),
            )
            .child(settings_dialog(state, tokens).absolute(left, top).w(440.0));
    }
    if downloads.pause_confirm.is_some() {
        let (left, top) = modal_position(width, height, 380.0, 200.0);
        root = root
            .child(
                el().key("browser-download-pause-scrim")
                    .absolute(0.0, 0.0)
                    .w(width)
                    .h(height)
                    .fill(tokens.text.alpha(0.22))
                    .on_press(|s: &mut AppState| dispatch(s, Action::BrowserDownloadPauseCancel)),
            )
            .child(pause_dialog(state, tokens).absolute(left, top).w(380.0));
    }
    Some(root)
}
