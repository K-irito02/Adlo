//! Left sidebar host: clipboard history on top, system monitor at the bottom
//! and the shared 8px resize hit.

use rune::{Drag, El, Phase, col, el};

use crate::app::state::AppState;
use crate::app::update::{Action, dispatch};
use crate::design::theme::{AdloTokens, LEFT_MAX, LEFT_MIN};
use crate::features::clipboard;
use crate::features::sysmon;
use crate::i18n::t;

pub fn view(state: &AppState, tokens: AdloTokens) -> El {
    let language = state.language;
    col()
        .key("leftbar")
        .role("region")
        .label(t(language, "shell.left.clipboard").to_string())
        .w(state.shell.left_width.clamp(LEFT_MIN, LEFT_MAX))
        .min_w(LEFT_MIN)
        .max_w(LEFT_MAX)
        .h_full()
        .fill(tokens.bg)
        .border_sides([0.0, 1.0, 0.0, 0.0], tokens.border_subtle)
        .child(clipboard::view::view(state, tokens))
        .child(sysmon::view::view(state, tokens))
        .child(
            el().key("leftbar-resize")
                .absolute(
                    (state.shell.left_width.clamp(LEFT_MIN, LEFT_MAX) - 7.0).max(0.0),
                    0.0,
                )
                .w(8.0)
                .h_full()
                .fill(rune::Color::TRANSPARENT)
                .hover_fill(tokens.border_strong)
                .on_drag(|s: &mut AppState, drag: &mut Drag, _tx: &mut rune::Tx| {
                    match drag.phase {
                        Phase::Down => drag.data = s.shell.left_width,
                        Phase::Move => {
                            dispatch(s, Action::SetLeftWidth(drag.data + drag.dx));
                        }
                        Phase::Up => {
                            dispatch(s, Action::PersistShell);
                        }
                    }
                }),
        )
}
