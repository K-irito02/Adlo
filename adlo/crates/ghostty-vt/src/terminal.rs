use std::cell::RefCell;
use std::ffi::{c_char, c_void};
use std::marker::PhantomData;
use std::ptr;

use crate::bindings;
use crate::error::{Error, Result, check};
use crate::render::Rgb;
use crate::sys::string_from_raw;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    Primary,
    Alternate,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Scrollbar {
    pub total: u64,
    pub offset: u64,
    pub len: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Effect {
    Bell,
    TitleChanged(String),
    PwdChanged(String),
}

#[derive(Debug)]
struct EffectState {
    effects: RefCell<Vec<Effect>>,
    pty_writes: RefCell<Vec<u8>>,
}

unsafe extern "C" fn on_write_pty(
    _terminal: bindings::Terminal,
    userdata: *mut c_void,
    data: *const u8,
    len: usize,
) {
    if userdata.is_null() || data.is_null() || len == 0 {
        return;
    }
    // SAFETY: userdata is the Box<EffectState> owned by Terminal for the
    // duration of the callback; bytes are valid for the call.
    let state = unsafe { &*(userdata as *const EffectState) };
    // SAFETY: Callback/FFI pointer provenance and lifetime are upheld by this wrapper's libghostty-vt C ABI usage.
    let bytes = unsafe { std::slice::from_raw_parts(data, len) };
    state.pty_writes.borrow_mut().extend_from_slice(bytes);
}

fn read_terminal_string(
    terminal: bindings::Terminal,
    data: bindings::TerminalData::Type,
) -> String {
    let mut raw = bindings::String::default();
    // SAFETY: handle is valid and `raw` is the documented out type.
    let code = unsafe {
        bindings::ghostty_terminal_get(terminal, data, (&mut raw as *mut bindings::String).cast())
    };
    if code != bindings::Result::SUCCESS {
        return String::new();
    }
    // SAFETY: borrowed string is valid until next mutating terminal call;
    // copied immediately into an owned String.
    unsafe { string_from_raw(raw) }
}

unsafe extern "C" fn on_title_changed(terminal: bindings::Terminal, userdata: *mut c_void) {
    if userdata.is_null() {
        return;
    }
    // SAFETY: Callback/FFI pointer provenance and lifetime are upheld by this wrapper's libghostty-vt C ABI usage.
    let state = unsafe { &*(userdata as *const EffectState) };
    let title = read_terminal_string(terminal, bindings::TerminalData::TITLE);
    state.effects.borrow_mut().push(Effect::TitleChanged(title));
}

unsafe extern "C" fn on_pwd_changed(terminal: bindings::Terminal, userdata: *mut c_void) {
    if userdata.is_null() {
        return;
    }
    // SAFETY: Callback/FFI pointer provenance and lifetime are upheld by this wrapper's libghostty-vt C ABI usage.
    let state = unsafe { &*(userdata as *const EffectState) };
    let pwd = read_terminal_string(terminal, bindings::TerminalData::PWD);
    state.effects.borrow_mut().push(Effect::PwdChanged(pwd));
}

unsafe extern "C" fn on_bell(_terminal: bindings::Terminal, userdata: *mut c_void) {
    if userdata.is_null() {
        return;
    }
    // SAFETY: Callback/FFI pointer provenance and lifetime are upheld by this wrapper's libghostty-vt C ABI usage.
    let state = unsafe { &*(userdata as *const EffectState) };
    state.effects.borrow_mut().push(Effect::Bell);
}

pub struct Terminal {
    handle: bindings::Terminal,
    state: Box<EffectState>,
    _not_send_sync: PhantomData<*mut ()>,
}

impl Terminal {
    pub fn new(cols: u16, rows: u16) -> Result<Self> {
        crate::sys::init()?;
        let mut handle = ptr::null_mut();
        // SAFETY: Callback/FFI pointer provenance and lifetime are upheld by this wrapper's libghostty-vt C ABI usage.
        check(unsafe { bindings::ghostty_terminal_new(ptr::null(), &mut handle, cols, rows) })?;
        if handle.is_null() {
            return Err(Error::InvalidArgument("terminal handle is null"));
        }
        let state = Box::new(EffectState {
            effects: RefCell::new(Vec::new()),
            pty_writes: RefCell::new(Vec::new()),
        });
        let state_ptr = (&*state as *const EffectState as *mut c_void).cast::<c_void>();
        let result = (|| -> Result<()> {
            // SAFETY: Callback/FFI pointer provenance and lifetime are upheld by this wrapper's libghostty-vt C ABI usage.
            unsafe {
                check(bindings::ghostty_terminal_set(
                    handle,
                    bindings::TerminalOption::USERDATA,
                    state_ptr,
                ))?;
                check(bindings::ghostty_terminal_set(
                    handle,
                    bindings::TerminalOption::WRITE_PTY,
                    on_write_pty as *const () as *const c_void,
                ))?;
                check(bindings::ghostty_terminal_set(
                    handle,
                    bindings::TerminalOption::TITLE_CHANGED,
                    on_title_changed as *const () as *const c_void,
                ))?;
                check(bindings::ghostty_terminal_set(
                    handle,
                    bindings::TerminalOption::PWD_CHANGED,
                    on_pwd_changed as *const () as *const c_void,
                ))?;
                check(bindings::ghostty_terminal_set(
                    handle,
                    bindings::TerminalOption::BELL,
                    on_bell as *const () as *const c_void,
                ))?;
            }
            Ok(())
        })();
        if let Err(error) = result {
            // SAFETY: Callback/FFI pointer provenance and lifetime are upheld by this wrapper's libghostty-vt C ABI usage.
            unsafe { bindings::ghostty_terminal_free(handle) };
            return Err(error);
        }
        Ok(Self { handle, state, _not_send_sync: PhantomData })
    }

    pub(crate) fn raw(&self) -> bindings::Terminal {
        self.handle
    }

    pub fn write(&mut self, bytes: &[u8]) {
        if bytes.is_empty() {
            return;
        }
        // SAFETY: handle is valid; bytes are only read during the call.
        unsafe {
            bindings::ghostty_terminal_vt_write(self.handle, bytes.as_ptr(), bytes.len());
        }
    }

    pub fn reset(&mut self) {
        // SAFETY: handle is valid and owned by self.
        unsafe { bindings::ghostty_terminal_reset(self.handle) };
    }

    /// 设置默认光标闪烁（DECSCUSR 默认 / RIS / DECSTR 恢复），对应 Ghostty 默认开启光标闪烁。
    pub fn set_default_cursor_blink(&mut self, enabled: bool) -> Result<()> {
        let value = enabled;
        // SAFETY: handle is valid; `value` lives for the duration of the call.
        check(unsafe {
            bindings::ghostty_terminal_set(
                self.handle,
                bindings::TerminalOption::DEFAULT_CURSOR_BLINK,
                (&value as *const bool).cast(),
            )
        })
    }

    pub fn resize(
        &mut self,
        cols: u16,
        rows: u16,
        cell_width_px: u32,
        cell_height_px: u32,
    ) -> Result<()> {
        // SAFETY: Callback/FFI pointer provenance and lifetime are upheld by this wrapper's libghostty-vt C ABI usage.
        check(unsafe {
            bindings::ghostty_terminal_resize(
                self.handle,
                cols,
                rows,
                cell_width_px,
                cell_height_px,
            )
        })
    }

    fn get_u16(&self, data: bindings::TerminalData::Type) -> Result<u16> {
        let mut value = 0u16;
        // SAFETY: Callback/FFI pointer provenance and lifetime are upheld by this wrapper's libghostty-vt C ABI usage.
        check(unsafe {
            bindings::ghostty_terminal_get(self.handle, data, (&mut value as *mut u16).cast())
        })?;
        Ok(value)
    }

    #[allow(dead_code)]
    fn get_bool(&self, data: bindings::TerminalData::Type) -> Result<bool> {
        let mut value = false;
        // SAFETY: Callback/FFI pointer provenance and lifetime are upheld by this wrapper's libghostty-vt C ABI usage.
        check(unsafe {
            bindings::ghostty_terminal_get(self.handle, data, (&mut value as *mut bool).cast())
        })?;
        Ok(value)
    }

    pub fn cols(&self) -> Result<u16> {
        self.get_u16(bindings::TerminalData::COLS)
    }

    pub fn rows(&self) -> Result<u16> {
        self.get_u16(bindings::TerminalData::ROWS)
    }

    pub fn cursor_position(&self) -> Result<(u16, u16)> {
        let mut x = 0u16;
        let mut y = 0u16;
        // SAFETY: Callback/FFI pointer provenance and lifetime are upheld by this wrapper's libghostty-vt C ABI usage.
        unsafe {
            check(bindings::ghostty_terminal_get(
                self.handle,
                bindings::TerminalData::CURSOR_X,
                (&mut x as *mut u16).cast(),
            ))?;
            check(bindings::ghostty_terminal_get(
                self.handle,
                bindings::TerminalData::CURSOR_Y,
                (&mut y as *mut u16).cast(),
            ))?;
        }
        Ok((x, y))
    }

    pub fn mouse_tracking(&self) -> Result<bool> {
        self.get_bool(bindings::TerminalData::MOUSE_TRACKING)
    }

    /// 查询 DEC/ANSI 终端模式当前值（如 2004 = bracketed paste）。
    pub fn mode_enabled(&self, mode: u16) -> Result<bool> {
        let mut config = bindings::TerminalModeConfig { mode: mode & 0x7fff, value: false };
        // SAFETY: Callback/FFI pointer provenance and lifetime are upheld by this wrapper's libghostty-vt C ABI usage.
        check(unsafe {
            bindings::ghostty_terminal_get(
                self.handle,
                bindings::TerminalData::MODE,
                (&mut config as *mut bindings::TerminalModeConfig).cast(),
            )
        })?;
        Ok(config.value)
    }

    pub fn scrollbar(&self) -> Result<Scrollbar> {
        let mut raw = bindings::TerminalScrollbar::default();
        // SAFETY: Callback/FFI pointer provenance and lifetime are upheld by this wrapper's libghostty-vt C ABI usage.
        check(unsafe {
            bindings::ghostty_terminal_get(
                self.handle,
                bindings::TerminalData::SCROLLBAR,
                (&mut raw as *mut bindings::TerminalScrollbar).cast(),
            )
        })?;
        Ok(Scrollbar { total: raw.total, offset: raw.offset, len: raw.len })
    }

    fn scroll_viewport(&self, behavior: bindings::TerminalScrollViewport) -> Result<()> {
        // SAFETY: Callback/FFI pointer provenance and lifetime are upheld by this wrapper's libghostty-vt C ABI usage.
        check(unsafe { bindings::ghostty_terminal_scroll_viewport(self.handle, behavior) })
    }

    pub fn scroll_viewport_top(&self) -> Result<()> {
        let behavior = bindings::TerminalScrollViewport {
            tag: bindings::TerminalScrollViewportTag::TOP,
            ..Default::default()
        };
        self.scroll_viewport(behavior)
    }

    pub fn scroll_viewport_bottom(&self) -> Result<()> {
        let behavior = bindings::TerminalScrollViewport {
            tag: bindings::TerminalScrollViewportTag::BOTTOM,
            ..Default::default()
        };
        self.scroll_viewport(behavior)
    }

    pub fn scroll_viewport_delta(&self, delta: i32) -> Result<()> {
        let behavior = bindings::TerminalScrollViewport {
            tag: bindings::TerminalScrollViewportTag::DELTA,
            value: bindings::TerminalScrollViewportValue { delta: delta as isize },
        };
        self.scroll_viewport(behavior)
    }

    pub fn scroll_viewport_row(&self, row: u64) -> Result<()> {
        let behavior = bindings::TerminalScrollViewport {
            tag: bindings::TerminalScrollViewportTag::ROW,
            value: bindings::TerminalScrollViewportValue { row: row as usize },
        };
        self.scroll_viewport(behavior)
    }

    pub fn active_screen(&self) -> Result<Screen> {
        let mut screen: bindings::TerminalScreen::Type = 0;
        // SAFETY: Callback/FFI pointer provenance and lifetime are upheld by this wrapper's libghostty-vt C ABI usage.
        check(unsafe {
            bindings::ghostty_terminal_get(
                self.handle,
                bindings::TerminalData::ACTIVE_SCREEN,
                (&mut screen as *mut _) as *mut std::ffi::c_void,
            )
        })?;
        Ok(if screen == bindings::TerminalScreen::ALTERNATE {
            Screen::Alternate
        } else {
            Screen::Primary
        })
    }

    pub fn title(&self) -> String {
        read_terminal_string(self.handle, bindings::TerminalData::TITLE)
    }

    pub fn pwd(&self) -> String {
        read_terminal_string(self.handle, bindings::TerminalData::PWD)
    }

    pub fn pty_writes_pending(&self) -> usize {
        self.state.pty_writes.borrow().len()
    }

    pub fn take_pty_writes(&mut self) -> Vec<u8> {
        std::mem::take(&mut *self.state.pty_writes.borrow_mut())
    }

    pub fn take_effects(&mut self) -> Vec<Effect> {
        std::mem::take(&mut *self.state.effects.borrow_mut())
    }

    fn set_option(
        &mut self,
        option: bindings::TerminalOption::Type,
        value: *const c_void,
    ) -> Result<()> {
        // SAFETY: Callback/FFI pointer provenance and lifetime are upheld by this wrapper's libghostty-vt C ABI usage.
        check(unsafe { bindings::ghostty_terminal_set(self.handle, option, value) })
    }

    pub fn set_scrollback_lines(&mut self, lines: Option<usize>) -> Result<()> {
        match lines {
            Some(value) => self.set_option(
                bindings::TerminalOption::SCROLLBACK_MAX_LINES,
                (&value as *const usize).cast(),
            ),
            None => self.set_option(bindings::TerminalOption::SCROLLBACK_MAX_LINES, ptr::null()),
        }
    }

    pub fn set_scrollback_bytes(&mut self, bytes: Option<usize>) -> Result<()> {
        match bytes {
            Some(value) => self.set_option(
                bindings::TerminalOption::SCROLLBACK_MAX_BYTES,
                (&value as *const usize).cast(),
            ),
            None => self.set_option(bindings::TerminalOption::SCROLLBACK_MAX_BYTES, ptr::null()),
        }
    }

    /// Windows ConPTY keeps its own screen buffer; disable pulling scrollback
    /// rows back into the active area on resize to stay in sync with it.
    pub fn set_resize_pull_scrollback(&mut self, enabled: bool) -> Result<()> {
        self.set_option(
            bindings::TerminalOption::RESIZE_PULL_SCROLLBACK,
            (&enabled as *const bool).cast(),
        )
    }

    pub fn set_kitty_image_storage_limit(&mut self, limit: Option<u64>) -> Result<()> {
        match limit {
            Some(value) => self.set_option(
                bindings::TerminalOption::KITTY_IMAGE_STORAGE_LIMIT,
                (&value as *const u64).cast(),
            ),
            None => {
                self.set_option(bindings::TerminalOption::KITTY_IMAGE_STORAGE_LIMIT, ptr::null())
            },
        }
    }

    pub fn set_theme(
        &mut self,
        foreground: Option<Rgb>,
        background: Option<Rgb>,
        cursor: Option<Rgb>,
        palette: Option<&[Rgb; 256]>,
    ) -> Result<()> {
        if let Some(value) = foreground {
            let raw = bindings::ColorRgb { r: value.r, g: value.g, b: value.b };
            self.set_option(
                bindings::TerminalOption::COLOR_FOREGROUND,
                (&raw as *const bindings::ColorRgb).cast(),
            )?;
        }
        if let Some(value) = background {
            let raw = bindings::ColorRgb { r: value.r, g: value.g, b: value.b };
            self.set_option(
                bindings::TerminalOption::COLOR_BACKGROUND,
                (&raw as *const bindings::ColorRgb).cast(),
            )?;
        }
        if let Some(value) = cursor {
            let raw = bindings::ColorRgb { r: value.r, g: value.g, b: value.b };
            self.set_option(
                bindings::TerminalOption::COLOR_CURSOR,
                (&raw as *const bindings::ColorRgb).cast(),
            )?;
        }
        if let Some(palette) = palette {
            let raw: Vec<bindings::ColorRgb> =
                palette.iter().map(|c| bindings::ColorRgb { r: c.r, g: c.g, b: c.b }).collect();
            self.set_option(
                bindings::TerminalOption::COLOR_PALETTE,
                raw.as_ptr().cast::<c_void>(),
            )?;
        }
        Ok(())
    }

    pub fn select_all(&mut self) -> Result<()> {
        let mut selection = bindings::Selection::default();
        // SAFETY: Callback/FFI pointer provenance and lifetime are upheld by this wrapper's libghostty-vt C ABI usage.
        check(unsafe { bindings::ghostty_terminal_select_all(self.handle, &mut selection) })?;
        // SAFETY: Callback/FFI pointer provenance and lifetime are upheld by this wrapper's libghostty-vt C ABI usage.
        check(unsafe {
            bindings::ghostty_terminal_set(
                self.handle,
                bindings::TerminalOption::SELECTION,
                (&selection as *const bindings::Selection).cast(),
            )
        })
    }

    pub fn clear_selection(&mut self) -> Result<()> {
        // SAFETY: Callback/FFI pointer provenance and lifetime are upheld by this wrapper's libghostty-vt C ABI usage.
        check(unsafe {
            bindings::ghostty_terminal_set(
                self.handle,
                bindings::TerminalOption::SELECTION,
                ptr::null(),
            )
        })
    }

    pub fn kitty_image(&mut self, image_id: u32) -> Result<Option<KittyImage>> {
        let graphics = self.kitty_graphics_handle()?;
        let Some(graphics) = graphics else {
            return Ok(None);
        };
        // SAFETY: graphics is borrowed from the terminal; lookup does not mutate.
        let image = unsafe { bindings::ghostty_kitty_graphics_image(graphics, image_id) };
        if image.is_null() {
            return Ok(None);
        }
        let mut width = 0u32;
        let mut height = 0u32;
        let mut format: bindings::KittyImageFormat::Type = 0;
        let mut generation = 0u64;
        let mut pixels = bindings::String::default();
        // SAFETY: Callback/FFI pointer provenance and lifetime are upheld by this wrapper's libghostty-vt C ABI usage.
        unsafe {
            check(bindings::ghostty_kitty_graphics_image_get(
                image,
                bindings::KittyGraphicsImageData::WIDTH,
                (&mut width as *mut u32).cast(),
            ))?;
            check(bindings::ghostty_kitty_graphics_image_get(
                image,
                bindings::KittyGraphicsImageData::HEIGHT,
                (&mut height as *mut u32).cast(),
            ))?;
            check(bindings::ghostty_kitty_graphics_image_get(
                image,
                bindings::KittyGraphicsImageData::FORMAT,
                (&mut format as *mut _) as *mut std::ffi::c_void,
            ))?;
            check(bindings::ghostty_kitty_graphics_image_get(
                image,
                bindings::KittyGraphicsImageData::GENERATION,
                (&mut generation as *mut u64).cast(),
            ))?;
            let pixels_result = bindings::ghostty_kitty_graphics_image_get(
                image,
                bindings::KittyGraphicsImageData::PIXELS,
                (&mut pixels as *mut bindings::String).cast(),
            );
            if pixels_result == bindings::Result::NO_VALUE {
                return Ok(Some(KittyImage {
                    width,
                    height,
                    format,
                    generation,
                    pixels: Vec::new(),
                }));
            }
            check(pixels_result)?;
        }
        let bytes = if pixels.ptr.is_null() || pixels.len == 0 {
            Vec::new()
        } else {
            // SAFETY: Callback/FFI pointer provenance and lifetime are upheld by this wrapper's libghostty-vt C ABI usage.
            unsafe { std::slice::from_raw_parts(pixels.ptr, pixels.len).to_vec() }
        };
        Ok(Some(KittyImage { width, height, format, generation, pixels: bytes }))
    }

    fn kitty_graphics_handle(&mut self) -> Result<Option<bindings::KittyGraphics>> {
        let mut graphics: bindings::KittyGraphics = ptr::null_mut();
        // SAFETY: Callback/FFI pointer provenance and lifetime are upheld by this wrapper's libghostty-vt C ABI usage.
        let code = unsafe {
            bindings::ghostty_terminal_get(
                self.handle,
                bindings::TerminalData::KITTY_GRAPHICS,
                (&mut graphics as *mut _) as *mut std::ffi::c_void,
            )
        };
        if code == bindings::Result::UNSUPPORTED || graphics.is_null() {
            return Ok(None);
        }
        check(code)?;
        Ok(Some(graphics))
    }

    /// Generation number of the Kitty graphics storage reported by the library.
    pub fn kitty_generation(&mut self) -> Result<Option<u64>> {
        let Some(graphics) = self.kitty_graphics_handle()? else {
            return Ok(None);
        };
        let mut generation = 0u64;
        // SAFETY: Callback/FFI pointer provenance and lifetime are upheld by this wrapper's libghostty-vt C ABI usage.
        let code = unsafe {
            bindings::ghostty_kitty_graphics_get(
                graphics,
                bindings::KittyGraphicsData::GENERATION,
                (&mut generation as *mut u64).cast(),
            )
        };
        if code == bindings::Result::UNSUPPORTED || code == bindings::Result::NO_VALUE {
            return Ok(None);
        }
        check(code)?;
        Ok(Some(generation))
    }

    /// Advance playing Kitty animations. Returns the next frame's timestamp
    /// on the caller's monotonic clock, or None when nothing is playing.
    pub fn tick_kitty_animations(&mut self, now_ms: u64) -> Result<Option<u64>> {
        let Some(graphics) = self.kitty_graphics_handle()? else {
            return Ok(None);
        };
        let mut next_ms = 0u64;
        // SAFETY: Callback/FFI pointer provenance and lifetime are upheld by this wrapper's libghostty-vt C ABI usage.
        let result = unsafe {
            bindings::ghostty_kitty_graphics_animation_tick(graphics, now_ms, &mut next_ms)
        };
        if result == bindings::Result::NO_VALUE {
            return Ok(None);
        }
        check(result)?;
        Ok(Some(next_ms))
    }

    pub fn paste(&mut self, text: &str, source: PasteSource) -> Result<bool> {
        let mut reader_state = PasteReaderState { bytes: text.as_bytes(), pos: 0 };
        let mime = "text/plain";
        let mimes = [bindings::String { ptr: mime.as_ptr(), len: mime.len() }];
        let paste = bindings::Paste {
            size: std::mem::size_of::<bindings::Paste>(),
            location: bindings::ClipboardLocation::STANDARD,
            source: source.as_raw(),
            mimes: mimes.as_ptr(),
            mimes_len: mimes.len(),
            reader: bindings::MimeReader {
                read: Some(read_paste_mime),
                userdata: (&mut reader_state as *mut PasteReaderState).cast(),
            },
            allow_unsafe: false,
        };
        let mut pasted = false;
        // SAFETY: Callback/FFI pointer provenance and lifetime are upheld by this wrapper's libghostty-vt C ABI usage.
        let result = unsafe {
            bindings::ghostty_terminal_paste(
                self.handle,
                &paste as *const bindings::Paste,
                &mut pasted,
            )
        };
        check(result)?;
        Ok(pasted)
    }
}

impl Drop for Terminal {
    fn drop(&mut self) {
        // Free the terminal before its callback state so no callback can run
        // against freed state.
        // SAFETY: handle is owned and freed once.
        unsafe { bindings::ghostty_terminal_free(self.handle) };
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KittyImage {
    pub width: u32,
    pub height: u32,
    pub format: bindings::KittyImageFormat::Type,
    pub generation: u64,
    pub pixels: Vec<u8>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PasteSource {
    Clipboard,
    Text,
}

impl PasteSource {
    fn as_raw(self) -> bindings::PasteSource::Type {
        match self {
            Self::Clipboard => bindings::PasteSource::CLIPBOARD,
            Self::Text => bindings::PasteSource::TEXT,
        }
    }
}

struct PasteReaderState<'a> {
    bytes: &'a [u8],
    pos: usize,
}

unsafe extern "C" fn read_paste_mime(
    userdata: *mut c_void,
    _mime: bindings::String,
    writer: bindings::Writer,
) -> bool {
    if userdata.is_null() {
        return false;
    }
    // SAFETY: userdata points to PasteReaderState for the synchronous call.
    let state = unsafe { &mut *(userdata as *mut PasteReaderState<'_>) };
    let Some(write) = writer.write else {
        return false;
    };
    let len = state.bytes.len().saturating_sub(state.pos);
    if len == 0 {
        return true;
    }
    // SAFETY: Callback/FFI pointer provenance and lifetime are upheld by this wrapper's libghostty-vt C ABI usage.
    let ptr = unsafe { state.bytes.as_ptr().add(state.pos) };
    // SAFETY: Callback/FFI pointer provenance and lifetime are upheld by this wrapper's libghostty-vt C ABI usage.
    let ok = unsafe { write(writer.userdata, ptr, len) };
    if ok {
        state.pos = state.bytes.len();
    }
    ok
}

#[allow(dead_code)]
fn _keep_c_char(_: *const c_char) {}
