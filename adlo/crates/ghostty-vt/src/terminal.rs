use std::cell::RefCell;
use std::ffi::c_void;
use std::marker::PhantomData;
use std::ptr;

use crate::bindings;
use crate::error::{Error, Result, check};
use crate::render::Rgb;
use crate::sys::string_from_raw;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Scrollbar {
    pub total: u64,
    pub offset: u64,
    pub len: u64,
}

/// OSC 22 请求的 W3C 鼠标指针形状（与 libghostty-vt `GhosttyMouseShape` 对应）；
/// 由 `adl-server` 的 `terminal_engine` 轮询后转发为 `mouseShape` 控制事件供 Host 应用。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MouseShape {
    Default,
    ContextMenu,
    Help,
    Pointer,
    Progress,
    Wait,
    Cell,
    Crosshair,
    Text,
    VerticalText,
    Alias,
    Copy,
    Move,
    NoDrop,
    NotAllowed,
    Grab,
    Grabbing,
    AllScroll,
    ColResize,
    RowResize,
    NResize,
    EResize,
    SResize,
    WResize,
    NeResize,
    NwResize,
    SeResize,
    SwResize,
    EwResize,
    NsResize,
    NeswResize,
    NwseResize,
    ZoomIn,
    ZoomOut,
    Unknown(u32),
}

impl MouseShape {
    fn from_raw(raw: bindings::MouseShape::Type) -> Self {
        match raw {
            bindings::MouseShape::DEFAULT => Self::Default,
            bindings::MouseShape::CONTEXT_MENU => Self::ContextMenu,
            bindings::MouseShape::HELP => Self::Help,
            bindings::MouseShape::POINTER => Self::Pointer,
            bindings::MouseShape::PROGRESS => Self::Progress,
            bindings::MouseShape::WAIT => Self::Wait,
            bindings::MouseShape::CELL => Self::Cell,
            bindings::MouseShape::CROSSHAIR => Self::Crosshair,
            bindings::MouseShape::TEXT => Self::Text,
            bindings::MouseShape::VERTICAL_TEXT => Self::VerticalText,
            bindings::MouseShape::ALIAS => Self::Alias,
            bindings::MouseShape::COPY => Self::Copy,
            bindings::MouseShape::MOVE => Self::Move,
            bindings::MouseShape::NO_DROP => Self::NoDrop,
            bindings::MouseShape::NOT_ALLOWED => Self::NotAllowed,
            bindings::MouseShape::GRAB => Self::Grab,
            bindings::MouseShape::GRABBING => Self::Grabbing,
            bindings::MouseShape::ALL_SCROLL => Self::AllScroll,
            bindings::MouseShape::COL_RESIZE => Self::ColResize,
            bindings::MouseShape::ROW_RESIZE => Self::RowResize,
            bindings::MouseShape::N_RESIZE => Self::NResize,
            bindings::MouseShape::E_RESIZE => Self::EResize,
            bindings::MouseShape::S_RESIZE => Self::SResize,
            bindings::MouseShape::W_RESIZE => Self::WResize,
            bindings::MouseShape::NE_RESIZE => Self::NeResize,
            bindings::MouseShape::NW_RESIZE => Self::NwResize,
            bindings::MouseShape::SE_RESIZE => Self::SeResize,
            bindings::MouseShape::SW_RESIZE => Self::SwResize,
            bindings::MouseShape::EW_RESIZE => Self::EwResize,
            bindings::MouseShape::NS_RESIZE => Self::NsResize,
            bindings::MouseShape::NESW_RESIZE => Self::NeswResize,
            bindings::MouseShape::NWSE_RESIZE => Self::NwseResize,
            bindings::MouseShape::ZOOM_IN => Self::ZoomIn,
            bindings::MouseShape::ZOOM_OUT => Self::ZoomOut,
            other => Self::Unknown(other),
        }
    }

    /// W3C CSS `cursor` 关键字（Host 可直接用于原生/Web 指针形状映射）。
    pub fn css_name(self) -> &'static str {
        match self {
            Self::Default | Self::Unknown(_) => "default",
            Self::ContextMenu => "context-menu",
            Self::Help => "help",
            Self::Pointer => "pointer",
            Self::Progress => "progress",
            Self::Wait => "wait",
            Self::Cell => "cell",
            Self::Crosshair => "crosshair",
            Self::Text => "text",
            Self::VerticalText => "vertical-text",
            Self::Alias => "alias",
            Self::Copy => "copy",
            Self::Move => "move",
            Self::NoDrop => "no-drop",
            Self::NotAllowed => "not-allowed",
            Self::Grab => "grab",
            Self::Grabbing => "grabbing",
            Self::AllScroll => "all-scroll",
            Self::ColResize => "col-resize",
            Self::RowResize => "row-resize",
            Self::NResize => "n-resize",
            Self::EResize => "e-resize",
            Self::SResize => "s-resize",
            Self::WResize => "w-resize",
            Self::NeResize => "ne-resize",
            Self::NwResize => "nw-resize",
            Self::SeResize => "se-resize",
            Self::SwResize => "sw-resize",
            Self::EwResize => "ew-resize",
            Self::NsResize => "ns-resize",
            Self::NeswResize => "nesw-resize",
            Self::NwseResize => "nwse-resize",
            Self::ZoomIn => "zoom-in",
            Self::ZoomOut => "zoom-out",
        }
    }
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

    fn get_bool(&self, data: bindings::TerminalData::Type) -> Result<bool> {
        let mut value = false;
        // SAFETY: Callback/FFI pointer provenance and lifetime are upheld by this wrapper's libghostty-vt C ABI usage.
        check(unsafe {
            bindings::ghostty_terminal_get(self.handle, data, (&mut value as *mut bool).cast())
        })?;
        Ok(value)
    }

    pub(crate) fn rows(&self) -> Result<u16> {
        self.get_u16(bindings::TerminalData::ROWS)
    }

    pub fn mouse_tracking(&self) -> Result<bool> {
        self.get_bool(bindings::TerminalData::MOUSE_TRACKING)
    }

    /// 读取应用通过 OSC 22 请求的鼠标指针形状（未请求时为默认 `Text`）；
    /// 消费方为 `adl-server` 的 `terminal_engine`（状态变化时发 `mouseShape` 事件）。
    pub fn mouse_shape(&self) -> Result<MouseShape> {
        let mut value: bindings::MouseShape::Type = bindings::MouseShape::TEXT;
        // SAFETY: handle is valid and `value` matches the documented output type.
        check(unsafe {
            bindings::ghostty_terminal_get(
                self.handle,
                bindings::TerminalData::MOUSE_SHAPE,
                (&mut value as *mut bindings::MouseShape::Type).cast(),
            )
        })?;
        Ok(MouseShape::from_raw(value))
    }

    /// 查询 DEC/ANSI 终端模式当前值。`mode` 为 libghostty-vt 打包值：bit 15 为 1 表示 ANSI
    /// 模式，0 表示 DEC 私有模式（例如 2004 = DEC bracketed paste，0x8000 | 4 = ANSI 4）。
    pub fn mode_enabled(&self, mode: u16) -> Result<bool> {
        let mut config = bindings::TerminalModeConfig { mode, value: false };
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
