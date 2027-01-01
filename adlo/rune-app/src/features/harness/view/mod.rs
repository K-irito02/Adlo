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

mod blocks;
use blocks::*;
mod cards;
use cards::*;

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
