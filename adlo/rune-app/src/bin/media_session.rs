//! SMTC helper process for Adlo Rune (Windows only).
//!
//! Reads JSON lines from stdin:
//!   {"cmd":"update","title":"...","status":"playing|paused|stopped","positionMs":0,"durationMs":null}
//!   {"cmd":"clear"}
//! Emits JSON lines on stdout for system media card button presses:
//!   {"command":"play"} / {"command":"pause"} / {"command":"stop"}

#[cfg_attr(not(windows), allow(dead_code))]
#[path = "../media_ticks.rs"]
mod media_ticks;

fn main() {
    #[cfg(windows)]
    windows_main();
    #[cfg(not(windows))]
    {
        eprintln!("adlo-media-session: only supported on Windows");
        std::process::exit(1);
    }
}

#[cfg(windows)]
fn windows_main() {
    use std::io::{BufRead, Write};
    use std::sync::{Arc, Mutex};

    use windows::Foundation::{TimeSpan, TypedEventHandler};
    use windows::Media::{
        MediaPlaybackStatus, MediaPlaybackType, SystemMediaTransportControls,
        SystemMediaTransportControlsButton, SystemMediaTransportControlsButtonPressedEventArgs,
        SystemMediaTransportControlsTimelineProperties,
    };
    use windows::Win32::System::WinRT::{
        ISystemMediaTransportControlsInterop, RO_INIT_MULTITHREADED, RoGetActivationFactory,
        RoInitialize,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DestroyWindow, WINDOW_EX_STYLE, WS_OVERLAPPED,
    };
    use windows::core::{HSTRING, w};

    const CLASS_NAME: &str = "Windows.Media.SystemMediaTransportControls";

    // SAFETY: helper process owns this thread; WinRT requires an initialized apartment.
    let _ = unsafe { RoInitialize(RO_INIT_MULTITHREADED) };
    // SAFETY: creates a private hidden STATIC window owned by this helper thread; all arguments are valid constants/nulls.
    let hwnd = match unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE(0),
            w!("STATIC"),
            w!("AdloMediaSession"),
            WS_OVERLAPPED,
            0,
            0,
            1,
            1,
            None,
            None,
            None,
            None,
        )
    } {
        Ok(hwnd) => hwnd,
        Err(error) => {
            eprintln!("CreateWindowExW: {error}");
            std::process::exit(1);
        },
    };
    let controls: Result<SystemMediaTransportControls, String> = (|| -> Result<_, String> {
        let interop: ISystemMediaTransportControlsInterop = {
            // SAFETY: CLASS_NAME is a constant WinRT class string and the factory is scoped to this thread.
            unsafe { RoGetActivationFactory(&HSTRING::from(CLASS_NAME)) }
        }
        .map_err(|e| format!("RoGetActivationFactory: {e}"))?;
        let controls: SystemMediaTransportControls = {
            // SAFETY: hwnd is a live window created above on this same initialized WinRT thread.
            unsafe { interop.GetForWindow(hwnd) }
        }
        .map_err(|e| format!("GetForWindow: {e}"))?;
        controls.SetIsPlayEnabled(true).map_err(|e| e.to_string())?;
        controls.SetIsPauseEnabled(true).map_err(|e| e.to_string())?;
        controls.SetIsStopEnabled(true).map_err(|e| e.to_string())?;
        controls.SetIsNextEnabled(false).map_err(|e| e.to_string())?;
        controls.SetIsPreviousEnabled(false).map_err(|e| e.to_string())?;
        Ok(controls)
    })();
    let controls = match controls {
        Ok(controls) => controls,
        Err(error) => {
            eprintln!("{error}");
            std::process::exit(1);
        },
    };
    let out_lock = Arc::new(Mutex::new(()));
    let handler_out = Arc::clone(&out_lock);
    let handler = TypedEventHandler::<
        SystemMediaTransportControls,
        SystemMediaTransportControlsButtonPressedEventArgs,
    >::new(move |_sender, args| {
        let button = args.as_ref().and_then(|args| args.Button().ok());
        let command = match button {
            Some(SystemMediaTransportControlsButton::Play) => Some("play"),
            Some(SystemMediaTransportControlsButton::Pause) => Some("pause"),
            Some(SystemMediaTransportControlsButton::Stop) => Some("stop"),
            _ => None,
        };
        if let Some(command) = command
            && let Ok(_guard) = handler_out.lock()
        {
            println!("{{\"command\":\"{command}\"}}");
            let _ = std::io::stdout().flush();
        }
        Ok(())
    });
    let _ = controls.ButtonPressed(&handler);

    let stdin = std::io::stdin();
    let mut last_title: Option<String> = None;
    for line in stdin.lock().lines() {
        let Ok(line) = line else { break };
        let Ok(value) = serde_json::from_str::<serde_json::Value>(&line) else { continue };
        match value.get("cmd").and_then(|v| v.as_str()).unwrap_or("") {
            "clear" => {
                let _ = controls.SetPlaybackStatus(MediaPlaybackStatus::Stopped);
                let _ = controls.SetIsEnabled(false);
                last_title = None;
            },
            "update" => {
                let title = value.get("title").and_then(|v| v.as_str()).unwrap_or("").to_string();
                let status = match value.get("status").and_then(|v| v.as_str()).unwrap_or("stopped")
                {
                    "playing" => MediaPlaybackStatus::Playing,
                    "paused" => MediaPlaybackStatus::Paused,
                    _ => MediaPlaybackStatus::Stopped,
                };
                let _ = controls.SetIsEnabled(true);
                let _ = controls.SetPlaybackStatus(status);
                if last_title.as_deref() != Some(title.as_str())
                    && let Ok(updater) = controls.DisplayUpdater()
                {
                    let _ = updater.SetType(MediaPlaybackType::Music);
                    if let Ok(music) = updater.MusicProperties() {
                        let _ = music.SetTitle(&HSTRING::from(title.as_str()));
                    }
                    let _ = updater.Update();
                    last_title = Some(title);
                }
                if let (Some(position), Some(duration)) = (
                    value.get("positionMs").and_then(|v| v.as_f64()),
                    value.get("durationMs").and_then(|v| v.as_f64()),
                ) && duration.is_finite()
                    && duration > 0.0
                    && let Ok(props) = SystemMediaTransportControlsTimelineProperties::new()
                {
                    let start = TimeSpan { Duration: 0 };
                    let end = TimeSpan { Duration: media_ticks::ticks_from_ms(duration) };
                    let position =
                        TimeSpan { Duration: media_ticks::ticks_from_ms(position.min(duration)) };
                    let _ = props.SetStartTime(start);
                    let _ = props.SetMinSeekTime(start);
                    let _ = props.SetEndTime(end);
                    let _ = props.SetMaxSeekTime(end);
                    let _ = props.SetPosition(position);
                    let _ = controls.UpdateTimelineProperties(&props);
                }
            },
            _ => {},
        }
    }
    // SAFETY: hwnd was created on this thread and is destroyed exactly once on helper shutdown.
    let _ = unsafe { DestroyWindow(hwnd) };
}
