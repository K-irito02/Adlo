use std::ffi::c_void;
use std::marker::PhantomData;
use std::mem::size_of;
use std::ptr;

use crate::bindings;
use crate::error::{Error, Result, check};
use crate::terminal::Terminal;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl From<bindings::ColorRgb> for Rgb {
    fn from(value: bindings::ColorRgb) -> Self {
        Self { r: value.r, g: value.g, b: value.b }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dirty {
    False,
    Partial,
    Full,
}

impl Dirty {
    fn from_raw(value: u32) -> Self {
        match value {
            bindings::RenderStateDirty::PARTIAL => Self::Partial,
            bindings::RenderStateDirty::FULL => Self::Full,
            _ => Self::False,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CursorStyle {
    Bar,
    Block,
    Underline,
    BlockHollow,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cursor {
    pub viewport_has_value: bool,
    pub viewport_x: u16,
    pub viewport_y: u16,
    pub wide_tail: bool,
    pub visible: bool,
    pub blinking: bool,
    pub password_input: bool,
    pub style: CursorStyle,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Colors {
    pub background: Rgb,
    pub foreground: Rgb,
    pub cursor: Rgb,
    pub cursor_has_value: bool,
    pub palette: [Rgb; 256],
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cell {
    /// Grapheme cluster text. Empty for a cell without text (draw as space/background).
    pub text: String,
    /// Raw Ghostty style flags (bits 0..8) and underline style bits (8..11).
    pub flags: u16,
    pub fg: Rgb,
    pub bg: Rgb,
    pub underline_color: Option<Rgb>,
    pub selected: bool,
}

impl Cell {
    pub fn bold(&self) -> bool {
        self.flags & bindings::STYLE_FLAG_BOLD != 0
    }
    pub fn italic(&self) -> bool {
        self.flags & bindings::STYLE_FLAG_ITALIC != 0
    }
    pub fn underline_style(&self) -> u16 {
        (self.flags & bindings::STYLE_UNDERLINE_MASK) >> bindings::STYLE_UNDERLINE_SHIFT
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    /// Viewport row index (0-based; negative only if overscan is requested).
    pub y: i32,
    pub cells: Vec<Cell>,
    pub selection: Option<(u16, u16)>,
    pub dirty: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImagePlacement {
    pub protocol: u32,
    pub image_id: u32,
    pub image_generation: u64,
    pub layer: u32,
    pub z: i32,
    pub viewport_col: i32,
    pub viewport_row: i32,
    pub grid_cols: u32,
    pub grid_rows: u32,
    pub cell_offset_x: u32,
    pub cell_offset_y: u32,
    pub pixel_width: u32,
    pub pixel_height: u32,
    pub source_x: u32,
    pub source_y: u32,
    pub source_width: u32,
    pub source_height: u32,
    pub kitty_placement_id: u32,
    pub kitty_kind: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    pub cols: u16,
    pub rows: u16,
    pub dirty: Dirty,
    pub cursor: Cursor,
    pub colors: Colors,
    pub rows_data: Vec<Row>,
    pub images: Vec<ImagePlacement>,
    pub image_placements_generation: u64,
}

struct HandleGuard<T: Copy> {
    handle: T,
    free: unsafe fn(T),
}

impl<T: Copy> Drop for HandleGuard<T> {
    fn drop(&mut self) {
        // SAFETY: the guard owns the handle and frees it exactly once.
        unsafe { (self.free)(self.handle) };
    }
}

pub struct RenderState {
    handle: bindings::RenderState,
    _not_send_sync: PhantomData<*mut ()>,
}

impl RenderState {
    pub fn new() -> Result<Self> {
        let mut handle = ptr::null_mut();
        // SAFETY: Callback/FFI pointer provenance and lifetime are upheld by this wrapper's libghostty-vt C ABI usage.
        check(unsafe { bindings::ghostty_render_state_new(ptr::null(), &mut handle) })?;
        if handle.is_null() {
            return Err(Error::InvalidArgument("render state handle is null"));
        }
        Ok(Self { handle, _not_send_sync: PhantomData })
    }

    pub fn update(&mut self, terminal: &mut Terminal) -> Result<Dirty> {
        // SAFETY: Callback/FFI pointer provenance and lifetime are upheld by this wrapper's libghostty-vt C ABI usage.
        check(unsafe { bindings::ghostty_render_state_update(self.handle, terminal.raw()) })?;
        self.dirty()
    }

    pub fn dirty(&self) -> Result<Dirty> {
        let mut value: bindings::RenderStateDirty::Type = 0;
        // SAFETY: Callback/FFI pointer provenance and lifetime are upheld by this wrapper's libghostty-vt C ABI usage.
        check(unsafe {
            bindings::ghostty_render_state_get(
                self.handle,
                bindings::RenderStateData::DIRTY,
                (&mut value as *mut _) as *mut std::ffi::c_void,
            )
        })?;
        Ok(Dirty::from_raw(value))
    }

    pub fn clean(&mut self) -> Result<()> {
        // SAFETY: Callback/FFI pointer provenance and lifetime are upheld by this wrapper's libghostty-vt C ABI usage.
        check(unsafe { bindings::ghostty_render_state_clean(self.handle) })
    }

    /// Read all viewport rows (full frame).
    pub fn frame(&self, terminal: &Terminal) -> Result<Frame> {
        self.read_frame(terminal, false)
    }

    /// Read only dirty viewport rows (still includes cursor/colors/images).
    pub fn dirty_frame(&self, terminal: &Terminal) -> Result<Frame> {
        self.read_frame(terminal, true)
    }

    fn read_frame(&self, terminal: &Terminal, dirty_only: bool) -> Result<Frame> {
        // SAFETY: Callback/FFI pointer provenance and lifetime are upheld by this wrapper's libghostty-vt C ABI usage.
        unsafe {
            let mut cols: u16 = 0;
            let mut rows: u16 = 0;
            let mut dirty_value: bindings::RenderStateDirty::Type = 0;
            check(bindings::ghostty_render_state_get(
                self.handle,
                bindings::RenderStateData::COLS,
                (&mut cols as *mut _) as *mut std::ffi::c_void,
            ))?;
            check(bindings::ghostty_render_state_get(
                self.handle,
                bindings::RenderStateData::ROWS,
                (&mut rows as *mut _) as *mut std::ffi::c_void,
            ))?;
            check(bindings::ghostty_render_state_get(
                self.handle,
                bindings::RenderStateData::DIRTY,
                (&mut dirty_value as *mut _) as *mut std::ffi::c_void,
            ))?;

            let mut raw_cursor = bindings::RenderStateCursor {
                size: size_of::<bindings::RenderStateCursor>(),
                ..Default::default()
            };
            check(bindings::ghostty_render_state_get(
                self.handle,
                bindings::RenderStateData::CURSOR,
                (&mut raw_cursor as *mut _) as *mut std::ffi::c_void,
            ))?;

            let mut raw_colors = bindings::RenderStateColors {
                size: size_of::<bindings::RenderStateColors>(),
                ..Default::default()
            };
            check(bindings::ghostty_render_state_get(
                self.handle,
                bindings::RenderStateData::COLORS,
                (&mut raw_colors as *mut _) as *mut std::ffi::c_void,
            ))?;

            let mut colors = Colors {
                background: raw_colors.background.into(),
                foreground: raw_colors.foreground.into(),
                cursor: raw_colors.cursor.into(),
                cursor_has_value: raw_colors.cursor_has_value,
                palette: [Rgb::default(); 256],
            };
            for (dst, src) in colors.palette.iter_mut().zip(raw_colors.palette.iter()) {
                *dst = (*src).into();
            }

            let cursor = Cursor {
                viewport_has_value: raw_cursor.viewport_has_value,
                viewport_x: raw_cursor.viewport_x,
                viewport_y: raw_cursor.viewport_y,
                wide_tail: raw_cursor.wide_tail,
                visible: raw_cursor.visible,
                blinking: raw_cursor.blinking,
                password_input: raw_cursor.password_input,
                style: match raw_cursor.visual_style {
                    bindings::CursorStyle::BLOCK => CursorStyle::Block,
                    bindings::CursorStyle::UNDERLINE => CursorStyle::Underline,
                    bindings::CursorStyle::BLOCK_HOLLOW => CursorStyle::BlockHollow,
                    _ => CursorStyle::Bar,
                },
            };

            let mut rows_data = Vec::new();
            self.read_rows(&mut rows_data, &colors, dirty_only)?;
            let images = self.read_images()?;
            let mut placements_generation: u64 = 0;
            check(bindings::ghostty_render_state_get(
                self.handle,
                bindings::RenderStateData::IMAGE_PLACEMENTS_GENERATION,
                (&mut placements_generation as *mut _) as *mut std::ffi::c_void,
            ))?;

            let _ = terminal;
            Ok(Frame {
                cols,
                rows,
                dirty: Dirty::from_raw(dirty_value),
                cursor,
                colors,
                rows_data,
                images,
                image_placements_generation: placements_generation,
            })
        }
    }

    unsafe fn read_rows(
        &self,
        out: &mut Vec<Row>,
        colors: &Colors,
        dirty_only: bool,
    ) -> Result<()> {
        let mut row_iter = ptr::null_mut();
        // SAFETY: Callback/FFI pointer provenance and lifetime are upheld by this wrapper's libghostty-vt C ABI usage.
        check(unsafe {
            bindings::ghostty_render_state_row_iterator_new(ptr::null(), &mut row_iter)
        })?;
        let _row_guard = HandleGuard {
            handle: row_iter,
            // SAFETY: Callback/FFI pointer provenance and lifetime are upheld by this wrapper's libghostty-vt C ABI usage.
            free: |h| unsafe { bindings::ghostty_render_state_row_iterator_free(h) },
        };
        // SAFETY: Callback/FFI pointer provenance and lifetime are upheld by this wrapper's libghostty-vt C ABI usage.
        check(unsafe {
            bindings::ghostty_render_state_get(
                self.handle,
                bindings::RenderStateData::ROW_ITERATOR,
                (&mut row_iter as *mut _) as *mut std::ffi::c_void,
            )
        })?;

        let mut cells = ptr::null_mut();
        // SAFETY: Callback/FFI pointer provenance and lifetime are upheld by this wrapper's libghostty-vt C ABI usage.
        check(unsafe { bindings::ghostty_render_state_row_cells_new(ptr::null(), &mut cells) })?;
        let _cells_guard = HandleGuard {
            handle: cells,
            // SAFETY: Callback/FFI pointer provenance and lifetime are upheld by this wrapper's libghostty-vt C ABI usage.
            free: |h| unsafe { bindings::ghostty_render_state_row_cells_free(h) },
        };

        loop {
            let has_row = if dirty_only {
                let mut y: u16 = 0;
                // SAFETY: Callback/FFI pointer provenance and lifetime are upheld by this wrapper's libghostty-vt C ABI usage.
                let more = unsafe {
                    bindings::ghostty_render_state_row_iterator_next_dirty(row_iter, &mut y)
                };
                if more {
                    // The y is read below from VIEWPORT_Y; keep iteration going.
                    true
                } else {
                    false
                }
            } else {
                // SAFETY: Callback/FFI pointer provenance and lifetime are upheld by this wrapper's libghostty-vt C ABI usage.
                unsafe { bindings::ghostty_render_state_row_iterator_next(row_iter) }
            };
            if !has_row {
                break;
            }

            let mut row_y: i32 = 0;
            // SAFETY: Callback/FFI pointer provenance and lifetime are upheld by this wrapper's libghostty-vt C ABI usage.
            check(unsafe {
                bindings::ghostty_render_state_row_get(
                    row_iter,
                    bindings::RenderStateRowData::VIEWPORT_Y,
                    (&mut row_y as *mut _) as *mut std::ffi::c_void,
                )
            })?;

            let mut dirty_flag = false;
            // SAFETY: Callback/FFI pointer provenance and lifetime are upheld by this wrapper's libghostty-vt C ABI usage.
            check(unsafe {
                bindings::ghostty_render_state_row_get(
                    row_iter,
                    bindings::RenderStateRowData::DIRTY,
                    (&mut dirty_flag as *mut _) as *mut std::ffi::c_void,
                )
            })?;

            let mut selection = bindings::RenderStateRowSelection {
                size: size_of::<bindings::RenderStateRowSelection>(),
                ..Default::default()
            };
            // SAFETY: Callback/FFI pointer provenance and lifetime are upheld by this wrapper's libghostty-vt C ABI usage.
            let sel_result = unsafe {
                bindings::ghostty_render_state_row_get(
                    row_iter,
                    bindings::RenderStateRowData::SELECTION,
                    (&mut selection as *mut _) as *mut std::ffi::c_void,
                )
            };
            let selection_range = if sel_result == bindings::Result::SUCCESS {
                Some((selection.start_x, selection.end_x))
            } else {
                None
            };

            // SAFETY: Callback/FFI pointer provenance and lifetime are upheld by this wrapper's libghostty-vt C ABI usage.
            check(unsafe {
                bindings::ghostty_render_state_row_get(
                    row_iter,
                    bindings::RenderStateRowData::CELLS,
                    (&mut cells as *mut _) as *mut std::ffi::c_void,
                )
            })?;

            let mut row_cells = Vec::new();
            let mut x: u16 = 0;
            // SAFETY: Callback/FFI pointer provenance and lifetime are upheld by this wrapper's libghostty-vt C ABI usage.
            while unsafe { bindings::ghostty_render_state_row_cells_next(cells) } {
                let mut grapheme_len: u32 = 0;
                // SAFETY: Callback/FFI pointer provenance and lifetime are upheld by this wrapper's libghostty-vt C ABI usage.
                check(unsafe {
                    bindings::ghostty_render_state_row_cells_get(
                        cells,
                        bindings::RenderStateRowCellsData::GRAPHEMES_LEN,
                        (&mut grapheme_len as *mut _) as *mut std::ffi::c_void,
                    )
                })?;
                let text = if grapheme_len == 0 {
                    String::new()
                } else {
                    read_grapheme(cells, grapheme_len as usize)?
                };

                let mut style = bindings::Style::default();
                // SAFETY: Callback/FFI pointer provenance and lifetime are upheld by this wrapper's libghostty-vt C ABI usage.
                check(unsafe {
                    bindings::ghostty_render_state_row_cells_get(
                        cells,
                        bindings::RenderStateRowCellsData::STYLE,
                        (&mut style as *mut _) as *mut std::ffi::c_void,
                    )
                })?;

                let mut fg = bindings::ColorRgb::default();
                // SAFETY: Callback/FFI pointer provenance and lifetime are upheld by this wrapper's libghostty-vt C ABI usage.
                let fg_result = unsafe {
                    bindings::ghostty_render_state_row_cells_get(
                        cells,
                        bindings::RenderStateRowCellsData::FG_COLOR,
                        (&mut fg as *mut _) as *mut std::ffi::c_void,
                    )
                };
                let fg = if fg_result == bindings::Result::SUCCESS {
                    fg.into()
                } else {
                    colors.foreground
                };

                let mut bg = bindings::ColorRgb::default();
                // SAFETY: Callback/FFI pointer provenance and lifetime are upheld by this wrapper's libghostty-vt C ABI usage.
                let bg_result = unsafe {
                    bindings::ghostty_render_state_row_cells_get(
                        cells,
                        bindings::RenderStateRowCellsData::BG_COLOR,
                        (&mut bg as *mut _) as *mut std::ffi::c_void,
                    )
                };
                let bg = if bg_result == bindings::Result::SUCCESS {
                    bg.into()
                } else {
                    colors.background
                };

                let underline_color = match style.underline_color.tag as u32 {
                    bindings::StyleColorTag::RGB => {
                        // SAFETY: Callback/FFI pointer provenance and lifetime are upheld by this wrapper's libghostty-vt C ABI usage.
                        Some(unsafe { style.underline_color.value.rgb }.into())
                    },
                    bindings::StyleColorTag::PALETTE => {
                        // SAFETY: Callback/FFI pointer provenance and lifetime are upheld by this wrapper's libghostty-vt C ABI usage.
                        let index = unsafe { style.underline_color.value.palette } as usize;
                        Some(colors.palette[index])
                    },
                    _ => None,
                };

                let selected = selection_range.is_some_and(|(start, end)| x >= start && x <= end);

                row_cells.push(Cell {
                    text,
                    flags: style.flags,
                    fg,
                    bg,
                    underline_color,
                    selected,
                });
                x = x.saturating_add(1);
            }

            out.push(Row {
                y: row_y,
                cells: row_cells,
                selection: selection_range,
                dirty: dirty_flag,
            });
        }

        let _ = colors;
        Ok(())
    }

    unsafe fn read_images(&self) -> Result<Vec<ImagePlacement>> {
        let mut iterator = ptr::null_mut();
        // SAFETY: Callback/FFI pointer provenance and lifetime are upheld by this wrapper's libghostty-vt C ABI usage.
        check(unsafe {
            bindings::ghostty_render_state_image_iterator_new(ptr::null(), &mut iterator)
        })?;
        let _guard = HandleGuard {
            handle: iterator,
            // SAFETY: Callback/FFI pointer provenance and lifetime are upheld by this wrapper's libghostty-vt C ABI usage.
            free: |h| unsafe { bindings::ghostty_render_state_image_iterator_free(h) },
        };
        // SAFETY: Callback/FFI pointer provenance and lifetime are upheld by this wrapper's libghostty-vt C ABI usage.
        check(unsafe {
            bindings::ghostty_render_state_get(
                self.handle,
                bindings::RenderStateData::IMAGE_ITERATOR,
                (&mut iterator as *mut _) as *mut std::ffi::c_void,
            )
        })?;

        let mut out = Vec::new();
        // SAFETY: Callback/FFI pointer provenance and lifetime are upheld by this wrapper's libghostty-vt C ABI usage.
        while unsafe { bindings::ghostty_render_state_image_iterator_next(iterator) } {
            let protocol = image_u32(iterator, bindings::RenderStateImageData::PROTOCOL)?;
            if protocol != bindings::ImageProtocol::KITTY {
                continue;
            }
            let image_id = image_u32(iterator, bindings::RenderStateImageData::IMAGE_ID)?;
            let image_generation =
                image_u64(iterator, bindings::RenderStateImageData::IMAGE_GENERATION)?;
            let layer = image_u32(iterator, bindings::RenderStateImageData::LAYER)?;
            let z = image_i32(iterator, bindings::RenderStateImageData::Z)?;
            let viewport_col = image_i32(iterator, bindings::RenderStateImageData::VIEWPORT_COL)?;
            let viewport_row = image_i32(iterator, bindings::RenderStateImageData::VIEWPORT_ROW)?;
            let grid_cols = image_u32(iterator, bindings::RenderStateImageData::GRID_COLS)?;
            let grid_rows = image_u32(iterator, bindings::RenderStateImageData::GRID_ROWS)?;
            let cell_offset_x = image_u32(iterator, bindings::RenderStateImageData::CELL_OFFSET_X)?;
            let cell_offset_y = image_u32(iterator, bindings::RenderStateImageData::CELL_OFFSET_Y)?;
            let pixel_width = image_u32(iterator, bindings::RenderStateImageData::PIXEL_WIDTH)?;
            let pixel_height = image_u32(iterator, bindings::RenderStateImageData::PIXEL_HEIGHT)?;
            let source_x = image_u32(iterator, bindings::RenderStateImageData::SOURCE_X)?;
            let source_y = image_u32(iterator, bindings::RenderStateImageData::SOURCE_Y)?;
            let source_width = image_u32(iterator, bindings::RenderStateImageData::SOURCE_WIDTH)?;
            let source_height = image_u32(iterator, bindings::RenderStateImageData::SOURCE_HEIGHT)?;
            let kitty_placement_id =
                image_u32(iterator, bindings::RenderStateImageData::KITTY_PLACEMENT_ID)?;
            let kitty_kind = image_u32(iterator, bindings::RenderStateImageData::KITTY_KIND)?;

            out.push(ImagePlacement {
                protocol,
                image_id,
                image_generation,
                layer,
                z,
                viewport_col,
                viewport_row,
                grid_cols,
                grid_rows,
                cell_offset_x,
                cell_offset_y,
                pixel_width,
                pixel_height,
                source_x,
                source_y,
                source_width,
                source_height,
                kitty_placement_id,
                kitty_kind,
            });
        }
        Ok(out)
    }
}

impl Drop for RenderState {
    fn drop(&mut self) {
        // SAFETY: handle is owned by this render state and freed once.
        unsafe { bindings::ghostty_render_state_free(self.handle) };
    }
}

fn read_grapheme(cells: bindings::RenderStateRowCells, length: usize) -> Result<String> {
    let mut codepoints = vec![0u32; length];
    let mut buffer =
        bindings::CodepointBuffer { ptr: codepoints.as_mut_ptr(), cap: length, len: 0 };
    // SAFETY: Callback/FFI pointer provenance and lifetime are upheld by this wrapper's libghostty-vt C ABI usage.
    let result = unsafe {
        bindings::ghostty_render_state_row_cells_get(
            cells,
            bindings::RenderStateRowCellsData::GRAPHEMES_BUF,
            (&mut buffer as *mut _) as *mut std::ffi::c_void,
        )
    };
    if result == bindings::Result::OUT_OF_SPACE && buffer.len > length {
        codepoints.resize(buffer.len, 0);
        buffer.ptr = codepoints.as_mut_ptr();
        buffer.cap = buffer.len;
        // SAFETY: Callback/FFI pointer provenance and lifetime are upheld by this wrapper's libghostty-vt C ABI usage.
        check(unsafe {
            bindings::ghostty_render_state_row_cells_get(
                cells,
                bindings::RenderStateRowCellsData::GRAPHEMES_BUF,
                (&mut buffer as *mut _) as *mut std::ffi::c_void,
            )
        })?;
    } else {
        check(result)?;
    }
    let used = buffer.len.min(buffer.cap);
    Ok(codepoints[..used].iter().filter_map(|&cp| char::from_u32(cp)).collect())
}

fn image_u32(
    iterator: bindings::RenderStateImageIterator,
    key: bindings::RenderStateImageData::Type,
) -> Result<u32> {
    let mut value = 0u32;
    // SAFETY: Callback/FFI pointer provenance and lifetime are upheld by this wrapper's libghostty-vt C ABI usage.
    check(unsafe {
        bindings::ghostty_render_state_image_get(
            iterator,
            key,
            (&mut value as *mut _) as *mut std::ffi::c_void,
        )
    })?;
    Ok(value)
}

fn image_u64(
    iterator: bindings::RenderStateImageIterator,
    key: bindings::RenderStateImageData::Type,
) -> Result<u64> {
    let mut value = 0u64;
    // SAFETY: Callback/FFI pointer provenance and lifetime are upheld by this wrapper's libghostty-vt C ABI usage.
    check(unsafe {
        bindings::ghostty_render_state_image_get(
            iterator,
            key,
            (&mut value as *mut _) as *mut std::ffi::c_void,
        )
    })?;
    Ok(value)
}

fn image_i32(
    iterator: bindings::RenderStateImageIterator,
    key: bindings::RenderStateImageData::Type,
) -> Result<i32> {
    let mut value = 0i32;
    // SAFETY: Callback/FFI pointer provenance and lifetime are upheld by this wrapper's libghostty-vt C ABI usage.
    check(unsafe {
        bindings::ghostty_render_state_image_get(
            iterator,
            key,
            (&mut value as *mut _) as *mut std::ffi::c_void,
        )
    })?;
    Ok(value)
}

#[allow(dead_code)]
fn _assert_opaque_pointers(_: *const c_void) {}
