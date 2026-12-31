//! WSL distribution discovery. Profiles use the `wsl:<distro>` id so the
//! profile itself is self-describing even before the shell menu is built.

use std::sync::mpsc;
use std::time::Duration;

/// Detect installed WSL distributions without blocking the caller for longer
/// than five seconds. Missing WSL or a failing command simply yields no WSL
/// profiles; built-in shell profiles remain available.
pub fn detect_wsl_distros() -> Vec<String> {
    #[cfg(not(windows))]
    {
        Vec::new()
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
        match receiver.recv_timeout(Duration::from_secs(5)) {
            Ok(Ok(output)) => {
                let mut text = decode_wsl_output(&output.stdout);
                let stderr = decode_wsl_output(&output.stderr);
                if !stderr.trim().is_empty() {
                    if !text.is_empty() {
                        text.push('\n');
                    }
                    text.push_str(&stderr);
                }
                parse_wsl_distros(&text)
            }
            _ => Vec::new(),
        }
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

/// Parse `wsl.exe --list --verbose` text. Header and message lines whose last
/// token is not a version number are ignored; distribution names may contain
/// spaces, and the leading `*` marks the default distribution.
fn parse_wsl_distros(text: &str) -> Vec<String> {
    let cleaned = text.replace('\0', "");
    let mut seen = std::collections::BTreeSet::new();
    let mut distros = Vec::new();
    for raw_line in cleaned.lines() {
        let trimmed = raw_line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let rest = trimmed.strip_prefix('*').unwrap_or(trimmed).trim_start();
        let tokens: Vec<&str> = rest.split_whitespace().collect();
        if tokens.len() < 3 {
            continue;
        }
        if tokens[tokens.len() - 1].parse::<u32>().is_err() {
            continue;
        }
        let name = tokens[..tokens.len() - 2].join(" ");
        if name.is_empty() || !seen.insert(name.clone()) {
            continue;
        }
        distros.push(name);
    }
    distros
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
    }

    #[test]
    fn empty_or_error_output_yields_no_distros() {
        assert!(parse_wsl_distros("").is_empty());
        assert!(parse_wsl_distros("Windows Subsystem for Linux is not installed.\r\n").is_empty());
    }
}
