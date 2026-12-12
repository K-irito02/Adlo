//! 窗口外框圆角偏好（Windows 11 DWM）。
//!
//! 应用使用 `decorations: false` 的自绘标题栏，窗口四角由 DWM 决定。
//! 这里显式声明偏好：还原态用系统的小半径（4px），最大化态不圆角。

#[cfg(not(windows))]
pub fn apply(_window: &tauri::Window) {}

#[cfg(windows)]
pub use imp::apply;

#[cfg(windows)]
mod imp {
    use std::ffi::c_void;
    use std::mem::size_of;
    use windows::Win32::Graphics::Dwm::{
        DWM_WINDOW_CORNER_PREFERENCE, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_DONOTROUND,
        DWMWCP_ROUNDSMALL, DwmSetWindowAttribute,
    };

    /// 还原态用系统小半径（4px DIP），最大化态交给方角。
    pub(super) fn corner_preference_for(maximized: bool) -> DWM_WINDOW_CORNER_PREFERENCE {
        if maximized { DWMWCP_DONOTROUND } else { DWMWCP_ROUNDSMALL }
    }

    pub fn apply(window: &tauri::Window) {
        let hwnd = match window.hwnd() {
            Ok(hwnd) => hwnd,
            Err(error) => {
                tracing::warn!(error = %error, "window_shape: main window hwnd unavailable");
                return;
            },
        };
        let maximized = window.is_maximized().unwrap_or(false);
        let preference = corner_preference_for(maximized);
        // SAFETY: `hwnd` 来自当前存活窗口；`preference` 在调用期间存活，
        // 长度参数取 `DWM_WINDOW_CORNER_PREFERENCE` 的 `size_of`。
        let result = unsafe {
            DwmSetWindowAttribute(
                hwnd,
                DWMWA_WINDOW_CORNER_PREFERENCE,
                &preference as *const _ as *const c_void,
                size_of::<DWM_WINDOW_CORNER_PREFERENCE>() as u32,
            )
        };
        if let Err(error) = result {
            tracing::warn!(
                error = %error,
                maximized,
                "window_shape: DwmSetWindowAttribute(corner preference) failed"
            );
        }
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::imp::corner_preference_for;

    #[test]
    fn corner_preference_is_small_when_restored_and_square_when_maximized() {
        assert_eq!(corner_preference_for(false).0, 3); // DWMWCP_ROUNDSMALL
        assert_eq!(corner_preference_for(true).0, 1); // DWMWCP_DONOTROUND
    }
}
