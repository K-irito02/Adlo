use super::*;

pub(super) fn port_details_overlay(
    state: &AppState,
    tokens: AdloTokens,
    width: f32,
    height: f32,
) -> Option<El> {
    let port = state.browser.port_details_open?;
    let language = state.language;
    let title = format!("{} · {port}", t(language, "browser.portDetailsTitle"));
    let mut panel = col()
        .key("browser-port-details-dialog")
        .role("dialog")
        .label(title.clone())
        .padding(16.0)
        .gap(8.0)
        .radius(8.0)
        .fill(tokens.surface)
        .border(1.0, tokens.border)
        .shadow(10.0, 24.0, rune::Color::BLACK.alpha(0.35))
        .child(modal_header(
            title,
            tokens,
            "browser-port-details-close",
            Action::BrowserPortDetailsClose,
        ));
    let details = state.browser.port_details.get(&port);
    let error = state.browser.port_details_errors.get(&port);
    if let Some(details) = details {
        let status_label = t(
            language,
            if details.is_open {
                "browser.portDetailsStatusOpen"
            } else {
                "browser.portDetailsStatusClosed"
            },
        );
        panel = panel
            .child(
                row()
                    .w_full()
                    .gap(8.0)
                    .child(txt(
                        t(language, "browser.portDetailsPort"),
                        tokens.text_secondary,
                        11.0,
                        400.0,
                    ))
                    .child(
                        txt(details.port.to_string(), tokens.text, 11.0, 500.0)
                            .key("browser-port-details-port"),
                    ),
            )
            .child(
                row()
                    .w_full()
                    .gap(8.0)
                    .child(txt(
                        t(language, "browser.portDetailsStatus"),
                        tokens.text_secondary,
                        11.0,
                        400.0,
                    ))
                    .child(
                        txt(
                            status_label,
                            if details.is_open {
                                tokens.success
                            } else {
                                tokens.danger
                            },
                            11.0,
                            500.0,
                        )
                        .key("browser-port-details-status"),
                    ),
            )
            .child(
                row()
                    .w_full()
                    .gap(8.0)
                    .child(txt(
                        t(language, "browser.portDetailsProtocol"),
                        tokens.text_secondary,
                        11.0,
                        400.0,
                    ))
                    .child(
                        txt(details.protocol.clone(), tokens.text, 11.0, 500.0)
                            .key("browser-port-details-protocol"),
                    ),
            )
            .child(
                row()
                    .w_full()
                    .gap(8.0)
                    .child(txt(
                        t(language, "browser.portDetailsLocalAddress"),
                        tokens.text_secondary,
                        11.0,
                        400.0,
                    ))
                    .child(
                        txt(details.local_address.clone(), tokens.text, 11.0, 500.0)
                            .key("browser-port-details-local-address"),
                    ),
            )
            .child(
                col()
                    .w_full()
                    .gap(4.0)
                    .child(txt(
                        t(language, "browser.portDetailsProcesses"),
                        tokens.text_secondary,
                        11.0,
                        400.0,
                    ))
                    .child(if details.processes.is_empty() {
                        txt(
                            t(
                                language,
                                if details.process_error.is_some() {
                                    "browser.portDetailsPermissionError"
                                } else {
                                    "browser.portDetailsNoProcess"
                                },
                            ),
                            tokens.text_muted,
                            11.0,
                            400.0,
                        )
                        .key("browser-port-details-processes")
                        .wrap()
                    } else {
                        let mut processes = col().key("browser-port-details-processes").gap(3.0);
                        for process in &details.processes {
                            processes = processes.child(
                                txt(
                                    format!("{}  PID: {}", process.name, process.pid),
                                    tokens.text,
                                    11.0,
                                    400.0,
                                )
                                .key(format!("browser-port-details-process-{}", process.pid)),
                            );
                        }
                        processes
                    }),
            );
    } else if let Some(error) = error {
        panel = panel.child(
            txt(error.clone(), tokens.danger, 11.0, 400.0)
                .key("browser-port-details-error")
                .wrap(),
        );
    } else {
        panel = panel.child(
            txt(
                t(language, "browser.portDetailsLoading"),
                tokens.text_secondary,
                11.0,
                400.0,
            )
            .key("browser-port-details-loading"),
        );
    }
    panel = panel.child(row().w_full().justify_end().child(button_sm::<AppState>(
        tokens,
        "browser-port-details-done",
        t(language, "browser.closeTab"),
        false,
        true,
        |s: &mut AppState| dispatch(s, Action::BrowserPortDetailsClose),
    )));
    Some(modal_layer(
        width,
        height,
        "browser-port-details-overlay",
        modal_scrim(
            tokens,
            width,
            height,
            "browser-port-details-scrim",
            Action::BrowserPortDetailsClose,
        ),
        panel,
        400.0,
    ))
}
