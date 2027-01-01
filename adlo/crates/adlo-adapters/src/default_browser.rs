//! Windows default-browser takeover: registry registration, association
//! status, default-apps settings launch and smart external URL opening.
//!
//! The decision/registration flow is generic over [`DefaultBrowserPlatform`]
//! so tests and callers can inject a fake registry/shell. The real Win32
//! implementation only exists on Windows; other platforms report an explicit
//! unsupported status/error instead of faking success.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use url::Url;

/// Fixed identity and registry locations used by default-browser takeover.
pub const ADLO_APP_NAME: &str = "Adlo";
pub const ADLO_PROGID_HTTP: &str = "Adlo.Url.Http";
pub const ADLO_PROGID_HTTPS: &str = "Adlo.Url.Https";
pub const ADLO_PROGID_HTML: &str = "Adlo.HTML";
pub const ADLO_CLIENT_SUBKEY: &str = "Software\\Clients\\StartMenuInternet\\Adlo";
pub const ADLO_CAPABILITIES_SUBKEY: &str =
    "Software\\Clients\\StartMenuInternet\\Adlo\\Capabilities";
pub const ADLO_REGISTERED_APPLICATIONS_SUBKEY: &str = "Software\\RegisteredApplications";
pub const ADLO_URL_ASSOCIATIONS_SUBKEY: &str =
    "Software\\Microsoft\\Windows\\Shell\\Associations\\UrlAssociations";
pub const ADLO_HTML_FILE_EXTS_SUBKEY: &str =
    "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\FileExts\\.html";
pub const ADLO_DEFAULT_APPS_SETTINGS_PREFIX: &str = "ms-settings:defaultapps?registeredAppUser=";
pub const ADLO_OPEN_FLAG: &str = "--adlo-open";

/// Candidate browser executables relative to common program roots.
pub const CANDIDATE_BROWSER_RELATIVE_PATHS: [&str; 4] = [
    r"Microsoft\Edge\Application\msedge.exe",
    r"Google\Chrome\Application\chrome.exe",
    r"Mozilla Firefox\firefox.exe",
    r"BraveSoftware\Brave-Browser\Application\brave.exe",
];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DefaultBrowserStatus {
    pub supported: bool,
    pub is_default: bool,
    pub http_default: bool,
    pub https_default: bool,
    pub html_default: bool,
}

impl DefaultBrowserStatus {
    /// Explicit unsupported status for platforms without default-browser takeover.
    pub fn unsupported() -> Self {
        Self {
            supported: false,
            is_default: false,
            http_default: false,
            https_default: false,
            html_default: false,
        }
    }
}

/// Low-level platform operations used by the registry/shell flows.
/// Implementations must be injectable so tests never touch the real registry.
pub trait DefaultBrowserPlatform {
    fn reg_set(&mut self, subkey: &str, name: Option<&str>, data: &str) -> Result<(), String>;
    fn reg_get(&self, subkey: &str, name: &str) -> Option<String>;
    fn notify_assoc_changed(&mut self);
    fn shell_open(&mut self, operation: &str, target: &str) -> Result<(), String>;
    fn existing_browsers(&self) -> Vec<PathBuf>;
    fn launch_browser(&mut self, executable: &Path, url: &str) -> bool;
}

/// Normalize an external-open target to an http/https URL or local `.html` file URL.
pub fn normalize_open_target(raw: &str) -> Option<String> {
    let trimmed = raw.trim().trim_matches('"');
    if trimmed.is_empty()
        || trimmed.len() > 8192
        || trimmed.chars().any(|c| c == '\0' || c == '\n' || c == '\r')
    {
        return None;
    }
    let path = Path::new(trimmed);
    if path.is_absolute() {
        if !is_html_path(path) {
            return None;
        }
        return Url::from_file_path(path).ok().map(|u| u.to_string());
    }
    if let Ok(url) = Url::parse(trimmed) {
        return match url.scheme() {
            "http" | "https" => {
                if url.host_str().is_some() {
                    Some(url.to_string())
                } else {
                    None
                }
            }
            "file" => {
                let file_path = url.to_file_path().ok()?;
                if is_html_path(&file_path) {
                    Some(url.to_string())
                } else {
                    None
                }
            }
            _ => None,
        };
    }
    None
}

/// Whether `path` has an `.html` extension (case-insensitive).
pub fn is_html_path(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("html"))
}

/// Whether Adlo currently handles `url` through Windows default associations
/// (http/https or local `.html` file URLs).
pub fn adlo_handles_target(url: &Url, state: &DefaultBrowserStatus) -> bool {
    match url.scheme() {
        "http" => state.http_default,
        "https" => state.https_default,
        "file" => {
            state.html_default
                && url
                    .to_file_path()
                    .ok()
                    .is_some_and(|path| is_html_path(&path))
        }
        _ => false,
    }
}

/// Extract `--adlo-open <url>` / `--adlo-open=<url>` from launch arguments
/// (only http/https/.html targets are accepted).
pub fn extract_external_open_target(args: &[String]) -> Option<String> {
    let equals_prefix = format!("{ADLO_OPEN_FLAG}=");
    let mut index = 0;
    while index < args.len() {
        let arg = &args[index];
        if arg == ADLO_OPEN_FLAG {
            return args
                .get(index + 1)
                .and_then(|raw| normalize_open_target(raw));
        }
        if let Some(raw) = arg.strip_prefix(&equals_prefix) {
            return normalize_open_target(raw);
        }
        index += 1;
    }
    None
}

/// Registry command line for a ProgID shell open verb.
pub fn command_line(exe: &Path) -> String {
    format!("\"{}\" {} \"%1\"", exe.to_string_lossy(), ADLO_OPEN_FLAG)
}

/// Collect existing candidate browser executables under the given roots.
pub fn candidate_browsers_in(roots: &[PathBuf]) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for relative in CANDIDATE_BROWSER_RELATIVE_PATHS {
        for root in roots {
            let candidate = root.join(relative);
            if candidate.is_file() && !found.contains(&candidate) {
                found.push(candidate);
            }
        }
    }
    found
}

/// Whether a UserChoice ProgID equals Adlo's expected ProgID (case-insensitive).
pub fn progid_matches(progid: Option<&str>, expected: &str) -> bool {
    progid.is_some_and(|id| id.eq_ignore_ascii_case(expected))
}

/// Read the effective UserChoice ProgID, preferring `UserChoiceLatest` (Windows
/// 11 22H2+) and falling back to legacy `UserChoice` only when the newer value
/// is absent.
pub fn user_choice_progid<P: DefaultBrowserPlatform>(ops: &P, base_subkey: &str) -> Option<String> {
    ops.reg_get(
        &format!("{base_subkey}\\UserChoiceLatest\\ProgId"),
        "ProgId",
    )
    .filter(|value| !value.is_empty())
    .or_else(|| ops.reg_get(&format!("{base_subkey}\\UserChoice"), "ProgId"))
}

/// Compute the current default-browser status from platform operations.
pub fn status_with<P: DefaultBrowserPlatform>(ops: &P) -> DefaultBrowserStatus {
    let http_default = progid_matches(
        user_choice_progid(ops, &format!("{ADLO_URL_ASSOCIATIONS_SUBKEY}\\http")).as_deref(),
        ADLO_PROGID_HTTP,
    );
    let https_default = progid_matches(
        user_choice_progid(ops, &format!("{ADLO_URL_ASSOCIATIONS_SUBKEY}\\https")).as_deref(),
        ADLO_PROGID_HTTPS,
    );
    let html_default = progid_matches(
        user_choice_progid(ops, ADLO_HTML_FILE_EXTS_SUBKEY).as_deref(),
        ADLO_PROGID_HTML,
    );
    DefaultBrowserStatus {
        supported: true,
        is_default: http_default && https_default && html_default,
        http_default,
        https_default,
        html_default,
    }
}

/// Write one ProgID tree (description, optional URL protocol, icon, command,
/// application metadata).
pub fn write_progid<P: DefaultBrowserPlatform>(
    ops: &mut P,
    progid: &str,
    description: &str,
    exe: &Path,
    with_url_protocol: bool,
) -> Result<(), String> {
    let base = format!("Software\\Classes\\{progid}");
    ops.reg_set(&base, None, description)?;
    if with_url_protocol {
        ops.reg_set(&base, Some("URL Protocol"), "")?;
    }
    let icon = format!("\"{}\",0", exe.to_string_lossy());
    ops.reg_set(&format!("{base}\\DefaultIcon"), None, &icon)?;
    ops.reg_set(
        &format!("{base}\\shell\\open\\command"),
        None,
        &command_line(exe),
    )?;
    ops.reg_set(
        &format!("{base}\\Application"),
        Some("ApplicationName"),
        ADLO_APP_NAME,
    )?;
    ops.reg_set(
        &format!("{base}\\Application"),
        Some("ApplicationIcon"),
        &icon,
    )?;
    Ok(())
}

/// Register Adlo as a candidate browser under HKCU and notify the shell.
pub fn register_with<P: DefaultBrowserPlatform>(ops: &mut P, exe: &Path) -> Result<(), String> {
    let icon = format!("\"{}\",0", exe.to_string_lossy());
    ops.reg_set(
        ADLO_CAPABILITIES_SUBKEY,
        Some("ApplicationName"),
        ADLO_APP_NAME,
    )?;
    ops.reg_set(
        ADLO_CAPABILITIES_SUBKEY,
        Some("ApplicationDescription"),
        "Adlo built-in browser",
    )?;
    ops.reg_set(ADLO_CAPABILITIES_SUBKEY, Some("ApplicationIcon"), &icon)?;
    ops.reg_set(
        &format!("{ADLO_CAPABILITIES_SUBKEY}\\FileAssociations"),
        Some(".html"),
        ADLO_PROGID_HTML,
    )?;
    ops.reg_set(
        &format!("{ADLO_CAPABILITIES_SUBKEY}\\UrlAssociations"),
        Some("http"),
        ADLO_PROGID_HTTP,
    )?;
    ops.reg_set(
        &format!("{ADLO_CAPABILITIES_SUBKEY}\\UrlAssociations"),
        Some("https"),
        ADLO_PROGID_HTTPS,
    )?;
    ops.reg_set(
        &format!("{ADLO_CAPABILITIES_SUBKEY}\\Startmenu"),
        Some("StartMenuInternet"),
        ADLO_APP_NAME,
    )?;

    ops.reg_set(ADLO_CLIENT_SUBKEY, None, ADLO_APP_NAME)?;
    ops.reg_set(
        &format!("{ADLO_CLIENT_SUBKEY}\\shell\\open\\command"),
        None,
        &format!("\"{}\"", exe.to_string_lossy()),
    )?;
    ops.reg_set(
        ADLO_REGISTERED_APPLICATIONS_SUBKEY,
        Some(ADLO_APP_NAME),
        ADLO_CAPABILITIES_SUBKEY,
    )?;

    write_progid(ops, ADLO_PROGID_HTTP, "Adlo HTTP URL", exe, true)?;
    write_progid(ops, ADLO_PROGID_HTTPS, "Adlo HTTPS URL", exe, true)?;
    write_progid(ops, ADLO_PROGID_HTML, "Adlo HTML Document", exe, false)?;

    ops.notify_assoc_changed();
    Ok(())
}

/// Open the Windows default-apps settings page focused on Adlo.
pub fn open_default_apps_settings_with<P: DefaultBrowserPlatform>(
    ops: &mut P,
) -> Result<(), String> {
    let target = format!("{ADLO_DEFAULT_APPS_SETTINGS_PREFIX}{ADLO_APP_NAME}");
    ops.shell_open("open", &target)
}

/// Register Adlo, open default-apps settings, then return the refreshed status.
pub fn register_and_open_settings_with<P: DefaultBrowserPlatform>(
    ops: &mut P,
    exe: &Path,
) -> Result<DefaultBrowserStatus, String> {
    register_with(ops, exe)?;
    open_default_apps_settings_with(ops)?;
    Ok(status_with(&*ops))
}

/// Launch the URL with the first working alternative browser; when none works,
/// open default-apps settings so the user can fix the association.
pub fn open_with_other_browser_with<P: DefaultBrowserPlatform>(
    ops: &mut P,
    url: &str,
) -> Result<(), String> {
    for browser in ops.existing_browsers() {
        if ops.launch_browser(&browser, url) {
            return Ok(());
        }
    }
    let _ = open_default_apps_settings_with(ops);
    Ok(())
}

/// Open an external URL: if Adlo is the Windows default for its scheme/file
/// type, bypass it through another browser; otherwise use the shell.
pub fn open_external_smart_with<P: DefaultBrowserPlatform>(
    ops: &mut P,
    url: &str,
) -> Result<(), String> {
    let parsed = Url::parse(url).map_err(|e| format!("invalid URL: {e}"))?;
    let state = status_with(&*ops);
    if adlo_handles_target(&parsed, &state) {
        return open_with_other_browser_with(ops, url);
    }
    ops.shell_open("open", url)
}

#[cfg(windows)]
mod platform {
    use super::*;
    use windows::Win32::Foundation::WIN32_ERROR;
    use windows::Win32::System::Registry::{
        HKEY_CURRENT_USER, KEY_WRITE, REG_OPTION_NON_VOLATILE, REG_SZ, RRF_RT_REG_SZ, RegCloseKey,
        RegCreateKeyExW, RegGetValueW, RegSetValueExW,
    };
    use windows::Win32::UI::Shell::{
        SHCNE_ASSOCCHANGED, SHCNF_IDLIST, SHChangeNotify, ShellExecuteW,
    };
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    use windows::core::PCWSTR;

    fn wide(value: &str) -> Vec<u16> {
        value.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn set_reg_value(subkey: &str, name: Option<&str>, data: &str) -> Result<(), String> {
        let subkey_w = wide(subkey);
        let name_w = name.map(wide);
        let data_w = wide(data);
        let mut key = Default::default();
        // SAFETY: subkey_w is NUL-terminated UTF-16 and lives across the call;
        // the returned key is closed exactly once below on both success/failure.
        let created = unsafe {
            RegCreateKeyExW(
                HKEY_CURRENT_USER,
                PCWSTR(subkey_w.as_ptr()),
                None,
                PCWSTR::null(),
                REG_OPTION_NON_VOLATILE,
                KEY_WRITE,
                None,
                &mut key,
                None,
            )
        };
        if created != WIN32_ERROR(0) {
            return Err(format!("RegCreateKeyExW({subkey}) failed: {}", created.0));
        }
        let name_ptr = name_w
            .as_ref()
            .map(|w| PCWSTR(w.as_ptr()))
            .unwrap_or_else(PCWSTR::null);
        let bytes =
            // SAFETY: data_w is NUL-terminated u16 data alive for the call; len * 2 is REG_SZ bytes.
            unsafe { std::slice::from_raw_parts(data_w.as_ptr().cast::<u8>(), data_w.len() * 2) };
        // SAFETY: key is valid from RegCreateKeyExW; name is live UTF-16 or null; bytes matches length.
        let written = unsafe { RegSetValueExW(key, name_ptr, None, REG_SZ, Some(bytes)) };
        // SAFETY: key was just created and is closed exactly once here.
        unsafe {
            let _ = RegCloseKey(key);
        }
        if written != WIN32_ERROR(0) {
            return Err(format!("RegSetValueExW({subkey}) failed: {}", written.0));
        }
        Ok(())
    }

    fn read_reg_value(subkey: &str, name: &str) -> Option<String> {
        let subkey_w = wide(subkey);
        let name_w = wide(name);
        let mut size: u32 = 0;
        // SAFETY: subkey_w/name_w are NUL-terminated UTF-16 alive across the call;
        // data buffer is None and size is a valid writable u32.
        let queried = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                PCWSTR(subkey_w.as_ptr()),
                PCWSTR(name_w.as_ptr()),
                RRF_RT_REG_SZ,
                None,
                None,
                Some(&mut size),
            )
        };
        if queried != WIN32_ERROR(0) || size == 0 {
            return None;
        }
        let mut buffer = vec![0u16; (size as usize).div_ceil(2)];
        // SAFETY: buffer is allocated to the byte count from the first query;
        // size carries capacity in and actual byte count back.
        let queried = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                PCWSTR(subkey_w.as_ptr()),
                PCWSTR(name_w.as_ptr()),
                RRF_RT_REG_SZ,
                None,
                Some(buffer.as_mut_ptr().cast()),
                Some(&mut size),
            )
        };
        if queried != WIN32_ERROR(0) {
            return None;
        }
        let end = buffer.iter().position(|u| *u == 0).unwrap_or(buffer.len());
        Some(String::from_utf16_lossy(&buffer[..end]))
    }

    struct Win32Platform;

    impl DefaultBrowserPlatform for Win32Platform {
        fn reg_set(&mut self, subkey: &str, name: Option<&str>, data: &str) -> Result<(), String> {
            set_reg_value(subkey, name, data)
        }

        fn reg_get(&self, subkey: &str, name: &str) -> Option<String> {
            read_reg_value(subkey, name)
        }

        fn notify_assoc_changed(&mut self) {
            // SAFETY: SHCNF_IDLIST with null paths only broadcasts an association change.
            unsafe {
                SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None);
            }
        }

        fn shell_open(&mut self, operation: &str, target: &str) -> Result<(), String> {
            execute_shell_open(operation, target)
        }

        fn existing_browsers(&self) -> Vec<PathBuf> {
            candidate_browsers()
        }

        fn launch_browser(&mut self, executable: &Path, url: &str) -> bool {
            std::process::Command::new(executable)
                .arg(url)
                .stdin(std::process::Stdio::null())
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .spawn()
                .is_ok()
        }
    }

    fn execute_shell_open(operation: &str, target: &str) -> Result<(), String> {
        let op = wide(operation);
        let target_w = wide(target);
        // SAFETY: op/target_w are NUL-terminated UTF-16 alive across the call;
        // remaining pointers are null as allowed by ShellExecuteW.
        let result = unsafe {
            ShellExecuteW(
                None,
                PCWSTR(op.as_ptr()),
                PCWSTR(target_w.as_ptr()),
                PCWSTR::null(),
                PCWSTR::null(),
                SW_SHOWNORMAL,
            )
        };
        if (result.0 as isize) <= 32 {
            return Err(format!(
                "ShellExecuteW({operation}) failed: {}",
                result.0 as isize
            ));
        }
        Ok(())
    }

    fn candidate_browsers() -> Vec<PathBuf> {
        let roots: Vec<PathBuf> = ["ProgramFiles", "ProgramFiles(x86)", "LOCALAPPDATA"]
            .into_iter()
            .filter_map(std::env::var_os)
            .map(PathBuf::from)
            .collect();
        candidate_browsers_in(&roots)
    }

    pub(super) fn status() -> DefaultBrowserStatus {
        let ops = Win32Platform;
        status_with(&ops)
    }

    pub(super) fn register_and_open_settings_for(
        exe: &Path,
    ) -> Result<DefaultBrowserStatus, String> {
        let mut ops = Win32Platform;
        register_and_open_settings_with(&mut ops, exe)
    }

    pub(super) fn open_external_smart(url: &str) -> Result<(), String> {
        let mut ops = Win32Platform;
        open_external_smart_with(&mut ops, url)
    }
}

/// Read the current Windows default-browser takeover status. Non-Windows
/// platforms return an explicit unsupported status.
pub fn status() -> DefaultBrowserStatus {
    #[cfg(windows)]
    {
        platform::status()
    }
    #[cfg(not(windows))]
    {
        DefaultBrowserStatus::unsupported()
    }
}

/// Register Adlo (using the current executable) and open Windows default-apps
/// settings, returning the refreshed status.
pub fn register_and_open_settings() -> Result<DefaultBrowserStatus, String> {
    let exe = std::env::current_exe().map_err(|e| format!("current exe unavailable: {e}"))?;
    register_and_open_settings_for(&exe)
}

/// Register the given Adlo executable and open Windows default-apps settings.
/// Non-Windows platforms return an explicit error.
pub fn register_and_open_settings_for(exe: &Path) -> Result<DefaultBrowserStatus, String> {
    #[cfg(windows)]
    {
        platform::register_and_open_settings_for(exe)
    }
    #[cfg(not(windows))]
    {
        let _ = exe;
        Err("default browser takeover is Windows desktop only".to_string())
    }
}

/// Open an external URL, bypassing Adlo when it is the default handler.
pub fn open_external_smart(url: &str) -> Result<(), String> {
    #[cfg(windows)]
    {
        platform::open_external_smart(url)
    }
    #[cfg(not(windows))]
    {
        let parsed = Url::parse(url).map_err(|e| format!("invalid URL: {e}"))?;
        let _ = parsed;
        #[cfg(target_os = "macos")]
        {
            std::process::Command::new("open")
                .arg(url)
                .spawn()
                .map_err(|e| format!("open failed: {e}"))?;
            Ok(())
        }
        #[cfg(all(unix, not(target_os = "macos")))]
        {
            std::process::Command::new("xdg-open")
                .arg(url)
                .spawn()
                .map_err(|e| format!("xdg-open failed: {e}"))?;
            Ok(())
        }
        #[cfg(not(any(target_os = "macos", unix)))]
        {
            Err("opening external URLs is not supported on this platform".to_string())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::collections::HashMap;

    #[derive(Default)]
    struct FakePlatform {
        values: HashMap<(String, String), String>,
        events: RefCell<Vec<String>>,
        browsers: Vec<PathBuf>,
        launch_results: Vec<bool>,
        launched: Vec<(PathBuf, String)>,
        shell_opens: Vec<(String, String)>,
        notify_count: usize,
        fail_set_after: Option<usize>,
    }

    impl FakePlatform {
        fn key(subkey: &str, name: &str) -> (String, String) {
            (subkey.to_string(), name.to_string())
        }

        fn seed(&mut self, subkey: &str, name: &str, value: &str) {
            self.values
                .insert(Self::key(subkey, name), value.to_string());
        }

        fn value(&self, subkey: &str, name: Option<&str>) -> Option<&str> {
            self.values
                .get(&Self::key(subkey, name.unwrap_or("")))
                .map(String::as_str)
        }

        fn seed_user_choice(&mut self, kind: &str, latest: Option<&str>, old: Option<&str>) {
            let root = match kind {
                "http" | "https" => format!("{ADLO_URL_ASSOCIATIONS_SUBKEY}\\{kind}"),
                ".html" => ADLO_HTML_FILE_EXTS_SUBKEY.to_string(),
                other => panic!("unexpected association kind: {other}"),
            };
            if let Some(value) = latest {
                self.seed(
                    &format!("{root}\\UserChoiceLatest\\ProgId"),
                    "ProgId",
                    value,
                );
            }
            if let Some(value) = old {
                self.seed(&format!("{root}\\UserChoice"), "ProgId", value);
            }
        }
    }

    impl DefaultBrowserPlatform for FakePlatform {
        fn reg_set(&mut self, subkey: &str, name: Option<&str>, data: &str) -> Result<(), String> {
            if self
                .fail_set_after
                .is_some_and(|limit| self.events.borrow().len() >= limit)
            {
                return Err("injected registry write failure".to_string());
            }
            self.values
                .insert(Self::key(subkey, name.unwrap_or("")), data.to_string());
            self.events
                .borrow_mut()
                .push(format!("set:{subkey}:{}", name.unwrap_or("")));
            Ok(())
        }

        fn reg_get(&self, subkey: &str, name: &str) -> Option<String> {
            self.events
                .borrow_mut()
                .push(format!("get:{subkey}:{name}"));
            self.values.get(&Self::key(subkey, name)).cloned()
        }

        fn notify_assoc_changed(&mut self) {
            self.notify_count += 1;
            self.events.borrow_mut().push("notify".to_string());
        }

        fn shell_open(&mut self, operation: &str, target: &str) -> Result<(), String> {
            self.shell_opens
                .push((operation.to_string(), target.to_string()));
            self.events
                .borrow_mut()
                .push(format!("shell:{operation}:{target}"));
            Ok(())
        }

        fn existing_browsers(&self) -> Vec<PathBuf> {
            self.browsers.clone()
        }

        fn launch_browser(&mut self, executable: &Path, url: &str) -> bool {
            self.launched
                .push((executable.to_path_buf(), url.to_string()));
            self.launch_results
                .get(self.launched.len() - 1)
                .copied()
                .unwrap_or(false)
        }
    }

    #[test]
    fn registry_paths_and_settings_uri_stay_linked_to_app_name() {
        assert_eq!(
            ADLO_CAPABILITIES_SUBKEY,
            format!("{ADLO_CLIENT_SUBKEY}\\Capabilities")
        );
        assert_eq!(
            format!("{ADLO_DEFAULT_APPS_SETTINGS_PREFIX}{ADLO_APP_NAME}"),
            "ms-settings:defaultapps?registeredAppUser=Adlo"
        );
    }

    #[test]
    fn normalize_accepts_http_https_html_and_rejects_other_targets() {
        assert_eq!(
            normalize_open_target("https://example.com/a?b=1").as_deref(),
            Some("https://example.com/a?b=1")
        );
        #[cfg(windows)]
        {
            let file = normalize_open_target(r"C:\tmp\page.html").expect("html path");
            assert!(file.starts_with("file:///"));
            assert!(file.ends_with("page.html"));
            assert_eq!(normalize_open_target(r"C:\tmp\page.htm"), None);
            assert_eq!(normalize_open_target(r"C:\tmp\doc.pdf"), None);
        }
        assert_eq!(normalize_open_target("javascript:alert(1)"), None);
        assert_eq!(normalize_open_target("file:///C:/tmp/doc.pdf"), None);
        assert_eq!(
            normalize_open_target("file:///C:/tmp/page.html").as_deref(),
            Some("file:///C:/tmp/page.html")
        );
        assert_eq!(normalize_open_target("   "), None);
        assert_eq!(normalize_open_target("https://example.com/\nnext"), None);
    }

    #[test]
    fn extracts_only_adlo_open_flag_value() {
        let args = vec![
            "--log-level".to_string(),
            "info".to_string(),
            ADLO_OPEN_FLAG.to_string(),
            "https://example.com".to_string(),
        ];
        assert_eq!(
            extract_external_open_target(&args).as_deref(),
            Some("https://example.com/")
        );
        let equals = vec![format!("{ADLO_OPEN_FLAG}=https://example.org")];
        assert_eq!(
            extract_external_open_target(&equals).as_deref(),
            Some("https://example.org/")
        );
        assert_eq!(
            extract_external_open_target(&["--log-level".to_string()]),
            None
        );
    }

    #[test]
    fn adlo_handles_target_covers_http_https_and_html_files() {
        let status = DefaultBrowserStatus {
            supported: true,
            is_default: false,
            http_default: true,
            https_default: false,
            html_default: true,
        };
        let parse = |value: &str| Url::parse(value).unwrap();
        assert!(adlo_handles_target(&parse("http://example.com"), &status));
        assert!(!adlo_handles_target(&parse("https://example.com"), &status));
        assert!(adlo_handles_target(
            &parse("file:///C:/tmp/page.html"),
            &status
        ));
        assert!(!adlo_handles_target(
            &parse("file:///C:/tmp/page.htm"),
            &status
        ));
        assert!(!adlo_handles_target(
            &parse("file:///C:/tmp/doc.pdf"),
            &status
        ));
        assert!(!adlo_handles_target(&parse("mailto:a@b.com"), &status));
    }

    #[test]
    fn unsupported_status_is_all_false() {
        let status = DefaultBrowserStatus::unsupported();
        assert!(!status.supported);
        assert!(!status.is_default);
        assert!(!status.http_default);
        assert!(!status.https_default);
        assert!(!status.html_default);
    }

    #[test]
    fn progid_matching_is_case_insensitive_and_requires_value() {
        assert!(progid_matches(Some("adlo.url.http"), ADLO_PROGID_HTTP));
        assert!(progid_matches(Some(ADLO_PROGID_HTML), ADLO_PROGID_HTML));
        assert!(!progid_matches(Some("MSEdgeHTM"), ADLO_PROGID_HTTP));
        assert!(!progid_matches(None, ADLO_PROGID_HTTP));
        assert!(!progid_matches(Some(""), ADLO_PROGID_HTTP));
    }

    #[test]
    fn status_prefers_user_choice_latest_and_falls_back_to_user_choice() {
        let mut platform = FakePlatform::default();
        platform.seed_user_choice("http", Some(""), Some(ADLO_PROGID_HTTP));
        platform.seed_user_choice("https", Some("adlo.url.https"), None);
        platform.seed_user_choice(".html", Some(ADLO_PROGID_HTML), None);

        assert_eq!(
            status_with(&platform),
            DefaultBrowserStatus {
                supported: true,
                is_default: true,
                http_default: true,
                https_default: true,
                html_default: true,
            }
        );
    }

    #[test]
    fn status_does_not_fall_back_when_latest_is_present_and_reports_partial() {
        let mut platform = FakePlatform::default();
        platform.seed_user_choice("http", Some("MSEdgeHTM"), Some(ADLO_PROGID_HTTP));
        platform.seed_user_choice("https", Some(""), Some(ADLO_PROGID_HTTPS));

        assert_eq!(
            status_with(&platform),
            DefaultBrowserStatus {
                supported: true,
                is_default: false,
                http_default: false,
                https_default: true,
                html_default: false,
            }
        );
    }

    #[test]
    fn register_writes_registry_then_notifies_then_opens_settings_then_reads_status() {
        let mut platform = FakePlatform::default();
        let exe = PathBuf::from(r"C:\Program Files\Adlo\Adlo.exe");
        let quoted_exe = format!("\"{}\",0", exe.to_string_lossy());
        let bare_exe = format!("\"{}\"", exe.to_string_lossy());

        let result = register_and_open_settings_with(&mut platform, &exe)
            .expect("register_and_open_settings_with should succeed");

        assert!(result.supported);
        assert!(!result.is_default);
        assert_eq!(platform.notify_count, 1);

        assert_eq!(
            platform.value(ADLO_CAPABILITIES_SUBKEY, Some("ApplicationName")),
            Some(ADLO_APP_NAME)
        );
        assert_eq!(
            platform.value(
                &format!("{ADLO_CAPABILITIES_SUBKEY}\\FileAssociations"),
                Some(".html")
            ),
            Some(ADLO_PROGID_HTML)
        );
        assert_eq!(
            platform.value(
                &format!("{ADLO_CAPABILITIES_SUBKEY}\\UrlAssociations"),
                Some("http")
            ),
            Some(ADLO_PROGID_HTTP)
        );
        assert_eq!(
            platform.value(
                &format!("{ADLO_CAPABILITIES_SUBKEY}\\UrlAssociations"),
                Some("https")
            ),
            Some(ADLO_PROGID_HTTPS)
        );
        assert_eq!(
            platform.value(
                &format!("{ADLO_CAPABILITIES_SUBKEY}\\Startmenu"),
                Some("StartMenuInternet")
            ),
            Some(ADLO_APP_NAME)
        );
        assert_eq!(
            platform.value(ADLO_CLIENT_SUBKEY, None),
            Some(ADLO_APP_NAME)
        );
        assert_eq!(
            platform.value(&format!("{ADLO_CLIENT_SUBKEY}\\shell\\open\\command"), None),
            Some(bare_exe.as_str())
        );
        assert_eq!(
            platform.value(ADLO_REGISTERED_APPLICATIONS_SUBKEY, Some(ADLO_APP_NAME)),
            Some(ADLO_CAPABILITIES_SUBKEY)
        );
        assert_eq!(
            platform.value(&format!("Software\\Classes\\{ADLO_PROGID_HTTP}"), None),
            Some("Adlo HTTP URL")
        );
        assert_eq!(
            platform.value(
                &format!("Software\\Classes\\{ADLO_PROGID_HTTP}"),
                Some("URL Protocol")
            ),
            Some("")
        );
        assert_eq!(
            platform.value(
                &format!("Software\\Classes\\{ADLO_PROGID_HTTP}\\DefaultIcon"),
                None
            ),
            Some(quoted_exe.as_str())
        );
        assert_eq!(
            platform.value(
                &format!("Software\\Classes\\{ADLO_PROGID_HTTP}\\shell\\open\\command"),
                None
            ),
            Some(format!("\"{}\" {} \"%1\"", exe.to_string_lossy(), ADLO_OPEN_FLAG).as_str())
        );
        assert_eq!(
            platform.value(
                &format!("Software\\Classes\\{ADLO_PROGID_HTTP}\\Application"),
                Some("ApplicationName")
            ),
            Some(ADLO_APP_NAME)
        );
        assert_eq!(
            platform.value(&format!("Software\\Classes\\{ADLO_PROGID_HTTPS}"), None),
            Some("Adlo HTTPS URL")
        );
        assert!(
            platform
                .value(
                    &format!("Software\\Classes\\{ADLO_PROGID_HTML}"),
                    Some("URL Protocol")
                )
                .is_none()
        );

        let events = platform.events.borrow();
        let notify_index = events
            .iter()
            .position(|event| event == "notify")
            .expect("notify event");
        assert!(
            events[..notify_index]
                .iter()
                .all(|event| event.starts_with("set:"))
        );
        let settings_uri = format!("{ADLO_DEFAULT_APPS_SETTINGS_PREFIX}{ADLO_APP_NAME}");
        assert_eq!(
            events[notify_index + 1],
            format!("shell:open:{settings_uri}")
        );
        assert_eq!(
            platform.shell_opens,
            vec![("open".to_string(), settings_uri)]
        );
        let status_read_index = events
            .iter()
            .position(|event| event.starts_with("get:"))
            .expect("status read event");
        assert_eq!(status_read_index, notify_index + 2);
        assert!(
            events[status_read_index..]
                .iter()
                .all(|event| event.starts_with("get:"))
        );
        assert_eq!(
            events[status_read_index],
            format!("get:{ADLO_URL_ASSOCIATIONS_SUBKEY}\\http\\UserChoiceLatest\\ProgId:ProgId")
        );
    }

    #[test]
    fn register_failure_stops_before_notify_and_settings() {
        let mut platform = FakePlatform {
            fail_set_after: Some(3),
            ..FakePlatform::default()
        };

        let error = match register_and_open_settings_with(&mut platform, Path::new("Adlo.exe")) {
            Ok(_) => panic!("expected registry write failure"),
            Err(error) => error,
        };

        assert!(error.contains("injected registry write failure"));
        assert_eq!(platform.notify_count, 0);
        assert!(platform.shell_opens.is_empty());
        assert_eq!(platform.events.borrow().len(), 3);
    }

    #[test]
    fn open_external_smart_uses_other_browser_when_adlo_is_default() {
        let mut platform = FakePlatform::default();
        platform.seed_user_choice("http", Some(ADLO_PROGID_HTTP), None);
        platform.browsers = vec![
            PathBuf::from(r"C:\Edge\msedge.exe"),
            PathBuf::from(r"C:\Chrome\chrome.exe"),
        ];
        platform.launch_results = vec![false, true];

        open_external_smart_with(&mut platform, "http://example.com/")
            .expect("open_external_smart_with should succeed");

        assert_eq!(
            platform.launched,
            vec![
                (
                    PathBuf::from(r"C:\Edge\msedge.exe"),
                    "http://example.com/".to_string()
                ),
                (
                    PathBuf::from(r"C:\Chrome\chrome.exe"),
                    "http://example.com/".to_string()
                ),
            ]
        );
        assert!(platform.shell_opens.is_empty());
    }

    #[test]
    fn open_external_smart_uses_shell_when_adlo_is_not_default() {
        let mut platform = FakePlatform::default();

        open_external_smart_with(&mut platform, "https://example.com/")
            .expect("open_external_smart_with should succeed");

        assert_eq!(
            platform.shell_opens,
            vec![("open".to_string(), "https://example.com/".to_string())]
        );
        assert!(platform.launched.is_empty());
    }

    #[test]
    fn open_external_smart_falls_back_to_settings_without_alternative_browser() {
        let mut platform = FakePlatform::default();
        platform.seed_user_choice("https", Some(ADLO_PROGID_HTTPS), None);
        platform.browsers = vec![PathBuf::from(r"C:\Edge\msedge.exe")];
        platform.launch_results = vec![false];

        open_external_smart_with(&mut platform, "https://example.com/")
            .expect("open_external_smart_with should succeed");

        assert_eq!(platform.launched.len(), 1);
        assert_eq!(
            platform.shell_opens,
            vec![(
                "open".to_string(),
                format!("{ADLO_DEFAULT_APPS_SETTINGS_PREFIX}{ADLO_APP_NAME}")
            )]
        );
    }

    #[test]
    fn open_external_smart_rejects_invalid_url() {
        let mut platform = FakePlatform::default();
        let error = open_external_smart_with(&mut platform, "not a url")
            .expect_err("invalid URL should fail");
        assert!(error.contains("invalid URL"));
        assert!(platform.launched.is_empty());
        assert!(platform.shell_opens.is_empty());
    }

    #[test]
    fn candidate_browsers_in_finds_only_existing_files() {
        let root = std::env::temp_dir().join(format!(
            "adlo-default-browser-fixture-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&root);
        let edge = root.join(CANDIDATE_BROWSER_RELATIVE_PATHS[0]);
        let chrome = root.join(CANDIDATE_BROWSER_RELATIVE_PATHS[1]);
        std::fs::create_dir_all(edge.parent().expect("edge parent")).unwrap();
        std::fs::create_dir_all(chrome.parent().expect("chrome parent")).unwrap();
        std::fs::write(&edge, b"stub").unwrap();
        std::fs::write(&chrome, b"stub").unwrap();

        let found = candidate_browsers_in(std::slice::from_ref(&root));
        assert_eq!(found.len(), 2);
        assert_eq!(found[0], edge);
        assert_eq!(found[1], chrome);

        let deduped = candidate_browsers_in(&[root.clone(), root.clone()]);
        assert_eq!(deduped.len(), 2);

        let _ = std::fs::remove_dir_all(&root);
    }
}
