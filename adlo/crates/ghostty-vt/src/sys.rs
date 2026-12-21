use std::ffi::{CStr, c_void};
use std::io::Cursor;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::OnceLock;

use crate::bindings;
use crate::error::{Error, Result, check};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuildInfo {
    pub major: usize,
    pub minor: usize,
    pub patch: usize,
    pub version: String,
    pub simd: bool,
    pub kitty_graphics: bool,
}

static INIT: OnceLock<Result<()>> = OnceLock::new();

/// Initialize process-global libghostty-vt hooks (currently the PNG decoder).
/// Must be called before creating terminals; repeated calls are idempotent.
pub fn init() -> Result<()> {
    INIT.get_or_init(|| {
        // SAFETY: SysOption::DECODE_PNG expects a function pointer value
        // passed directly as void*; it is process-global and set before any
        // terminal is created on this thread/process.
        unsafe {
            let decoder = decode_png as *const () as *const c_void;
            check(bindings::ghostty_sys_set(
                bindings::SysOption::GHOSTTY_SYS_OPT_DECODE_PNG,
                decoder,
            ))
        }
    })
    .clone()
}

/// Query the version string reported by the loaded DLL.
pub fn version() -> String {
    // SAFETY: returns a static NUL-terminated string owned by the loaded library.
    unsafe { CStr::from_ptr(bindings::ghostty_version()).to_string_lossy().into_owned() }
}

pub fn build_info() -> Result<BuildInfo> {
    let mut major = 0usize;
    let mut minor = 0usize;
    let mut patch = 0usize;
    let mut version = bindings::String::default();
    let mut simd = false;
    let mut kitty_graphics = false;

    // SAFETY: each out pointer matches the documented C type for its key.
    unsafe {
        check(bindings::ghostty_build_info(
            bindings::BuildInfo::VERSION_MAJOR,
            (&mut major as *mut usize).cast(),
        ))?;
        check(bindings::ghostty_build_info(
            bindings::BuildInfo::VERSION_MINOR,
            (&mut minor as *mut usize).cast(),
        ))?;
        check(bindings::ghostty_build_info(
            bindings::BuildInfo::VERSION_PATCH,
            (&mut patch as *mut usize).cast(),
        ))?;
        check(bindings::ghostty_build_info(
            bindings::BuildInfo::VERSION_STRING,
            (&mut version as *mut bindings::String).cast(),
        ))?;
        check(bindings::ghostty_build_info(
            bindings::BuildInfo::SIMD,
            (&mut simd as *mut bool).cast(),
        ))?;
        check(bindings::ghostty_build_info(
            bindings::BuildInfo::KITTY_GRAPHICS,
            (&mut kitty_graphics as *mut bool).cast(),
        ))?;
    }

    Ok(BuildInfo {
        major,
        minor,
        patch,
        version: // SAFETY: FFI/raw-pointer access follows libghostty-vt contract with valid handle or pointer/length supplied by the caller.
// SAFETY: Callback/FFI pointer provenance and lifetime are upheld by this wrapper's libghostty-vt C ABI usage.
unsafe { string_from_raw(version) },
        simd,
        kitty_graphics,
    })
}

pub(crate) unsafe fn string_from_raw(value: bindings::String) -> String {
    if value.ptr.is_null() || value.len == 0 {
        return String::new();
    }
    // SAFETY: caller guarantees the borrowed string is valid for this read.
    let bytes = // SAFETY: FFI/raw-pointer access follows libghostty-vt contract with valid handle or pointer/length supplied by the caller.
// SAFETY: Callback/FFI pointer provenance and lifetime are upheld by this wrapper's libghostty-vt C ABI usage.
unsafe { std::slice::from_raw_parts(value.ptr, value.len) };
    String::from_utf8_lossy(bytes).into_owned()
}

fn decode_png_bytes(bytes: &[u8]) -> std::result::Result<(u32, u32, Vec<u8>), String> {
    let mut decoder = png::Decoder::new(Cursor::new(bytes));
    decoder.set_transformations(
        png::Transformations::normalize_to_color8() | png::Transformations::ALPHA,
    );
    let mut reader = decoder.read_info().map_err(|e| e.to_string())?;
    let mut buf = vec![0u8; reader.output_buffer_size().ok_or("missing output buffer size")?];
    let info = reader.next_frame(&mut buf).map_err(|e| e.to_string())?;
    let input = &buf[..info.buffer_size()];
    if info.bit_depth != png::BitDepth::Eight {
        return Err(format!("unsupported bit depth after normalization: {:?}", info.bit_depth));
    }
    let pixels = info.width as usize * info.height as usize;
    let rgba = match info.color_type {
        png::ColorType::Rgba => {
            if input.len() != pixels * 4 {
                return Err("invalid RGBA buffer length".into());
            }
            input.to_vec()
        },
        png::ColorType::Rgb => {
            if input.len() != pixels * 3 {
                return Err("invalid RGB buffer length".into());
            }
            let mut out = Vec::with_capacity(pixels * 4);
            for px in input.chunks_exact(3) {
                out.extend_from_slice(&[px[0], px[1], px[2], 255]);
            }
            out
        },
        png::ColorType::GrayscaleAlpha => {
            if input.len() != pixels * 2 {
                return Err("invalid grayscale+alpha buffer length".into());
            }
            let mut out = Vec::with_capacity(pixels * 4);
            for px in input.chunks_exact(2) {
                out.extend_from_slice(&[px[0], px[0], px[0], px[1]]);
            }
            out
        },
        png::ColorType::Grayscale => {
            if input.len() != pixels {
                return Err("invalid grayscale buffer length".into());
            }
            let mut out = Vec::with_capacity(pixels * 4);
            for &v in input {
                out.extend_from_slice(&[v, v, v, 255]);
            }
            out
        },
        other => return Err(format!("unsupported PNG color type: {other:?}")),
    };
    Ok((info.width, info.height, rgba))
}

unsafe extern "C" fn decode_png(
    _userdata: *mut c_void,
    allocator: *const bindings::Allocator,
    data: *const u8,
    data_len: usize,
    out: *mut bindings::SysImage,
) -> bool {
    if data.is_null() || out.is_null() {
        return false;
    }
    // SAFETY: the library passes a valid byte slice for the callback duration.
    let bytes = // SAFETY: FFI/raw-pointer access follows libghostty-vt contract with valid handle or pointer/length supplied by the caller.
// SAFETY: Callback/FFI pointer provenance and lifetime are upheld by this wrapper's libghostty-vt C ABI usage.
unsafe { std::slice::from_raw_parts(data, data_len) };
    let decoded = catch_unwind(AssertUnwindSafe(|| decode_png_bytes(bytes)));
    let Ok(Ok((width, height, rgba))) = decoded else {
        if let Ok(Err(message)) = decoded {
            tracing::warn!(%message, "libghostty-vt PNG decode failed");
        }
        return false;
    };

    // SAFETY: ghostty_alloc returns memory owned by the library allocator;
    // it must be freed by the library with the same allocator and length.
    unsafe {
        let pixels = bindings::ghostty_alloc(allocator, rgba.len());
        if pixels.is_null() {
            return false;
        }
        std::ptr::copy_nonoverlapping(rgba.as_ptr(), pixels, rgba.len());
        *out = bindings::SysImage { width, height, data: pixels, data_len: rgba.len() };
    }
    true
}

/// Decode helper exposed for tests and callers that need pure RGBA decoding.
pub fn decode_png_rgba(bytes: &[u8]) -> Result<(u32, u32, Vec<u8>)> {
    decode_png_bytes(bytes).map_err(Error::Png)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_and_build_info_match_pinned_release() {
        assert_eq!(version(), "1.1.0");
        let info = build_info().expect("build info");
        assert_eq!((info.major, info.minor, info.patch), (1, 1, 0));
        assert!(info.version.starts_with("1.1.0"));
        assert!(info.kitty_graphics);
    }
}
