use adl_errors::AppError;
use serde::Serialize;
use std::path::Path;

const APP_NAME: &str = "Adlo";
const PROGID_HTTP: &str = "Adlo.Url.Http";
const PROGID_HTTPS: &str = "Adlo.Url.Https";
const PROGID_HTML: &str = "Adlo.HTML";
const CAPABILITIES_REL: &str = "Software\\Clients\\StartMenuInternet\\Adlo\\Capabilities";
const OPEN_FLAG: &str = "--adl-open";

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct DefaultBrowserStatus {
    pub supported: bool,
    pub is_default: bool,
    pub http_default: bool,
    pub https_default: bool,
    pub html_default: bool,
}

fn normalize_open_target(raw: &str) -> Option<String> {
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
        return url::Url::from_file_path(path).ok().map(|u| u.to_string());
    }
    if let Ok(url) = url::Url::parse(trimmed) {
        return match url.scheme() {
            "http" | "https" => {
                if url.host_str().is_some() {
                    Some(url.to_string())
                } else {
                    None
                }
            },
            "file" => {
                let file_path = url.to_file_path().ok()?;
                if is_html_path(&file_path) { Some(url.to_string()) } else { None }
            },
            _ => None,
        };
    }
    None
}

fn is_html_path(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("html"))
}

/// 返回 Adlo 当前由 Windows 默认应用关联接管的 URL（http/https 或本地 `.html` file URL）。
/// 消费方：`platform::open_external_smart` 用于决定外部打开是否需绕过 Adlo。
#[cfg(any(windows, test))]
fn adlo_handles_target(url: &url::Url, state: &DefaultBrowserStatus) -> bool {
    match url.scheme() {
        "http" => state.http_default,
        "https" => state.https_default,
        "file" => {
            state.html_default && url.to_file_path().ok().is_some_and(|path| is_html_path(&path))
        },
        _ => false,
    }
}

/// 从启动参数提取 `--adl-open <url>` / `--adl-open=<url>` 的外部打开目标（仅 http/https/.html）。
/// 消费方：`single_instance::boot` 与 `tests`。
pub(crate) fn extract_external_open_target(args: &[String]) -> Option<String> {
    let mut index = 0;
    while index < args.len() {
        let arg = &args[index];
        if arg == OPEN_FLAG {
            return args.get(index + 1).and_then(|raw| normalize_open_target(raw));
        }
        if let Some(raw) = arg.strip_prefix("--adl-open=") {
            return normalize_open_target(raw);
        }
        index += 1;
    }
    None
}

#[cfg(windows)]
mod platform {
    use super::*;
    use std::path::PathBuf;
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
        // SAFETY: subkey_w 是 NUL 结尾 UTF-16 且调用期间存活；RegCreateKeyExW 成功后返回的 key 在 RegSetValueExW 无论成功或失败后均于下方关闭一次，创建失败时提前返回、无句柄可关。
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
        let name_ptr = name_w.as_ref().map(|w| PCWSTR(w.as_ptr())).unwrap_or_else(PCWSTR::null);
        let bytes =
            // SAFETY: data_w 以 NUL 结尾的 u16 元素存活到调用结束；len * 2 即对应 REG_SZ 字节数。
            unsafe { std::slice::from_raw_parts(data_w.as_ptr().cast::<u8>(), data_w.len() * 2) };
        // SAFETY: key 由 RegCreateKeyExW 成功返回且仍有效；name 为存活 UTF-16 或 null；bytes 与字节长度匹配并在调用期间存活。
        let written = unsafe { RegSetValueExW(key, name_ptr, None, REG_SZ, Some(bytes)) };
        // SAFETY: key 是本函数刚创建且尚未关闭的注册表句柄，只在此处关闭一次。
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
        // SAFETY: subkey_w/name_w 是 NUL 结尾 UTF-16 且调用期间存活；数据缓冲为 None，size 是有效可写 u32。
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
        // SAFETY: buffer 按首次查询的字节数分配为可写 u16 缓冲；size 传入当前容量并由 API 回写实际字节数。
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

    fn command_line(exe: &Path) -> String {
        format!("\"{}\" {} \"%1\"", exe.to_string_lossy(), OPEN_FLAG)
    }

    fn write_progid(
        progid: &str,
        description: &str,
        exe: &Path,
        with_url_protocol: bool,
    ) -> Result<(), String> {
        let base = format!("Software\\Classes\\{progid}");
        set_reg_value(&base, None, description)?;
        if with_url_protocol {
            set_reg_value(&base, Some("URL Protocol"), "")?;
        }
        let icon = format!("\"{}\",0", exe.to_string_lossy());
        set_reg_value(&format!("{base}\\DefaultIcon"), None, &icon)?;
        set_reg_value(&format!("{base}\\shell\\open\\command"), None, &command_line(exe))?;
        set_reg_value(&format!("{base}\\Application"), Some("ApplicationName"), APP_NAME)?;
        set_reg_value(&format!("{base}\\Application"), Some("ApplicationIcon"), &icon)?;
        Ok(())
    }

    pub fn register(exe: &Path) -> Result<(), String> {
        let icon = format!("\"{}\",0", exe.to_string_lossy());
        set_reg_value(CAPABILITIES_REL, Some("ApplicationName"), APP_NAME)?;
        set_reg_value(CAPABILITIES_REL, Some("ApplicationDescription"), "Adlo built-in browser")?;
        set_reg_value(CAPABILITIES_REL, Some("ApplicationIcon"), &icon)?;
        set_reg_value(
            &format!("{CAPABILITIES_REL}\\FileAssociations"),
            Some(".html"),
            PROGID_HTML,
        )?;
        set_reg_value(&format!("{CAPABILITIES_REL}\\UrlAssociations"), Some("http"), PROGID_HTTP)?;
        set_reg_value(
            &format!("{CAPABILITIES_REL}\\UrlAssociations"),
            Some("https"),
            PROGID_HTTPS,
        )?;
        set_reg_value(
            &format!("{CAPABILITIES_REL}\\Startmenu"),
            Some("StartMenuInternet"),
            APP_NAME,
        )?;

        let client_base = "Software\\Clients\\StartMenuInternet\\Adlo";
        set_reg_value(client_base, None, APP_NAME)?;
        set_reg_value(
            &format!("{client_base}\\shell\\open\\command"),
            None,
            &format!("\"{}\"", exe.to_string_lossy()),
        )?;
        set_reg_value("Software\\RegisteredApplications", Some(APP_NAME), CAPABILITIES_REL)?;

        write_progid(PROGID_HTTP, "Adlo HTTP URL", exe, true)?;
        write_progid(PROGID_HTTPS, "Adlo HTTPS URL", exe, true)?;
        write_progid(PROGID_HTML, "Adlo HTML Document", exe, false)?;

        // SAFETY: SHCNF_IDLIST 配合 None 无需传入路径指针，仅广播关联变化。
        unsafe {
            SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None);
        }
        Ok(())
    }

    fn user_choice_progid(base_subkey: &str) -> Option<String> {
        // Windows 11 22H2+ 把有效关联写入 UserChoiceLatest\ProgId；旧 UserChoice 会残留
        // 之前的选择（实测：UserChoice=MSEdgeHTM、UserChoiceLatest=Adlo.Url.Http）。
        // 先读新结构，缺失再回退旧结构。
        read_reg_value(&format!("{base_subkey}\\UserChoiceLatest\\ProgId"), "ProgId")
            .filter(|value| !value.is_empty())
            .or_else(|| read_reg_value(&format!("{base_subkey}\\UserChoice"), "ProgId"))
    }

    pub(super) fn status() -> DefaultBrowserStatus {
        let http_default = user_choice_progid(
            "Software\\Microsoft\\Windows\\Shell\\Associations\\UrlAssociations\\http",
        )
        .is_some_and(|id| id.eq_ignore_ascii_case(PROGID_HTTP));
        let https_default = user_choice_progid(
            "Software\\Microsoft\\Windows\\Shell\\Associations\\UrlAssociations\\https",
        )
        .is_some_and(|id| id.eq_ignore_ascii_case(PROGID_HTTPS));
        let html_default = user_choice_progid(
            "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\FileExts\\.html",
        )
        .is_some_and(|id| id.eq_ignore_ascii_case(PROGID_HTML));
        DefaultBrowserStatus {
            supported: true,
            is_default: http_default && https_default && html_default,
            http_default,
            https_default,
            html_default,
        }
    }

    fn shell_open(operation: &str, target: &str) -> Result<(), String> {
        let op = wide(operation);
        let target_w = wide(target);
        // SAFETY: op/target_w 是 NUL 结尾 UTF-16 并存活到调用结束；其余指针与参数按 API 允许为 null。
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
            return Err(format!("ShellExecuteW({operation}) failed: {}", result.0 as isize));
        }
        Ok(())
    }

    pub fn open_default_apps_settings() -> Result<(), String> {
        shell_open("open", "ms-settings:defaultapps?registeredAppUser=Adlo")
    }

    fn candidate_browsers() -> Vec<PathBuf> {
        let mut found = Vec::new();
        let roots: Vec<PathBuf> = ["ProgramFiles", "ProgramFiles(x86)", "LOCALAPPDATA"]
            .into_iter()
            .filter_map(std::env::var_os)
            .map(PathBuf::from)
            .collect();
        for relative in [
            r"Microsoft\Edge\Application\msedge.exe",
            r"Google\Chrome\Application\chrome.exe",
            r"Mozilla Firefox\firefox.exe",
            r"BraveSoftware\Brave-Browser\Application\brave.exe",
        ] {
            for root in &roots {
                let candidate = root.join(relative);
                if candidate.is_file() && !found.contains(&candidate) {
                    found.push(candidate);
                }
            }
        }
        found
    }

    fn open_with_other_browser(url: &str) -> Result<(), String> {
        for browser in candidate_browsers() {
            let spawned = std::process::Command::new(&browser)
                .arg(url)
                .stdin(std::process::Stdio::null())
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .spawn();
            if spawned.is_ok() {
                return Ok(());
            }
        }
        tracing::warn!(
            "no alternative browser found; opening Windows default apps settings instead"
        );
        let _ = open_default_apps_settings();
        Ok(())
    }

    pub(super) fn open_external_smart(url: &str) -> Result<(), String> {
        let parsed = url::Url::parse(url).map_err(|e| format!("invalid URL: {e}"))?;
        let state = status();
        if adlo_handles_target(&parsed, &state) {
            return open_with_other_browser(url);
        }
        shell_open("open", url)
    }
}

/// 读取当前 Windows 默认浏览器接管状态。消费方：`commands::default_browser::default_browser_get_status`。
#[cfg(windows)]
pub(crate) fn status() -> DefaultBrowserStatus {
    platform::status()
}

/// 注册 Adlo 候选浏览器并打开 Windows 默认应用设置，返回最新状态。
/// 消费方：`commands::default_browser::default_browser_open_settings`。
#[cfg(windows)]
pub(crate) fn register_and_open_settings() -> Result<DefaultBrowserStatus, AppError> {
    let exe = std::env::current_exe()
        .map_err(|e| AppError::Internal(format!("current exe unavailable: {e}")))?;
    platform::register(&exe).map_err(AppError::Internal)?;
    platform::open_default_apps_settings().map_err(AppError::Internal)?;
    Ok(platform::status())
}

/// 非 Windows 平台不支持默认浏览器接管；返回不可用状态。
/// 消费方：`commands::default_browser::default_browser_get_status`（仅系统信息回显）。
#[cfg(not(windows))]
pub(crate) fn status() -> DefaultBrowserStatus {
    DefaultBrowserStatus {
        supported: false,
        is_default: false,
        http_default: false,
        https_default: false,
        html_default: false,
    }
}

/// 非 Windows 平台调用默认浏览器设置返回明确错误。消费方：`commands::default_browser`。
#[cfg(not(windows))]
pub(crate) fn register_and_open_settings() -> Result<DefaultBrowserStatus, AppError> {
    Err(AppError::InvalidInput("default browser takeover is Windows desktop only".to_string()))
}

/// 在外部打开 URL；若 Windows 默认关联指向 Adlo（含 Adlo 接管的 `.html`）则改用其他浏览器兜底。
/// 消费方：`commands::default_browser::window_open_external_url`。
pub(crate) fn open_external_smart(url: &str) -> Result<(), AppError> {
    #[cfg(windows)]
    {
        platform::open_external_smart(url).map_err(AppError::Internal)
    }
    #[cfg(not(windows))]
    {
        let parsed = url::Url::parse(url)
            .map_err(|e| AppError::InvalidInput(format!("invalid URL: {e}")))?;
        let _ = parsed;
        #[cfg(target_os = "macos")]
        {
            std::process::Command::new("open")
                .arg(url)
                .spawn()
                .map_err(|e| AppError::Internal(format!("open failed: {e}")))?;
            Ok(())
        }
        #[cfg(all(unix, not(target_os = "macos")))]
        {
            std::process::Command::new("xdg-open")
                .arg(url)
                .spawn()
                .map_err(|e| AppError::Internal(format!("xdg-open failed: {e}")))?;
            Ok(())
        }
        #[cfg(not(any(target_os = "macos", unix)))]
        {
            Err(AppError::InvalidInput(
                "opening external URLs is not supported on this platform".to_string(),
            ))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_accepts_http_https_html_and_rejects_other_targets() {
        assert_eq!(
            normalize_open_target("https://example.com/a?b=1").as_deref(),
            Some("https://example.com/a?b=1")
        );
        let file = normalize_open_target(r"C:\tmp\page.html").expect("html path");
        assert!(file.starts_with("file:///"));
        assert!(file.ends_with("page.html"));
        assert_eq!(normalize_open_target(r"C:\tmp\page.htm"), None);
        assert_eq!(normalize_open_target(r"C:\tmp\doc.pdf"), None);
        assert_eq!(normalize_open_target("javascript:alert(1)"), None);
        assert_eq!(normalize_open_target("file:///C:/tmp/doc.pdf"), None);
        assert_eq!(
            normalize_open_target("file:///C:/tmp/page.html").as_deref(),
            Some("file:///C:/tmp/page.html")
        );
    }

    #[test]
    fn extracts_only_adl_open_flag_value() {
        let args = vec![
            "--log-level".to_string(),
            "info".to_string(),
            "--adl-open".to_string(),
            "https://example.com".to_string(),
        ];
        assert_eq!(extract_external_open_target(&args).as_deref(), Some("https://example.com/"));
        assert_eq!(extract_external_open_target(&["--log-level".to_string()]), None);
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
        let parse = |value: &str| url::Url::parse(value).unwrap();
        assert!(adlo_handles_target(&parse("http://example.com"), &status));
        assert!(!adlo_handles_target(&parse("https://example.com"), &status));
        assert!(adlo_handles_target(&parse("file:///C:/tmp/page.html"), &status));
        assert!(!adlo_handles_target(&parse("file:///C:/tmp/page.htm"), &status));
        assert!(!adlo_handles_target(&parse("file:///C:/tmp/doc.pdf"), &status));
        assert!(!adlo_handles_target(&parse("mailto:a@b.com"), &status));
    }
}
