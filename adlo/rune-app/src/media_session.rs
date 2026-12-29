#![cfg_attr(target_arch = "wasm32", allow(dead_code))]
//! System media transport controls bridge (Slice 6).
//!
//! WinRT SMTC requires `unsafe` Win32/WinRT calls, which the Rune library crate
//! forbids; the actual SMTC session lives in the `adlo-media-session` helper
//! binary. This module spawns it lazily and speaks line-delimited JSON over
//! stdin/stdout.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlaybackStatus {
    Playing,
    Paused,
    Stopped,
}

impl PlaybackStatus {
    pub fn id(self) -> &'static str {
        match self {
            Self::Playing => "playing",
            Self::Paused => "paused",
            Self::Stopped => "stopped",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct NowPlaying {
    pub title: String,
    pub status: PlaybackStatus,
    pub position_ms: Option<f64>,
    pub duration_ms: Option<f64>,
}

#[cfg(not(target_arch = "wasm32"))]
mod native {
    use std::io::{BufRead, BufReader, Write};
    use std::process::{Child, ChildStdin, Command, Stdio};
    use std::sync::{Arc, Mutex, OnceLock};

    use super::NowPlaying;

    struct Worker {
        stdin: Option<ChildStdin>,
        commands: Arc<Mutex<Vec<String>>>,
    }

    static WORKER: OnceLock<Mutex<Option<Worker>>> = OnceLock::new();

    fn helper_path() -> Option<std::path::PathBuf> {
        if let Ok(explicit) = std::env::var("ADLO_MEDIA_SESSION_BIN") {
            let path = std::path::PathBuf::from(explicit);
            if path.is_file() {
                return Some(path);
            }
        }
        let name = if cfg!(windows) { "adlo-media-session.exe" } else { "adlo-media-session" };
        let exe = std::env::current_exe().ok()?;
        let sibling = exe.parent()?.join(name);
        if sibling.is_file() {
            return Some(sibling);
        }
        None
    }

    fn spawn_worker() -> Option<Worker> {
        let path = helper_path()?;
        let mut child: Child = Command::new(path)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .ok()?;
        let stdin = child.stdin.take();
        let stdout = child.stdout.take()?;
        let commands = Arc::new(Mutex::new(Vec::new()));
        let commands_for_reader = Arc::clone(&commands);
        std::thread::spawn(move || {
            let reader = BufReader::new(stdout);
            for line in reader.lines().map_while(Result::ok) {
                if let Ok(value) = serde_json::from_str::<serde_json::Value>(&line)
                    && let Some(command) = value.get("command").and_then(|v| v.as_str())
                    && let Ok(mut guard) = commands_for_reader.lock()
                {
                    guard.push(command.to_string());
                }
            }
        });
        // Keep the child alive for the process lifetime by leaking it into a thread.
        std::thread::spawn(move || {
            let _ = child.wait();
        });
        Some(Worker { stdin, commands })
    }

    fn ensure_worker() -> Option<&'static Mutex<Option<Worker>>> {
        let slot = WORKER.get_or_init(|| Mutex::new(None));
        if let Ok(mut guard) = slot.lock()
            && guard.is_none()
        {
            *guard = spawn_worker();
        }
        Some(slot)
    }

    fn send_line(line: &str) -> bool {
        let Some(slot) = ensure_worker() else {
            return false;
        };
        let Ok(mut guard) = slot.lock() else {
            return false;
        };
        let Some(worker) = guard.as_mut() else {
            return false;
        };
        let Some(stdin) = worker.stdin.as_mut() else {
            return false;
        };
        stdin.write_all(line.as_bytes()).is_ok()
            && stdin.write_all(b"\n").is_ok()
            && stdin.flush().is_ok()
    }

    pub fn update(now_playing: NowPlaying) -> bool {
        let payload = serde_json::json!({
            "cmd": "update",
            "title": now_playing.title,
            "status": now_playing.status.id(),
            "positionMs": now_playing.position_ms,
            "durationMs": now_playing.duration_ms,
        });
        send_line(&payload.to_string())
    }

    pub fn clear() -> bool {
        send_line(r#"{"cmd":"clear"}"#)
    }

    pub fn take_commands() -> Vec<String> {
        let Some(slot) = WORKER.get() else {
            return Vec::new();
        };
        let Ok(guard) = slot.lock() else {
            return Vec::new();
        };
        guard
            .as_ref()
            .and_then(|worker| {
                worker.commands.lock().ok().map(|mut cmds| std::mem::take(&mut *cmds))
            })
            .unwrap_or_default()
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub use native::{clear, take_commands, update};

#[cfg(target_arch = "wasm32")]
pub fn update(_now_playing: NowPlaying) -> bool {
    false
}

#[cfg(target_arch = "wasm32")]
pub fn clear() -> bool {
    false
}

#[cfg(target_arch = "wasm32")]
pub fn take_commands() -> Vec<String> {
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ticks_from_ms(milliseconds: f64) -> i64 {
        if !milliseconds.is_finite() || milliseconds <= 0.0 {
            return 0;
        }
        (milliseconds * 10_000.0).round() as i64
    }

    #[test]
    fn ticks_from_ms_converts_and_clamps() {
        assert_eq!(ticks_from_ms(1000.0), 10_000_000);
        assert_eq!(ticks_from_ms(90_000.0), 900_000_000);
        assert_eq!(ticks_from_ms(-5.0), 0);
        assert_eq!(ticks_from_ms(f64::NAN), 0);
        assert_eq!(PlaybackStatus::Playing.id(), "playing");
        assert_eq!(PlaybackStatus::Stopped.id(), "stopped");
    }
}
