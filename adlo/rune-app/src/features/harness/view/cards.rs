use super::*;

pub(super) fn runtime_card(
    state: &AppState,
    tokens: AdloTokens,
    language: Language,
    page_busy: bool,
) -> El {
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

pub(super) fn source_summary_card(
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

pub(super) fn official_links_card(tokens: AdloTokens, kind: HarnessKind, language: Language) -> El {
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

#[allow(dead_code)]
pub(super) fn _pending_marker(_: HarnessPendingAction, _: bool, _: &str) {
    let _ = is_cancelled_message("");
    let _ = describe_harness_error(Language::ZhCn, "");
}
