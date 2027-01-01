//! Network settings page: download source, proxy and connection test.

use adlo_protocol::ProxyMode;
use rune::{El, TextStyle, col, row, text_input};

use crate::app::state::AppState;
use crate::app::update::{Action, dispatch};
use crate::design::theme::AdloTokens;
use crate::i18n::t;
use crate::kit::widgets::{Tone, badge, button_sm, card, hint, section_title, txt};

use super::{NetworkResetKind, NetworkSourceChoice, describe_test_result};

fn label(tokens: AdloTokens, value: impl Into<String>) -> El {
    txt(value, tokens.text_secondary, 12.0, 500.0)
}

fn text_field(
    tokens: AdloTokens,
    input_key: &str,
    label_text: String,
    edit: &rune::TextEdit,
    placeholder: String,
    on_edit: impl Fn(&mut AppState) -> &mut rune::TextEdit + 'static,
) -> El {
    col()
        .w_full()
        .gap(2.0)
        .child(label(tokens, label_text.clone()))
        .child(
            text_input(edit, TextStyle::new(12.0, 400.0))
                .key(input_key.to_string())
                .label(label_text)
                .w_full()
                .h(28.0)
                .padding(6.0)
                .radius(4.0)
                .fill(tokens.input_bg)
                .border(1.0, tokens.border)
                .color(tokens.text)
                .placeholder(placeholder, tokens.text_muted)
                .on_edit(on_edit),
        )
}

pub fn view(state: &AppState, tokens: AdloTokens) -> El {
    let language = state.language;
    let network = &state.network;
    let mut page = col()
        .key("settings-network")
        .role("region")
        .label(t(language, "settings.group.network").to_string())
        .w_full()
        .gap(10.0)
        .padding(12.0);

    let reset_label = t(language, "network.resetAll");
    page = page.child(
        row()
            .key("settings-network-header")
            .w_full()
            .gap(8.0)
            .items_center()
            .child(
                button_sm::<AppState>(
                    tokens,
                    "settings-network-reset",
                    reset_label,
                    false,
                    !network.saving,
                    |s| dispatch(s, Action::NetworkReset(NetworkResetKind::All)),
                )
                .h(24.0),
            )
            .child(
                txt(t(language, "network.title"), tokens.text, 16.0, 600.0)
                    .key("settings-network-title"),
            ),
    );

    if network.loading && !network.loaded {
        page = page.child(
            col()
                .key("settings-network-loading")
                .role("status")
                .label(t(language, "common.loading").to_string())
                .w_full()
                .child(hint(tokens, t(language, "network.loading"))),
        );
    }
    if let Some(error) = &network.error {
        page = page.child(
            card(tokens, "settings-network-error")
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
                        "settings-network-retry",
                        t(language, "common.retry"),
                        false,
                        !network.loading,
                        |s| dispatch(s, Action::NetworkRefresh),
                    )
                    .w_full(),
                ),
        );
    }

    // --- Download source block -------------------------------------------
    let mut source_card = card(tokens, "settings-network-source-card")
        .child(section_title(tokens, t(language, "network.source.title")))
        .child(hint(tokens, t(language, "network.source.desc")));
    for choice in NetworkSourceChoice::ALL {
        let selected = network.source_choice == choice;
        source_card = source_card.child(
            button_sm::<AppState>(
                tokens,
                &format!("settings-network-source-{}", choice.key()),
                t(language, choice.label_key()),
                selected,
                !network.saving,
                move |s| dispatch(s, Action::NetworkSelectSource(choice)),
            )
            .w_full(),
        );
    }
    if network.source_choice == NetworkSourceChoice::Custom {
        source_card = source_card.child(text_field(
            tokens,
            "settings-network-custom-url",
            t(language, "network.source.customUrl").to_string(),
            &network.custom_url,
            t(language, "network.source.customPlaceholder").to_string(),
            |s| &mut s.network.custom_url,
        ));
    }
    if let Some(note) = network.source_note(language) {
        source_card = source_card.child(
            txt(note, tokens.accent, 12.0, 400.0)
                .key("settings-network-source-note")
                .wrap(),
        );
    }
    source_card = source_card.child(
        button_sm::<AppState>(
            tokens,
            "settings-network-source-reset",
            t(language, "network.resetSource"),
            false,
            !network.saving && network.source_choice != NetworkSourceChoice::Auto,
            |s| dispatch(s, Action::NetworkReset(NetworkResetKind::Source)),
        )
        .w_full(),
    );
    page = page.child(source_card);

    // --- Proxy block ------------------------------------------------------
    let mut proxy_card = card(tokens, "settings-network-proxy-card")
        .child(section_title(tokens, t(language, "network.proxy.title")))
        .child(hint(tokens, t(language, "network.proxy.desc")));
    for mode in [ProxyMode::Auto, ProxyMode::Manual, ProxyMode::None] {
        let selected = network.proxy_mode == mode;
        let key = match mode {
            ProxyMode::Auto => "auto",
            ProxyMode::Manual => "manual",
            ProxyMode::None => "none",
        };
        let label_key = match mode {
            ProxyMode::Auto => "network.proxy.modeAuto",
            ProxyMode::Manual => "network.proxy.modeManual",
            ProxyMode::None => "network.proxy.modeNone",
        };
        proxy_card = proxy_card.child(
            button_sm::<AppState>(
                tokens,
                &format!("settings-network-proxy-{key}"),
                t(language, label_key),
                selected,
                !network.saving,
                move |s| dispatch(s, Action::NetworkSelectProxyMode(mode)),
            )
            .w_full(),
        );
    }
    if network.proxy_mode == ProxyMode::Manual {
        proxy_card = proxy_card
            .child(text_field(
                tokens,
                "settings-network-http-proxy",
                t(language, "network.proxy.http").to_string(),
                &network.http_proxy,
                t(language, "network.proxy.placeholder").to_string(),
                |s| &mut s.network.http_proxy,
            ))
            .child(text_field(
                tokens,
                "settings-network-https-proxy",
                t(language, "network.proxy.https").to_string(),
                &network.https_proxy,
                t(language, "network.proxy.placeholder").to_string(),
                |s| &mut s.network.https_proxy,
            ))
            .child(text_field(
                tokens,
                "settings-network-no-proxy",
                t(language, "network.proxy.noProxy").to_string(),
                &network.no_proxy,
                t(language, "network.proxy.noProxyPlaceholder").to_string(),
                |s| &mut s.network.no_proxy,
            ));
    }
    if let Some(note) = network.proxy_note(language) {
        proxy_card = proxy_card.child(
            txt(note, tokens.accent, 12.0, 400.0)
                .key("settings-network-proxy-note")
                .wrap(),
        );
    }
    proxy_card = proxy_card.child(
        button_sm::<AppState>(
            tokens,
            "settings-network-proxy-reset",
            t(language, "network.resetProxy"),
            false,
            !network.saving && network.proxy_mode != ProxyMode::Auto,
            |s| dispatch(s, Action::NetworkReset(NetworkResetKind::Proxy)),
        )
        .w_full(),
    );
    page = page.child(proxy_card);

    // --- Connection test block -------------------------------------------
    let mut test_card = card(tokens, "settings-network-test-card")
        .child(section_title(tokens, t(language, "network.test.title")))
        .child(hint(tokens, t(language, "network.test.desc")));
    let test_label = if network.testing {
        t(language, "network.test.testing")
    } else {
        t(language, "network.test.button")
    };
    test_card = test_card.child(
        button_sm::<AppState>(
            tokens,
            "settings-network-test",
            test_label,
            false,
            !network.testing && !network.saving,
            |s| dispatch(s, Action::NetworkTestConnection),
        )
        .w_full(),
    );
    if let Some(result) = &network.test_result {
        let message = describe_test_result(language, result);
        let tone = if result.reachable {
            tokens.success
        } else {
            tokens.danger
        };
        test_card = test_card.child(
            txt(message, tone, 12.0, 500.0)
                .key("settings-network-test-result")
                .wrap(),
        );
    }
    if let Some(error) = &network.test_error {
        test_card = test_card.child(
            txt(error.clone(), tokens.danger, 12.0, 500.0)
                .key("settings-network-test-error")
                .wrap(),
        );
    }
    page = page.child(test_card);

    // --- Save row ---------------------------------------------------------
    let dirty = network.is_dirty();
    let mut save_row = col().key("settings-network-save-row").w_full().gap(4.0);
    if let Some(error) = &network.save_error {
        save_row = save_row.child(
            txt(error.clone(), tokens.danger, 12.0, 500.0)
                .key("settings-network-save-error")
                .wrap(),
        );
    }
    if dirty {
        save_row = save_row.child(badge(
            tokens,
            "settings-network-dirty",
            t(language, "network.unsaved"),
            Tone::Warning,
        ));
    }
    let save_label = if network.saving {
        t(language, "network.saving")
    } else {
        t(language, "network.save")
    };
    save_row = save_row.child(
        button_sm::<AppState>(
            tokens,
            "settings-network-save",
            save_label,
            true,
            dirty && !network.saving && !network.loading && network.status.is_some(),
            |s| dispatch(s, Action::NetworkSave),
        )
        .w_full(),
    );
    page = page.child(save_row);

    page
}
