use super::*;

pub(super) fn format_bytes(bytes: u64) -> String {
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

pub(super) fn format_eta(seconds: f64) -> String {
    let total = seconds.max(0.0).round() as u64;
    if total < 60 {
        format!("{total}s")
    } else if total < 3600 {
        format!("{}m {:02}s", total / 60, total % 60)
    } else {
        format!("{}h {:02}m", total / 3600, (total % 3600) / 60)
    }
}

pub(super) fn civil_from_days(days: i64) -> (i64, i64, i64) {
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

pub(super) fn format_timestamp(secs: i64) -> String {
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

pub(super) fn icon_action_button(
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

pub(super) fn labeled_action_button(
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

pub(super) fn switch_track(tokens: AdloTokens, checked: bool) -> El {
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

pub(super) fn is_http(url: &str) -> bool {
    let lower = url.trim().to_ascii_lowercase();
    lower.starts_with("http://") || lower.starts_with("https://")
}

pub(super) fn download_status_text(
    state: &AppState,
    record: &BrowserDownloadRecord,
) -> Option<String> {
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

pub(super) fn downloads_anchor(state: &AppState) -> &'static str {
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

pub(super) fn modal_position(
    width: f32,
    height: f32,
    panel_width: f32,
    panel_height: f32,
) -> (f32, f32) {
    let left = ((width - panel_width) / 2.0).max(8.0);
    let top = ((height - panel_height) / 2.0).max(24.0);
    (left, top)
}
