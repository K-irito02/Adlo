//! Left sidebar skeleton: clipboard header/body plus system monitor header.

use rune::{El, col, el, row};

use crate::app::state::AppState;
use crate::design::theme::{AdloTokens, LEFT_WIDTH};
use crate::i18n::t;
use crate::kit::widgets::{Tone, badge, divider, hint, txt};

pub fn view(state: &AppState, tokens: AdloTokens) -> El {
    let language = state.language;
    col()
        .key("leftbar")
        .role("region")
        .label(t(language, "shell.left.clipboard").to_string())
        .w(LEFT_WIDTH)
        .min_w(crate::design::theme::LEFT_MIN)
        .max_w(crate::design::theme::LEFT_MAX)
        .h_full()
        .fill(tokens.bg)
        .border(1.0, tokens.border)
        // Upper: clipboard history header and toolbar placeholder.
        .child(
            row()
                .key("leftbar-clipboard-header")
                .role("group")
                .label(t(language, "shell.left.clipboard").to_string())
                .w_full()
                .h(32.0)
                .padding(8.0)
                .gap(4.0)
                .items_center()
                .justify_between()
                .child(txt(
                    t(language, "shell.left.clipboard"),
                    tokens.text,
                    12.0,
                    600.0,
                ))
                .child(badge(
                    tokens,
                    "leftbar-clipboard-placeholder",
                    t(language, "shell.placeholder"),
                    Tone::Neutral,
                )),
        )
        // Middle: search/list/empty-state placeholder grows with the window.
        .child(
            col()
                .key("leftbar-clipboard-body")
                .role("group")
                .label(t(language, "shell.left.clipboardEmpty").to_string())
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .padding(12.0)
                .gap(6.0)
                .items_center()
                .justify_center()
                .child(el().w(24.0).h(1.0).fill(tokens.border_strong))
                .child(
                    hint(tokens, t(language, "shell.left.clipboardEmpty"))
                        .key("leftbar-clipboard-empty"),
                ),
        )
        .child(divider(tokens, "leftbar-sysmon-divider"))
        // Lower: system monitor header and mini/details placeholder labels.
        .child(
            col()
                .key("leftbar-sysmon")
                .role("group")
                .label(t(language, "shell.left.sysmon").to_string())
                .w_full()
                .h(140.0)
                .padding(8.0)
                .gap(6.0)
                .child(
                    row()
                        .w_full()
                        .justify_between()
                        .items_center()
                        .child(txt(
                            t(language, "shell.left.sysmon"),
                            tokens.text,
                            12.0,
                            600.0,
                        ))
                        .child(badge(
                            tokens,
                            "leftbar-sysmon-placeholder",
                            t(language, "shell.placeholder"),
                            Tone::Neutral,
                        )),
                )
                .child(
                    hint(tokens, format!("{}  --%", t(language, "shell.left.cpu")))
                        .key("leftbar-cpu"),
                )
                .child(
                    hint(tokens, format!("{}  --%", t(language, "shell.left.memory")))
                        .key("leftbar-memory"),
                ),
        )
}
