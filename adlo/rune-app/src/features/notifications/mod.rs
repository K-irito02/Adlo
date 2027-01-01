//! Notification center state + update-check UI state.
//!
//! Pure data and formatting helpers only; actions live in `app::update` and
//! rendering lives in `shell::titlebar` / `features::settings::view`.

use crate::i18n::{format_t, t};
use adlo_protocol::{GitSnapshot, Language, UpdateCheckResult, UpdateDecision};

/// Long sessions must not grow notification memory without bound (legacy cap).
pub const MAX_NOTIFICATIONS: usize = 100;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotificationKind {
    Conflict,
    Update,
}

#[derive(Clone, Debug, PartialEq)]
pub struct NotificationItem {
    pub id: String,
    pub kind: NotificationKind,
    /// Stored title (update cards carry `v{version}`; conflict cards are
    /// localized at render time from `notifConflictTitle`).
    pub title: String,
    pub summary: String,
    pub full_info: String,
    pub timestamp: u64,
    pub read: bool,
    pub expanded: bool,
    pub version: Option<String>,
    pub skipped: bool,
    pub source: Option<String>,
    pub download_url: Option<String>,
    pub notes: Option<String>,
}

impl NotificationItem {
    /// Human-readable full detail used by the copy action. For update cards the
    /// release notes are the full information; conflict cards already store it.
    pub fn copy_text(&self) -> String {
        if self.full_info.trim().is_empty() {
            self.summary.clone()
        } else {
            self.full_info.clone()
        }
    }
}

pub fn system_now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_millis() as u64)
        .unwrap_or(0)
}

#[derive(Clone, Debug, PartialEq)]
pub struct NotificationsState {
    pub items: Vec<NotificationItem>,
    pub panel_open: bool,
    /// Signature of the conflict set currently represented by notifications.
    pub conflict_signature: Option<String>,
    /// Wall clock used for relative-time rendering, refreshed by the poll loop.
    pub now_ms: u64,
    next_id: u64,
}

impl Default for NotificationsState {
    fn default() -> Self {
        Self {
            items: Vec::new(),
            panel_open: false,
            conflict_signature: None,
            now_ms: system_now_ms(),
            next_id: 1,
        }
    }
}

impl NotificationsState {
    pub fn unread_count(&self) -> usize {
        self.items.iter().filter(|item| !item.read).count()
    }

    pub fn badge_text(&self) -> Option<String> {
        let count = self.unread_count();
        if count == 0 {
            None
        } else if count > 99 {
            Some("99+".to_string())
        } else {
            Some(count.to_string())
        }
    }

    pub fn get(&self, id: &str) -> Option<&NotificationItem> {
        self.items.iter().find(|item| item.id == id)
    }

    pub fn get_mut(&mut self, id: &str) -> Option<&mut NotificationItem> {
        self.items.iter_mut().find(|item| item.id == id)
    }

    pub fn push_new(
        &mut self,
        kind: NotificationKind,
        title: String,
        summary: String,
        full_info: String,
        timestamp: u64,
    ) -> String {
        let id = format!("notif-{}", self.next_id);
        self.next_id = self.next_id.wrapping_add(1);
        self.items.insert(
            0,
            NotificationItem {
                id: id.clone(),
                kind,
                title,
                summary,
                full_info,
                timestamp,
                read: false,
                expanded: false,
                version: None,
                skipped: false,
                source: None,
                download_url: None,
                notes: None,
            },
        );
        self.truncate();
        id
    }

    pub fn remove(&mut self, id: &str) -> Option<NotificationItem> {
        let index = self.items.iter().position(|item| item.id == id)?;
        Some(self.items.remove(index))
    }

    pub fn clear(&mut self) {
        // Keep `conflict_signature`: a repeated refresh of the same unresolved
        // conflict must not recreate a card the user explicitly cleared.
        self.items.clear();
    }

    pub fn mark_read(&mut self, id: &str) {
        if let Some(item) = self.get_mut(id) {
            item.read = true;
        }
    }

    pub fn mark_all_read(&mut self) {
        for item in &mut self.items {
            item.read = true;
        }
    }

    pub fn toggle_expand(&mut self, id: &str) {
        if let Some(item) = self.get_mut(id) {
            item.expanded = !item.expanded;
        }
    }

    fn truncate(&mut self) {
        if self.items.len() > MAX_NOTIFICATIONS {
            self.items.truncate(MAX_NOTIFICATIONS);
        }
    }
}

/// Relative time label matching the legacy notification card:
/// just now / N min ago / N hr ago / N days ago (30-day buckets past a month).
pub fn format_relative_time(timestamp_ms: u64, now_ms: u64, language: Language) -> String {
    if now_ms < timestamp_ms {
        return String::new();
    }
    let seconds = (now_ms - timestamp_ms) / 1000;
    if seconds < 60 {
        return t(language, "relativeTimeJustNow").to_string();
    }
    let minutes = seconds / 60;
    if minutes < 60 {
        return format_t(
            language,
            "relativeTimeMinutesAgo",
            &[("n", &minutes.to_string())],
        );
    }
    let hours = minutes / 60;
    if hours < 24 {
        return format_t(
            language,
            "relativeTimeHoursAgo",
            &[("n", &hours.to_string())],
        );
    }
    let days = hours / 24;
    let display_days = if days < 30 { days } else { (days / 30) * 30 };
    format_t(
        language,
        "relativeTimeDaysAgo",
        &[("n", &display_days.to_string())],
    )
}

/// Stable conflict signature derived from real Git status data. `None` means
/// there is no conflict state to notify about.
pub fn conflict_signature(snapshot: &GitSnapshot) -> Option<String> {
    if !snapshot.is_repo || snapshot.conflicts.is_empty() {
        return None;
    }
    let mut files = snapshot.conflicts.clone();
    files.sort();
    files.dedup();
    let branch = snapshot.branch.clone().unwrap_or_default();
    Some(format!("{branch}|{}", files.join("\n")))
}

fn conflict_full_info(
    language: Language,
    branch: &str,
    files: &[String],
    timestamp_ms: u64,
) -> String {
    let mut lines = vec![
        format_t(
            language,
            "notifConflictBranch",
            &[("branch", if branch.is_empty() { "—" } else { branch })],
        ),
        format_t(
            language,
            "notifConflictTime",
            &[("time", &timestamp_ms.to_string())],
        ),
        t(language, "notifConflictFiles").to_string(),
    ];
    lines.extend(files.iter().map(|file| format!("  - {file}")));
    lines.join("\n")
}

/// Reconcile conflict notifications against the latest real Git snapshot:
/// - no conflicts -> remove stale conflict cards and reset the signature;
/// - new signature -> replace older conflict cards with one unread card;
/// - same signature -> do nothing (repeated refreshes never duplicate).
pub fn sync_conflict_notifications(
    notifications: &mut NotificationsState,
    snapshot: Option<&GitSnapshot>,
    language: Language,
    now_ms: u64,
) {
    let signature = snapshot.and_then(conflict_signature);
    if notifications.conflict_signature == signature {
        return;
    }
    notifications
        .items
        .retain(|item| item.kind != NotificationKind::Conflict);
    notifications.conflict_signature = signature.clone();
    let Some(signature) = signature else {
        return;
    };
    let Some(snapshot) = snapshot else {
        return;
    };
    let mut files = snapshot.conflicts.clone();
    files.sort();
    files.dedup();
    let branch = snapshot.branch.clone().unwrap_or_default();
    let summary = format_t(
        language,
        "notifConflictSummary",
        &[("count", &files.len().to_string())],
    );
    let full_info = conflict_full_info(language, &branch, &files, now_ms);
    let _ = signature;
    notifications.push_new(
        NotificationKind::Conflict,
        t(language, "notifConflictTitle").to_string(),
        summary,
        full_info,
        now_ms,
    );
}

pub fn update_notification_id(version: &str) -> String {
    format!("update-{version}")
}

/// Release notes are shown without trailing periods/whitespace (legacy card
/// convention); empty notes fall back to the localized "no notes" line.
pub fn clean_update_notes(notes: Option<&str>) -> String {
    notes
        .unwrap_or("")
        .trim_end_matches(|ch: char| ch == '。' || ch == '.' || ch.is_whitespace())
        .to_string()
}

/// Create or update the single update card for `version`; any card for a
/// different version is removed so only the active version stays actionable.
pub fn ensure_update_notification(
    notifications: &mut NotificationsState,
    version: &str,
    notes: Option<&str>,
    source: Option<&str>,
    download_url: Option<&str>,
    timestamp: u64,
    language: Language,
) -> String {
    notifications.items.retain(|item| {
        item.kind != NotificationKind::Update || item.version.as_deref() == Some(version)
    });
    let cleaned = clean_update_notes(notes);
    let summary = if cleaned.is_empty() {
        t(language, "updateNoNotes").to_string()
    } else {
        cleaned.clone()
    };
    let full_info = notes
        .map(str::trim)
        .filter(|raw| !raw.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| t(language, "updateNoNotes").to_string());
    if let Some(existing) = notifications.items.iter_mut().find(|item| {
        item.kind == NotificationKind::Update && item.version.as_deref() == Some(version)
    }) {
        existing.title = format!("v{version}");
        existing.summary = summary;
        existing.full_info = full_info;
        if existing.timestamp == 0 {
            existing.timestamp = timestamp;
        }
        existing.skipped = false;
        existing.source = source.map(str::to_string);
        existing.download_url = download_url.map(str::to_string);
        existing.notes = Some(cleaned);
        return existing.id.clone();
    }
    let id = update_notification_id(version);
    notifications.items.insert(
        0,
        NotificationItem {
            id: id.clone(),
            kind: NotificationKind::Update,
            title: format!("v{version}"),
            summary,
            full_info,
            timestamp,
            read: false,
            expanded: false,
            version: Some(version.to_string()),
            skipped: false,
            source: source.map(str::to_string),
            download_url: download_url.map(str::to_string),
            notes: Some(cleaned),
        },
    );
    notifications.truncate();
    id
}

pub fn remove_update_notifications(
    notifications: &mut NotificationsState,
    version: Option<&str>,
) -> usize {
    let before = notifications.items.len();
    notifications.items.retain(|item| {
        item.kind != NotificationKind::Update
            || version.is_some_and(|version| item.version.as_deref() != Some(version))
    });
    before - notifications.items.len()
}

pub fn remove_conflict_notifications(notifications: &mut NotificationsState) -> usize {
    let before = notifications.items.len();
    notifications
        .items
        .retain(|item| item.kind != NotificationKind::Conflict);
    notifications.conflict_signature = None;
    before - notifications.items.len()
}

/// Derived phase shown by the About update row.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum UpdatePhase {
    #[default]
    Idle,
    Checking,
    UpToDate,
    Available,
    Unavailable,
    Error,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct UpdateUiState {
    pub checking: bool,
    pub result: Option<UpdateCheckResult>,
    pub error: Option<String>,
    /// Whether the in-flight check came from an explicit user action (manual
    /// checks bypass "skip this version", matching the legacy behavior).
    pub manual_requested: bool,
    /// Optional wall-clock schedule (Rune clock seconds) for periodic checks.
    pub next_check_at: Option<f64>,
}

impl UpdateUiState {
    pub fn phase(&self) -> UpdatePhase {
        if self.checking {
            return UpdatePhase::Checking;
        }
        if self.error.is_some() {
            return UpdatePhase::Error;
        }
        match self.result.as_ref().map(|result| result.decision) {
            Some(UpdateDecision::UpdateAvailable) => UpdatePhase::Available,
            Some(UpdateDecision::UpToDate) => UpdatePhase::UpToDate,
            Some(UpdateDecision::Unavailable) => UpdatePhase::Unavailable,
            None => UpdatePhase::Idle,
        }
    }

    pub fn available_version(&self) -> Option<&str> {
        self.result
            .as_ref()
            .filter(|result| result.decision == UpdateDecision::UpdateAvailable)
            .and_then(|result| result.newest_version.as_deref())
    }

    pub fn available_notes(&self) -> Option<&str> {
        self.result
            .as_ref()
            .filter(|result| result.decision == UpdateDecision::UpdateAvailable)
            .and_then(|result| result.notes.as_deref())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn snapshot_with_conflicts(conflicts: &[&str]) -> GitSnapshot {
        GitSnapshot {
            is_repo: true,
            branch: Some("main".into()),
            head: Some("abc".into()),
            ahead: None,
            behind: None,
            staged: Vec::new(),
            unstaged: Vec::new(),
            untracked: Vec::new(),
            conflicts: conflicts.iter().map(|path| (*path).to_string()).collect(),
            captured_at: 1,
        }
    }

    #[test]
    fn relative_time_matches_legacy_buckets() {
        let now = 1_000_000_000u64;
        assert_eq!(
            format_relative_time(now - 30_000, now, Language::EnUs),
            "Just now"
        );
        assert_eq!(
            format_relative_time(now - 120_000, now, Language::ZhCn),
            "2 分钟前"
        );
        assert_eq!(
            format_relative_time(now - 2 * 3_600_000, now, Language::EnUs),
            "2 hr ago"
        );
        assert_eq!(
            format_relative_time(now - 2 * 86_400_000, now, Language::ZhCn),
            "2 天前"
        );
        assert_eq!(
            format_relative_time(now, now + 65 * 86_400_000, Language::EnUs),
            "60 days ago"
        );
        assert_eq!(format_relative_time(now + 1000, now, Language::EnUs), "");
    }

    #[test]
    fn conflict_sync_creates_dedupes_and_clears() {
        let mut state = NotificationsState::default();
        let snapshot = snapshot_with_conflicts(&["b.rs", "a.rs", "a.rs"]);
        sync_conflict_notifications(&mut state, Some(&snapshot), Language::EnUs, 10);
        assert_eq!(state.items.len(), 1);
        let item = &state.items[0];
        assert_eq!(item.kind, NotificationKind::Conflict);
        assert_eq!(state.unread_count(), 1);
        assert!(item.summary.contains("2"));
        assert!(item.full_info.contains("main"));
        assert!(item.full_info.contains("a.rs"));
        assert!(item.full_info.contains("b.rs"));

        // Same signature: repeated refresh does not duplicate.
        sync_conflict_notifications(&mut state, Some(&snapshot), Language::EnUs, 20);
        assert_eq!(state.items.len(), 1);
        assert_eq!(state.items[0].timestamp, 10);

        // Resolved conflicts remove the card.
        let clean = snapshot_with_conflicts(&[]);
        sync_conflict_notifications(&mut state, Some(&clean), Language::EnUs, 30);
        assert!(state.items.is_empty());
        assert!(state.conflict_signature.is_none());

        // New conflict set creates a new card.
        sync_conflict_notifications(
            &mut state,
            Some(&snapshot_with_conflicts(&["c.rs"])),
            Language::EnUs,
            40,
        );
        assert_eq!(state.items.len(), 1);
        assert!(state.items[0].summary.contains('1'));
    }

    #[test]
    fn update_notification_replaces_older_versions_and_keeps_single_card() {
        let mut state = NotificationsState::default();
        let id = ensure_update_notification(
            &mut state,
            "0.4.0",
            Some("## 修复\n- 修好"),
            Some("https://source"),
            Some("https://download"),
            100,
            Language::ZhCn,
        );
        assert_eq!(id, "update-0.4.0");
        assert_eq!(state.items.len(), 1);
        assert_eq!(state.items[0].summary, "## 修复\n- 修好");
        // Same version updates in place without duplicating.
        ensure_update_notification(
            &mut state,
            "0.4.0",
            Some("新的说明。"),
            Some("https://source2"),
            None,
            200,
            Language::EnUs,
        );
        assert_eq!(state.items.len(), 1);
        assert_eq!(state.items[0].summary, "新的说明");
        assert_eq!(state.items[0].timestamp, 100);
        // New version replaces old version card.
        ensure_update_notification(&mut state, "0.5.0", None, None, None, 300, Language::EnUs);
        assert_eq!(state.items.len(), 1);
        assert_eq!(state.items[0].version.as_deref(), Some("0.5.0"));
        assert_eq!(state.items[0].summary, "This release has no notes");
    }
}
