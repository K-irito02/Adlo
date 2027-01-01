//! Transient terminal runtime state polled from the backend.
//!
//! The authoritative screen lives in `TerminalSnapshot`; this state owns only
//! the monotonic event cursor and the side-channel notifications (cwd, title,
//! bell, OSC 52 clipboard) delivered by `GET /api/v1/pty/events`, plus the last
//! transport error per session. It never performs I/O and does not replace the
//! existing session lifecycle.

use std::collections::BTreeMap;

use adlo_protocol::{TerminalEvent, TerminalEventRecord, TerminalSnapshot};

/// Bounded recent OSC 52 clipboard events emitted as data only.
const MAX_CLIPBOARD_EVENTS: usize = 32;

/// One OSC 52 clipboard sequence observed for a session.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TerminalClipboardEvent {
    pub session_id: String,
    pub selection: String,
    pub text: String,
}

/// Per-session transient terminal state fed by event polling and snapshots.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TerminalRuntimeState {
    /// Last consumed/allocated event sequence per session (the `since` cursor).
    pub event_seq: BTreeMap<String, u64>,
    /// Normalized working directory reported by OSC 7/9;9 or a snapshot.
    pub reported_cwd: BTreeMap<String, String>,
    /// Latest OSC 0/2 title per session.
    pub title: BTreeMap<String, String>,
    /// BEL count observed per session.
    pub bell_count: BTreeMap<String, u64>,
    /// Cumulative events reported as dropped outside the retained window.
    pub dropped: BTreeMap<String, u64>,
    /// Recent OSC 52 clipboard events in arrival order (bounded).
    pub clipboard: Vec<TerminalClipboardEvent>,
    /// Last transport/backend error per session; cleared by a successful reply.
    pub errors: BTreeMap<String, String>,
}

impl TerminalRuntimeState {
    /// Last consumed event sequence for a session; zero when none was observed.
    pub fn last_event_seq(&self, session_id: &str) -> u64 {
        self.event_seq.get(session_id).copied().unwrap_or(0)
    }

    /// Cursor to pass as `since`, or `None` when no event was observed yet.
    pub fn since(&self, session_id: &str) -> Option<u64> {
        self.event_seq.get(session_id).copied()
    }

    /// Reported cwd for a session, normalized to a native drive path when the
    /// backend used an MSYS `/e/...` spelling.
    pub fn effective_cwd(&self, session_id: &str) -> Option<&str> {
        self.reported_cwd.get(session_id).map(String::as_str)
    }

    /// Latest reported title for a session.
    pub fn title(&self, session_id: &str) -> Option<&str> {
        self.title.get(session_id).map(String::as_str)
    }

    /// Number of BEL events observed for a session.
    pub fn bell_count(&self, session_id: &str) -> u64 {
        self.bell_count.get(session_id).copied().unwrap_or(0)
    }

    /// Cumulative dropped events reported for a session.
    pub fn dropped_count(&self, session_id: &str) -> u64 {
        self.dropped.get(session_id).copied().unwrap_or(0)
    }

    /// Alias for [`Self::dropped_count`] matching the response field name.
    pub fn dropped(&self, session_id: &str) -> u64 {
        self.dropped_count(session_id)
    }

    /// Last transport/backend error recorded for a session.
    pub fn last_error(&self, session_id: &str) -> Option<&str> {
        self.errors.get(session_id).map(String::as_str)
    }

    /// Adopt metadata carried by a snapshot without discarding richer event
    /// state (empty snapshot fields never clear previously reported values).
    pub fn observe_snapshot(&mut self, snapshot: &TerminalSnapshot) {
        let session_id = snapshot.session_id.as_str();
        if snapshot.event_seq > 0 || self.event_seq.contains_key(session_id) {
            let seq = self.last_event_seq(session_id).max(snapshot.event_seq);
            self.event_seq.insert(session_id.to_string(), seq);
        }
        let title = snapshot.title.trim();
        if !title.is_empty() {
            self.title.insert(session_id.to_string(), title.to_string());
        }
        if let Some(cwd) = normalize_reported_cwd(&snapshot.cwd) {
            self.reported_cwd.insert(session_id.to_string(), cwd);
        }
    }

    /// Record an explicitly reported cwd (OSC 7/9;9 or a shell report).
    pub fn report_cwd(&mut self, session_id: &str, cwd: &str) {
        if let Some(normalized) = normalize_reported_cwd(cwd) {
            self.reported_cwd.insert(session_id.to_string(), normalized);
        }
    }

    /// Apply one `GET /api/v1/pty/events` response for a session.
    pub fn apply_events(
        &mut self,
        session_id: &str,
        events: &[TerminalEventRecord],
        next_seq: u64,
        dropped: u64,
    ) {
        let mut observed_max = next_seq;
        for record in events {
            observed_max = observed_max.max(record.seq);
            match &record.event {
                TerminalEvent::Bell => {
                    *self.bell_count.entry(session_id.to_string()).or_insert(0) += 1;
                }
                TerminalEvent::Title { title } => {
                    let title = title.trim();
                    if title.is_empty() {
                        self.title.remove(session_id);
                    } else {
                        self.title.insert(session_id.to_string(), title.to_string());
                    }
                }
                TerminalEvent::Cwd { cwd } => {
                    if let Some(normalized) = normalize_reported_cwd(cwd) {
                        self.reported_cwd.insert(session_id.to_string(), normalized);
                    }
                }
                TerminalEvent::Clipboard { selection, text } => {
                    self.clipboard.push(TerminalClipboardEvent {
                        session_id: session_id.to_string(),
                        selection: selection.clone(),
                        text: text.clone(),
                    });
                    if self.clipboard.len() > MAX_CLIPBOARD_EVENTS {
                        let drain = self.clipboard.len() - MAX_CLIPBOARD_EVENTS;
                        self.clipboard.drain(0..drain);
                    }
                }
            }
        }
        let current = self.last_event_seq(session_id);
        let next = current.max(observed_max);
        self.event_seq.insert(session_id.to_string(), next);
        if dropped > 0 {
            *self.dropped.entry(session_id.to_string()).or_insert(0) += dropped;
        }
        self.errors.remove(session_id);
    }

    /// Remember a transport/backend failure for a session.
    pub fn record_error(&mut self, session_id: &str, message: impl Into<String>) {
        self.errors.insert(session_id.to_string(), message.into());
    }

    /// Clear a previous transport error for a session.
    pub fn clear_error(&mut self, session_id: &str) {
        self.errors.remove(session_id);
    }

    /// Drop all transient state for a closed session.
    pub fn forget_session(&mut self, session_id: &str) {
        self.event_seq.remove(session_id);
        self.reported_cwd.remove(session_id);
        self.title.remove(session_id);
        self.bell_count.remove(session_id);
        self.dropped.remove(session_id);
        self.errors.remove(session_id);
        self.clipboard
            .retain(|event| event.session_id != session_id);
    }
}

/// Normalize an MSYS-style single-drive path (`/e/workspaces/x` -> `E:\workspaces\x`).
/// Other paths are trimmed and returned unchanged; empty input yields `None`.
pub fn normalize_reported_cwd(raw: &str) -> Option<String> {
    let raw = raw.trim();
    if raw.is_empty() {
        return None;
    }
    let bytes = raw.as_bytes();
    if bytes.first() == Some(&b'/')
        && bytes.len() >= 2
        && bytes[1].is_ascii_alphabetic()
        && (bytes.len() == 2 || bytes[2] == b'/')
    {
        let drive = (bytes[1] as char).to_ascii_uppercase();
        let rest = if bytes.len() == 2 { "" } else { &raw[2..] };
        let rest = rest.replace('/', "\\");
        if rest.is_empty() {
            return Some(format!("{drive}:\\"));
        }
        return Some(format!("{drive}:{rest}"));
    }
    Some(raw.to_string())
}
