//! WSL distribution discovery. Profiles use the `wsl:<distro>` id so the
//! profile itself is self-describing even before the shell menu is built.
//! Discovery is explicit: the server endpoint returns this structured result
//! and the Rune client owns which distributions appear in terminal menus.

use adlo_protocol::{WslDetectionResult, WslDistroInfo};
use std::time::Duration;

#[cfg(windows)]
use std::sync::mpsc;

const WSL_DETECT_TIMEOUT: Duration = Duration::from_secs(5);

/// Name-only helper for adapters that report which shells exist. It never
/// injects WSL profiles into menus; explicit settings/guard flows call
/// [`detect_wsl`] and surface its structured errors instead.
pub fn detect_wsl_distros() -> Vec<String> {
    detect_wsl()
        .map(|result| {
            result
                .distros
                .into_iter()
                .map(|distro| distro.name)
                .collect()
        })
        .unwrap_or_default()
}

/// Run `wsl.exe --list --verbose` off the UI thread's critical path and keep
/// its typed outcome. Missing WSL reports `supported: false`; timeout, I/O
/// failures and non-zero exits are returned as errors for the UI to display.
pub fn detect_wsl() -> Result<WslDetectionResult, String> {
    #[cfg(not(windows))]
    {
        Ok(WslDetectionResult {
            supported: false,
            distros: Vec::new(),
        })
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        use std::process::{Command, Stdio};
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;

        let (sender, receiver) = mpsc::channel();
        std::thread::spawn(move || {
            let output = Command::new("wsl.exe")
                .args(["--list", "--verbose"])
                .stdin(Stdio::null())
                .creation_flags(CREATE_NO_WINDOW)
                .output();
            let _ = sender.send(output);
        });
        let output = match receiver.recv_timeout(WSL_DETECT_TIMEOUT) {
            Ok(Ok(output)) => output,
            Ok(Err(error)) if error.kind() == std::io::ErrorKind::NotFound => {
                return Ok(WslDetectionResult {
                    supported: false,
                    distros: Vec::new(),
                });
            }
            Ok(Err(error)) => return Err(format!("failed to run wsl.exe: {error}")),
            Err(mpsc::RecvTimeoutError::Timeout) => {
                return Err(format!(
                    "wsl.exe detection timed out after {}s",
                    WSL_DETECT_TIMEOUT.as_secs()
                ));
            }
            Err(error) => return Err(format!("failed to run wsl.exe: {error}")),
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
    }
}

/// Decode `wsl.exe` output. Windows emits UTF-16LE (optionally with a BOM);
/// tests and newer builds may emit plain UTF-8.
fn decode_wsl_output(bytes: &[u8]) -> String {
    if bytes.is_empty() {
        return String::new();
    }
    let has_bom = bytes.starts_with(&[0xff, 0xfe]);
    let pairs = bytes.len() / 2;
    let odd_zeroes = bytes.iter().skip(1).step_by(2).filter(|&&b| b == 0).count();
    let looks_utf16 = has_bom || (pairs > 0 && odd_zeroes * 2 >= pairs);
    if looks_utf16 {
        let start = if has_bom { 2 } else { 0 };
        let units: Vec<u16> = bytes[start..]
            .chunks_exact(2)
            .map(|chunk| u16::from_le_bytes([chunk[0], chunk[1]]))
            .collect();
        String::from_utf16_lossy(&units)
            .trim_start_matches('\u{feff}')
            .to_string()
    } else {
        String::from_utf8_lossy(bytes)
            .trim_start_matches('\u{feff}')
            .to_string()
    }
}

fn is_no_distributions_notice(text: &str) -> bool {
    let lower = text.to_lowercase();
    lower.contains("has no installed distributions")
        || text.contains("没有已安装的分发版")
        || text.contains("沒有已安裝的分發版")
}

/// Map a finished `wsl.exe` invocation into a result. The known localized
/// "no distributions" notice is an empty successful discovery, not an error.
fn parse_detect_output(
    success: bool,
    exit_code: Option<i32>,
    text: &str,
) -> Result<WslDetectionResult, String> {
    let distros = parse_wsl_distros_detailed(text);
    if success || is_no_distributions_notice(text) {
        return Ok(WslDetectionResult {
            supported: true,
            distros,
        });
    }
    let code = exit_code
        .map(|value| format!(" (exit code {value})"))
        .unwrap_or_default();
    let detail = text.trim();
    if detail.is_empty() {
        Err(format!("wsl.exe failed{code}"))
    } else {
        Err(format!("wsl.exe failed{code}: {detail}"))
    }
}

/// Parse `wsl.exe --list --verbose` text into grouped entries. Repeated names
/// increment `duplicate_count` while preserving the first version and order.
fn parse_wsl_distros_detailed(text: &str) -> Vec<WslDistroInfo> {
    let cleaned = text.replace('\0', "");
    let mut distros: Vec<WslDistroInfo> = Vec::new();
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
        let Ok(version) = tokens[tokens.len() - 1].parse::<u32>() else {
            continue;
        };
        let name = tokens[..tokens.len() - 2].join(" ");
        if name.is_empty() {
            continue;
        }
        if let Some(existing) = distros.iter_mut().find(|distro| distro.name == name) {
            existing.duplicate_count += 1;
            existing.is_default |= is_default;
            continue;
        }
        distros.push(WslDistroInfo {
            name,
            version,
            is_default,
            duplicate_count: 1,
        });
    }
    distros
}

/// Legacy name-only view kept for adapter callers and diagnostics.
pub fn parse_wsl_distros(text: &str) -> Vec<String> {
    parse_wsl_distros_detailed(text)
        .into_iter()
        .map(|distro| distro.name)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn utf16le(text: &str, bom: bool) -> Vec<u8> {
        let mut bytes = if bom { vec![0xff, 0xfe] } else { Vec::new() };
        for unit in text.encode_utf16() {
            bytes.extend_from_slice(&unit.to_le_bytes());
        }
        bytes
    }

    #[test]
    fn decodes_utf16_and_utf8_wsl_output() {
        let text = "  NAME            STATE           VERSION\r\n* Ubuntu-26.04    Stopped         2\r\n  Debian          Running         1\r\n";
        assert_eq!(decode_wsl_output(&utf16le(text, true)), text);
        assert_eq!(decode_wsl_output(&utf16le(text, false)), text);
        assert_eq!(decode_wsl_output(text.as_bytes()), text);
    }

    #[test]
    fn parses_default_named_and_spaced_distros_once() {
        let text = [
            "  NAME                STATE           VERSION",
            "* Ubuntu-26.04        Stopped         2",
            "  Debian              Running         1",
            "  My Linux Distro     Stopped         2",
            "  Ubuntu-26.04        Running         2",
            "Windows Subsystem for Linux has no installed distributions.",
            "",
        ]
        .join("\r\n");
        assert_eq!(
            parse_wsl_distros(&text),
            vec!["Ubuntu-26.04", "Debian", "My Linux Distro"]
        );
        let detailed = parse_wsl_distros_detailed(&text);
        assert_eq!(detailed.len(), 3);
        assert_eq!(detailed[0].version, 2);
        assert!(detailed[0].is_default);
        assert_eq!(detailed[0].duplicate_count, 2);
        assert_eq!(detailed[1].duplicate_count, 1);
    }

    #[test]
    fn empty_or_error_output_yields_no_distros() {
        assert!(parse_wsl_distros("").is_empty());
        assert!(parse_wsl_distros("Windows Subsystem for Linux is not installed.\r\n").is_empty());
    }

    #[test]
    fn detect_output_handles_empty_localized_notice_and_failures() {
        let empty = parse_detect_output(
            false,
            Some(-1),
            "Windows Subsystem for Linux has no installed distributions.\r\n",
        )
        .expect("no distributions is an empty discovery");
        assert!(empty.supported);
        assert!(empty.distros.is_empty());
        let chinese = parse_detect_output(false, Some(1), "没有已安装的分发版").unwrap();
        assert!(chinese.supported);
        let error = parse_detect_output(false, Some(5), "access denied").unwrap_err();
        assert_eq!(error, "wsl.exe failed (exit code 5): access denied");
    }
}
