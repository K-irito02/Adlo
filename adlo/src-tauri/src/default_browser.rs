use adl_errors::AppError;
use serde::Serialize;
use std::path::Path;

/// 默认浏览器接管使用的固定标识与注册表路径（集中定义在此处）。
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

    trait PlatformOps {
        fn reg_set(&mut self, subkey: &str, name: Option<&str>, data: &str) -> Result<(), String>;
        fn reg_get(&self, subkey: &str, name: &str) -> Option<String>;
        fn notify_assoc_changed(&mut self);
        fn shell_open(&mut self, operation: &str, target: &str) -> Result<(), String>;
        fn existing_browsers(&self) -> Vec<PathBuf>;
        fn launch_browser(&mut self, executable: &Path, url: &str) -> bool;
    }

    struct Win32Platform;

    impl PlatformOps for Win32Platform {
        fn reg_set(&mut self, subkey: &str, name: Option<&str>, data: &str) -> Result<(), String> {
            set_reg_value(subkey, name, data)
        }

        fn reg_get(&self, subkey: &str, name: &str) -> Option<String> {
            read_reg_value(subkey, name)
        }

        fn notify_assoc_changed(&mut self) {
            // SAFETY: SHCNF_IDLIST 配合 None 无需传入路径指针，仅广播关联变化。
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

    fn command_line(exe: &Path) -> String {
        format!("\"{}\" {} \"%1\"", exe.to_string_lossy(), OPEN_FLAG)
    }

    fn write_progid<P: PlatformOps>(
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
        ops.reg_set(&format!("{base}\\shell\\open\\command"), None, &command_line(exe))?;
        ops.reg_set(&format!("{base}\\Application"), Some("ApplicationName"), APP_NAME)?;
        ops.reg_set(&format!("{base}\\Application"), Some("ApplicationIcon"), &icon)?;
        Ok(())
    }

    fn register_with<P: PlatformOps>(ops: &mut P, exe: &Path) -> Result<(), String> {
        let icon = format!("\"{}\",0", exe.to_string_lossy());
        ops.reg_set(CAPABILITIES_SUBKEY, Some("ApplicationName"), APP_NAME)?;
        ops.reg_set(CAPABILITIES_SUBKEY, Some("ApplicationDescription"), "Adlo built-in browser")?;
        ops.reg_set(CAPABILITIES_SUBKEY, Some("ApplicationIcon"), &icon)?;
        ops.reg_set(
            &format!("{CAPABILITIES_SUBKEY}\\FileAssociations"),
            Some(".html"),
            PROGID_HTML,
        )?;
        ops.reg_set(&format!("{CAPABILITIES_SUBKEY}\\UrlAssociations"), Some("http"), PROGID_HTTP)?;
        ops.reg_set(
            &format!("{CAPABILITIES_SUBKEY}\\UrlAssociations"),
            Some("https"),
            PROGID_HTTPS,
        )?;
        ops.reg_set(
            &format!("{CAPABILITIES_SUBKEY}\\Startmenu"),
            Some("StartMenuInternet"),
            APP_NAME,
        )?;

        ops.reg_set(CLIENT_SUBKEY, None, APP_NAME)?;
        ops.reg_set(
            &format!("{CLIENT_SUBKEY}\\shell\\open\\command"),
            None,
            &format!("\"{}\"", exe.to_string_lossy()),
        )?;
        ops.reg_set(REGISTERED_APPLICATIONS_SUBKEY, Some(APP_NAME), CAPABILITIES_SUBKEY)?;

        write_progid(ops, PROGID_HTTP, "Adlo HTTP URL", exe, true)?;
        write_progid(ops, PROGID_HTTPS, "Adlo HTTPS URL", exe, true)?;
        write_progid(ops, PROGID_HTML, "Adlo HTML Document", exe, false)?;

        ops.notify_assoc_changed();
        Ok(())
    }

    fn user_choice_progid<P: PlatformOps>(ops: &P, base_subkey: &str) -> Option<String> {
        // Windows 11 22H2+ 把有效关联写入 UserChoiceLatest\ProgId；旧 UserChoice 会残留
        // 之前的选择（实测：UserChoice=MSEdgeHTM、UserChoiceLatest=Adlo.Url.Http）。
        // 先读新结构，缺失再回退旧结构。
        ops.reg_get(&format!("{base_subkey}\\UserChoiceLatest\\ProgId"), "ProgId")
            .filter(|value| !value.is_empty())
            .or_else(|| ops.reg_get(&format!("{base_subkey}\\UserChoice"), "ProgId"))
    }

    fn status_with<P: PlatformOps>(ops: &P) -> DefaultBrowserStatus {
        let http_default = user_choice_progid(ops, &format!("{URL_ASSOCIATIONS_SUBKEY}\\http"))
            .is_some_and(|id| id.eq_ignore_ascii_case(PROGID_HTTP));
        let https_default = user_choice_progid(ops, &format!("{URL_ASSOCIATIONS_SUBKEY}\\https"))
            .is_some_and(|id| id.eq_ignore_ascii_case(PROGID_HTTPS));
        let html_default = user_choice_progid(ops, HTML_FILE_EXTS_SUBKEY)
            .is_some_and(|id| id.eq_ignore_ascii_case(PROGID_HTML));
        DefaultBrowserStatus {
            supported: true,
            is_default: http_default && https_default && html_default,
            http_default,
            https_default,
            html_default,
        }
    }

    fn execute_shell_open(operation: &str, target: &str) -> Result<(), String> {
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

    fn open_default_apps_settings_with<P: PlatformOps>(ops: &mut P) -> Result<(), String> {
        let target = format!("{DEFAULT_APPS_SETTINGS_PREFIX}{APP_NAME}");
        ops.shell_open("open", &target)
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

    fn open_with_other_browser<P: PlatformOps>(ops: &mut P, url: &str) -> Result<(), String> {
        for browser in ops.existing_browsers() {
            if ops.launch_browser(&browser, url) {
                return Ok(());
            }
        }
        tracing::warn!(
            "no alternative browser found; opening Windows default apps settings instead"
        );
        let _ = open_default_apps_settings_with(ops);
        Ok(())
    }

    fn open_external_smart_with<P: PlatformOps>(ops: &mut P, url: &str) -> Result<(), String> {
        let parsed = url::Url::parse(url).map_err(|e| format!("invalid URL: {e}"))?;
        let state = status_with(&*ops);
        if adlo_handles_target(&parsed, &state) {
            return open_with_other_browser(ops, url);
        }
        ops.shell_open("open", url)
    }

    fn register_and_open_settings_with<P: PlatformOps>(
        ops: &mut P,
        exe: &Path,
    ) -> Result<DefaultBrowserStatus, String> {
        register_with(ops, exe)?;
        open_default_apps_settings_with(ops)?;
        Ok(status_with(&*ops))
    }

    pub fn register_and_open_settings(exe: &Path) -> Result<DefaultBrowserStatus, String> {
        let mut ops = Win32Platform;
        register_and_open_settings_with(&mut ops, exe)
    }

    pub(super) fn status() -> DefaultBrowserStatus {
        let ops = Win32Platform;
        status_with(&ops)
    }

    pub(super) fn open_external_smart(url: &str) -> Result<(), String> {
        let mut ops = Win32Platform;
        open_external_smart_with(&mut ops, url)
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
                self.values.insert(Self::key(subkey, name), value.to_string());
            }

            fn value(&self, subkey: &str, name: Option<&str>) -> Option<&str> {
                self.values.get(&Self::key(subkey, name.unwrap_or(""))).map(String::as_str)
            }

            fn seed_user_choice(&mut self, kind: &str, latest: Option<&str>, old: Option<&str>) {
                let root = match kind {
                    "http" | "https" => format!("{URL_ASSOCIATIONS_SUBKEY}\\{kind}"),
                    ".html" => HTML_FILE_EXTS_SUBKEY.to_string(),
                    other => panic!("unexpected association kind: {other}"),
                };
                if let Some(value) = latest {
                    self.seed(&format!("{root}\\UserChoiceLatest\\ProgId"), "ProgId", value);
                }
                if let Some(value) = old {
                    self.seed(&format!("{root}\\UserChoice"), "ProgId", value);
                }
            }
        }

        impl PlatformOps for FakePlatform {
            fn reg_set(
                &mut self,
                subkey: &str,
                name: Option<&str>,
                data: &str,
            ) -> Result<(), String> {
                if self.fail_set_after.is_some_and(|limit| self.events.borrow().len() >= limit) {
                    return Err("injected registry write failure".to_string());
                }
                self.values.insert(Self::key(subkey, name.unwrap_or("")), data.to_string());
                self.events.borrow_mut().push(format!("set:{subkey}:{}", name.unwrap_or("")));
                Ok(())
            }

            fn reg_get(&self, subkey: &str, name: &str) -> Option<String> {
                self.events.borrow_mut().push(format!("get:{subkey}:{name}"));
                self.values.get(&Self::key(subkey, name)).cloned()
            }

            fn notify_assoc_changed(&mut self) {
                self.notify_count += 1;
                self.events.borrow_mut().push("notify".to_string());
            }

            fn shell_open(&mut self, operation: &str, target: &str) -> Result<(), String> {
                self.shell_opens.push((operation.to_string(), target.to_string()));
                self.events.borrow_mut().push(format!("shell:{operation}:{target}"));
                Ok(())
            }

            fn existing_browsers(&self) -> Vec<PathBuf> {
                self.browsers.clone()
            }

            fn launch_browser(&mut self, executable: &Path, url: &str) -> bool {
                self.launched.push((executable.to_path_buf(), url.to_string()));
                self.launch_results.get(self.launched.len() - 1).copied().unwrap_or(false)
            }
        }

        #[test]
        fn status_prefers_user_choice_latest_and_falls_back_to_user_choice() {
            let mut platform = FakePlatform::default();
            platform.seed_user_choice("http", Some(""), Some(PROGID_HTTP));
            platform.seed_user_choice("https", Some("adlo.url.https"), None);
            platform.seed_user_choice(".html", Some(PROGID_HTML), None);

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
            platform.seed_user_choice("http", Some("MSEdgeHTM"), Some(PROGID_HTTP));
            platform.seed_user_choice("https", Some(""), Some(PROGID_HTTPS));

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
                platform.value(CAPABILITIES_SUBKEY, Some("ApplicationName")),
                Some(APP_NAME)
            );
            assert_eq!(
                platform.value(&format!("{CAPABILITIES_SUBKEY}\\FileAssociations"), Some(".html")),
                Some(PROGID_HTML)
            );
            assert_eq!(
                platform.value(&format!("{CAPABILITIES_SUBKEY}\\UrlAssociations"), Some("http")),
                Some(PROGID_HTTP)
            );
            assert_eq!(
                platform.value(&format!("{CAPABILITIES_SUBKEY}\\UrlAssociations"), Some("https")),
                Some(PROGID_HTTPS)
            );
            assert_eq!(
                platform
                    .value(&format!("{CAPABILITIES_SUBKEY}\\Startmenu"), Some("StartMenuInternet")),
                Some(APP_NAME)
            );
            assert_eq!(platform.value(CLIENT_SUBKEY, None), Some(APP_NAME));
            assert_eq!(
                platform.value(&format!("{CLIENT_SUBKEY}\\shell\\open\\command"), None),
                Some(bare_exe.as_str())
            );
            assert_eq!(
                platform.value(REGISTERED_APPLICATIONS_SUBKEY, Some(APP_NAME)),
                Some(CAPABILITIES_SUBKEY)
            );
            assert_eq!(
                platform.value(&format!("Software\\Classes\\{PROGID_HTTP}"), None),
                Some("Adlo HTTP URL")
            );
            assert_eq!(
                platform.value(&format!("Software\\Classes\\{PROGID_HTTP}"), Some("URL Protocol")),
                Some("")
            );
            assert_eq!(
                platform.value(&format!("Software\\Classes\\{PROGID_HTTP}\\DefaultIcon"), None),
                Some(quoted_exe.as_str())
            );
            assert_eq!(
                platform.value(
                    &format!("Software\\Classes\\{PROGID_HTTP}\\shell\\open\\command"),
                    None
                ),
                Some(format!("\"{}\" {OPEN_FLAG} \"%1\"", exe.to_string_lossy()).as_str())
            );
            assert_eq!(
                platform.value(
                    &format!("Software\\Classes\\{PROGID_HTTP}\\Application"),
                    Some("ApplicationName")
                ),
                Some(APP_NAME)
            );
            assert_eq!(
                platform.value(&format!("Software\\Classes\\{PROGID_HTTPS}"), None),
                Some("Adlo HTTPS URL")
            );
            assert!(
                platform
                    .value(&format!("Software\\Classes\\{PROGID_HTML}"), Some("URL Protocol"))
                    .is_none()
            );

            let events = platform.events.borrow();
            let notify_index =
                events.iter().position(|event| event == "notify").expect("notify event");
            assert!(events[..notify_index].iter().all(|event| event.starts_with("set:")));
            let settings_uri = format!("{DEFAULT_APPS_SETTINGS_PREFIX}{APP_NAME}");
            assert_eq!(events[notify_index + 1], format!("shell:open:{settings_uri}"));
            assert_eq!(platform.shell_opens, vec![("open".to_string(), settings_uri)]);
            // 设置页打开之后才读取默认浏览器状态，且只包含读注册表事件。
            let status_read_index = events
                .iter()
                .position(|event| event.starts_with("get:"))
                .expect("status read event");
            assert_eq!(status_read_index, notify_index + 2);
            assert!(events[status_read_index..].iter().all(|event| event.starts_with("get:")));
            assert_eq!(
                events[status_read_index],
                format!("get:{URL_ASSOCIATIONS_SUBKEY}\\http\\UserChoiceLatest\\ProgId:ProgId")
            );
        }

        #[test]
        fn register_failure_stops_before_notify_and_settings() {
            let mut platform = FakePlatform { fail_set_after: Some(3), ..FakePlatform::default() };

            let error = match register_and_open_settings_with(&mut platform, Path::new("Adlo.exe"))
            {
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
            platform.seed_user_choice("http", Some(PROGID_HTTP), None);
            platform.browsers =
                vec![PathBuf::from(r"C:\Edge\msedge.exe"), PathBuf::from(r"C:\Chrome\chrome.exe")];
            platform.launch_results = vec![false, true];

            open_external_smart_with(&mut platform, "http://example.com/")
                .expect("open_external_smart_with should succeed");

            assert_eq!(
                platform.launched,
                vec![
                    (PathBuf::from(r"C:\Edge\msedge.exe"), "http://example.com/".to_string()),
                    (PathBuf::from(r"C:\Chrome\chrome.exe"), "http://example.com/".to_string()),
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
            platform.seed_user_choice("https", Some(PROGID_HTTPS), None);
            platform.browsers = vec![PathBuf::from(r"C:\Edge\msedge.exe")];
            platform.launch_results = vec![false];

            open_external_smart_with(&mut platform, "https://example.com/")
                .expect("open_external_smart_with should succeed");

            assert_eq!(platform.launched.len(), 1);
            assert_eq!(
                platform.shell_opens,
                vec![("open".to_string(), format!("{DEFAULT_APPS_SETTINGS_PREFIX}{APP_NAME}"))]
            );
        }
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
    platform::register_and_open_settings(&exe).map_err(AppError::Internal)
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
    fn registry_paths_and_settings_uri_stay_linked_to_app_name() {
        assert_eq!(CAPABILITIES_SUBKEY, format!("{CLIENT_SUBKEY}\\Capabilities"));
        assert_eq!(
            format!("{DEFAULT_APPS_SETTINGS_PREFIX}{APP_NAME}"),
            "ms-settings:defaultapps?registeredAppUser=Adlo"
        );
    }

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
