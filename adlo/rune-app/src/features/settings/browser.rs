//! Browser settings and Open-method settings pages.

use adlo_protocol::{
    BrowserDefaultOpenLocation, BrowserDownloadMode, DEFAULT_BROWSER_INACTIVE_TAB_SUSPEND_MS,
    DefaultBrowserStatus, Language, MAX_BROWSER_SUSPEND_MS, MIN_BROWSER_SUSPEND_MS, Preferences,
    normalize_origin,
};
use rune::{El, FileDialogOptions, TextStyle, col, row, text_input};

use crate::app::state::{AppState, SettingsGroup};
use crate::app::update::{Action, dispatch};
use crate::design::theme::AdloTokens;
use crate::i18n::{format_t, t};
use crate::kit::widgets::{Tone, badge, button_sm, card, hint, section_title, txt};

use super::model::{self, SettingsRow};

/// Preset timeout buttons: Off, 5, 15, 30, 60 and 120 minutes.
pub const SUSPEND_PRESET_MS: [u64; 6] = [
    0,
    5 * 60_000,
    15 * 60_000,
    30 * 60_000,
    60 * 60_000,
    120 * 60_000,
];

/// Unit for custom suspension duration entry.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SuspendUnit {
    Second,
    #[default]
    Minute,
    Hour,
    Day,
}

impl SuspendUnit {
    pub const ALL: [SuspendUnit; 4] = [
        SuspendUnit::Second,
        SuspendUnit::Minute,
        SuspendUnit::Hour,
        SuspendUnit::Day,
    ];

    pub fn key(self) -> &'static str {
        match self {
            Self::Second => "s",
            Self::Minute => "m",
            Self::Hour => "h",
            Self::Day => "d",
        }
    }

    pub fn label_key(self) -> &'static str {
        match self {
            Self::Second => "browserSettingsSuspendUnitSecond",
            Self::Minute => "browserSettingsSuspendUnitMinute",
            Self::Hour => "browserSettingsSuspendUnitHour",
            Self::Day => "browserSettingsSuspendUnitDay",
        }
    }

    pub fn unit_ms(self) -> u64 {
        match self {
            Self::Second => 1_000,
            Self::Minute => 60_000,
            Self::Hour => 3_600_000,
            Self::Day => 86_400_000,
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "s" => Some(Self::Second),
            "m" => Some(Self::Minute),
            "h" => Some(Self::Hour),
            "d" => Some(Self::Day),
            _ => None,
        }
    }
}

/// Convert a positive custom value in `unit` into milliseconds, clamped to
/// 1 second .. 30 days. Non-finite or non-positive values are rejected.
pub fn suspend_ms_from_custom(raw: f64, unit: SuspendUnit) -> Option<u64> {
    if !raw.is_finite() || raw <= 0.0 {
        return None;
    }
    let ms = (raw * unit.unit_ms() as f64).round();
    if !ms.is_finite() {
        return None;
    }
    Some(
        (ms.max(MIN_BROWSER_SUSPEND_MS as f64)
            .min(MAX_BROWSER_SUSPEND_MS as f64)) as u64,
    )
}

/// Format milliseconds in a unit with up to 4 decimal places (matching legacy
/// conversion behaviour), returning an empty string for non-finite values.
pub fn format_ms_for_unit(ms: u64, unit: SuspendUnit) -> String {
    let value = (ms as f64 / unit.unit_ms() as f64 * 10_000.0).round() / 10_000.0;
    if value.fract() == 0.0 {
        format!("{}", value as u64)
    } else {
        format!("{value}")
    }
}

/// Choose the coarsest unit that represents `ms` exactly; Off defaults to
/// minutes for the custom draft seed.
pub fn seed_suspend_unit(ms: u64) -> SuspendUnit {
    if ms > 0 {
        if ms % SuspendUnit::Day.unit_ms() == 0 {
            return SuspendUnit::Day;
        }
        if ms % SuspendUnit::Hour.unit_ms() == 0 {
            return SuspendUnit::Hour;
        }
        if ms % SuspendUnit::Minute.unit_ms() == 0 {
            return SuspendUnit::Minute;
        }
        return SuspendUnit::Second;
    }
    SuspendUnit::Minute
}

pub fn is_suspend_preset(ms: u64) -> bool {
    SUSPEND_PRESET_MS.contains(&ms)
}

pub fn suspend_unit_max(unit: SuspendUnit) -> u64 {
    MAX_BROWSER_SUSPEND_MS / unit.unit_ms()
}

/// Summary badge key/tone for the default-browser status block.
pub fn default_browser_summary(status: &DefaultBrowserStatus) -> (&'static str, Tone) {
    if !status.supported {
        ("browserDefaultBrowserStatusNone", Tone::Neutral)
    } else if status.is_default {
        ("browserDefaultBrowserStatusDefault", Tone::Success)
    } else if status.http_default || status.https_default || status.html_default {
        ("browserDefaultBrowserStatusPartial", Tone::Warning)
    } else {
        ("browserDefaultBrowserStatusNone", Tone::Neutral)
    }
}

/// State for the Browser settings page UI. Persisted fields live in
/// `Preferences`; drafts and default-browser status live here.
pub struct BrowserSettingsUiState {
    pub default_status: Option<DefaultBrowserStatus>,
    pub default_loading: bool,
    pub default_error: Option<String>,
    pub default_generation: u64,
    pub default_busy: bool,
    pub suspend_custom: bool,
    pub suspend_value: rune::TextEdit,
    pub suspend_unit: SuspendUnit,
    pub suspend_error: Option<String>,
    pub whitelist_draft: rune::TextEdit,
    pub whitelist_error: Option<String>,
    pub download_dir_draft: rune::TextEdit,
    pub download_dir_error: Option<String>,
    last_download_dir: Option<String>,
    last_suspend_ms: Option<u64>,
}

impl Default for BrowserSettingsUiState {
    fn default() -> Self {
        Self {
            default_status: None,
            default_loading: false,
            default_error: None,
            default_generation: 0,
            default_busy: false,
            suspend_custom: false,
            suspend_value: rune::TextEdit::new(""),
            suspend_unit: SuspendUnit::Minute,
            suspend_error: None,
            whitelist_draft: rune::TextEdit::new(""),
            whitelist_error: None,
            download_dir_draft: rune::TextEdit::new(""),
            download_dir_error: None,
            last_download_dir: None,
            last_suspend_ms: None,
        }
    }
}

impl BrowserSettingsUiState {
    /// Sync drafts when persisted preferences change (including optimistic
    /// patches and server responses). User-edited drafts survive unrelated
    /// preference changes.
    pub fn sync_from_preferences(&mut self, prefs: &Preferences) {
        if self.last_suspend_ms != Some(prefs.browser_inactive_tab_suspend_ms) {
            self.last_suspend_ms = Some(prefs.browser_inactive_tab_suspend_ms);
            self.suspend_error = None;
            if is_suspend_preset(prefs.browser_inactive_tab_suspend_ms) {
                self.suspend_custom = false;
                self.suspend_value = rune::TextEdit::new("");
            } else {
                let unit = seed_suspend_unit(prefs.browser_inactive_tab_suspend_ms);
                self.suspend_unit = unit;
                self.suspend_value = rune::TextEdit::new(format_ms_for_unit(
                    prefs.browser_inactive_tab_suspend_ms,
                    unit,
                ));
            }
        }
        if self.last_download_dir != prefs.download_default_dir {
            self.last_download_dir = prefs.download_default_dir.clone();
            self.download_dir_draft =
                rune::TextEdit::new(prefs.download_default_dir.clone().unwrap_or_default());
            self.download_dir_error = None;
        }
    }

    pub fn begin_default_status_refresh(&mut self) -> u64 {
        self.default_generation = self.default_generation.wrapping_add(1);
        self.default_loading = true;
        self.default_error = None;
        self.default_generation
    }
}

fn reset_block_button(tokens: AdloTokens, key: &str, enabled: bool, row: SettingsRow) -> El {
    button_sm::<AppState>(tokens, key, "↺", false, enabled, move |s| {
        dispatch(s, Action::SettingsResetRow(row))
    })
}

#[allow(clippy::too_many_arguments)]
fn toggle_row(
    tokens: AdloTokens,
    key: &str,
    label: String,
    desc: Option<String>,
    on: bool,
    on_label: &str,
    off_label: &str,
    handler: impl Fn(&mut AppState) + 'static,
) -> El {
    let mut row_el = row()
        .key(key)
        .role("switch")
        .label(label.clone())
        .checked(on)
        .focusable(true)
        .w_full()
        .gap(8.0)
        .items_center()
        .padding(6.0)
        .radius(3.0)
        .fill(tokens.surface)
        .border(1.0, tokens.border_subtle)
        .hover_fill(tokens.hover)
        .press_fill(tokens.pressed)
        .on_press(handler);
    let mut label_col =
        col()
            .grow(1.0)
            .min_w(0.0)
            .gap(1.0)
            .child(txt(label, tokens.text, 12.0, 500.0));
    if let Some(desc) = desc {
        label_col = label_col.child(hint(tokens, desc));
    }
    row_el = row_el.child(label_col).child(badge(
        tokens,
        format!("{key}-state"),
        if on { on_label } else { off_label },
        if on { Tone::Accent } else { Tone::Neutral },
    ));
    row_el
}

fn anchor_wrap(anchor: &str, body: El) -> El {
    col().key(anchor).w_full().child(body)
}

fn browser_default_block(state: &AppState, tokens: AdloTokens, language: Language) -> El {
    let prefs = &state.preferences;
    let ui = &state.browser_settings;
    let mut block = card(tokens, "settings-browser-default")
        .child(
            row()
                .w_full()
                .items_center()
                .gap(6.0)
                .child(section_title(tokens, t(language, "browserDefaultBrowserTitle")).grow(1.0))
                .child(button_sm::<AppState>(
                    tokens,
                    "settings-browser-default-refresh",
                    t(language, "browserDefaultBrowserRefresh"),
                    false,
                    !ui.default_loading,
                    |s| dispatch(s, Action::BrowserDefaultStatusRefresh),
                )),
        )
        .child(hint(tokens, t(language, "browserDefaultBrowserToggleDesc")));

    match &ui.default_status {
        Some(status) => {
            let (summary_key, tone) = default_browser_summary(status);
            block = block.child(
                row()
                    .w_full()
                    .gap(4.0)
                    .items_center()
                    .child(
                        badge(
                            tokens,
                            "settings-browser-default-overall",
                            t(language, summary_key),
                            tone,
                        )
                        .key("settings-browser-default-overall"),
                    )
                    .child(
                        badge(
                            tokens,
                            "settings-browser-default-http",
                            format!(
                                "{} {}",
                                t(language, "browserDefaultHttp"),
                                if status.http_default { "✓" } else { "✗" }
                            ),
                            if status.http_default {
                                Tone::Success
                            } else {
                                Tone::Neutral
                            },
                        )
                        .key("settings-browser-default-http"),
                    )
                    .child(
                        badge(
                            tokens,
                            "settings-browser-default-https",
                            format!(
                                "{} {}",
                                t(language, "browserDefaultHttps"),
                                if status.https_default { "✓" } else { "✗" }
                            ),
                            if status.https_default {
                                Tone::Success
                            } else {
                                Tone::Neutral
                            },
                        )
                        .key("settings-browser-default-https"),
                    )
                    .child(
                        badge(
                            tokens,
                            "settings-browser-default-html",
                            format!(
                                "{} {}",
                                t(language, "browserDefaultHtml"),
                                if status.html_default { "✓" } else { "✗" }
                            ),
                            if status.html_default {
                                Tone::Success
                            } else {
                                Tone::Neutral
                            },
                        )
                        .key("settings-browser-default-html"),
                    ),
            );
            if !status.supported {
                block = block.child(
                    hint(tokens, t(language, "browserDefaultBrowserWindowsOnly"))
                        .key("settings-browser-default-unsupported"),
                );
            }
            let supported = status.supported;
            block = block.child(
                button_sm::<AppState>(
                    tokens,
                    "settings-browser-default-register",
                    if ui.default_busy {
                        t(language, "browserDefaultBrowserRegistering")
                    } else {
                        t(language, "browserDefaultBrowserOpenSettings")
                    },
                    true,
                    supported && !ui.default_busy,
                    |s| dispatch(s, Action::BrowserDefaultRegister),
                )
                .w_full(),
            );
        }
        None => {
            block = block.child(
                hint(
                    tokens,
                    if ui.default_loading {
                        t(language, "common.loading")
                    } else {
                        t(language, "browserDefaultBrowserWindowsOnly")
                    },
                )
                .key("settings-browser-default-status-pending"),
            );
        }
    }
    if let Some(error) = &ui.default_error {
        block = block.child(
            txt(
                format_t(language, "browserDefaultBrowserError", &[("error", error)]),
                tokens.danger,
                11.0,
                500.0,
            )
            .key("settings-browser-default-error")
            .wrap(),
        );
    }

    // Default open target (persisted even without default association).
    block = block.child(
        col()
            .key("settings-browser-open-target")
            .w_full()
            .gap(3.0)
            .child(
                row()
                    .w_full()
                    .items_center()
                    .gap(6.0)
                    .child(
                        txt(
                            t(language, "browserDefaultOpenTarget"),
                            tokens.text,
                            12.0,
                            500.0,
                        )
                        .grow(1.0),
                    )
                    .child(reset_block_button(
                        tokens,
                        "settings-browser-reset-open-target",
                        prefs.browser_default_open_location != BrowserDefaultOpenLocation::Center,
                        SettingsRow::BrowserDefaultOpenLocation,
                    )),
            )
            .child(hint(tokens, t(language, "browserDefaultOpenTargetDesc")))
            .child(
                row()
                    .w_full()
                    .gap(6.0)
                    .child(
                        button_sm::<AppState>(
                            tokens,
                            "settings-browser-open-center",
                            t(language, "browserDefaultOpenCenter"),
                            prefs.browser_default_open_location
                                == BrowserDefaultOpenLocation::Center,
                            true,
                            |s| {
                                dispatch(
                                    s,
                                    Action::BrowserSettingsDefaultOpenLocation(
                                        BrowserDefaultOpenLocation::Center,
                                    ),
                                )
                            },
                        )
                        .grow(1.0),
                    )
                    .child(
                        button_sm::<AppState>(
                            tokens,
                            "settings-browser-open-panel",
                            t(language, "browserDefaultOpenPanel"),
                            prefs.browser_default_open_location
                                == BrowserDefaultOpenLocation::Panel,
                            true,
                            |s| {
                                dispatch(
                                    s,
                                    Action::BrowserSettingsDefaultOpenLocation(
                                        BrowserDefaultOpenLocation::Panel,
                                    ),
                                )
                            },
                        )
                        .grow(1.0),
                    ),
            ),
    );
    anchor_wrap("settings-anchor-browser-defaultBrowser", block)
}

fn browser_profile_block(state: &AppState, tokens: AdloTokens, language: Language) -> El {
    let prefs = &state.preferences;
    let block = card(tokens, "settings-browser-profile")
        .child(
            row()
                .w_full()
                .items_center()
                .gap(6.0)
                .child(section_title(tokens, t(language, "browserShareProfileTitle")).grow(1.0))
                .child(reset_block_button(
                    tokens,
                    "settings-browser-reset-profile",
                    !prefs.browser_share_profile,
                    SettingsRow::BrowserShareProfile,
                )),
        )
        .child(toggle_row(
            tokens,
            "settings-browser-share-profile",
            t(language, "browserShareProfile").to_string(),
            Some(t(language, "browserShareProfileDesc").to_string()),
            prefs.browser_share_profile,
            t(language, "browserShareProfileOn"),
            t(language, "browserShareProfileOff"),
            |s| dispatch(s, Action::BrowserSettingsShareProfileToggle),
        ));
    anchor_wrap("settings-anchor-browser-profile", block)
}

fn browser_performance_block(state: &AppState, tokens: AdloTokens, language: Language) -> El {
    let prefs = &state.preferences;
    let ui = &state.browser_settings;
    let current_ms = prefs.browser_inactive_tab_suspend_ms;
    let show_custom = ui.suspend_custom || !is_suspend_preset(current_ms);
    let suspend_at_default = current_ms == DEFAULT_BROWSER_INACTIVE_TAB_SUSPEND_MS
        && !prefs.browser_suspend_whitelist_enabled
        && prefs.browser_suspend_whitelist.is_empty();
    let mut block = card(tokens, "settings-browser-performance")
        .child(
            row()
                .w_full()
                .items_center()
                .gap(6.0)
                .child(section_title(tokens, t(language, "browserSettingsSuspendTitle")).grow(1.0))
                .child(reset_block_button(
                    tokens,
                    "settings-browser-reset-suspend",
                    !suspend_at_default,
                    SettingsRow::BrowserSuspend,
                )),
        )
        .child(hint(tokens, t(language, "browserSettingsSuspendDesc")));

    let mut presets = row().w_full().gap(4.0).items_center();
    for ms in SUSPEND_PRESET_MS {
        let selected = !show_custom && current_ms == ms;
        let key = if ms == 0 {
            "settings-browser-suspend-off".to_string()
        } else {
            format!("settings-browser-suspend-{}m", ms / 60_000)
        };
        let label = if ms == 0 {
            t(language, "browserSettingsSuspendOff").to_string()
        } else {
            format_t(
                language,
                "browserSettingsSuspendMin",
                &[("n", &(ms / 60_000).to_string())],
            )
        };
        presets = presets.child(
            button_sm::<AppState>(tokens, &key, label, selected, true, move |s| {
                dispatch(s, Action::BrowserSettingsSuspendPreset(ms))
            })
            .grow(1.0),
        );
    }
    block = block.child(presets);
    block = block.child(
        row().w_full().gap(6.0).items_center().child(
            button_sm::<AppState>(
                tokens,
                "settings-browser-suspend-custom",
                t(language, "browserSettingsSuspendCustom"),
                show_custom,
                true,
                |s| dispatch(s, Action::BrowserSettingsSuspendCustomMode),
            )
            .grow(1.0),
        ),
    );
    if show_custom {
        let input = text_input(&ui.suspend_value, TextStyle::new(12.0, 400.0))
            .key("settings-browser-suspend-custom-input")
            .label(t(language, "browserSettingsSuspendCustom").to_string())
            .w(72.0)
            .h(24.0)
            .padding(4.0)
            .radius(2.0)
            .fill(tokens.input_bg)
            .border(1.0, tokens.border)
            .color(tokens.text)
            .on_edit(|s: &mut AppState| &mut s.browser_settings.suspend_value);
        let mut unit_row = row().w_full().gap(4.0).items_center().child(input);
        for unit in SuspendUnit::ALL {
            let selected = ui.suspend_unit == unit;
            unit_row = unit_row.child(
                button_sm::<AppState>(
                    tokens,
                    &format!("settings-browser-suspend-unit-{}", unit.key()),
                    t(language, unit.label_key()),
                    selected,
                    true,
                    move |s| dispatch(s, Action::BrowserSettingsSuspendUnit(unit)),
                )
                .h(24.0),
            );
        }
        unit_row = unit_row.child(button_sm::<AppState>(
            tokens,
            "settings-browser-suspend-apply",
            t(language, "browserSettingsSuspendApply"),
            true,
            true,
            |s| dispatch(s, Action::BrowserSettingsSuspendApply),
        ));
        block = block.child(unit_row);
    }
    if let Some(error) = &ui.suspend_error {
        block = block.child(
            txt(error.clone(), tokens.danger, 11.0, 500.0)
                .key("settings-browser-suspend-error")
                .wrap(),
        );
    }
    block = block.child(toggle_row(
        tokens,
        "settings-browser-whitelist-toggle",
        t(language, "browserSuspendWhitelistEnabled").to_string(),
        Some(t(language, "browserSuspendWhitelistEnabledDesc").to_string()),
        prefs.browser_suspend_whitelist_enabled,
        t(language, "browserShareProfileOn"),
        t(language, "browserShareProfileOff"),
        |s| dispatch(s, Action::BrowserSettingsWhitelistToggle),
    ));
    if prefs.browser_suspend_whitelist_enabled {
        let input = text_input(&ui.whitelist_draft, TextStyle::new(12.0, 400.0))
            .key("settings-browser-whitelist-input")
            .label(t(language, "browserSuspendWhitelist").to_string())
            .grow(1.0)
            .min_w(0.0)
            .h(24.0)
            .padding(4.0)
            .radius(2.0)
            .fill(tokens.input_bg)
            .border(1.0, tokens.border)
            .color(tokens.text)
            .placeholder(
                t(language, "browserSuspendWhitelistPlaceholder"),
                tokens.text_muted,
            )
            .on_edit(|s: &mut AppState| &mut s.browser_settings.whitelist_draft)
            .on_submit(|s: &mut AppState, _tx: &mut rune::Tx| {
                dispatch(s, Action::BrowserSettingsWhitelistAdd);
            });
        block = block
            .child(row().w_full().gap(4.0).items_center().child(input).child(
                button_sm::<AppState>(
                    tokens,
                    "settings-browser-whitelist-add",
                    t(language, "browserSuspendWhitelistAdd"),
                    false,
                    true,
                    |s| dispatch(s, Action::BrowserSettingsWhitelistAdd),
                ),
            ))
            .child(hint(tokens, t(language, "browserSuspendWhitelistDesc")));
        if let Some(error) = &ui.whitelist_error {
            block = block.child(
                txt(error.clone(), tokens.danger, 11.0, 500.0)
                    .key("settings-browser-whitelist-error")
                    .wrap(),
            );
        }
        if prefs.browser_suspend_whitelist.is_empty() {
            block = block.child(
                hint(tokens, t(language, "browserSuspendWhitelistEmpty"))
                    .key("settings-browser-whitelist-empty"),
            );
        }
        for (index, origin) in prefs.browser_suspend_whitelist.iter().enumerate() {
            let remove_origin = origin.clone();
            block = block.child(
                row()
                    .key(format!("settings-browser-whitelist-item-{index}"))
                    .w_full()
                    .gap(4.0)
                    .items_center()
                    .child(
                        txt(origin.clone(), tokens.text, 11.0, 400.0)
                            .grow(1.0)
                            .truncate(),
                    )
                    .child(button_sm::<AppState>(
                        tokens,
                        &format!("settings-browser-whitelist-remove-{index}"),
                        t(language, "browserSuspendWhitelistRemove"),
                        false,
                        true,
                        move |s| {
                            dispatch(
                                s,
                                Action::BrowserSettingsWhitelistRemove(remove_origin.clone()),
                            )
                        },
                    )),
            );
        }
    }
    anchor_wrap("settings-anchor-browser-performance", block)
}

fn browser_download_block(state: &AppState, tokens: AdloTokens, language: Language) -> El {
    let prefs = &state.preferences;
    let ui = &state.browser_settings;
    let mut block = card(tokens, "settings-browser-download")
        .child(
            row()
                .w_full()
                .items_center()
                .gap(6.0)
                .child(section_title(tokens, t(language, "browserDownloadSettingsTitle")).grow(1.0))
                .child(reset_block_button(
                    tokens,
                    "settings-browser-reset-download-mode",
                    prefs.download_mode != BrowserDownloadMode::Auto,
                    SettingsRow::BrowserDownloadMode,
                )),
        )
        .child(hint(tokens, t(language, "browserDownloadSettingsModeHint")))
        .child(
            row()
                .w_full()
                .gap(6.0)
                .child(
                    button_sm::<AppState>(
                        tokens,
                        "settings-browser-download-auto",
                        t(language, "browserDownloadSettingsModeAuto"),
                        prefs.download_mode == BrowserDownloadMode::Auto,
                        true,
                        |s| {
                            dispatch(
                                s,
                                Action::BrowserSettingsDownloadMode(BrowserDownloadMode::Auto),
                            )
                        },
                    )
                    .grow(1.0),
                )
                .child(
                    button_sm::<AppState>(
                        tokens,
                        "settings-browser-download-ask",
                        t(language, "browserDownloadSettingsModeAsk"),
                        prefs.download_mode == BrowserDownloadMode::Ask,
                        true,
                        |s| {
                            dispatch(
                                s,
                                Action::BrowserSettingsDownloadMode(BrowserDownloadMode::Ask),
                            )
                        },
                    )
                    .grow(1.0),
                ),
        )
        .child(
            row()
                .w_full()
                .items_center()
                .gap(6.0)
                .child(
                    txt(
                        t(language, "browserDownloadSettingsPath"),
                        tokens.text,
                        12.0,
                        500.0,
                    )
                    .grow(1.0),
                )
                .child(reset_block_button(
                    tokens,
                    "settings-browser-reset-download-path",
                    prefs.download_default_dir.is_some() || prefs.migrate_tracked_on_change,
                    SettingsRow::BrowserDownloadDir,
                )),
        )
        .child(hint(tokens, t(language, "browserDownloadSettingsPathDesc")));
    let input = text_input(&ui.download_dir_draft, TextStyle::new(12.0, 400.0))
        .key("settings-browser-download-dir-input")
        .label(t(language, "browserDownloadSettingsPath").to_string())
        .w_full()
        .h(26.0)
        .padding(5.0)
        .radius(2.0)
        .fill(tokens.input_bg)
        .border(1.0, tokens.border)
        .color(tokens.text)
        .placeholder(
            t(language, "browserDownloadSettingsPathPlaceholder"),
            tokens.text_muted,
        )
        .on_edit(|s: &mut AppState| &mut s.browser_settings.download_dir_draft)
        .on_submit(|s: &mut AppState, _tx: &mut rune::Tx| {
            dispatch(s, Action::BrowserSettingsDownloadDirApply);
        });
    block = block
        .child(input)
        .child(
            row()
                .w_full()
                .gap(4.0)
                .items_center()
                .child(
                    button_sm::<AppState>(
                        tokens,
                        "settings-browser-download-dir-apply",
                        t(language, "browserDownloadApplyPath"),
                        true,
                        true,
                        |s| dispatch(s, Action::BrowserSettingsDownloadDirApply),
                    )
                    .grow(1.0),
                )
                .child(
                    row()
                        .key("settings-browser-download-dir-pick")
                        .role("button")
                        .label(t(language, "browserDownloadPick").to_string())
                        .focusable(true)
                        .h(30.0)
                        .min_h(30.0)
                        .padding(8.0)
                        .grow(1.0)
                        .items_center()
                        .justify_center()
                        .radius(3.0)
                        .fill(tokens.surface)
                        .border(1.0, tokens.border)
                        .hover_fill(tokens.hover)
                        .press_fill(tokens.pressed)
                        .child(
                            txt(t(language, "browserDownloadPick"), tokens.text, 12.0, 500.0)
                                .truncate(),
                        )
                        .on_press(move |s: &mut AppState, tx: &mut rune::Tx| {
                            let language = s.language;
                            let title = t(language, "browserDownloadSettingsPath").to_string();
                            tx.open_folder(
                                FileDialogOptions {
                                    title,
                                    ..Default::default()
                                },
                                move |state: &mut AppState,
                                      result: rune::FileDialogResult,
                                      _tx: &mut rune::Tx| {
                                    match result {
                                        Ok(Some(path)) => dispatch(
                                            state,
                                            Action::BrowserSettingsDownloadDirPicked(
                                                path.to_string_lossy().into_owned(),
                                            ),
                                        ),
                                        Ok(None) => {}
                                        Err(error) => {
                                            state.browser_settings.download_dir_error =
                                                Some(format!(
                                                    "{}: {error}",
                                                    t(language, "browserDownloadSettingsPath")
                                                ));
                                        }
                                    }
                                },
                            );
                        }),
                )
                .child(
                    button_sm::<AppState>(
                        tokens,
                        "settings-browser-download-dir-clear",
                        t(language, "browserDownloadClearPath"),
                        false,
                        true,
                        |s| dispatch(s, Action::BrowserSettingsDownloadDirClear),
                    )
                    .grow(1.0),
                ),
        )
        .child(
            hint(tokens, t(language, "browserDownloadPickUnavailable"))
                .key("settings-browser-download-dir-pick-note"),
        );
    if let Some(error) = &ui.download_dir_error {
        block = block.child(
            txt(error.clone(), tokens.danger, 11.0, 500.0)
                .key("settings-browser-download-dir-error")
                .wrap(),
        );
    }
    block = block
        .child(toggle_row(
            tokens,
            "settings-browser-download-migrate",
            t(language, "browserDownloadMigrateLabel").to_string(),
            Some(t(language, "browserDownloadMigrateHint").to_string()),
            prefs.migrate_tracked_on_change,
            t(language, "browserShareProfileOn"),
            t(language, "browserShareProfileOff"),
            |s| dispatch(s, Action::BrowserSettingsMigrateToggle),
        ))
        .child(
            hint(tokens, t(language, "browserDownloadMigrateHint"))
                .key("settings-browser-download-runtime-note"),
        );
    anchor_wrap("settings-anchor-browser-download", block)
}

/// Browser settings page (default browser, profile, suspension, downloads).
pub fn view(state: &AppState, tokens: AdloTokens) -> El {
    let language = state.language;
    let at_default = model::browser_at_default(&state.preferences);
    let mut page = col()
        .key("settings-browser")
        .role("region")
        .label(t(language, "settings.group.browser").to_string())
        .w_full()
        .gap(10.0)
        .padding(12.0)
        .child(
            row().w_full().gap(6.0).items_center().child(
                txt(
                    t(language, "browserDefaultBrowserTitle"),
                    tokens.text,
                    13.0,
                    600.0,
                )
                .key("settings-browser-title")
                .grow(1.0)
                .min_w(0.0),
            ),
        )
        .child(
            row().w_full().gap(6.0).child(
                button_sm::<AppState>(
                    tokens,
                    "settings-browser-reset-group",
                    t(language, "browserResetGroup"),
                    false,
                    !at_default,
                    |s| {
                        dispatch(
                            s,
                            Action::SettingsResetGroupRequested(SettingsGroup::Browser),
                        )
                    },
                )
                .w_full(),
            ),
        );
    if state.base_url.is_none() {
        page = page.child(
            hint(tokens, t(language, "browserSettingsOffline"))
                .key("settings-browser-offline-note"),
        );
    }
    page = page
        .child(browser_default_block(state, tokens, language))
        .child(browser_profile_block(state, tokens, language))
        .child(browser_performance_block(state, tokens, language))
        .child(browser_download_block(state, tokens, language))
        .child(
            txt(
                t(language, "browserDownloadMigrateHint"),
                tokens.text_muted,
                10.0,
                400.0,
            )
            .key("settings-browser-runtime-note")
            .wrap(),
        );
    page
}

/// Open-method settings page (internal link location + agent link intercept).
pub fn open_method_view(state: &AppState, tokens: AdloTokens) -> El {
    let language = state.language;
    let prefs = &state.preferences;
    let at_default = model::open_method_at_default(prefs);
    let mut page = col()
        .key("settings-open-method")
        .role("region")
        .label(t(language, "settings.group.openMethod").to_string())
        .w_full()
        .gap(10.0)
        .padding(12.0)
        .child(
            row().w_full().gap(6.0).items_center().child(
                txt(
                    t(language, "settingsOpenMethodTitle"),
                    tokens.text,
                    13.0,
                    600.0,
                )
                .key("settings-open-method-title")
                .grow(1.0)
                .min_w(0.0),
            ),
        )
        .child(
            button_sm::<AppState>(
                tokens,
                "settings-open-method-reset-group",
                format_t(
                    language,
                    "settingsResetGroupToDefault",
                    &[("group", t(language, "settings.group.openMethod"))],
                ),
                false,
                !at_default,
                |s| {
                    dispatch(
                        s,
                        Action::SettingsResetGroupRequested(SettingsGroup::OpenMethod),
                    )
                },
            )
            .w_full(),
        );

    let link_card = card(tokens, "settings-open-method-link")
        .child(
            row()
                .w_full()
                .items_center()
                .gap(6.0)
                .child(
                    txt(
                        t(language, "settingsLinkOpenMethod"),
                        tokens.text,
                        12.0,
                        600.0,
                    )
                    .grow(1.0),
                )
                .child(reset_block_button(
                    tokens,
                    "settings-open-method-reset-link",
                    prefs.link_open_method != adlo_protocol::LinkOpenMethod::Middle,
                    SettingsRow::LinkOpenMethod,
                )),
        )
        .child(hint(tokens, t(language, "settingsLinkOpenMethodDesc")))
        .child(
            row()
                .w_full()
                .gap(6.0)
                .child(
                    button_sm::<AppState>(
                        tokens,
                        "settings-open-method-middle",
                        t(language, "settingsLinkOpenMiddle"),
                        prefs.link_open_method == adlo_protocol::LinkOpenMethod::Middle,
                        true,
                        |s| {
                            dispatch(
                                s,
                                Action::SettingsOpenMethodSelected(
                                    adlo_protocol::LinkOpenMethod::Middle,
                                ),
                            )
                        },
                    )
                    .grow(1.0),
                )
                .child(
                    button_sm::<AppState>(
                        tokens,
                        "settings-open-method-panel",
                        t(language, "settingsLinkOpenPanel"),
                        prefs.link_open_method == adlo_protocol::LinkOpenMethod::Panel,
                        true,
                        |s| {
                            dispatch(
                                s,
                                Action::SettingsOpenMethodSelected(
                                    adlo_protocol::LinkOpenMethod::Panel,
                                ),
                            )
                        },
                    )
                    .grow(1.0),
                ),
        );
    page = page.child(anchor_wrap(
        "settings-anchor-openMethod-linkOpenMethod",
        link_card,
    ));

    let intercept_card = card(tokens, "settings-open-method-intercept")
        .child(
            row()
                .w_full()
                .items_center()
                .gap(6.0)
                .child(
                    txt(
                        t(language, "settingsAgentIntercept"),
                        tokens.text,
                        12.0,
                        600.0,
                    )
                    .grow(1.0),
                )
                .child(reset_block_button(
                    tokens,
                    "settings-open-method-reset-intercept",
                    prefs.agent_link_intercept,
                    SettingsRow::AgentLinkIntercept,
                )),
        )
        .child(hint(tokens, t(language, "settingsAgentInterceptDesc")))
        .child(toggle_row(
            tokens,
            "settings-open-method-agent-intercept",
            t(language, "settingsAgentIntercept").to_string(),
            None,
            prefs.agent_link_intercept,
            t(language, "browserShareProfileOn"),
            t(language, "browserShareProfileOff"),
            |s| dispatch(s, Action::SettingsAgentLinkInterceptToggle),
        ));
    page = page.child(anchor_wrap(
        "settings-anchor-openMethod-agentLinkIntercept",
        intercept_card,
    ));
    page = page.child(
        hint(tokens, t(language, "settingsOpenMethodRuntimeNote"))
            .key("settings-open-method-runtime-note"),
    );
    page
}

/// Normalize a user-entered whitelist origin; exposed for reducer + tests.
pub fn parse_whitelist_origin(raw: &str) -> Option<String> {
    normalize_origin(raw)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn suspend_custom_conversion_clamps_and_rejects_bad_values() {
        assert_eq!(
            suspend_ms_from_custom(15.0, SuspendUnit::Minute),
            Some(900_000)
        );
        assert_eq!(
            suspend_ms_from_custom(1.0, SuspendUnit::Second),
            Some(1_000)
        );
        assert_eq!(
            suspend_ms_from_custom(0.1, SuspendUnit::Second),
            Some(1_000)
        );
        assert_eq!(
            suspend_ms_from_custom(999.0, SuspendUnit::Day),
            Some(MAX_BROWSER_SUSPEND_MS)
        );
        assert_eq!(suspend_ms_from_custom(0.0, SuspendUnit::Minute), None);
        assert_eq!(suspend_ms_from_custom(-1.0, SuspendUnit::Minute), None);
        assert_eq!(suspend_ms_from_custom(f64::NAN, SuspendUnit::Minute), None);
    }

    #[test]
    fn suspend_unit_seeding_and_formatting_are_stable() {
        assert_eq!(seed_suspend_unit(0), SuspendUnit::Minute);
        assert_eq!(seed_suspend_unit(7_000), SuspendUnit::Second);
        assert_eq!(seed_suspend_unit(420_000), SuspendUnit::Minute);
        assert_eq!(seed_suspend_unit(7 * 3_600_000), SuspendUnit::Hour);
        assert_eq!(seed_suspend_unit(86_400_000), SuspendUnit::Day);
        assert_eq!(format_ms_for_unit(420_000, SuspendUnit::Minute), "7");
        assert_eq!(format_ms_for_unit(420_000, SuspendUnit::Hour), "0.1167");
        assert_eq!(suspend_unit_max(SuspendUnit::Day), 30);
        assert!(is_suspend_preset(900_000));
        assert!(!is_suspend_preset(420_000));
    }

    #[test]
    fn default_browser_summary_maps_supported_partial_default_none() {
        let unsupported = DefaultBrowserStatus::unsupported();
        assert_eq!(
            default_browser_summary(&unsupported),
            ("browserDefaultBrowserStatusNone", Tone::Neutral)
        );
        let partial = DefaultBrowserStatus {
            supported: true,
            is_default: false,
            http_default: true,
            https_default: false,
            html_default: false,
        };
        assert_eq!(
            default_browser_summary(&partial),
            ("browserDefaultBrowserStatusPartial", Tone::Warning)
        );
        let default = DefaultBrowserStatus {
            supported: true,
            is_default: true,
            http_default: true,
            https_default: true,
            html_default: true,
        };
        assert_eq!(
            default_browser_summary(&default),
            ("browserDefaultBrowserStatusDefault", Tone::Success)
        );
        let none = DefaultBrowserStatus {
            supported: true,
            is_default: false,
            http_default: false,
            https_default: false,
            html_default: false,
        };
        assert_eq!(
            default_browser_summary(&none),
            ("browserDefaultBrowserStatusNone", Tone::Neutral)
        );
    }

    #[test]
    fn origins_are_normalized_to_http_https_origin() {
        assert_eq!(
            parse_whitelist_origin("https://Docs.Example.com:443/path?q=1"),
            Some("https://docs.example.com".into())
        );
        assert_eq!(
            parse_whitelist_origin("http://127.0.0.1:3080/a"),
            Some("http://127.0.0.1:3080".into())
        );
        assert_eq!(parse_whitelist_origin("ftp://example.com"), None);
        assert_eq!(parse_whitelist_origin("not a url"), None);
    }
}
