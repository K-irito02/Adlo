//! Pure R5b browser landing helpers: persisted shortcut/local-port mutation,
//! manual port validation, background adjustment bounds and local auth URL
//! classification. No I/O or views live here so the reducer stays pure.

use std::collections::BTreeSet;

use adlo_protocol::{
    BrowserBackgroundAdjust, BrowserBackgroundConfig, BrowserBackgroundFit, BrowserBackgroundMode,
    BrowserLandingSettings, BrowserLocalPort, BrowserPortDetails, BrowserPortScanEntry,
    BrowserShortcut, normalize_browser_url,
};

/// Local auth-aware loopback classifiers (legacy `localAuthPorts.ts`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LocalAuthOpener {
    Dsh,
}

pub const SCALE_MIN: f32 = 0.25;
pub const SCALE_MAX: f32 = 5.0;
pub const OFFSET_MIN: f32 = -50.0;
pub const OFFSET_MAX: f32 = 50.0;
pub const SCALE_STEP: f32 = 0.1;
pub const OFFSET_STEP: f32 = 5.0;

#[derive(Clone, Debug, Default)]
pub struct ShortcutDialogState {
    pub open: bool,
    pub editing_id: Option<String>,
    pub name: rune::TextEdit,
    pub url: rune::TextEdit,
    pub error: Option<String>,
}

impl ShortcutDialogState {
    pub fn open_add(&mut self) {
        self.open = true;
        self.editing_id = None;
        self.name = rune::TextEdit::new("");
        self.url = rune::TextEdit::new("");
        self.error = None;
    }

    pub fn open_edit(&mut self, shortcut: &BrowserShortcut) {
        self.open = true;
        self.editing_id = Some(shortcut.id.clone());
        self.name = rune::TextEdit::new(shortcut.name.clone());
        self.url = rune::TextEdit::new(shortcut.url.clone());
        self.error = None;
    }

    pub fn close(&mut self) {
        self.open = false;
        self.editing_id = None;
        self.name = rune::TextEdit::new("");
        self.url = rune::TextEdit::new("");
        self.error = None;
    }

    pub fn is_editing(&self) -> bool {
        self.editing_id.is_some()
    }
}

#[derive(Clone, Debug, Default)]
pub struct ManualPortDialogState {
    pub open: bool,
    pub port: rune::TextEdit,
    pub label: rune::TextEdit,
    pub error: Option<String>,
}

impl ManualPortDialogState {
    pub fn open(&mut self) {
        self.open = true;
        self.port = rune::TextEdit::new("");
        self.label = rune::TextEdit::new("");
        self.error = None;
    }

    pub fn close(&mut self) {
        self.open = false;
        self.port = rune::TextEdit::new("");
        self.label = rune::TextEdit::new("");
        self.error = None;
    }
}

#[derive(Clone, Debug)]
pub struct PortRenameState {
    pub id: String,
    pub port: u16,
    pub label: rune::TextEdit,
}

#[derive(Clone, Debug, Default)]
pub struct PortConfigState {
    pub open: bool,
    pub draft: Vec<u16>,
    pub input: rune::TextEdit,
    pub error: Option<String>,
}

impl PortConfigState {
    pub fn open(&mut self, configured: &[u16]) {
        self.open = true;
        self.draft = configured.to_vec();
        self.input = rune::TextEdit::new("");
        self.error = None;
    }

    pub fn close(&mut self) {
        self.open = false;
        self.draft.clear();
        self.input = rune::TextEdit::new("");
        self.error = None;
    }

    pub fn add_input(&mut self) -> bool {
        let Ok(port) = parse_port_text(&self.input.text) else {
            self.error = Some("browser.portInvalid".to_string());
            return false;
        };
        if self.draft.contains(&port) {
            self.error = Some("browser.portExists".to_string());
            return false;
        }
        self.draft.push(port);
        self.draft.sort_unstable();
        self.input = rune::TextEdit::new("");
        self.error = None;
        true
    }

    pub fn remove(&mut self, port: u16) {
        self.draft.retain(|entry| *entry != port);
    }

    pub fn reset(&mut self, defaults: &[u16]) {
        self.draft = defaults.to_vec();
        self.input = rune::TextEdit::new("");
        self.error = None;
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PortDetailsPending {
    pub port: u16,
    pub generation: u64,
    pub copy_pid: bool,
}

/// Parse a manual port input strictly: decimal digits only, 1..=65535.
pub fn parse_port_text(raw: &str) -> Result<u16, &'static str> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || !trimmed.chars().all(|ch| ch.is_ascii_digit()) || trimmed.len() > 5 {
        return Err("browser.portInvalid");
    }
    let port: u32 = trimmed.parse().map_err(|_| "browser.portInvalid")?;
    if !(1..=65535).contains(&port) {
        return Err("browser.portInvalid");
    }
    Ok(port as u16)
}

pub fn unique_id(prefix: &str, existing: impl IntoIterator<Item = String>) -> String {
    let existing: BTreeSet<String> = existing.into_iter().collect();
    let mut index = 1u64;
    loop {
        let candidate = format!("{prefix}-{index}");
        if !existing.contains(&candidate) {
            return candidate;
        }
        index += 1;
    }
}

pub fn sorted_shortcuts(settings: &BrowserLandingSettings) -> Vec<BrowserShortcut> {
    let mut shortcuts = settings.shortcuts.clone();
    shortcuts.sort_by_key(|shortcut| (shortcut.sort_order, shortcut.created_at));
    shortcuts
}

pub fn sorted_local_ports(settings: &BrowserLandingSettings) -> Vec<BrowserLocalPort> {
    let mut ports = settings.local_ports.clone();
    ports.sort_by_key(|port| (port.sort_order, port.last_alive_at));
    ports
}

pub fn add_shortcut(
    settings: &mut BrowserLandingSettings,
    name: &str,
    url: &str,
) -> Result<BrowserShortcut, &'static str> {
    let name = name.trim();
    if name.is_empty() {
        return Err("browser.shortcutNameRequired");
    }
    if url.trim().is_empty() {
        return Err("browser.shortcutUrlRequired");
    }
    let url = normalize_browser_url(url).map_err(|_| "browser.shortcutUrlInvalid")?;
    let id = unique_id(
        "shortcut",
        settings
            .shortcuts
            .iter()
            .map(|shortcut| shortcut.id.clone()),
    );
    let max_sort = settings
        .shortcuts
        .iter()
        .map(|shortcut| shortcut.sort_order)
        .max()
        .unwrap_or(0);
    let created_at = settings
        .shortcuts
        .iter()
        .map(|shortcut| shortcut.created_at)
        .max()
        .unwrap_or(0)
        .saturating_add(1);
    let shortcut = BrowserShortcut {
        id,
        name: name.to_string(),
        url,
        icon: None,
        sort_order: max_sort.saturating_add(1),
        created_at,
    };
    settings.shortcuts.push(shortcut.clone());
    Ok(shortcut)
}

pub fn update_shortcut(
    settings: &mut BrowserLandingSettings,
    id: &str,
    name: &str,
    url: &str,
) -> Result<(), &'static str> {
    let name = name.trim();
    if name.is_empty() {
        return Err("browser.shortcutNameRequired");
    }
    if url.trim().is_empty() {
        return Err("browser.shortcutUrlRequired");
    }
    let url = normalize_browser_url(url).map_err(|_| "browser.shortcutUrlInvalid")?;
    let Some(shortcut) = settings.shortcuts.iter_mut().find(|entry| entry.id == id) else {
        return Err("browser.shortcutNotFound");
    };
    shortcut.name = name.to_string();
    shortcut.url = url;
    Ok(())
}

pub fn delete_shortcut(settings: &mut BrowserLandingSettings, id: &str) -> bool {
    let before = settings.shortcuts.len();
    settings.shortcuts.retain(|shortcut| shortcut.id != id);
    settings.shortcuts.len() != before
}

/// Move a shortcut by `offset` positions in the sorted order and normalize
/// sort orders to the resulting indices.
pub fn move_shortcut(settings: &mut BrowserLandingSettings, id: &str, offset: i32) -> bool {
    let mut shortcuts = sorted_shortcuts(settings);
    let Some(index) = shortcuts.iter().position(|shortcut| shortcut.id == id) else {
        return false;
    };
    let target = (index as i64 + i64::from(offset)).clamp(0, shortcuts.len() as i64 - 1) as usize;
    if target == index {
        return false;
    }
    let moved = shortcuts.remove(index);
    shortcuts.insert(target, moved);
    for (order, shortcut) in shortcuts.iter_mut().enumerate() {
        shortcut.sort_order = order as i64;
    }
    settings.shortcuts = shortcuts;
    true
}

pub fn add_manual_port(
    settings: &mut BrowserLandingSettings,
    raw_port: &str,
    label: &str,
) -> Result<BrowserLocalPort, &'static str> {
    let port = parse_port_text(raw_port)?;
    if settings
        .local_ports
        .iter()
        .any(|entry| entry.host.eq_ignore_ascii_case("localhost") && entry.port == port)
    {
        return Err("browser.portExists");
    }
    let id = unique_id(
        "localport",
        settings.local_ports.iter().map(|entry| entry.id.clone()),
    );
    let max_sort = settings
        .local_ports
        .iter()
        .map(|entry| entry.sort_order)
        .max()
        .unwrap_or(0);
    let label = label.trim();
    let entry = BrowserLocalPort {
        id,
        host: "localhost".to_string(),
        port,
        label: (!label.is_empty()).then(|| label.to_string()),
        is_auto_discovered: false,
        healthy: false,
        last_alive_at: 0,
        sort_order: max_sort.saturating_add(1),
    };
    settings.local_ports.push(entry.clone());
    Ok(entry)
}

pub fn remove_local_port(settings: &mut BrowserLandingSettings, id: &str) -> bool {
    let before = settings.local_ports.len();
    settings.local_ports.retain(|entry| entry.id != id);
    settings.local_ports.len() != before
}

pub fn rename_local_port(settings: &mut BrowserLandingSettings, id: &str, label: &str) -> bool {
    let label = label.trim();
    let Some(entry) = settings.local_ports.iter_mut().find(|entry| entry.id == id) else {
        return false;
    };
    entry.label = (!label.is_empty()).then(|| label.to_string());
    true
}

pub fn local_port_url(port: &BrowserLocalPort) -> String {
    let host = port.host.trim();
    let host = if host.is_empty() { "localhost" } else { host };
    if host.starts_with("http://") || host.starts_with("https://") {
        format!("{}/", host.trim_end_matches('/'))
    } else {
        format!("http://{host}:{}", port.port)
    }
}

fn is_loopback_host(host: &str) -> bool {
    let host = host.trim().to_ascii_lowercase();
    if host == "localhost" || host == "::1" {
        return true;
    }
    let parts: Vec<&str> = host.split('.').collect();
    parts.len() == 4
        && parts[0] == "127"
        && parts
            .iter()
            .all(|part| !part.is_empty() && part.parse::<u8>().is_ok())
}

/// Classify a loopback URL that needs the legacy DSH auth flow. Resolution of
/// the real tokenized entry URL is not available in R5b; callers open the
/// original URL truthfully.
pub fn classify_local_auth_url(raw: &str) -> Option<LocalAuthOpener> {
    let trimmed = raw.trim();
    let lower = trimmed.to_ascii_lowercase();
    let rest = lower
        .strip_prefix("http://")
        .or_else(|| lower.strip_prefix("https://"))?;
    let (authority, path) = match rest.find('/') {
        Some(index) => (&rest[..index], &rest[index..]),
        None => (rest, "/"),
    };
    if authority.is_empty() {
        return None;
    }
    let (host, port) = if let Some(stripped) = authority.strip_prefix('[') {
        let end = stripped.find(']')?;
        let host = &stripped[..end];
        let remainder = &stripped[end + 1..];
        let port = remainder.strip_prefix(':')?;
        (host, port)
    } else {
        authority.rsplit_once(':')?
    };
    if port != "3080" || !is_loopback_host(host) {
        return None;
    }
    if path == "/api" || path.starts_with("/api/") {
        return None;
    }
    Some(LocalAuthOpener::Dsh)
}

pub fn background_adjust(config: &BrowserBackgroundConfig) -> BrowserBackgroundAdjust {
    config.adjust.clone().unwrap_or_default()
}

pub fn set_background_fit(settings: &mut BrowserLandingSettings, fit: BrowserBackgroundFit) {
    if settings.background.mode == BrowserBackgroundMode::Video
        && fit == BrowserBackgroundFit::Repeat
    {
        settings.background.fit = BrowserBackgroundFit::Cover;
    } else {
        settings.background.fit = fit;
    }
    settings.background.adjust = Some(BrowserBackgroundAdjust::default());
}

pub fn adjust_background_scale(settings: &mut BrowserLandingSettings, delta: f32) {
    let mut adjust = background_adjust(&settings.background);
    if delta.is_finite() {
        adjust.scale = (adjust.scale + delta).clamp(SCALE_MIN, SCALE_MAX);
    }
    settings.background.adjust = Some(adjust);
}

pub fn adjust_background_offset(settings: &mut BrowserLandingSettings, dx: f32, dy: f32) {
    let mut adjust = background_adjust(&settings.background);
    if dx.is_finite() {
        adjust.offset_x = (adjust.offset_x + dx).clamp(OFFSET_MIN, OFFSET_MAX);
    }
    if dy.is_finite() {
        adjust.offset_y = (adjust.offset_y + dy).clamp(OFFSET_MIN, OFFSET_MAX);
    }
    settings.background.adjust = Some(adjust);
}

pub fn reset_background_adjust(settings: &mut BrowserLandingSettings) {
    settings.background.adjust = Some(BrowserBackgroundAdjust::default());
}

pub fn clear_background(settings: &mut BrowserLandingSettings) {
    settings.background = BrowserBackgroundConfig::default();
}

pub fn pick_background(settings: &mut BrowserLandingSettings, path: &str) -> Option<String> {
    let path = path.trim();
    if path.is_empty() {
        return None;
    }
    let file_name = path
        .rsplit(['/', '\\'])
        .next()
        .filter(|name| !name.is_empty())
        .map(str::to_string);
    settings.background.mode = BrowserBackgroundMode::Image;
    settings.background.asset_path = Some(path.to_string());
    settings.background.file_name = file_name;
    Some(path.to_string())
}

pub fn scan_request_ports(settings: &BrowserLandingSettings) -> Vec<u16> {
    let mut ports = settings.configured_ports.clone();
    ports.extend(settings.local_ports.iter().map(|entry| entry.port));
    ports.sort_unstable();
    ports.dedup();
    ports
}

pub fn details_from_scan_entry(entry: &BrowserPortScanEntry) -> BrowserPortDetails {
    BrowserPortDetails {
        port: entry.port,
        is_open: entry.is_open,
        protocol: entry.protocol.clone(),
        local_address: entry.local_address.clone(),
        processes: entry.processes.clone(),
        process_error: entry.process_error.clone(),
    }
}
