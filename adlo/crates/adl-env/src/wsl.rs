//! Windows Subsystem for Linux (WSL) distribution detection.
//!
//! Detection is **manual**: the server only runs [`detect`] when the user
//! explicitly asks for it (terminal settings button, or validating a specific
//! injected WSL profile before selecting/opening it). Nothing here polls or
//! caches — no background scans.

#[cfg(any(windows, test))]
use std::collections::HashMap;
#[cfg(any(windows, test))]
use std::io::Read;
#[cfg(any(windows, test))]
use std::process::{Command, Output, Stdio};
#[cfg(any(windows, test))]
use std::time::{Duration, Instant};

use adl_errors::AppError;
use serde::Serialize;

/// Upper bound for one manual `wsl.exe --list --verbose` invocation.
#[cfg(any(windows, test))]
const WSL_DETECT_TIMEOUT: Duration = Duration::from_secs(5);

#[cfg(any(windows, test))]
#[derive(Debug, PartialEq, Eq)]
enum RunCommandError {
    NotFound,
    Timeout,
    Io(String),
}

/// Run a command with piped output under a hard deadline. On timeout the child
/// is killed so the caller receives a bounded failure instead of hanging.
#[cfg(any(windows, test))]
fn run_command_with_timeout(
    mut command: Command,
    timeout: Duration,
) -> Result<Output, RunCommandError> {
    command.stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = command.spawn().map_err(|error| {
        if error.kind() == std::io::ErrorKind::NotFound {
            RunCommandError::NotFound
        } else {
            RunCommandError::Io(error.to_string())
        }
    })?;
    let stdout_reader = child.stdout.take().map(|mut pipe| {
        std::thread::spawn(move || {
            let mut buffer = Vec::new();
            let _ = pipe.read_to_end(&mut buffer);
            buffer
        })
    });
    let stderr_reader = child.stderr.take().map(|mut pipe| {
        std::thread::spawn(move || {
            let mut buffer = Vec::new();
            let _ = pipe.read_to_end(&mut buffer);
            buffer
        })
    });
    let deadline = Instant::now() + timeout;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => {
                let remaining = deadline.saturating_duration_since(Instant::now());
                if remaining.is_zero() {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(RunCommandError::Timeout);
                }
                std::thread::sleep(Duration::from_millis(10).min(remaining));
            },
            Err(error) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(RunCommandError::Io(error.to_string()));
            },
        }
    };
    let stdout = stdout_reader.and_then(|reader| reader.join().ok()).unwrap_or_default();
    let stderr = stderr_reader.and_then(|reader| reader.join().ok()).unwrap_or_default();
    Ok(Output { status, stdout, stderr })
}

#[cfg(any(windows, test))]
fn is_no_distributions_notice(text: &str) -> bool {
    let lower = text.to_lowercase();
    lower.contains("has no installed distributions")
        || text.contains("没有已安装的分发版")
        || text.contains("沒有已安裝的分發版")
}

/// Map the finished `wsl.exe` process into a detection result. Non-zero exits
/// are errors unless the text is the known localized "no distributions" notice.
#[cfg(any(windows, test))]
fn parse_detect_output(
    success: bool,
    exit_code: Option<i32>,
    text: &str,
) -> Result<WslDetectionResult, String> {
    let distros = parse_wsl_list_output(text);
    if success || is_no_distributions_notice(text) {
        return Ok(WslDetectionResult { supported: true, distros });
    }
    let code = exit_code.map(|value| format!(" (exit code {value})")).unwrap_or_default();
    let detail = text.trim();
    if detail.is_empty() {
        Err(format!("wsl.exe failed{code}"))
    } else {
        Err(format!("wsl.exe failed{code}: {detail}"))
    }
}

/// One installed WSL distribution. `duplicate_count` aggregates repeated
/// `DistributionName` entries returned by `wsl.exe`; WSL itself can only launch
/// a distribution by name, so duplicates are surfaced as a warning instead of
/// pretending they are independently addressable profiles.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WslDistroInfo {
    pub name: String,
    pub version: u32,
    pub is_default: bool,
    pub duplicate_count: u32,
}

/// Result of a manual WSL detection pass.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WslDetectionResult {
    /// False on non-Windows hosts or when `wsl.exe` is not available.
    pub supported: bool,
    pub distros: Vec<WslDistroInfo>,
}

/// Decode `wsl.exe` output. It is UTF-16LE on Windows (with or without a BOM);
/// tests may feed plain UTF-8, which is accepted as well.
#[cfg(any(windows, test))]
fn decode_wsl_output(bytes: &[u8]) -> String {
    if bytes.is_empty() {
        return String::new();
    }
    let has_bom = bytes.starts_with(&[0xff, 0xfe]);
    let odd_zeroes = bytes.iter().skip(1).step_by(2).filter(|&&b| b == 0).count();
    let pairs = bytes.len() / 2;
    let looks_utf16 = has_bom || (pairs > 0 && odd_zeroes * 2 >= pairs);
    if looks_utf16 {
        let start = if has_bom { 2 } else { 0 };
        let units: Vec<u16> = bytes[start..]
            .chunks_exact(2)
            .map(|chunk| u16::from_le_bytes([chunk[0], chunk[1]]))
            .collect();
        String::from_utf16_lossy(&units).trim_start_matches('\u{feff}').to_string()
    } else {
        String::from_utf8_lossy(bytes).into_owned()
    }
}

/// Parse `wsl.exe --list --verbose` text into grouped distribution entries.
/// Header / message lines whose last token is not a version number are skipped.
#[cfg(any(windows, test))]
fn parse_wsl_list_output(text: &str) -> Vec<WslDistroInfo> {
    let cleaned = text.replace('\0', "");
    let mut order: Vec<String> = Vec::new();
    let mut groups: HashMap<String, WslDistroInfo> = HashMap::new();
    for raw_line in cleaned.lines() {
        let trimmed = raw_line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let (is_default, rest) = match trimmed.strip_prefix('*') {
            Some(rest) => (true, rest.trim_start()),
            None => (false, trimmed),
        };
        let tokens: Vec<&str> = rest.split_whitespace().collect();
        if tokens.len() < 3 {
            continue;
        }
        let Some(version) = tokens[tokens.len() - 1].parse::<u32>().ok() else {
            continue;
        };
        // NAME can contain spaces; STATE is the single token before VERSION.
        let name = tokens[..tokens.len() - 2].join(" ");
        if name.is_empty() {
            continue;
        }
        if let Some(existing) = groups.get_mut(&name) {
            existing.duplicate_count += 1;
            existing.is_default |= is_default;
            continue;
        }
        order.push(name.clone());
        groups
            .insert(name.clone(), WslDistroInfo { name, version, is_default, duplicate_count: 1 });
    }
    order.into_iter().filter_map(|name| groups.remove(&name)).collect()
}

/// Run `wsl.exe --list --verbose` synchronously. Callers run this inside
/// `spawn_blocking` (server handler) or off the UI thread.
pub fn detect() -> Result<WslDetectionResult, AppError> {
    #[cfg(not(windows))]
    {
        Ok(WslDetectionResult { supported: false, distros: Vec::new() })
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;

        let mut command = Command::new("wsl.exe");
        command.arg("--list").arg("--verbose");
        command.creation_flags(CREATE_NO_WINDOW);
        let output = match run_command_with_timeout(command, WSL_DETECT_TIMEOUT) {
            Ok(output) => output,
            Err(RunCommandError::NotFound) => {
                return Ok(WslDetectionResult { supported: false, distros: Vec::new() });
            },
            Err(RunCommandError::Timeout) => {
                return Err(AppError::Internal(format!(
                    "wsl.exe detection timed out after {}s",
                    WSL_DETECT_TIMEOUT.as_secs()
                )));
            },
            Err(RunCommandError::Io(message)) => {
                return Err(AppError::Internal(format!("failed to run wsl.exe: {message}")));
            },
        };
        let mut text = decode_wsl_output(&output.stdout);
        let stderr = decode_wsl_output(&output.stderr);
        if !stderr.trim().is_empty() {
            if !text.is_empty() {
                text.push('\n');
            }
            text.push_str(&stderr);
        }
        parse_detect_output(output.status.success(), output.status.code(), &text)
            .map_err(|message| AppError::Internal(format!("wsl.exe detection failed: {message}")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_output() -> String {
        [
            "  NAME            STATE           VERSION",
            "* Ubuntu-26.04    Stopped         2",
            "  Debian          Running         1",
            "",
        ]
        .join("\r\n") // hygiene-allow: wsl.exe --list --verbose fixture uses CRLF
    }

    #[test]
    fn parses_name_state_version_and_default_marker() {
        let distros = parse_wsl_list_output(&sample_output());
        assert_eq!(
            distros,
            vec![
                WslDistroInfo {
                    name: "Ubuntu-26.04".into(),
                    version: 2,
                    is_default: true,
                    duplicate_count: 1,
                },
                WslDistroInfo {
                    name: "Debian".into(),
                    version: 1,
                    is_default: false,
                    duplicate_count: 1,
                },
            ]
        );
    }

    #[test]
    fn supports_spaces_in_names_and_duplicate_names() {
        let text = [
            "  NAME STATE VERSION",
            "* Ubuntu 24.04 Stopped 2",
            "  Ubuntu 24.04 Running 2",
            "  Ubuntu 24.04 Stopped 1",
        ]
        .join("\n"); // hygiene-allow: WSL list parser fixture uses LF
        let distros = parse_wsl_list_output(&text);
        assert_eq!(distros.len(), 1);
        assert_eq!(distros[0].name, "Ubuntu 24.04");
        assert_eq!(distros[0].version, 2);
        assert!(distros[0].is_default);
        assert_eq!(distros[0].duplicate_count, 3);
    }

    #[test]
    fn ignores_headers_notices_and_garbage_lines() {
        assert!(parse_wsl_list_output("  NAME STATE VERSION\n").is_empty());
        assert!(
            parse_wsl_list_output("Windows Subsystem for Linux has no installed distributions.\n")
                .is_empty()
        );
        assert!(parse_wsl_list_output("  BadLine onlytwo\n").is_empty());
    }

    #[test]
    fn decodes_utf16le_with_bom() {
        let sample = "  NAME STATE VERSION\n* Ubuntu-22.04 Stopped 2\n";
        let mut bytes = vec![0xff, 0xfe];
        for unit in sample.encode_utf16() {
            bytes.extend_from_slice(&unit.to_le_bytes());
        }
        let decoded = decode_wsl_output(&bytes);
        let distros = parse_wsl_list_output(&decoded);
        assert_eq!(distros.len(), 1);
        assert_eq!(distros[0].name, "Ubuntu-22.04");
    }

    #[test]
    fn decodes_utf16le_without_bom() {
        let sample = "  NAME STATE VERSION\n  Debian Stopped 2\n";
        let bytes: Vec<u8> = sample.encode_utf16().flat_map(|u| u.to_le_bytes()).collect();
        let decoded = decode_wsl_output(&bytes);
        assert!(decoded.contains("Debian"));
        assert_eq!(parse_wsl_list_output(&decoded)[0].version, 2);
    }

    #[test]
    fn wire_shape_is_camel_case() {
        let value = serde_json::to_value(WslDetectionResult {
            supported: true,
            distros: vec![WslDistroInfo {
                name: "Ubuntu".into(),
                version: 2,
                is_default: true,
                duplicate_count: 1,
            }],
        })
        .unwrap();
        assert_eq!(value["supported"], true);
        assert_eq!(value["distros"][0]["isDefault"], true);
        assert_eq!(value["distros"][0]["duplicateCount"], 1);
    }

    #[test]
    fn parse_detect_output_rejects_nonzero_failure() {
        let error = parse_detect_output(false, Some(1), "WSL service error").unwrap_err();
        assert!(error.contains("exit code 1"));
        assert!(error.contains("WSL service error"));
    }

    #[test]
    fn parse_detect_output_keeps_empty_state_for_no_distributions_notice() {
        let expected = WslDetectionResult { supported: true, distros: Vec::new() };
        for notice in [
            "Windows Subsystem for Linux has no installed distributions.",
            "适用于 Linux 的 Windows 子系统没有已安装的分发版。",
        ] {
            assert_eq!(parse_detect_output(false, Some(1), notice).unwrap(), expected);
        }
    }

    #[test]
    fn run_command_with_timeout_kills_slow_child() {
        #[cfg(windows)]
        let command = {
            let mut command = Command::new("cmd.exe");
            command.args(["/C", "ping", "-n", "6", "127.0.0.1"]);
            command
        };
        #[cfg(not(windows))]
        let command = {
            let mut command = Command::new("sh");
            command.args(["-c", "sleep 5"]);
            command
        };
        let result = run_command_with_timeout(command, Duration::from_millis(80));
        assert!(matches!(result, Err(RunCommandError::Timeout)));
    }

    #[test]
    fn run_command_with_timeout_reports_missing_binary() {
        let command = Command::new("adlo-definitely-missing-binary-for-test");
        let result = run_command_with_timeout(command, Duration::from_secs(1));
        assert!(matches!(result, Err(RunCommandError::NotFound)));
    }
}
