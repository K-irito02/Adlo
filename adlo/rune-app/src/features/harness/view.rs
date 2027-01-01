//! Shared DSH / OpenCode settings page renderer (R6b/R8).

use adlo_protocol::{HarnessEffectiveSource, HarnessSourceMode, Language};
use rune::{El, TextStyle, col, el, row, text};

use crate::app::state::{AppState, SettingsGroup};
use crate::app::update::{Action, dispatch};
use crate::design::theme::AdloTokens;
use crate::i18n::{format_t, t};
use crate::kit::widgets::{Tone, badge, button_sm, card, hint, section_title, txt};

use super::{
    HarnessChannel, HarnessKind, HarnessPageUi, HarnessPendingAction, describe_harness_error,
    is_cancelled_message, resolved_source_label, source_summary, task_cancel_label_key,
    task_phase_label_key,
};

fn prefix(kind: HarnessKind) -> &'static str {
    match kind {
        HarnessKind::Dsh => "settings-dsh",
        HarnessKind::Opencode => "settings-opencode",
    }
}

fn key(kind: HarnessKind, suffix: &str) -> String {
    format!("{}-{suffix}", prefix(kind))
}

fn source_mode_label(language: Language, mode: HarnessSourceMode) -> &'static str {
    match mode {
        HarnessSourceMode::Auto => t(language, "harness.sourceAuto"),
        HarnessSourceMode::System => t(language, "harness.sourceSystem"),
        HarnessSourceMode::Host => t(language, "harness.sourceHost"),
    }
}

fn error_text(tokens: AdloTokens, key_name: String, message: impl Into<String>) -> El {
    text(message.into())
        .key(key_name)
        .font(TextStyle::new(11.0, 400.0).lh(16.0))
        .color(tokens.danger)
        .wrap()
}

fn link_button(tokens: AdloTokens, key_name: String, label: String, url: &'static str) -> El {
    row()
        .key(key_name)
        .role("link")
        .label(label.clone())
        .focusable(true)
        .h(24.0)
        .items_center()
        .radius(2.0)
        .hover_fill(tokens.hover)
        .child(txt(label, tokens.accent, 12.0, 500.0))
        .on_press(move |_s: &mut AppState, tx: &mut rune::Tx| {
            let _ = tx.open_url(url);
        })
}

fn source_note(
    language: Language,
    kind: HarnessKind,
    page: &HarnessPageUi,
    tokens: AdloTokens,
) -> El {
    let mut block = col().key(key(kind, "source-note")).w_full().gap(4.0);
    let Some(_) = page.source_status.as_ref() else {
        if page.version.source_failed {
            block = block.child(txt(
                t(language, "harness.sourceUnavailable"),
                tokens.danger,
                11.0,
                400.0,
            ));
        }
        return block;
    };
    let mode = page.source_mode();
    let resolved = page.resolved_for_mode();
    if mode == HarnessSourceMode::Auto {
        if let Some(label) = resolved_source_label(language, resolved) {
            block = block.child(
                txt(
                    format_t(language, "harness.autoResolved", &[("value", label)]),
                    tokens.accent,
                    12.0,
                    400.0,
                )
                .key(key(kind, "source-resolved"))
                .wrap(),
            );
        }
    }
    if page.system_managed() {
        let tool = t(language, kind.short_name_key());
        block = block.child(
            txt(
                format_t(language, "harness.systemManagedNote", &[("tool", tool)]),
                tokens.warning,
                11.0,
                400.0,
            )
            .key(key(kind, "source-warning"))
            .wrap(),
        );
    } else if resolved == HarnessEffectiveSource::None {
        let note_key = if mode == HarnessSourceMode::Host {
            "harness.noSourceHostNote"
        } else {
            "harness.noSourceAutoNote"
        };
        let tool = t(language, kind.short_name_key());
        block = block.child(
            txt(
                format_t(language, note_key, &[("tool", tool)]),
                tokens.warning,
                11.0,
                400.0,
            )
            .key(key(kind, "source-warning"))
            .wrap(),
        );
    }
    block
}

fn source_block(
    tokens: AdloTokens,
    kind: HarnessKind,
    page: &HarnessPageUi,
    language: Language,
) -> El {
    let busy = page.version.busy();
    let current_mode = page.source_mode();
    let mut block = card(tokens, &key(kind, "source-card"))
        .child(section_title(tokens, t(language, "harness.sourceTitle")))
        .child(hint(tokens, t(language, "harness.sourceDesc")));
    for mode in [
        HarnessSourceMode::Auto,
        HarnessSourceMode::System,
        HarnessSourceMode::Host,
    ] {
        let selected = current_mode == mode;
        let key_name = key(kind, &format!("source-{}", mode.as_str()));
        block = block.child(
            button_sm::<AppState>(
                tokens,
                &key_name,
                source_mode_label(language, mode),
                selected,
                !busy,
                move |s| dispatch(s, Action::HarnessSourceModeRequested { kind, mode }),
            )
            .w_full(),
        );
    }
    if let Some(target) = page.version.pending_source_mode {
        let target_label = source_mode_label(language, target);
        block = block
            .child(
                txt(
                    format_t(
                        language,
                        "harness.sourceConfirm",
                        &[("target", target_label)],
                    ),
                    tokens.text_secondary,
                    12.0,
                    400.0,
                )
                .key(key(kind, "source-confirm-message"))
                .wrap(),
            )
            .child(
                row()
                    .w_full()
                    .gap(4.0)
                    .child(
                        button_sm::<AppState>(
                            tokens,
                            &key(kind, "source-confirm"),
                            t(language, "harness.sourceApplyNow"),
                            true,
                            !busy,
                            move |s| dispatch(s, Action::HarnessSourceModeConfirm { kind }),
                        )
                        .grow(1.0),
                    )
                    .child(
                        button_sm::<AppState>(
                            tokens,
                            &key(kind, "source-cancel"),
                            t(language, "common.cancel"),
                            false,
                            !busy,
                            move |s| dispatch(s, Action::HarnessSourceModeCancel { kind }),
                        )
                        .grow(1.0),
                    ),
            );
    }
    block = block.child(source_note(language, kind, page, tokens));
    if let Some(error) = page.version.row_error("source") {
        block = block.child(error_text(tokens, key(kind, "source-error"), error.clone()));
    }
    block
}

fn isolated_db_block(
    tokens: AdloTokens,
    kind: HarnessKind,
    page: &HarnessPageUi,
    language: Language,
) -> Option<El> {
    if kind != HarnessKind::Opencode || page.system_managed() {
        return None;
    }
    let enabled = page.isolated_enabled();
    let pending = page.isolated_pending.is_some();
    let busy = page.version.busy();
    let toggle_label = t(language, "harness.sessionDb").to_string();
    let track_color = if enabled { tokens.text } else { tokens.border };
    let thumb_color = if enabled { tokens.bg } else { tokens.surface };
    let mut track = row()
        .w(36.0)
        .h(20.0)
        .padding(2.0)
        .items_center()
        .radius(10.0)
        .fill(track_color)
        .child(el().size(16.0, 16.0).radius(8.0).fill(thumb_color));
    track = if enabled {
        track.justify_end()
    } else {
        track.justify_start()
    };
    let toggle = row()
        .key(key(kind, "isolated-db"))
        .role("switch")
        .label(toggle_label.clone())
        .checked(enabled)
        .focusable(!busy && !pending)
        .disabled(busy || pending)
        .size(36.0, 20.0)
        .radius(10.0)
        .hover_fill(tokens.hover)
        .child(track);
    let toggle = if busy || pending {
        toggle
    } else {
        toggle.on_press(move |s: &mut AppState| {
            dispatch(
                s,
                Action::HarnessSetIsolatedSessionDb {
                    enabled: !s.harness.opencode.isolated_enabled(),
                },
            );
        })
    };
    let mut block = col()
        .key(key(kind, "isolated-db-row"))
        .w_full()
        .gap(4.0)
        .child(
            row()
                .w_full()
                .gap(8.0)
                .items_center()
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .gap(2.0)
                        .child(txt(toggle_label, tokens.text, 13.0, 500.0))
                        .child(hint(tokens, t(language, "harness.sessionDbDesc"))),
                )
                .child(toggle),
        )
        .child(hint(tokens, t(language, "harness.sessionDbHint")));
    if let Some(error) = page.version.row_error("isolated") {
        block = block.child(error_text(
            tokens,
            key(kind, "isolated-error"),
            error.clone(),
        ));
    }
    Some(block)
}

fn current_version_block(
    tokens: AdloTokens,
    kind: HarnessKind,
    page: &HarnessPageUi,
    language: Language,
) -> Option<El> {
    if page.source_status.is_none() || page.system_managed() {
        return None;
    }
    let tool = t(language, kind.short_name_key());
    let (value, value_color) = if page.version.version_status.is_some() {
        match page.current_selected() {
            Some(version) => (version.to_string(), tokens.text),
            None => (
                t(language, "harness.notInstalled").to_string(),
                tokens.text_muted,
            ),
        }
    } else if page.version.version_failed {
        (t(language, "harness.loadFailed").to_string(), tokens.danger)
    } else {
        (
            t(language, "harness.loading").to_string(),
            tokens.text_muted,
        )
    };
    let mut block = col()
        .key(key(kind, "current-row"))
        .w_full()
        .gap(2.0)
        .child(txt(
            t(language, "harness.current"),
            tokens.text,
            13.0,
            500.0,
        ))
        .child(hint(
            tokens,
            format_t(language, "harness.currentDesc", &[("tool", tool)]),
        ))
        .child(
            txt(value, value_color, 13.0, 600.0)
                .key(key(kind, "current-version"))
                .wrap(),
        );
    if let Some(error) = page.version.row_error("current") {
        block = block.child(error_text(
            tokens,
            key(kind, "current-error"),
            error.clone(),
        ));
    }
    Some(block)
}

fn task_block(
    state: &AppState,
    tokens: AdloTokens,
    kind: HarnessKind,
    page: &HarnessPageUi,
    language: Language,
) -> Option<El> {
    let task = page.version.task.as_ref()?;
    let phase = t(language, task_phase_label_key(task.phase));
    let percent = task
        .percent
        .map(|value| format!("{value}%"))
        .unwrap_or_else(|| "…".to_string());
    let mut block = col()
        .key(key(kind, "task"))
        .role("status")
        .label(format!(
            "{} {phase} {percent}",
            t(language, "harness.taskPrefix")
        ))
        .w_full()
        .gap(4.0)
        .padding(8.0)
        .radius(4.0)
        .fill(tokens.hover);
    block = block.child(
        row()
            .w_full()
            .justify_between()
            .items_center()
            .child(
                txt(
                    format!(
                        "{} {} · {}",
                        t(language, "harness.taskPrefix"),
                        task.kind,
                        phase
                    ),
                    tokens.text_secondary,
                    11.0,
                    500.0,
                )
                .key(key(kind, "task-phase")),
            )
            .child(txt(percent, tokens.text_muted, 11.0, 400.0).key(key(kind, "task-percent"))),
    );
    if task.total > 0 && task.phase == adlo_protocol::HarnessTaskPhase::Installing
        || task.total > 0 && task.phase == adlo_protocol::HarnessTaskPhase::Removing
    {
        block = block.child(
            txt(
                format!("{} / {}", task.done, task.total),
                tokens.text_muted,
                11.0,
                400.0,
            )
            .key(key(kind, "task-count")),
        );
    }
    let cancel_label = t(language, task_cancel_label_key(&task.kind));
    let cancel_enabled = task.cancellable && page.version.pending.is_some();
    block = block.child(
        button_sm::<AppState>(
            tokens,
            &key(kind, "cancel-task"),
            cancel_label,
            false,
            cancel_enabled,
            move |s| dispatch(s, Action::HarnessCancelTask { kind }),
        )
        .w_full(),
    );
    if state.base_url.is_none() {
        block = block.child(hint(tokens, t(language, "harness.offline")));
    }
    Some(block)
}

fn update_row(
    tokens: AdloTokens,
    kind: HarnessKind,
    page: &HarnessPageUi,
    language: Language,
) -> Option<El> {
    if !page.manage_visible() {
        return None;
    }
    let busy = page.version.busy();
    let tool = t(language, kind.short_name_key());
    let status = page.version.version_status.as_ref();
    let status_text = if page.version.catalog_failed {
        t(language, "harness.catalogUnavailable").to_string()
    } else if let Some(status) = status {
        if status.has_update
            && let Some(latest) = &status.latest_available
        {
            format_t(language, "harness.hasUpdate", &[("version", latest)])
        } else {
            t(language, "harness.noUpdate").to_string()
        }
    } else {
        t(language, "harness.loading").to_string()
    };
    let mut block = col()
        .key(key(kind, "update-row"))
        .w_full()
        .gap(4.0)
        .child(txt(t(language, "harness.update"), tokens.text, 13.0, 500.0))
        .child(hint(
            tokens,
            format_t(language, "harness.updateDesc", &[("tool", tool)]),
        ))
        .child(
            txt(status_text, tokens.text_secondary, 12.0, 500.0)
                .key(key(kind, "update-status"))
                .wrap(),
        );
    if let Some(status) = status
        && status.has_prerelease_update
        && let Some(pre) = &status.prerelease_available
    {
        block = block.child(
            txt(
                format_t(language, "harness.prereleaseUpdate", &[("version", pre)]),
                tokens.accent,
                11.0,
                400.0,
            )
            .key(key(kind, "update-prerelease"))
            .wrap(),
        );
    }
    if let Some(error) = page.version.row_error("update") {
        block = block.child(error_text(tokens, key(kind, "update-error"), error.clone()));
    }
    let has_latest = status.is_some_and(|status| status.latest_available.is_some());
    block = block.child(
        row()
            .w_full()
            .gap(4.0)
            .child(
                button_sm::<AppState>(
                    tokens,
                    &key(kind, "check-update"),
                    t(language, "harness.checkUpdate"),
                    false,
                    !busy,
                    move |s| dispatch(s, Action::HarnessRefresh { kind }),
                )
                .grow(1.0),
            )
            .child(
                button_sm::<AppState>(
                    tokens,
                    &key(kind, "update"),
                    t(language, "harness.updateAction"),
                    true,
                    !busy && has_latest,
                    move |s| dispatch(s, Action::HarnessUpdate { kind }),
                )
                .grow(1.0),
            ),
    );
    Some(block)
}

fn channel_row(
    tokens: AdloTokens,
    kind: HarnessKind,
    channel: HarnessChannel,
    page: &HarnessPageUi,
    language: Language,
) -> Option<El> {
    if !page.manage_visible() {
        return None;
    }
    let busy = page.version.busy();
    let channel_key = channel.key();
    let infos = page.channel_infos(channel);
    let effective = page.effective_channel_version(channel);
    let current = page.current_selected().map(str::to_string);
    let installed = page.installed().to_vec();
    let mut block = col()
        .key(key(kind, &format!("{channel_key}-row")))
        .w_full()
        .gap(4.0)
        .child(txt(
            t(language, channel.title_key()),
            tokens.text,
            13.0,
            500.0,
        ))
        .child(hint(tokens, t(language, channel.desc_key())));

    let Some(version) = effective else {
        let text_value = if page.channel_unknown(channel) {
            t(language, "harness.listUnknown")
        } else {
            t(language, channel.empty_key())
        };
        return Some(
            block.child(
                txt(text_value.to_string(), tokens.text_muted, 12.0, 400.0)
                    .key(key(kind, &format!("{channel_key}-empty")))
                    .wrap(),
            ),
        );
    };
    let is_current = current.as_deref() == Some(version.as_str());
    let is_installed = installed.iter().any(|item| item == &version);
    let display_version = version
        .strip_prefix('v')
        .map(str::to_string)
        .unwrap_or_else(|| version.clone());

    block = block.child(
        row()
            .w_full()
            .gap(4.0)
            .items_center()
            .child(
                button_sm::<AppState>(
                    tokens,
                    &key(kind, &format!("{channel_key}-picker")),
                    format!("{display_version} ▾"),
                    false,
                    !busy,
                    move |s| dispatch(s, Action::HarnessToggleChannelMenu { kind, channel }),
                )
                .grow(1.0),
            )
            .child(if is_current {
                badge(
                    tokens,
                    key(kind, &format!("{channel_key}-badge-current")),
                    t(language, "harness.currentBadge"),
                    Tone::Accent,
                )
            } else if is_installed {
                badge(
                    tokens,
                    key(kind, &format!("{channel_key}-badge-installed")),
                    t(language, "harness.installed"),
                    Tone::Neutral,
                )
            } else {
                badge(
                    tokens,
                    key(kind, &format!("{channel_key}-badge-new")),
                    t(language, "harness.newBadge"),
                    Tone::Success,
                )
            }),
    );

    if page.version.open_channel == Some(channel) {
        let mut menu = col()
            .key(key(kind, &format!("{channel_key}-menu")))
            .role("listbox")
            .label(t(language, channel.title_key()).to_string())
            .w_full()
            .gap(1.0)
            .padding(4.0)
            .radius(4.0)
            .fill(tokens.surface)
            .border(1.0, tokens.border);
        for info in &infos {
            let option_version = info.version.clone();
            let selected = option_version == version;
            let option_key = key(kind, &format!("{channel_key}-option-{}", option_version));
            let option_label = info.version.clone();
            menu = menu.child(
                row()
                    .key(option_key)
                    .role("option")
                    .label(option_label.clone())
                    .checked(selected)
                    .focusable(true)
                    .w_full()
                    .h(24.0)
                    .padding(6.0)
                    .items_center()
                    .radius(2.0)
                    .fill(if selected {
                        tokens.accent_soft
                    } else {
                        tokens.surface
                    })
                    .hover_fill(tokens.hover)
                    .press_fill(tokens.pressed)
                    .child(txt(
                        option_label,
                        if selected { tokens.accent } else { tokens.text },
                        12.0,
                        if selected { 600.0 } else { 400.0 },
                    ))
                    .on_press({
                        let version = option_version.clone();
                        move |s: &mut AppState| {
                            dispatch(
                                s,
                                Action::HarnessSelectChannelVersion {
                                    kind,
                                    channel,
                                    version: version.clone(),
                                },
                            );
                        }
                    }),
            );
        }
        block = block.child(menu);
    }

    if let Some(error) = page.version.row_error(&version) {
        block = block.child(error_text(
            tokens,
            key(kind, &format!("{channel_key}-error")),
            error.clone(),
        ));
    }

    let mut actions = row().w_full().gap(4.0);
    if is_installed {
        let armed = page.version.uninstall_armed.as_deref() == Some(version.as_str());
        let uninstall_label = if armed {
            t(language, "harness.confirmUninstall")
        } else {
            t(language, "harness.uninstall")
        };
        actions = actions.child(
            button_sm::<AppState>(
                tokens,
                &key(kind, &format!("{channel_key}-uninstall")),
                uninstall_label,
                armed,
                !busy,
                {
                    let version = version.clone();
                    move |s| {
                        dispatch(
                            s,
                            Action::HarnessUninstallVersion {
                                kind,
                                version: version.clone(),
                            },
                        )
                    }
                },
            )
            .grow(1.0),
        );
        actions = actions.child(
            button_sm::<AppState>(
                tokens,
                &key(kind, &format!("{channel_key}-reinstall")),
                t(language, "harness.reinstallAction"),
                false,
                !busy,
                {
                    let version = version.clone();
                    move |s| {
                        dispatch(
                            s,
                            Action::HarnessReinstallVersion {
                                kind,
                                version: version.clone(),
                            },
                        )
                    }
                },
            )
            .grow(1.0),
        );
        if !is_current {
            actions = actions.child(
                button_sm::<AppState>(
                    tokens,
                    &key(kind, &format!("{channel_key}-switch")),
                    t(language, "harness.switchTo"),
                    false,
                    !busy,
                    {
                        let version = version.clone();
                        move |s| {
                            dispatch(
                                s,
                                Action::HarnessSwitchVersion {
                                    kind,
                                    version: version.clone(),
                                },
                            )
                        }
                    },
                )
                .grow(1.0),
            );
        }
    } else {
        actions = actions.child(
            button_sm::<AppState>(
                tokens,
                &key(kind, &format!("{channel_key}-install")),
                t(language, "harness.install"),
                true,
                !busy,
                {
                    let version = version.clone();
                    move |s| {
                        dispatch(
                            s,
                            Action::HarnessInstallVersion {
                                kind,
                                version: version.clone(),
                            },
                        )
                    }
                },
            )
            .grow(1.0),
        );
    }
    block = block.child(actions);

    if page.version.uninstall_armed.as_deref() == Some(version.as_str()) && is_current {
        block = block.child(
            txt(
                t(language, "harness.uninstallCurrentHint"),
                tokens.warning,
                11.0,
                400.0,
            )
            .key(key(kind, &format!("{channel_key}-uninstall-hint")))
            .wrap(),
        );
    }
    Some(block)
}

fn runtime_card(state: &AppState, tokens: AdloTokens, language: Language, page_busy: bool) -> El {
    let title = t(language, "harness.runtimeStatus");
    let active = state.dsh.starting || state.dsh.opening || state.dsh.restarting;
    let running = state.dsh.running();
    let (status_text, tone) = if active {
        (t(language, "harness.runtimeStarting"), Tone::Warning)
    } else if running {
        (t(language, "harness.runtimeRunning"), Tone::Success)
    } else {
        (t(language, "harness.runtimeStopped"), Tone::Neutral)
    };
    let busy = page_busy || state.dsh.opening || state.dsh.restarting;
    let mut block = card(tokens, "dsh-runtime-card")
        .child(section_title(tokens, title))
        .child(badge(tokens, "dsh-runtime-status", status_text, tone))
        .child(hint(tokens, t(language, "harness.runtimeDesc")));
    if let Some(error) = &state.dsh.error {
        block = block.child(
            txt(error.clone(), tokens.danger, 11.0, 400.0)
                .key("dsh-runtime-error")
                .wrap(),
        );
    }
    block.child(
        button_sm::<AppState>(
            tokens,
            "dsh-runtime-restart",
            t(language, "dsh.restartButton"),
            false,
            !busy,
            |s| {
                dispatch(
                    s,
                    Action::DshRestartRequested {
                        from_launcher: false,
                    },
                )
            },
        )
        .w_full(),
    )
}

fn source_summary_card(
    tokens: AdloTokens,
    kind: HarnessKind,
    page: &HarnessPageUi,
    language: Language,
) -> El {
    let mut block = card(tokens, &key(kind, "source-summary-card")).child(section_title(
        tokens,
        t(language, "harness.sourceSummaryTitle"),
    ));
    match source_summary(language, page) {
        Some(summary) => {
            block = block.child(
                txt(summary, tokens.text_secondary, 12.0, 400.0)
                    .key(key(kind, "source-summary"))
                    .wrap(),
            );
        }
        None => {
            block = block.child(
                txt(
                    t(language, "harness.sourceSummaryUnavailable"),
                    tokens.text_muted,
                    12.0,
                    400.0,
                )
                .key(key(kind, "source-summary-unavailable")),
            );
        }
    }
    block = block.child(
        button_sm::<AppState>(
            tokens,
            &key(kind, "source-summary-modify"),
            t(language, "harness.sourceSummaryModify"),
            false,
            true,
            |s| dispatch(s, Action::SelectGroup(SettingsGroup::Network)),
        )
        .w_full(),
    );
    block.child(hint(tokens, t(language, "harness.sourceSummaryHint")))
}

fn official_links_card(tokens: AdloTokens, kind: HarnessKind, language: Language) -> El {
    card(tokens, &key(kind, "official-links"))
        .child(section_title(
            tokens,
            t(language, "harness.officialLinksLabel"),
        ))
        .child(hint(tokens, t(language, "harness.officialLinksDesc")))
        .child(link_button(
            tokens,
            key(kind, "link-site"),
            t(language, "harness.officialSite").to_string(),
            kind.official_site_url(),
        ))
        .child(link_button(
            tokens,
            key(kind, "link-npm"),
            t(language, "harness.officialNpm").to_string(),
            kind.npm_url(),
        ))
        .child(link_button(
            tokens,
            key(kind, "link-github"),
            t(language, "harness.officialGithub").to_string(),
            kind.github_url(),
        ))
}

pub fn view(state: &AppState, tokens: AdloTokens, kind: HarnessKind) -> El {
    let language = state.language;
    let page = state.harness.page(kind);
    let busy = page.version.busy();
    let tool = kind.tool_name(language);
    let mut page_el = col()
        .key(key(kind, "").trim_end_matches('-').to_string())
        .role("region")
        .label(format_t(language, "harness.title", &[("tool", tool)]))
        .w_full()
        .gap(10.0)
        .padding(12.0);

    let reset_label = format_t(language, "harness.resetGroupToDefault", &[("tool", tool)]);
    page_el = page_el.child(
        row()
            .key(key(kind, "header"))
            .w_full()
            .gap(8.0)
            .items_center()
            .child(
                button_sm::<AppState>(
                    tokens,
                    &key(kind, "reset"),
                    reset_label,
                    false,
                    !busy,
                    move |s| dispatch(s, Action::HarnessGroupReset { kind }),
                )
                .h(24.0),
            )
            .child(
                button_sm::<AppState>(
                    tokens,
                    &key(kind, "refresh"),
                    t(language, "common.refresh"),
                    false,
                    !busy,
                    move |s| dispatch(s, Action::HarnessRefresh { kind }),
                )
                .h(24.0),
            )
            .child(
                txt(
                    format_t(language, "harness.title", &[("tool", tool)]),
                    tokens.text,
                    15.0,
                    600.0,
                )
                .key(key(kind, "title")),
            ),
    );
    page_el = page_el.child(hint(
        tokens,
        format_t(language, "harness.hint", &[("tool", tool)]),
    ));

    if page.version.loading && !page.version.loaded {
        page_el = page_el.child(
            col()
                .key(key(kind, "loading"))
                .role("status")
                .label(t(language, "harness.loading").to_string())
                .w_full()
                .child(hint(tokens, t(language, "harness.loading"))),
        );
    }
    if let Some(error) = &page.version.error {
        page_el = page_el.child(
            card(tokens, &key(kind, "error"))
                .child(txt(
                    t(language, "common.unavailable"),
                    tokens.danger,
                    12.0,
                    600.0,
                ))
                .child(hint(tokens, error.clone()))
                .child(
                    button_sm::<AppState>(
                        tokens,
                        &key(kind, "retry"),
                        t(language, "common.retry"),
                        false,
                        !page.version.loading,
                        move |s| dispatch(s, Action::HarnessRefresh { kind }),
                    )
                    .w_full(),
                ),
        );
    }
    if page.version.version_failed && page.version.version_status.is_none() {
        page_el = page_el.child(
            card(tokens, &key(kind, "version-error"))
                .child(txt(
                    t(language, "harness.loadFailed"),
                    tokens.danger,
                    12.0,
                    500.0,
                ))
                .child(hint(tokens, t(language, "harness.errorNetwork"))),
        );
    }
    if let Some(error) = page.version.row_error("group") {
        page_el = page_el.child(error_text(tokens, key(kind, "group-error"), error.clone()));
    }

    // Version management card.
    let mut version_card = card(tokens, &key(kind, "version-card"))
        .child(section_title(
            tokens,
            format_t(language, "harness.title", &[("tool", tool)]),
        ))
        .child(source_block(tokens, kind, page, language));
    if let Some(isolated) = isolated_db_block(tokens, kind, page, language) {
        version_card = version_card.child(isolated);
    }
    if let Some(current) = current_version_block(tokens, kind, page, language) {
        version_card = version_card.child(current);
    }
    if let Some(update) = update_row(tokens, kind, page, language) {
        version_card = version_card.child(update);
    }
    if let Some(stable) = channel_row(tokens, kind, HarnessChannel::Stable, page, language) {
        version_card = version_card.child(stable);
    }
    if let Some(prerelease) = channel_row(tokens, kind, HarnessChannel::Prerelease, page, language)
    {
        version_card = version_card.child(prerelease);
    }
    page_el = page_el.child(version_card);

    if let Some(task) = task_block(state, tokens, kind, page, language) {
        page_el = page_el.child(task);
    }
    if page.source_status.is_none() && !page.version.loaded && !page.version.loading {
        page_el = page_el.child(
            col()
                .key(key(kind, "unavailable"))
                .role("status")
                .label(t(language, "harness.offline").to_string())
                .w_full()
                .child(hint(tokens, t(language, "harness.offline"))),
        );
    }
    if kind == HarnessKind::Dsh {
        page_el = page_el.child(runtime_card(state, tokens, language, busy));
    }
    page_el = page_el.child(source_summary_card(tokens, kind, page, language));
    page_el = page_el.child(official_links_card(tokens, kind, language));
    page_el
}

#[allow(dead_code)]
fn _pending_marker(_: HarnessPendingAction, _: bool, _: &str) {
    let _ = is_cancelled_message("");
    let _ = describe_harness_error(Language::ZhCn, "");
}
