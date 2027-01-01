//! Terminal scroll viewport helpers: scrollbar overlay and cursor positioning
//! math derived from Rune's reported `ScrollPos`.

use rune::{El, el};

use crate::design::theme::AdloTokens;

use super::super::TerminalScrollMetrics;

/// Overlay scrollbar track/thumb for a terminal screen. Hidden when the content
/// fits the viewport (`max <= 0`) so non-scrolling terminal scenes keep their
/// original geometry.
pub(super) fn scrollbar_overlay(
    key: &str,
    metrics: TerminalScrollMetrics,
    tokens: AdloTokens,
) -> Option<El> {
    if metrics.max <= 0.5 || metrics.viewport <= 1.0 {
        return None;
    }
    let track_h = (metrics.viewport - 16.0).max(1.0);
    let thumb_h = (metrics.viewport * metrics.viewport / (metrics.max + metrics.viewport))
        .clamp(20.0, track_h);
    let travel = (track_h - thumb_h).max(0.0);
    let ratio = (metrics.offset / metrics.max).clamp(0.0, 1.0);
    let thumb_top = 8.0 + ratio * travel;
    Some(
        el().key(key)
            .pin(None, Some(8.0), Some(3.0), Some(8.0))
            .w(6.0)
            .child(
                el().key(format!("{key}-track"))
                    .w_full()
                    .h_full()
                    .radius(3.0)
                    .fill(tokens.text_muted.alpha(0.08)),
            )
            .child(
                el().key(format!("{key}-thumb"))
                    .pin(None, Some(thumb_top), Some(0.0), None)
                    .w(6.0)
                    .h(thumb_h)
                    .radius(3.0)
                    .fill(tokens.text_muted.alpha(0.45)),
            ),
    )
}
