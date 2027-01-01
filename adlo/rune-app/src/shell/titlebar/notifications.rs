use super::*;

pub(super) fn panel_text_button(
    tokens: AdloTokens,
    key: impl Into<String>,
    label: impl Into<String>,
    handler: impl Fn(&mut AppState) + 'static,
) -> El {
    let key = key.into();
    let label = label.into();
    row()
        .key(key)
        .role("button")
        .label(label.clone())
        .help(label.clone())
        .focusable(true)
        .h(22.0)
        .px(5.0)
        .items_center()
        .justify_center()
        .radius(2.0)
        .hover_fill(tokens.hover)
        .press_fill(tokens.pressed)
        .child(txt(label, tokens.text_secondary, 10.5, 500.0))
        .on_press(handler)
}

pub(super) fn card_icon_button(
    tokens: AdloTokens,
    key: impl Into<String>,
    glyph: &'static Icon,
    label: impl Into<String>,
    handler: impl Fn(&mut AppState) + 'static,
) -> El {
    let key = key.into();
    let label = label.into();
    row()
        .key(key)
        .role("button")
        .label(label.clone())
        .help(label)
        .focusable(true)
        .size(20.0, 20.0)
        .items_center()
        .justify_center()
        .radius(2.0)
        .hover_fill(tokens.hover)
        .press_fill(tokens.pressed)
        .child(icon(glyph, 12.0).color(tokens.text_secondary))
        .on_press(handler)
}

pub(super) fn disabled_unsupported_button(tokens: AdloTokens, key: &str, label: &str) -> El {
    row()
        .key(key)
        .role("button")
        .label(label.to_string())
        .help(label.to_string())
        .disabled(true)
        .focusable(false)
        .h(24.0)
        .px(8.0)
        .items_center()
        .justify_center()
        .radius(2.0)
        .fill(tokens.hover)
        .layer_opacity(0.5)
        .child(txt(label, tokens.text_muted, 10.5, 600.0))
}

pub(super) fn notification_header(
    item: &NotificationItem,
    state: &AppState,
    tokens: AdloTokens,
    title: String,
) -> El {
    let language = state.language;
    let id = item.id.clone();
    let time = format_relative_time(item.timestamp, state.notifications.now_ms, language);
    row()
        .w_full()
        .gap(6.0)
        .items_center()
        .child(txt(title, tokens.text, 12.0, 600.0).grow(1.0).truncate())
        .child(txt(time, tokens.text_muted, 10.0, 400.0))
        .child(card_icon_button(
            tokens,
            format!("notification-close-{}", item.id),
            &icons::CLOSE,
            t(language, "notifClose"),
            move |s: &mut AppState| dispatch(s, Action::NotificationClose(id.clone())),
        ))
}

pub(super) fn notification_body(
    item: &NotificationItem,
    state: &AppState,
    tokens: AdloTokens,
    summary: &str,
    expanded_kind: &'static str,
) -> El {
    let language = state.language;
    let expand_id = item.id.clone();
    let copy_id = item.id.clone();
    let mut card = col().w_full().gap(5.0);
    card = card.child(
        txt(summary.to_string(), tokens.text_secondary, 11.0, 400.0)
            .key(format!("notification-summary-{}", item.id))
            .wrap(),
    );
    if item.expanded {
        let details = if item.full_info.trim().is_empty() {
            summary.to_string()
        } else {
            item.full_info.clone()
        };
        card = card.child(
            col()
                .w_full()
                .padding(6.0)
                .radius(2.0)
                .fill(tokens.bg)
                .border(1.0, tokens.border_subtle)
                .child(
                    txt(details, tokens.text_secondary, 10.0, 400.0)
                        .key(format!("notification-details-{}", item.id))
                        .wrap(),
                ),
        );
    }
    let expand_label = match (expanded_kind, item.expanded) {
        ("update", false) => t(language, "updateExpandNotes"),
        ("update", true) => t(language, "updateCollapseNotes"),
        (_, false) => t(language, "notifExpandDetails"),
        (_, true) => t(language, "notifCollapseDetails"),
    };
    let expand_glyph = if item.expanded {
        &icons::CHEVRON_UP
    } else {
        &icons::CHEVRON_DOWN
    };
    let footer = row()
        .key(format!("notification-footer-{}", item.id))
        .w_full()
        .gap(4.0)
        .items_center()
        .child(card_icon_button(
            tokens,
            format!("notification-copy-{}", item.id),
            &icons::CLIPBOARD,
            t(language, "notifCopyFullInfo"),
            move |s: &mut AppState| dispatch(s, Action::NotificationCopy(copy_id.clone())),
        ))
        .child(
            txt(t(language, "notifCopyHint"), tokens.text_muted, 9.5, 400.0)
                .grow(1.0)
                .truncate(),
        )
        .child(
            row()
                .key(format!("notification-expand-{}", item.id))
                .role("button")
                .label(expand_label.to_string())
                .help(expand_label.to_string())
                .focusable(true)
                .size(22.0, 22.0)
                .items_center()
                .justify_center()
                .radius(2.0)
                .hover_fill(tokens.hover)
                .press_fill(tokens.pressed)
                .child(icon(expand_glyph, 12.0).color(tokens.text_secondary))
                .on_press(move |s: &mut AppState| {
                    dispatch(s, Action::NotificationToggleExpand(expand_id.clone()));
                }),
        );
    card.child(footer)
}

pub(super) fn conflict_card(state: &AppState, tokens: AdloTokens, item: &NotificationItem) -> El {
    let language = state.language;
    let mark_id = item.id.clone();
    let header = notification_header(
        item,
        state,
        tokens,
        t(language, "notifConflictTitle").to_string(),
    );
    let mut card = col()
        .key(format!("notification-{}", item.id))
        .role("article")
        .label(t(language, "notifConflictTitle").to_string())
        .w_full()
        .gap(4.0)
        .padding(8.0)
        .radius(4.0)
        .fill(tokens.surface_raised)
        .border(
            1.0,
            if item.read {
                tokens.border
            } else {
                tokens.border_strong
            },
        )
        .hover_fill(tokens.hover)
        .on_press(move |s: &mut AppState| {
            dispatch(s, Action::NotificationMarkRead(mark_id.clone()));
        })
        .child(header);
    card = card.child(notification_body(
        item,
        state,
        tokens,
        &item.summary,
        "conflict",
    ));
    card
}

pub(super) fn update_card(state: &AppState, tokens: AdloTokens, item: &NotificationItem) -> El {
    let language = state.language;
    let mark_id = item.id.clone();
    let close_id = item.id.clone();
    let version = item.version.as_deref().unwrap_or("—").to_string();
    let time = format_relative_time(item.timestamp, state.notifications.now_ms, language);
    let header = row()
        .w_full()
        .gap(6.0)
        .items_center()
        .child(
            txt(
                t(language, "updateAvailableShort"),
                tokens.text,
                12.0,
                600.0,
            )
            .grow(1.0),
        )
        .child(
            row()
                .key(format!("notification-version-{}", item.id))
                .padding(4.0)
                .radius(3.0)
                .fill(tokens.accent_soft)
                .child(txt(format!("v{version}"), tokens.accent, 10.0, 600.0)),
        )
        .child(txt(time, tokens.text_muted, 10.0, 400.0))
        .child(card_icon_button(
            tokens,
            format!("notification-close-{}", item.id),
            &icons::CLOSE,
            t(language, "notifClose"),
            move |s: &mut AppState| dispatch(s, Action::NotificationClose(close_id.clone())),
        ));
    let summary = if item.summary.trim().is_empty() {
        t(language, "updateNoNotes").to_string()
    } else {
        item.summary.clone()
    };
    col()
        .key(format!("notification-{}", item.id))
        .role("article")
        .label(t(language, "updateAvailableShort").to_string())
        .w_full()
        .gap(5.0)
        .padding(8.0)
        .radius(4.0)
        .fill(tokens.surface_raised)
        .border(
            1.0,
            if item.read {
                tokens.border
            } else {
                tokens.border_strong
            },
        )
        .hover_fill(tokens.hover)
        .on_press(move |s: &mut AppState| {
            dispatch(s, Action::NotificationMarkRead(mark_id.clone()));
        })
        .child(header)
        .child(notification_body(item, state, tokens, &summary, "update"))
        .child(
            row()
                .w_full()
                .gap(6.0)
                .items_center()
                .justify_end()
                .child(panel_text_button(
                    tokens,
                    "notification-skip-version",
                    t(language, "updateSkipVersion"),
                    |s: &mut AppState| dispatch(s, Action::NotificationSkipVersion),
                ))
                .child(disabled_unsupported_button(
                    tokens,
                    "notification-download",
                    t(language, "updateDownload"),
                ))
                .child(disabled_unsupported_button(
                    tokens,
                    "notification-install",
                    t(language, "updateInstallNow"),
                )),
        )
        .child(
            txt(
                t(language, "updateInstallUnavailable"),
                tokens.text_muted,
                9.5,
                400.0,
            )
            .key("notification-install-note")
            .wrap(),
        )
}

pub(super) fn notification_card(
    state: &AppState,
    tokens: AdloTokens,
    item: &NotificationItem,
) -> El {
    match item.kind {
        NotificationKind::Conflict => conflict_card(state, tokens, item),
        NotificationKind::Update => update_card(state, tokens, item),
    }
}
