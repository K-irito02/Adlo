use super::*;

pub(super) fn about_page(state: &AppState, tokens: AdloTokens) -> El {
    let language = state.language;
    let mut page = col()
        .key("settings-about")
        .role("region")
        .label(t(language, "settings.group.about").to_string())
        .w_full()
        .gap(10.0)
        .padding(12.0)
        .items_center()
        .child(txt("Adlo · 阿洛", tokens.text, 20.0, 700.0).key("settings-about-title"));
    if let Some(error) = &state.app_info_error {
        page = page.child(
            card(tokens, "settings-about-info-error")
                .child(hint(tokens, error.clone()))
                .child(button_sm::<AppState>(
                    tokens,
                    "settings-about-info-retry",
                    t(language, "common.retry"),
                    false,
                    true,
                    |s| dispatch(s, Action::FetchAppInfoRequested),
                )),
        );
    } else if let Some(info) = &state.app_info {
        let version_text = format_t(language, "aboutVersion", &[("version", &info.version)]);
        page = page.child(
            col()
                .key("settings-anchor-about-version")
                .items_center()
                .child(
                    txt(version_text, tokens.text_secondary, 12.0, 400.0)
                        .key("settings-about-version"),
                )
                .child(txt(
                    t(language, "aboutTagline"),
                    tokens.text_secondary,
                    12.0,
                    400.0,
                ))
                .child(txt(
                    t(language, "aboutLicenseLine"),
                    tokens.text_muted,
                    11.0,
                    400.0,
                )),
        );
        let system_line = format!("{} {}", info.runtime.os, info.runtime.arch);
        let runtime_line = format!(
            "{} · {} {} · {} {}",
            t(language, "aboutRuntimeNative"),
            t(language, "aboutSystem"),
            system_line,
            t(language, "aboutEngine"),
            info.runtime.shell
        );
        page = page.child(
            txt(runtime_line, tokens.text_secondary, 11.0, 400.0).key("settings-about-runtime"),
        );
        if let Some(workspace) = &info.current_workspace {
            page = page.child(
                txt(
                    format!(
                        "{}: {}",
                        t(language, "aboutCurrentWorkspace"),
                        workspace.name
                    ),
                    tokens.text_secondary,
                    11.0,
                    400.0,
                )
                .key("settings-about-workspace"),
            );
        } else {
            page = page.child(
                txt(
                    format!(
                        "{}: {}",
                        t(language, "aboutCurrentWorkspace"),
                        t(language, "aboutNoWorkspace")
                    ),
                    tokens.text_muted,
                    11.0,
                    400.0,
                )
                .key("settings-about-workspace"),
            );
        }
        page = page.child(
            col()
                .w_full()
                .gap(2.0)
                .child(
                    row()
                        .key("settings-about-log-dir")
                        .w_full()
                        .gap(4.0)
                        .items_center()
                        .child(txt(
                            t(language, "aboutLogDir"),
                            tokens.text_secondary,
                            11.0,
                            500.0,
                        ))
                        .child(
                            txt(info.runtime.log_dir.clone(), tokens.text, 10.0, 400.0).truncate(),
                        ),
                )
                .child(
                    row()
                        .key("settings-about-data-dir")
                        .w_full()
                        .gap(4.0)
                        .items_center()
                        .child(txt(
                            t(language, "aboutDataDir"),
                            tokens.text_secondary,
                            11.0,
                            500.0,
                        ))
                        .child(txt(info.data_dir.clone(), tokens.text, 10.0, 400.0).truncate()),
                ),
        );
    } else if state.app_info_loading {
        page =
            page.child(hint(tokens, t(language, "common.loading")).key("settings-about-loading"));
    } else {
        page = page.child(
            card(tokens, "settings-about-info-empty")
                .child(hint(tokens, t(language, "aboutUnknown")))
                .child(button_sm::<AppState>(
                    tokens,
                    "settings-about-info-fetch",
                    t(language, "common.retry"),
                    false,
                    true,
                    |s| dispatch(s, Action::FetchAppInfoRequested),
                )),
        );
    }

    // Links
    page = page.child(
        col().key("settings-anchor-about-links").w_full().child(
            row()
                .key("settings-about-links")
                .w_full()
                .gap(6.0)
                .items_center()
                .flex_wrap()
                .child(link_button(
                    tokens,
                    "settings-about-link-github",
                    t(language, "aboutRepository"),
                    about::ABOUT_REPOSITORY_URL,
                ))
                .child(link_button(
                    tokens,
                    "settings-about-link-gitee",
                    t(language, "aboutGiteeRepository"),
                    about::ABOUT_GITEE_URL,
                ))
                .child(link_button(
                    tokens,
                    "settings-about-link-issues",
                    t(language, "aboutIssues"),
                    about::ABOUT_ISSUES_URL,
                )),
        ),
    );
    // Dialog triggers.
    page = page.child(
        row()
            .key("settings-about-actions")
            .w_full()
            .gap(6.0)
            .items_center()
            .flex_wrap()
            .child(
                col()
                    .key("settings-anchor-about-license")
                    .child(button_sm::<AppState>(
                        tokens,
                        "settings-about-license",
                        t(language, "aboutLicense"),
                        false,
                        true,
                        |s| dispatch(s, Action::SettingsAboutDialogOpen(AboutDialogKind::License)),
                    )),
            )
            .child(
                col()
                    .key("settings-anchor-about-credits")
                    .child(button_sm::<AppState>(
                        tokens,
                        "settings-about-credits",
                        t(language, "aboutCredits"),
                        false,
                        true,
                        |s| dispatch(s, Action::SettingsAboutDialogOpen(AboutDialogKind::Credits)),
                    )),
            )
            .child(
                col()
                    .key("settings-anchor-about-notices")
                    .child(button_sm::<AppState>(
                        tokens,
                        "settings-about-notices",
                        t(language, "aboutThirdPartyNotices"),
                        false,
                        true,
                        |s| dispatch(s, Action::SettingsAboutDialogOpen(AboutDialogKind::Notices)),
                    )),
            ),
    );
    // Logs folder: copy path is real; opening a folder has no platform effect
    // in this slice and is exposed as disabled with a truthful note.
    let log_dir = state
        .app_info
        .as_ref()
        .map(|info| info.runtime.log_dir.clone())
        .unwrap_or_default();
    page = page.child(
        col()
            .key("settings-anchor-about-logs")
            .w_full()
            .gap(3.0)
            .child(
                row()
                    .w_full()
                    .gap(6.0)
                    .items_center()
                    .child(
                        row()
                            .key("settings-about-copy-logs")
                            .role("button")
                            .label(t(language, "aboutCopyLogs").to_string())
                            .focusable(!log_dir.is_empty())
                            .disabled(log_dir.is_empty())
                            .h(24.0)
                            .px(8.0)
                            .items_center()
                            .radius(2.0)
                            .hover_fill(tokens.hover)
                            .layer_opacity(if log_dir.is_empty() { 0.5 } else { 1.0 })
                            .child(txt(
                                t(language, "aboutCopyLogs"),
                                tokens.text_secondary,
                                11.0,
                                500.0,
                            ))
                            .on_press(move |s: &mut AppState, tx: &mut rune::Tx| {
                                let path = s
                                    .app_info
                                    .as_ref()
                                    .map(|info| info.runtime.log_dir.clone())
                                    .unwrap_or_default();
                                if !path.is_empty() {
                                    tx.copy(path);
                                    s.push_toast(
                                        crate::app::state::ToastKind::Info,
                                        t(s.language, "aboutLogsCopied").to_string(),
                                    );
                                }
                            }),
                    )
                    .child(
                        row()
                            .key("settings-about-open-logs")
                            .role("button")
                            .label(t(language, "aboutOpenLogsDir").to_string())
                            .focusable(false)
                            .disabled(true)
                            .h(24.0)
                            .px(8.0)
                            .items_center()
                            .radius(2.0)
                            .layer_opacity(0.5)
                            .child(txt(
                                t(language, "aboutOpenLogsDir"),
                                tokens.text_muted,
                                11.0,
                                500.0,
                            )),
                    ),
            )
            .child(
                hint(tokens, t(language, "aboutOpenLogsUnavailable"))
                    .key("settings-about-open-logs-note"),
            ),
    );
    page = page.child(about_update_section(state, tokens));
    page = page.child(txt(
        t(language, "aboutCopyright"),
        tokens.text_muted,
        11.0,
        400.0,
    ));

    page
}

pub(super) fn about_update_section(state: &AppState, tokens: AdloTokens) -> El {
    let language = state.language;
    let update = &state.update_check;
    let phase = update.phase();
    let now_ms = state.notifications.now_ms;
    let last_checked = state
        .preferences
        .update_last_checked_at
        .or_else(|| update.result.as_ref().map(|result| result.checked_at));
    let last_checked_text = last_checked
        .map(|timestamp| {
            format_t(
                language,
                "aboutUpdateLastChecked",
                &[("time", &format_relative_time(timestamp, now_ms, language))],
            )
        })
        .unwrap_or_else(|| t(language, "aboutUpdateNeverChecked").to_string());
    let status = match phase {
        UpdatePhase::Checking => t(language, "aboutUpdateChecking").to_string(),
        UpdatePhase::Error => match &update.error {
            Some(_) => t(language, "aboutUpdateError").to_string(),
            None => t(language, "updateCheckFailed").to_string(),
        },
        UpdatePhase::Available => match update.available_version() {
            Some(version) => format_t(language, "aboutUpdateAvailable", &[("version", version)]),
            None => t(language, "aboutUpdateUpToDate").to_string(),
        },
        UpdatePhase::UpToDate => {
            if last_checked.is_some() {
                format!(
                    "{} · {}",
                    t(language, "aboutUpdateUpToDate"),
                    last_checked_text
                )
            } else {
                t(language, "aboutUpdateUpToDate").to_string()
            }
        }
        UpdatePhase::Unavailable => t(language, "aboutUpdateUnavailable").to_string(),
        UpdatePhase::Idle => last_checked_text,
    };
    let check_label = if phase == UpdatePhase::Error {
        t(language, "aboutUpdateRetry")
    } else if phase == UpdatePhase::Checking {
        t(language, "aboutUpdateChecking")
    } else {
        t(language, "aboutUpdateCheck")
    };
    let mut row_view = row()
        .key("settings-about-update")
        .w_full()
        .gap(6.0)
        .items_center()
        .flex_wrap()
        .padding(6.0)
        .radius(3.0)
        .fill(tokens.surface)
        .child(
            hint(tokens, status.clone())
                .key("settings-about-update-note")
                .role("status")
                .label(status),
        )
        .child(button_sm::<AppState>(
            tokens,
            "settings-about-update-check",
            check_label,
            false,
            phase != UpdatePhase::Checking,
            |s| {
                dispatch(s, Action::UpdateCheckRequested { manual: true });
            },
        ))
        .child(button_sm::<AppState>(
            tokens,
            "settings-about-update-download",
            t(language, "updateDownload"),
            false,
            false,
            |_| {},
        ))
        .child(button_sm::<AppState>(
            tokens,
            "settings-about-update-install",
            t(language, "updateInstallNow"),
            false,
            false,
            |_| {},
        ));
    if let Some(error) = &update.error {
        row_view = row_view.child(
            hint(tokens, error.clone())
                .key("settings-about-update-error")
                .role("alert")
                .label(error.clone()),
        );
    }
    if phase == UpdatePhase::Unavailable
        && let Some(error) = update
            .result
            .as_ref()
            .and_then(|result| result.error.as_ref())
    {
        row_view = row_view.child(
            hint(tokens, error.clone())
                .key("settings-about-update-error")
                .role("alert")
                .label(error.clone()),
        );
    }
    let mut section = col()
        .key("settings-anchor-about-update")
        .w_full()
        .gap(4.0)
        .child(row_view);
    if phase == UpdatePhase::Available
        && let Some(version) = update.available_version().map(str::to_string)
    {
        let notes = update
            .available_notes()
            .filter(|notes| !notes.trim().is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| t(language, "updateNoNotes").to_string());
        let skipped = state.preferences.skipped_update_version.as_deref() == Some(version.as_str());
        let mut actions = row()
            .key("settings-about-update-actions")
            .w_full()
            .gap(6.0)
            .items_center()
            .flex_wrap();
        if skipped {
            actions = actions.child(
                hint(tokens, t(language, "aboutUpdateSkipped"))
                    .key("settings-about-update-skipped"),
            );
        } else {
            actions = actions.child(button_sm::<AppState>(
                tokens,
                "settings-about-update-skip",
                t(language, "updateSkipVersion"),
                false,
                true,
                |s| dispatch(s, Action::NotificationSkipVersion),
            ));
        }
        section = section.child(actions).child(
            col()
                .key("settings-about-update-release-notes")
                .w_full()
                .gap(2.0)
                .padding(6.0)
                .radius(2.0)
                .fill(tokens.bg)
                .child(txt(
                    t(language, "aboutUpdateReleaseNotes"),
                    tokens.text_secondary,
                    11.0,
                    600.0,
                ))
                .child(
                    txt(notes.clone(), tokens.text_secondary, 11.0, 400.0)
                        .key("settings-about-update-notes")
                        .role("note")
                        .label(notes)
                        .wrap(),
                ),
        );
    }
    section = section.child(
        hint(tokens, t(language, "updateInstallUnavailable"))
            .key("settings-about-update-install-note"),
    );
    section
}

pub(super) fn about_dialog(state: &AppState, tokens: AdloTokens, dialog: AboutDialogKind) -> El {
    let language = state.language;
    let (key, title_key) = match dialog {
        AboutDialogKind::License => ("settings-about-dialog-license", "aboutLicenseTitle"),
        AboutDialogKind::Credits => ("settings-about-dialog-credits", "aboutCreditsTitle"),
        AboutDialogKind::Notices => (
            "settings-about-dialog-notices",
            "aboutThirdPartyNoticesTitle",
        ),
    };
    let mut panel = col()
        .key(key)
        .role("dialog")
        .label(t(language, title_key).to_string())
        .w(210.0)
        .gap(6.0)
        .padding(8.0)
        .radius(4.0)
        .fill(tokens.surface_raised)
        .border(1.0, tokens.border_strong)
        .child(
            row()
                .w_full()
                .items_center()
                .justify_between()
                .child(txt(t(language, title_key), tokens.text, 12.0, 600.0))
                .child(
                    row()
                        .key("settings-about-dialog-close")
                        .role("button")
                        .label(t(language, "aboutClose").to_string())
                        .focusable(true)
                        .h(20.0)
                        .px(6.0)
                        .items_center()
                        .radius(2.0)
                        .hover_fill(tokens.hover)
                        .child(icon(&icons::CLOSE, 11.0).color(tokens.text_secondary))
                        .on_press(|s: &mut AppState| dispatch(s, Action::SettingsAboutDialogClose)),
                ),
        );
    match dialog {
        AboutDialogKind::License => {
            panel = panel
                .child(hint(tokens, t(language, "aboutLicenseSubtitle")))
                .child(
                    text(about::MIT_LICENSE_TEXT.to_string())
                        .key("settings-about-license-text")
                        .font(TextStyle::new(10.0, 400.0).lh(14.0))
                        .color(tokens.text_secondary)
                        .max_w(188.0)
                        .wrap(),
                );
        }
        AboutDialogKind::Credits => {
            panel = panel.child(
                col()
                    .w_full()
                    .gap(4.0)
                    .child(txt(
                        t(language, "aboutCreditsEyebrow"),
                        tokens.text_muted,
                        10.0,
                        500.0,
                    ))
                    .child(txt(
                        t(language, "aboutCreditsSalutation"),
                        tokens.text,
                        12.0,
                        600.0,
                    ))
                    .child(hint(tokens, t(language, "aboutCreditsLetterBody")))
                    .child(hint(tokens, t(language, "aboutCreditsLetterThanks")))
                    .child(txt(
                        t(language, "aboutCreditsSignature"),
                        tokens.text_secondary,
                        11.0,
                        500.0,
                    ))
                    .child(txt(
                        t(language, "aboutCreditsThirdPartyNames"),
                        tokens.text_secondary,
                        11.0,
                        600.0,
                    ))
                    .child(hint(tokens, t(language, "aboutCreditsTrademarkNote"))),
            );
        }
        AboutDialogKind::Notices => {
            let count = about::THIRD_PARTY_NOTICES.len();
            panel = panel
                .child(hint(tokens, t(language, "aboutThirdPartyNoticesSubtitle")))
                .child(
                    txt(
                        format_t(
                            language,
                            "aboutNoticesTotals",
                            &[("total", &count.to_string())],
                        ),
                        tokens.text_secondary,
                        11.0,
                        500.0,
                    )
                    .key("settings-about-notices-total"),
                );
            for (
                index,
                NoticeEntry {
                    name,
                    version,
                    license,
                    note,
                },
            ) in about::THIRD_PARTY_NOTICES.iter().enumerate()
            {
                panel = panel.child(
                    col()
                        .key(format!("settings-about-notice-{index}"))
                        .w_full()
                        .gap(1.0)
                        .child(txt(
                            format!("{name} {version} · {license}"),
                            tokens.text,
                            11.0,
                            500.0,
                        ))
                        .child(txt(*note, tokens.text_secondary, 10.0, 400.0).wrap()),
                );
            }
            panel = panel.child(
                hint(tokens, t(language, "aboutThirdPartyNoticesScope"))
                    .key("settings-about-notices-scope"),
            );
        }
    }
    panel
}
