//! Native capability ports (window/dialog/CEF) are introduced by later slices.
//!
//! M0/M1 keep platform access behind the transport and Rune's window. Nothing
//! in this module performs filesystem or process I/O.

/// The initial window size contract.
pub const WINDOW_SIZE: (f32, f32) = (1280.0, 800.0);
/// The minimum usable window size contract.
pub const MIN_WINDOW_SIZE: (f32, f32) = (640.0, 480.0);
