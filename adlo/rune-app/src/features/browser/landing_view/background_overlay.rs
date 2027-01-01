use super::*;

pub(super) fn background_overlay(
    state: &AppState,
    tokens: AdloTokens,
    width: f32,
    height: f32,
) -> El {
    let language = state.language;
    let config = &state.browser.landing.background;
    let adjust = background_adjust(config);
    let file_name = config
        .file_name
        .clone()
        .or_else(|| config.asset_path.clone())
        .unwrap_or_else(|| "—".to_string());
    let mut panel = col()
        .key("browser-bg-dialog")
        .role("dialog")
        .label(t(language, "browser.bgSettings").to_string())
        .padding(16.0)
        .gap(10.0)
        .radius(8.0)
        .fill(tokens.surface)
        .border(1.0, tokens.border)
        .shadow(10.0, 24.0, rune::Color::BLACK.alpha(0.35))
        .child(modal_header(
            t(language, "browser.bgSettings").to_string(),
            tokens,
            "browser-bg-close",
            Action::BrowserBackgroundDialogClose,
        ))
        .child(
            row()
                .w_full()
                .gap(8.0)
                .items_center()
                .flex_wrap()
                .child(
                    row()
                        .key("browser-bg-pick")
                        .role("button")
                        .label(t(language, "browser.bgPick").to_string())
                        .focusable(true)
                        .h(30.0)
                        .px(8.0)
                        .gap(4.0)
                        .items_center()
                        .justify_center()
                        .radius(4.0)
                        .fill(tokens.accent)
                        .hover_fill(tokens.accent_hover)
                        .press_fill(tokens.accent_hover)
                        .child(icon(&icons::FOLDER, 13.0).color(tokens.on_accent))
                        .child(txt(
                            t(language, "browser.bgPick"),
                            tokens.on_accent,
                            12.0,
                            500.0,
                        ))
                        .on_press(open_background_picker),
                )
                .child(button_sm::<AppState>(
                    tokens,
                    "browser-bg-clear",
                    t(language, "browser.bgClear"),
                    false,
                    true,
                    |s: &mut AppState| dispatch(s, Action::BrowserBackgroundClear),
                )),
        )
        .child(
            txt(
                format!("{}: {file_name}", t(language, "browser.bgFile")),
                tokens.text_secondary,
                11.0,
                400.0,
            )
            .key("browser-bg-file")
            .truncate(),
        );
    if config.mode == BrowserBackgroundMode::Video {
        panel = panel.child(
            txt(
                t(language, "browser.bgVideoUnsupported"),
                tokens.warning,
                11.0,
                400.0,
            )
            .key("browser-bg-video-unsupported")
            .wrap(),
        );
    }
    if state.browser.background_loading {
        panel = panel.child(
            txt(
                t(language, "browser.bgLoading"),
                tokens.text_secondary,
                11.0,
                400.0,
            )
            .key("browser-bg-loading"),
        );
    }
    if let Some(error) = &state.browser.background_error {
        panel = panel.child(
            txt(error.clone(), tokens.danger, 11.0, 400.0)
                .key("browser-bg-error")
                .wrap(),
        );
    }
    panel = panel
        .child(
            col()
                .w_full()
                .gap(4.0)
                .child(txt(
                    t(language, "browser.bgFit"),
                    tokens.text_secondary,
                    11.0,
                    500.0,
                ))
                .child(row().key("browser-bg-fit").w_full().gap(4.0).children([
                    fit_button(
                        state,
                        tokens,
                        "browser-bg-fit-cover",
                        BrowserBackgroundFit::Cover,
                        t(language, "browser.bgFitCover"),
                    ),
                    fit_button(
                        state,
                        tokens,
                        "browser-bg-fit-contain",
                        BrowserBackgroundFit::Contain,
                        t(language, "browser.bgFitContain"),
                    ),
                    fit_button(
                        state,
                        tokens,
                        "browser-bg-fit-repeat",
                        BrowserBackgroundFit::Repeat,
                        t(language, "browser.bgFitRepeat"),
                    ),
                ])),
        )
        .child(
            row()
                .w_full()
                .gap(6.0)
                .items_center()
                .flex_wrap()
                .child(
                    txt(
                        format!(
                            "{}: {:.0}%",
                            t(language, "browser.bgFit"),
                            adjust.scale * 100.0
                        ),
                        tokens.text_secondary,
                        11.0,
                        500.0,
                    )
                    .key("browser-bg-scale-value"),
                )
                .child(button_sm::<AppState>(
                    tokens,
                    "browser-bg-scale-down",
                    t(language, "browser.bgScaleDown"),
                    false,
                    true,
                    |s: &mut AppState| {
                        dispatch(s, Action::BrowserBackgroundScale { delta: -SCALE_STEP })
                    },
                ))
                .child(button_sm::<AppState>(
                    tokens,
                    "browser-bg-scale-up",
                    t(language, "browser.bgScaleUp"),
                    false,
                    true,
                    |s: &mut AppState| {
                        dispatch(s, Action::BrowserBackgroundScale { delta: SCALE_STEP })
                    },
                ))
                .child(button_sm::<AppState>(
                    tokens,
                    "browser-bg-adjust-reset",
                    t(language, "browser.bgAdjustReset"),
                    false,
                    true,
                    |s: &mut AppState| dispatch(s, Action::BrowserBackgroundResetAdjust),
                )),
        )
        .child(
            row()
                .w_full()
                .gap(6.0)
                .items_center()
                .flex_wrap()
                .child(button_sm::<AppState>(
                    tokens,
                    "browser-bg-offset-left",
                    t(language, "browser.bgOffsetLeft"),
                    false,
                    true,
                    |s: &mut AppState| {
                        dispatch(
                            s,
                            Action::BrowserBackgroundOffset {
                                dx: -OFFSET_STEP,
                                dy: 0.0,
                            },
                        )
                    },
                ))
                .child(button_sm::<AppState>(
                    tokens,
                    "browser-bg-offset-right",
                    t(language, "browser.bgOffsetRight"),
                    false,
                    true,
                    |s: &mut AppState| {
                        dispatch(
                            s,
                            Action::BrowserBackgroundOffset {
                                dx: OFFSET_STEP,
                                dy: 0.0,
                            },
                        )
                    },
                ))
                .child(button_sm::<AppState>(
                    tokens,
                    "browser-bg-offset-up",
                    t(language, "browser.bgOffsetUp"),
                    false,
                    true,
                    |s: &mut AppState| {
                        dispatch(
                            s,
                            Action::BrowserBackgroundOffset {
                                dx: 0.0,
                                dy: -OFFSET_STEP,
                            },
                        )
                    },
                ))
                .child(button_sm::<AppState>(
                    tokens,
                    "browser-bg-offset-down",
                    t(language, "browser.bgOffsetDown"),
                    false,
                    true,
                    |s: &mut AppState| {
                        dispatch(
                            s,
                            Action::BrowserBackgroundOffset {
                                dx: 0.0,
                                dy: OFFSET_STEP,
                            },
                        )
                    },
                )),
        );
    modal_layer(
        width,
        height,
        "browser-bg-overlay",
        modal_scrim(
            tokens,
            width,
            height,
            "browser-bg-scrim",
            Action::BrowserBackgroundDialogClose,
        ),
        panel,
        440.0,
    )
}
