use std::ffi::c_void;
use std::marker::PhantomData;
use std::ptr;

use crate::bindings;
use crate::error::{Error, Result, check};
use crate::terminal::Terminal;

pub mod keys {
    pub use crate::bindings::Key::*;
}

pub mod mods {
    pub use crate::bindings::{
        MODS_ALT, MODS_ALT_SIDE, MODS_CAPS_LOCK, MODS_CTRL, MODS_CTRL_SIDE, MODS_NUM_LOCK,
        MODS_SHIFT, MODS_SHIFT_SIDE, MODS_SUPER, MODS_SUPER_SIDE,
    };
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyAction {
    Release,
    Press,
    Repeat,
}

impl KeyAction {
    fn as_raw(self) -> bindings::KeyAction::Type {
        match self {
            Self::Release => bindings::KeyAction::RELEASE,
            Self::Press => bindings::KeyAction::PRESS,
            Self::Repeat => bindings::KeyAction::REPEAT,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Win32Key {
    pub virtual_key: u16,
    pub scan_code: u16,
    pub extended: bool,
    pub has_unicode_char: bool,
    pub unicode_char: u16,
}

pub struct KeyEvent {
    handle: bindings::KeyEvent,
    _not_send_sync: PhantomData<*mut ()>,
}

impl KeyEvent {
    pub fn new() -> Result<Self> {
        let mut handle = ptr::null_mut();
        // SAFETY: Callback/FFI pointer provenance and lifetime are upheld by this wrapper's libghostty-vt C ABI usage.
        check(unsafe { bindings::ghostty_key_event_new(ptr::null(), &mut handle) })?;
        if handle.is_null() {
            return Err(Error::InvalidArgument("key event handle is null"));
        }
        Ok(Self { handle, _not_send_sync: PhantomData })
    }

    pub fn set_action(&mut self, action: KeyAction) -> Result<()> {
        // SAFETY: Callback/FFI pointer provenance and lifetime are upheld by this wrapper's libghostty-vt C ABI usage.
        check(unsafe { bindings::ghostty_key_event_set_action(self.handle, action.as_raw()) })
    }

    pub fn set_key(&mut self, key: u32) -> Result<()> {
        // SAFETY: Callback/FFI pointer provenance and lifetime are upheld by this wrapper's libghostty-vt C ABI usage.
        check(unsafe { bindings::ghostty_key_event_set_key(self.handle, key) })
    }

    pub fn set_mods(&mut self, mods: u16) -> Result<()> {
        // SAFETY: Callback/FFI pointer provenance and lifetime are upheld by this wrapper's libghostty-vt C ABI usage.
        check(unsafe { bindings::ghostty_key_event_set_mods(self.handle, mods) })
    }

    pub fn set_consumed_mods(&mut self, mods: u16) -> Result<()> {
        // SAFETY: Callback/FFI pointer provenance and lifetime are upheld by this wrapper's libghostty-vt C ABI usage.
        check(unsafe { bindings::ghostty_key_event_set_consumed_mods(self.handle, mods) })
    }

    pub fn set_composing(&mut self, composing: bool) -> Result<()> {
        // SAFETY: Callback/FFI pointer provenance and lifetime are upheld by this wrapper's libghostty-vt C ABI usage.
        check(unsafe { bindings::ghostty_key_event_set_composing(self.handle, composing) })
    }

    pub fn set_utf8(&mut self, text: &str) -> Result<()> {
        let raw = bindings::String { ptr: text.as_ptr(), len: text.len() };
        // SAFETY: Callback/FFI pointer provenance and lifetime are upheld by this wrapper's libghostty-vt C ABI usage.
        check(unsafe { bindings::ghostty_key_event_set_utf8(self.handle, raw) })
    }

    pub fn set_unshifted_codepoint(&mut self, codepoint: u32) -> Result<()> {
        // SAFETY: Callback/FFI pointer provenance and lifetime are upheld by this wrapper's libghostty-vt C ABI usage.
        check(unsafe {
            bindings::ghostty_key_event_set_unshifted_codepoint(self.handle, codepoint)
        })
    }

    pub fn set_win32(&mut self, key: Win32Key) -> Result<()> {
        let raw = bindings::KeyEventWin32 {
            virtual_key: key.virtual_key,
            scan_code: key.scan_code,
            extended: key.extended,
            has_unicode_char: key.has_unicode_char,
            unicode_char: key.unicode_char,
        };
        // SAFETY: Callback/FFI pointer provenance and lifetime are upheld by this wrapper's libghostty-vt C ABI usage.
        check(unsafe { bindings::ghostty_key_event_set_win32(self.handle, raw) })
    }
}

impl Drop for KeyEvent {
    fn drop(&mut self) {
        // SAFETY: owned handle freed once.
        unsafe { bindings::ghostty_key_event_free(self.handle) };
    }
}

pub struct KeyEncoder {
    handle: bindings::KeyEncoder,
    _not_send_sync: PhantomData<*mut ()>,
}

impl KeyEncoder {
    pub fn new() -> Result<Self> {
        let mut handle = ptr::null_mut();
        // SAFETY: Callback/FFI pointer provenance and lifetime are upheld by this wrapper's libghostty-vt C ABI usage.
        check(unsafe { bindings::ghostty_key_encoder_new(ptr::null(), &mut handle) })?;
        if handle.is_null() {
            return Err(Error::InvalidArgument("key encoder handle is null"));
        }
        Ok(Self { handle, _not_send_sync: PhantomData })
    }

    pub fn sync_from_terminal(&mut self, terminal: &Terminal) -> Result<()> {
        // SAFETY: Callback/FFI pointer provenance and lifetime are upheld by this wrapper's libghostty-vt C ABI usage.
        check(unsafe {
            bindings::ghostty_key_encoder_set_from_terminal(self.handle, terminal.raw())
        })
    }

    fn set_option(
        &mut self,
        option: bindings::KeyEncoderOption::Type,
        value: *const c_void,
    ) -> Result<()> {
        // SAFETY: Callback/FFI pointer provenance and lifetime are upheld by this wrapper's libghostty-vt C ABI usage.
        check(unsafe { bindings::ghostty_key_encoder_set(self.handle, option, value) })
    }

    pub fn set_win32_input(&mut self, enabled: bool) -> Result<()> {
        self.set_option(bindings::KeyEncoderOption::WIN32_INPUT, (&enabled as *const bool).cast())
    }

    pub fn set_kitty_flags(&mut self, flags: u8) -> Result<()> {
        self.set_option(bindings::KeyEncoderOption::KITTY_FLAGS, (&flags as *const u8).cast())
    }

    pub fn set_backarrow_key_mode(&mut self, enabled: bool) -> Result<()> {
        self.set_option(
            bindings::KeyEncoderOption::BACKARROW_KEY_MODE,
            (&enabled as *const bool).cast(),
        )
    }

    pub fn encode(&self, event: &KeyEvent) -> Result<Vec<u8>> {
        // SAFETY: Callback/FFI pointer provenance and lifetime are upheld by this wrapper's libghostty-vt C ABI usage.
        encode_to_vec(|buf, len, written| unsafe {
            bindings::ghostty_key_encoder_encode(self.handle, event.handle, buf, len, written)
        })
    }
}

impl Drop for KeyEncoder {
    fn drop(&mut self) {
        // SAFETY: owned handle freed once.
        unsafe { bindings::ghostty_key_encoder_free(self.handle) };
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MouseAction {
    Press,
    Release,
    Motion,
}

impl MouseAction {
    fn as_raw(self) -> bindings::MouseAction::Type {
        match self {
            Self::Press => bindings::MouseAction::PRESS,
            Self::Release => bindings::MouseAction::RELEASE,
            Self::Motion => bindings::MouseAction::MOTION,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MouseButton {
    Left,
    Right,
    Middle,
    Four,
    Five,
    Six,
    Seven,
    Eight,
    Nine,
    Ten,
    Eleven,
}

impl MouseButton {
    fn as_raw(self) -> bindings::MouseButton::Type {
        match self {
            Self::Left => bindings::MouseButton::LEFT,
            Self::Right => bindings::MouseButton::RIGHT,
            Self::Middle => bindings::MouseButton::MIDDLE,
            Self::Four => bindings::MouseButton::FOUR,
            Self::Five => bindings::MouseButton::FIVE,
            Self::Six => bindings::MouseButton::SIX,
            Self::Seven => bindings::MouseButton::SEVEN,
            Self::Eight => bindings::MouseButton::EIGHT,
            Self::Nine => bindings::MouseButton::NINE,
            Self::Ten => bindings::MouseButton::TEN,
            Self::Eleven => bindings::MouseButton::ELEVEN,
        }
    }
}

pub struct MouseEvent {
    handle: bindings::MouseEvent,
    _not_send_sync: PhantomData<*mut ()>,
}

impl MouseEvent {
    pub fn new() -> Result<Self> {
        let mut handle = ptr::null_mut();
        // SAFETY: Callback/FFI pointer provenance and lifetime are upheld by this wrapper's libghostty-vt C ABI usage.
        check(unsafe { bindings::ghostty_mouse_event_new(ptr::null(), &mut handle) })?;
        if handle.is_null() {
            return Err(Error::InvalidArgument("mouse event handle is null"));
        }
        Ok(Self { handle, _not_send_sync: PhantomData })
    }

    pub fn set_action(&mut self, action: MouseAction) -> Result<()> {
        // SAFETY: Callback/FFI pointer provenance and lifetime are upheld by this wrapper's libghostty-vt C ABI usage.
        check(unsafe { bindings::ghostty_mouse_event_set_action(self.handle, action.as_raw()) })
    }

    pub fn set_button(&mut self, button: Option<MouseButton>) -> Result<()> {
        match button {
            // SAFETY: Callback/FFI pointer provenance and lifetime are upheld by this wrapper's libghostty-vt C ABI usage.
            Some(button) => check(unsafe {
                bindings::ghostty_mouse_event_set_button(self.handle, button.as_raw())
            }),
            // SAFETY: Callback/FFI pointer provenance and lifetime are upheld by this wrapper's libghostty-vt C ABI usage.
            None => check(unsafe { bindings::ghostty_mouse_event_clear_button(self.handle) }),
        }
    }

    pub fn set_mods(&mut self, mods: u16) -> Result<()> {
        // SAFETY: Callback/FFI pointer provenance and lifetime are upheld by this wrapper's libghostty-vt C ABI usage.
        check(unsafe { bindings::ghostty_mouse_event_set_mods(self.handle, mods) })
    }

    pub fn set_position(&mut self, x: f32, y: f32) -> Result<()> {
        // SAFETY: Callback/FFI pointer provenance and lifetime are upheld by this wrapper's libghostty-vt C ABI usage.
        check(unsafe {
            bindings::ghostty_mouse_event_set_position(
                self.handle,
                bindings::MousePosition { x, y },
            )
        })
    }
}

impl Drop for MouseEvent {
    fn drop(&mut self) {
        // SAFETY: owned handle freed once.
        unsafe { bindings::ghostty_mouse_event_free(self.handle) };
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MouseGeometry {
    pub screen_width: u32,
    pub screen_height: u32,
    pub cell_width: u32,
    pub cell_height: u32,
    pub padding_top: u32,
    pub padding_bottom: u32,
    pub padding_left: u32,
    pub padding_right: u32,
}

impl Default for MouseGeometry {
    fn default() -> Self {
        Self {
            screen_width: 1,
            screen_height: 1,
            cell_width: 1,
            cell_height: 1,
            padding_top: 0,
            padding_bottom: 0,
            padding_left: 0,
            padding_right: 0,
        }
    }
}

pub struct MouseEncoder {
    handle: bindings::MouseEncoder,
    _not_send_sync: PhantomData<*mut ()>,
}

impl MouseEncoder {
    pub fn new() -> Result<Self> {
        let mut handle = ptr::null_mut();
        // SAFETY: Callback/FFI pointer provenance and lifetime are upheld by this wrapper's libghostty-vt C ABI usage.
        check(unsafe { bindings::ghostty_mouse_encoder_new(ptr::null(), &mut handle) })?;
        if handle.is_null() {
            return Err(Error::InvalidArgument("mouse encoder handle is null"));
        }
        Ok(Self { handle, _not_send_sync: PhantomData })
    }

    pub fn sync_from_terminal(&mut self, terminal: &Terminal) -> Result<()> {
        // SAFETY: Callback/FFI pointer provenance and lifetime are upheld by this wrapper's libghostty-vt C ABI usage.
        check(unsafe {
            bindings::ghostty_mouse_encoder_set_from_terminal(self.handle, terminal.raw())
        })
    }

    pub fn set_geometry(&mut self, geometry: MouseGeometry) -> Result<()> {
        let raw = bindings::MouseEncoderSize {
            size: std::mem::size_of::<bindings::MouseEncoderSize>(),
            screen_width: geometry.screen_width,
            screen_height: geometry.screen_height,
            cell_width: geometry.cell_width,
            cell_height: geometry.cell_height,
            padding_top: geometry.padding_top,
            padding_bottom: geometry.padding_bottom,
            padding_right: geometry.padding_right,
            padding_left: geometry.padding_left,
        };
        // SAFETY: Callback/FFI pointer provenance and lifetime are upheld by this wrapper's libghostty-vt C ABI usage.
        check(unsafe {
            bindings::ghostty_mouse_encoder_set(
                self.handle,
                bindings::MouseEncoderOption::SIZE,
                (&raw as *const bindings::MouseEncoderSize).cast(),
            )
        })
    }

    pub fn set_track_last_cell(&mut self, enabled: bool) -> Result<()> {
        // SAFETY: Callback/FFI pointer provenance and lifetime are upheld by this wrapper's libghostty-vt C ABI usage.
        check(unsafe {
            bindings::ghostty_mouse_encoder_set(
                self.handle,
                bindings::MouseEncoderOption::TRACK_LAST_CELL,
                (&enabled as *const bool).cast(),
            )
        })
    }

    pub fn set_any_button_pressed(&mut self, pressed: bool) -> Result<()> {
        // SAFETY: Callback/FFI pointer provenance and lifetime are upheld by this wrapper's libghostty-vt C ABI usage.
        check(unsafe {
            bindings::ghostty_mouse_encoder_set(
                self.handle,
                bindings::MouseEncoderOption::ANY_BUTTON_PRESSED,
                (&pressed as *const bool).cast(),
            )
        })
    }

    pub fn encode(&self, event: &MouseEvent) -> Result<Vec<u8>> {
        // SAFETY: Callback/FFI pointer provenance and lifetime are upheld by this wrapper's libghostty-vt C ABI usage.
        encode_to_vec(|buf, len, written| unsafe {
            bindings::ghostty_mouse_encoder_encode(self.handle, event.handle, buf, len, written)
        })
    }
}

impl Drop for MouseEncoder {
    fn drop(&mut self) {
        // SAFETY: owned handle freed once.
        unsafe { bindings::ghostty_mouse_encoder_free(self.handle) };
    }
}

pub fn encode_focus(gained: bool) -> Result<Vec<u8>> {
    let event = if gained { bindings::FocusEvent::GAINED } else { bindings::FocusEvent::LOST };
    // SAFETY: Callback/FFI pointer provenance and lifetime are upheld by this wrapper's libghostty-vt C ABI usage.
    encode_to_vec(|buf, len, written| unsafe {
        bindings::ghostty_focus_encode(event, buf, len, written)
    })
}

pub fn paste_is_safe(text: &str) -> bool {
    // SAFETY: pointer/len describe a valid byte slice for the call.
    unsafe { bindings::ghostty_paste_is_safe(text.as_ptr().cast(), text.len()) }
}

pub fn encode_paste(text: &str, bracketed: bool) -> Result<Vec<u8>> {
    let mut data = text.as_bytes().to_vec();
    let mut needed = 0usize;
    // SAFETY: Callback/FFI pointer provenance and lifetime are upheld by this wrapper's libghostty-vt C ABI usage.
    let query = unsafe {
        bindings::ghostty_paste_encode(
            data.as_mut_ptr().cast(),
            data.len(),
            bracketed,
            ptr::null_mut(),
            0,
            &mut needed,
        )
    };
    if query == bindings::Result::SUCCESS || query == bindings::Result::OUT_OF_SPACE {
        let mut buf = vec![0u8; needed];
        let mut written = 0usize;
        // SAFETY: Callback/FFI pointer provenance and lifetime are upheld by this wrapper's libghostty-vt C ABI usage.
        let code = unsafe {
            bindings::ghostty_paste_encode(
                data.as_mut_ptr().cast(),
                data.len(),
                bracketed,
                buf.as_mut_ptr(),
                buf.len(),
                &mut written,
            )
        };
        check(code)?;
        buf.truncate(written);
        Ok(buf)
    } else {
        check(query)?;
        Ok(Vec::new())
    }
}

fn encode_to_vec(
    mut encode: impl FnMut(*mut u8, usize, &mut usize) -> bindings::Result::Type,
) -> Result<Vec<u8>> {
    let mut needed = 0usize;
    let query = encode(ptr::null_mut(), 0, &mut needed);
    if query == bindings::Result::SUCCESS {
        return Ok(Vec::new());
    }
    if query != bindings::Result::OUT_OF_SPACE {
        check(query)?;
        return Ok(Vec::new());
    }
    let mut buf = vec![0u8; needed];
    let mut written = 0usize;
    check(encode(buf.as_mut_ptr(), buf.len(), &mut written))?;
    buf.truncate(written);
    Ok(buf)
}
