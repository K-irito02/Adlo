#![allow(non_camel_case_types)]
#![allow(non_snake_case)]
#![allow(non_upper_case_globals)]

#[allow(dead_code)]
mod bindings;

mod error;
mod input;
mod render;
mod search;
mod sys;
mod terminal;

pub use error::{Error, Result};
pub use input::{
    KeyAction, KeyEncoder, KeyEvent, MouseAction, MouseButton, MouseEncoder, MouseEvent,
    MouseGeometry, Win32Key, encode_focus, encode_paste, keys, mods,
};
pub use render::{
    Cell, Colors, Cursor, CursorStyle, Dirty, Frame, ImagePlacement, RenderState, Rgb, Row,
};
pub use search::{MatchCell, MatchRange, Search};
pub use sys::init;
pub use terminal::{
    ClipboardBridge, ClipboardError, Effect, KittyImage, MouseShape, Scrollbar, Terminal,
};
