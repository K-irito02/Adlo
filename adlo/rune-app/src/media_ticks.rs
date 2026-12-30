//! Shared timeline conversion for the media-session helper and Rune shell.

/// Convert milliseconds to WinRT 100-nanosecond ticks, clamping invalid or
/// non-positive input to 0.
pub fn ticks_from_ms(ms: f64) -> i64 {
    if !ms.is_finite() || ms <= 0.0 { 0 } else { (ms * 10_000.0).round() as i64 }
}
