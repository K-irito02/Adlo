#![cfg_attr(target_arch = "wasm32", allow(dead_code))]
//! Windows default-browser takeover (Slice 6/8 native migration): status probe
//! and candidate registration via `reg.exe`, opening Windows default-apps
//! settings. Mirrors `src-tauri/src/default_browser.rs` contract.

const APP_NAME: &str = "Adlo";
const PROGID_HTTP: &str = "Adlo.Url.Http";
const PROGID_HTTPS: &str = "Adlo.Url.Https";
const PROGID_HTML: &str = "Adlo.HTML";
const CLIENT_SUBKEY: &str = "Software\\Clients\\StartMenuInternet\\Adlo";
const CAPABILITIES_SUBKEY: &str = "Software\\Clients\\StartMenuInternet\\Adlo\\Capabilities";
const REGISTERED_APPLICATIONS_SUBKEY: &str = "Software\\RegisteredApplications";
const URL_ASSOCIATIONS_SUBKEY: &str =
    "Software\\Microsoft\\Windows\\Shell\\Associations\\UrlAssociations";
const HTML_FILE_EXTS_SUBKEY: &str =
    "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\FileExts\\.html";
const DEFAULT_APPS_SETTINGS_PREFIX: &str = "ms-settings:defaultapps?registeredAppUser=";
const OPEN_FLAG: &str = "--adl-open";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DefaultBrowserStatus {
    pub supported: bool,
    pub is_default: bool,
    pub http_default: bool,
    pub https_default: bool,
    pub html_default: bool,
}

impl DefaultBrowserStatus {
    pub fn summary(&self) -> String {
        if !self.supported {
            return "默认浏览器接管：仅 Windows 桌面可用".to_string();
        }
        format!(
            "默认浏览器：{} · http {} · https {} · .html {}",
            if self.is_default { "已接管" } else { "未接管" },
            if self.http_default { "✓" } else { "×" },
            if self.https_default { "✓" } else { "×" },
            if self.html_default { "✓" } else { "×" }
        )
    }
}

/// Parse `reg query <key> /v ProgId` output into the REG_SZ value.
pub fn parse_reg_prog_id(stdout: &str) -> Option<String> {
    for line in stdout.lines() {
        let Some((_, rest)) = line.split_once("REG_SZ") else {
            continue;
        };
        let value = rest.trim().trim_matches('\r');
        if !value.is_empty() {
            return Some(value.to_string());
        }
    }
    None
}

/// Pure status builder from the three user-choice ProgIds (testable off-Windows).
pub fn classify_default_status(
    http: Option<&str>,
    https: Option<&str>,
    html: Option<&str>,
) -> DefaultBrowserStatus {
    let http_default = http.is_some_and(|id| id.eq_ignore_ascii_case(PROGID_HTTP));
    let https_default = https.is_some_and(|id| id.eq_ignore_ascii_case(PROGID_HTTPS));
    let html_default = html.is_some_and(|id| id.eq_ignore_ascii_case(PROGID_HTML));
    DefaultBrowserStatus {
        supported: true,
        is_default: http_default && https_default && html_default,
        http_default,
        https_default,
        html_default,
    }
}

#[cfg(windows)]
fn query_prog_id(subkey: &str) -> Option<String> {
    let output = std::process::Command::new("reg")
        .args(["query", &format!("HKCU\\{subkey}"), "/v", "ProgId"])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    parse_reg_prog_id(&String::from_utf8_lossy(&output.stdout))
}

#[cfg(windows)]
fn user_choice_progid(base: &str) -> Option<String> {
    query_prog_id(&format!("{base}\\UserChoiceLatest\\ProgId"))
        .filter(|value| !value.is_empty())
        .or_else(|| query_prog_id(&format!("{base}\\UserChoice")))
}

#[cfg(windows)]
fn reg_add(subkey: &str, name: Option<&str>, data: &str) -> Result<(), String> {
    let mut command = std::process::Command::new("reg");
    let full = format!("HKCU\\{subkey}");
    command.args(["add", &full]);
    match name {
        Some(name) => {
            command.args(["/v", name]);
        },
        None => {
            command.arg("/ve");
        },
    }
    command.args(["/t", "REG_SZ", "/d", data, "/f"]);
    let output = command.output().map_err(|e| format!("reg add {full}: {e}"))?;
    if !output.status.success() {
        return Err(format!(
            "reg add {full} failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    Ok(())
}

#[cfg(windows)]
fn write_progid(
    progid: &str,
    description: &str,
    exe: &str,
    with_url_protocol: bool,
) -> Result<(), String> {
    let base = format!("Software\\Classes\\{progid}");
    reg_add(&base, None, description)?;
    if with_url_protocol {
        reg_add(&base, Some("URL Protocol"), "")?;
    }
    let icon = format!("\"{exe}\",0");
    reg_add(&format!("{base}\\DefaultIcon"), None, &icon)?;
    let command_line = format!("\"{exe}\" {OPEN_FLAG} \"%1\"");
    reg_add(&format!("{base}\\shell\\open\\command"), None, &command_line)?;
    reg_add(&format!("{base}\\Application"), Some("ApplicationName"), APP_NAME)?;
    reg_add(&format!("{base}\\Application"), Some("ApplicationIcon"), &icon)?;
    Ok(())
}

pub fn status() -> DefaultBrowserStatus {
    #[cfg(windows)]
    {
        let http = user_choice_progid(&format!("{URL_ASSOCIATIONS_SUBKEY}\\http"));
        let https = user_choice_progid(&format!("{URL_ASSOCIATIONS_SUBKEY}\\https"));
        let html = user_choice_progid(HTML_FILE_EXTS_SUBKEY);
        classify_default_status(http.as_deref(), https.as_deref(), html.as_deref())
    }
    #[cfg(not(windows))]
    {
        DefaultBrowserStatus::default()
    }
}

pub fn register_and_open_settings() -> Result<DefaultBrowserStatus, String> {
    #[cfg(windows)]
    {
        let exe = std::env::current_exe().map_err(|e| format!("current exe unavailable: {e}"))?;
        let exe = exe.to_string_lossy().into_owned();
        let icon = format!("\"{exe}\",0");
        reg_add(CAPABILITIES_SUBKEY, Some("ApplicationName"), APP_NAME)?;
        reg_add(CAPABILITIES_SUBKEY, Some("ApplicationDescription"), "Adlo built-in browser")?;
        reg_add(CAPABILITIES_SUBKEY, Some("ApplicationIcon"), &icon)?;
        reg_add(&format!("{CAPABILITIES_SUBKEY}\\FileAssociations"), Some(".html"), PROGID_HTML)?;
        reg_add(&format!("{CAPABILITIES_SUBKEY}\\UrlAssociations"), Some("http"), PROGID_HTTP)?;
        reg_add(&format!("{CAPABILITIES_SUBKEY}\\UrlAssociations"), Some("https"), PROGID_HTTPS)?;
        reg_add(&format!("{CAPABILITIES_SUBKEY}\\Startmenu"), Some("StartMenuInternet"), APP_NAME)?;
        reg_add(CLIENT_SUBKEY, None, APP_NAME)?;
        reg_add(&format!("{CLIENT_SUBKEY}\\shell\\open\\command"), None, &format!("\"{exe}\""))?;
        reg_add(REGISTERED_APPLICATIONS_SUBKEY, Some(APP_NAME), CAPABILITIES_SUBKEY)?;
        write_progid(PROGID_HTTP, "Adlo HTTP URL", &exe, true)?;
        write_progid(PROGID_HTTPS, "Adlo HTTPS URL", &exe, true)?;
        write_progid(PROGID_HTML, "Adlo HTML Document", &exe, false)?;
        let target = format!("{DEFAULT_APPS_SETTINGS_PREFIX}{APP_NAME}");
        std::process::Command::new("cmd")
            .args(["/C", "start", "", &target])
            .spawn()
            .map_err(|e| format!("open default apps settings: {e}"))?;
        Ok(status())
    }
    #[cfg(not(windows))]
    {
        Err("default browser takeover is Windows desktop only".to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_reg_output_extracts_prog_id() {
        let sample = "\r\nHKEY_CURRENT_USER\\Software\\Microsoft\\Windows\\Shell\\Associations\\UrlAssociations\\http\\UserChoice\r\n    ProgId    REG_SZ    ChromeHTML\r\n";
        assert_eq!(parse_reg_prog_id(sample).as_deref(), Some("ChromeHTML"));
        assert_eq!(parse_reg_prog_id("no values"), None);
    }

    #[test]
    fn classify_status_requires_all_three_associations() {
        let status = classify_default_status(
            Some("adlo.url.http"),
            Some("Adlo.Url.Https"),
            Some("Adlo.HTML"),
        );
        assert!(status.supported && status.is_default && status.http_default);
        let partial = classify_default_status(Some("Adlo.Url.Http"), Some("MSEdgeHTM"), None);
        assert!(!partial.is_default);
        assert!(partial.http_default && !partial.https_default && !partial.html_default);
        assert!(partial.summary().contains("未接管"));
    }

    #[test]
    fn non_windows_register_is_rejected_and_status_unsupported() {
        #[cfg(not(windows))]
        {
            assert!(register_and_open_settings().is_err());
            assert!(!status().supported);
        }
    }
}
