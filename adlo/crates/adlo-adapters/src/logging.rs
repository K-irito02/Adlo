//! Small file logger with level filtering and credential redaction.

use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU8, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

/// Log severity ordered from most to least severe.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum LogLevel {
    Error = 0,
    Warn = 1,
    Info = 2,
    Debug = 3,
}

impl LogLevel {
    pub fn parse(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "error" => Self::Error,
            "warn" | "warning" => Self::Warn,
            "debug" | "trace" => Self::Debug,
            _ => Self::Info,
        }
    }
}

/// Redact credentials and the current user's home prefix from log text.
pub fn redact(input: &str) -> String {
    let mut out = input.to_string();
    for key in [
        "token",
        "access_token",
        "api_key",
        "apikey",
        "password",
        "secret",
        "authorization",
    ] {
        out = redact_parameter(&out, key);
    }
    out = redact_bearer(&out);
    if let Some(home) = dirs::home_dir() {
        let home = home.to_string_lossy();
        if home.len() > 2 {
            for variant in [home.to_string(), home.replace('\\', "/")] {
                out = out.replace(&variant, "~");
            }
        }
    }
    out
}

fn redact_parameter(input: &str, key: &str) -> String {
    let lower = input.to_ascii_lowercase();
    let mut out = String::with_capacity(input.len());
    let mut cursor = 0;
    let mut search = 0;
    while let Some(offset) = lower[search..].find(key) {
        let start = search + offset;
        if !input[start + key.len()..].starts_with('=') {
            search = start + key.len();
            continue;
        }
        let eq = start + key.len();
        let prefix_ok = start == 0
            || !lower.as_bytes()[start - 1].is_ascii_alphanumeric()
                && lower.as_bytes()[start - 1] != b'_';
        if !prefix_ok {
            search = start + key.len();
            continue;
        }
        let value_start = eq + 1;
        let value_end = input[value_start..]
            .find(['&', ' ', ',', ';', '"', '\''])
            .map(|offset| value_start + offset)
            .unwrap_or(input.len());
        out.push_str(&input[cursor..value_start]);
        out.push_str("[REDACTED]");
        cursor = value_end;
        search = value_end;
    }
    if cursor == 0 {
        return input.to_string();
    }
    out.push_str(&input[cursor..]);
    out
}

fn redact_bearer(input: &str) -> String {
    let lower = input.to_ascii_lowercase();
    let mut out = String::with_capacity(input.len());
    let mut cursor = 0;
    let mut search = 0;
    while let Some(offset) = lower[search..].find("bearer ") {
        let start = search + offset;
        let value_start = start + "bearer ".len();
        let value_end = input[value_start..]
            .find(|c: char| c.is_whitespace() || c == '"' || c == '\'')
            .map(|offset| value_start + offset)
            .unwrap_or(input.len());
        out.push_str(&input[cursor..value_start]);
        out.push_str("[REDACTED]");
        cursor = value_end;
        search = value_end;
    }
    if cursor == 0 {
        return input.to_string();
    }
    out.push_str(&input[cursor..]);
    out
}

fn level_code(level: LogLevel) -> u8 {
    match level {
        LogLevel::Error => 0,
        LogLevel::Warn => 1,
        LogLevel::Info => 2,
        LogLevel::Debug => 3,
    }
}

fn code_level(code: u8) -> LogLevel {
    match code {
        0 => LogLevel::Error,
        1 => LogLevel::Warn,
        2 => LogLevel::Info,
        _ => LogLevel::Debug,
    }
}

/// Append-only log file shared by server components.
pub struct LogSink {
    path: PathBuf,
    level: AtomicU8,
    file: Mutex<File>,
}

impl LogSink {
    /// Open or create `<log_dir>/adlo-server.log`.
    pub fn new(log_dir: &Path, level: LogLevel) -> Result<Self, String> {
        fs::create_dir_all(log_dir)
            .map_err(|error| format!("create {}: {error}", log_dir.display()))?;
        let path = log_dir.join("adlo-server.log");
        let file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)
            .map_err(|error| format!("open {}: {error}", path.display()))?;
        Ok(Self {
            path,
            level: AtomicU8::new(level_code(level)),
            file: Mutex::new(file),
        })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Current runtime verbosity threshold.
    pub fn level(&self) -> LogLevel {
        code_level(self.level.load(Ordering::Relaxed))
    }

    /// Change the runtime verbosity threshold immediately.
    pub fn set_level(&self, level: LogLevel) {
        self.level.store(level_code(level), Ordering::Relaxed);
    }

    /// Write one redacted line if `level` passes the configured threshold.
    pub fn log(&self, level: LogLevel, target: &str, message: &str) {
        if level > self.level() {
            return;
        }
        let seconds = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_secs())
            .unwrap_or(0);
        let label = match level {
            LogLevel::Error => "error",
            LogLevel::Warn => "warn",
            LogLevel::Info => "info",
            LogLevel::Debug => "debug",
        };
        let line = format!("[{seconds}] {label} {target}: {}\n", redact(message));
        if let Ok(mut file) = self.file.lock() {
            let _ = file.write_all(line.as_bytes());
            let _ = file.flush();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redact_masks_credentials_and_bearer_tokens() {
        let text = "GET /api/v1/health?token=abc123&x=1 Authorization: Bearer sk-live-secret password=hunter2 api_key=xyz";
        let clean = redact(text);
        assert!(!clean.contains("abc123"));
        assert!(!clean.contains("sk-live-secret"));
        assert!(!clean.contains("hunter2"));
        assert!(!clean.contains("xyz"));
        assert!(clean.contains("token=[REDACTED]"));
        assert!(clean.contains("x=1"));
    }

    #[test]
    fn redact_keeps_ordinary_words() {
        assert_eq!(
            redact("server started on http://127.0.0.1:4321"),
            "server started on http://127.0.0.1:4321"
        );
        assert_eq!(redact("tokenizer=on"), "tokenizer=on");
    }

    #[test]
    fn log_level_filters_and_writes_file() {
        let dir = tempfile::tempdir().unwrap();
        let sink = LogSink::new(dir.path(), LogLevel::Info).unwrap();
        sink.log(LogLevel::Debug, "test", "hidden debug detail");
        sink.log(LogLevel::Info, "test", "visible info detail token=abc");
        sink.log(LogLevel::Error, "test", "visible error");
        let body = fs::read_to_string(sink.path()).unwrap();
        assert!(!body.contains("hidden debug"));
        assert!(body.contains("visible info detail"));
        assert!(!body.contains("token=abc"));
        assert!(body.contains("visible error"));

        sink.set_level(LogLevel::Debug);
        assert_eq!(sink.level(), LogLevel::Debug);
        sink.log(LogLevel::Debug, "test", "now visible debug");
        let body = fs::read_to_string(sink.path()).unwrap();
        assert!(body.contains("now visible debug"));
    }
}
