//! R5e browser download state: records, settings, progress rate samples,
//! pause confirmation and request generations. All I/O stays in effects.

use std::collections::{BTreeMap, BTreeSet};

use adlo_protocol::{BrowserDownloadRecord, BrowserDownloadSettings, BrowserDownloadState};
use rune::TextEdit;

/// Rolling transfer speed/ETA derived from consecutive progress samples.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DownloadRate {
    pub last_at: f64,
    pub last_bytes: u64,
    pub speed_bps: f64,
    pub eta_seconds: Option<f64>,
    pub has_sample: bool,
}

impl Default for DownloadRate {
    fn default() -> Self {
        Self {
            last_at: 0.0,
            last_bytes: 0,
            speed_bps: 0.0,
            eta_seconds: None,
            has_sample: false,
        }
    }
}

pub fn now_unix_secs_f64() -> f64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_secs_f64())
        .unwrap_or(0.0)
}

#[derive(Clone, Debug)]
pub struct BrowserDownloadsState {
    pub loaded: bool,
    pub loading: bool,
    pub error: Option<String>,
    pub records: Vec<BrowserDownloadRecord>,
    pub settings: BrowserDownloadSettings,
    pub settings_loaded: bool,
    pub settings_loading: bool,
    pub settings_error: Option<String>,
    /// Download popover (menu) visibility.
    pub open: bool,
    pub search: TextEdit,
    pub rates: BTreeMap<String, DownloadRate>,
    /// Record id awaiting the non-resumable pause confirmation dialog.
    pub pause_confirm: Option<String>,
    pub action_error: Option<String>,
    pub notice: Option<String>,
    pub settings_dialog_open: bool,
    pub list_generation: u64,
    pub settings_generation: u64,
    pub pending_list: Option<u64>,
    pub pending_settings: Option<u64>,
    pub redownloading: BTreeSet<String>,
}

impl Default for BrowserDownloadsState {
    fn default() -> Self {
        Self {
            loaded: false,
            loading: false,
            error: None,
            records: Vec::new(),
            settings: BrowserDownloadSettings::default(),
            settings_loaded: false,
            settings_loading: false,
            settings_error: None,
            open: false,
            search: TextEdit::new(""),
            rates: BTreeMap::new(),
            pause_confirm: None,
            action_error: None,
            notice: None,
            settings_dialog_open: false,
            list_generation: 0,
            settings_generation: 0,
            pending_list: None,
            pending_settings: None,
            redownloading: BTreeSet::new(),
        }
    }
}

impl BrowserDownloadsState {
    pub fn record(&self, id: &str) -> Option<&BrowserDownloadRecord> {
        self.records.iter().find(|record| record.id == id)
    }

    pub fn next_list_generation(&mut self) -> u64 {
        self.list_generation = self.list_generation.wrapping_add(1).max(1);
        self.list_generation
    }

    pub fn next_settings_generation(&mut self) -> u64 {
        self.settings_generation = self.settings_generation.wrapping_add(1).max(1);
        self.settings_generation
    }

    /// Apply one record update (event, route response or optimistic snapshot
    /// entry) and refresh the progress speed/ETA sample.
    pub fn upsert_record(&mut self, record: BrowserDownloadRecord, at: f64) {
        match record.state {
            BrowserDownloadState::InProgress => {
                let previous = self.rates.get(&record.id).copied();
                let rate = sample_rate(previous, &record, at);
                self.rates.insert(record.id.clone(), rate);
                self.redownloading.remove(&record.id);
            }
            _ => {
                self.rates.remove(&record.id);
                if record.state != BrowserDownloadState::Failed
                    && record.state != BrowserDownloadState::Canceled
                {
                    self.redownloading.remove(&record.id);
                }
            }
        }
        self.loaded = true;
        self.loading = false;
        self.pending_list = None;
        self.error = None;
        if let Some(existing) = self.records.iter_mut().find(|entry| entry.id == record.id) {
            *existing = record;
        } else {
            self.records.push(record);
        }
    }

    pub fn apply_snapshot(&mut self, mut downloads: Vec<BrowserDownloadRecord>) {
        // Preserve rates only for records that are still actively progressing.
        let active_ids: BTreeSet<String> = downloads
            .iter()
            .filter(|record| record.state == BrowserDownloadState::InProgress)
            .map(|record| record.id.clone())
            .collect();
        self.rates.retain(|id, _| active_ids.contains(id));
        self.redownloading
            .retain(|id| downloads.iter().any(|record| &record.id == id));
        downloads.sort_by(|left, right| {
            right
                .started_at
                .cmp(&left.started_at)
                .then_with(|| left.id.cmp(&right.id))
        });
        self.records = downloads;
        self.loaded = true;
        self.loading = false;
        self.pending_list = None;
        self.error = None;
    }

    pub fn apply_settings(&mut self, settings: BrowserDownloadSettings) {
        self.settings = settings;
        self.settings_loaded = true;
        self.settings_loading = false;
        self.pending_settings = None;
        self.settings_error = None;
    }

    pub fn search_query(&self) -> String {
        self.search.text.trim().to_ascii_lowercase()
    }

    /// Filtered by search query and sorted newest first.
    pub fn visible_records(&self) -> Vec<&BrowserDownloadRecord> {
        let query = self.search_query();
        let mut records: Vec<&BrowserDownloadRecord> = self
            .records
            .iter()
            .filter(|record| {
                query.is_empty()
                    || record.filename.to_lowercase().contains(&query)
                    || record.url.to_lowercase().contains(&query)
            })
            .collect();
        records.sort_by(|left, right| {
            right
                .started_at
                .cmp(&left.started_at)
                .then_with(|| left.id.cmp(&right.id))
        });
        records
    }

    pub fn active_count(&self) -> usize {
        self.records
            .iter()
            .filter(|record| record.state == BrowserDownloadState::InProgress)
            .count()
    }

    pub fn overall_active_progress(&self) -> f32 {
        let active: Vec<&BrowserDownloadRecord> = self
            .records
            .iter()
            .filter(|record| record.state == BrowserDownloadState::InProgress)
            .collect();
        let total: u64 = active.iter().filter_map(|record| record.total_bytes).sum();
        if total == 0 {
            return 0.0;
        }
        let received: u64 = active.iter().map(|record| record.received_bytes).sum();
        (received as f32 / total as f32).clamp(0.0, 1.0)
    }

    pub fn rate(&self, id: &str) -> Option<DownloadRate> {
        self.rates.get(id).copied()
    }

    pub fn progress_for(&self, record: &BrowserDownloadRecord) -> Option<f32> {
        let total = record.total_bytes?;
        if total == 0 {
            return None;
        }
        Some((record.received_bytes as f32 / total as f32).clamp(0.0, 1.0))
    }
}

fn sample_rate(
    previous: Option<DownloadRate>,
    record: &BrowserDownloadRecord,
    at: f64,
) -> DownloadRate {
    let Some(previous) = previous else {
        return DownloadRate {
            last_at: at,
            last_bytes: record.received_bytes,
            speed_bps: 0.0,
            eta_seconds: None,
            has_sample: true,
        };
    };
    if !previous.has_sample {
        return DownloadRate {
            last_at: at,
            last_bytes: record.received_bytes,
            speed_bps: 0.0,
            eta_seconds: None,
            has_sample: true,
        };
    }
    let mut speed = previous.speed_bps;
    let mut last_at = previous.last_at;
    let mut last_bytes = previous.last_bytes;
    if at > previous.last_at && record.received_bytes >= previous.last_bytes {
        let delta_bytes = (record.received_bytes - previous.last_bytes) as f64;
        let delta_time = at - previous.last_at;
        speed = if delta_time > 0.0 {
            delta_bytes / delta_time
        } else {
            previous.speed_bps
        };
        last_at = at;
        last_bytes = record.received_bytes;
    } else if record.received_bytes < previous.last_bytes {
        // Restart/redownload restart sample.
        last_at = at;
        last_bytes = record.received_bytes;
        speed = 0.0;
    }
    let eta_seconds = match record.total_bytes {
        Some(total) if speed > 0.0 && total > record.received_bytes => {
            Some((total - record.received_bytes) as f64 / speed)
        }
        Some(_) if speed > 0.0 => Some(0.0),
        _ => None,
    };
    DownloadRate {
        last_at,
        last_bytes,
        speed_bps: speed,
        eta_seconds,
        has_sample: true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(id: &str, bytes: u64, total: Option<u64>) -> BrowserDownloadRecord {
        BrowserDownloadRecord {
            id: id.into(),
            url: "https://example.test/a.bin".into(),
            filename: "a.bin".into(),
            path: "C:/Downloads/a.bin".into(),
            received_bytes: bytes,
            total_bytes: total,
            state: BrowserDownloadState::InProgress,
            started_at: 10,
            from_default_path: true,
            file_exists: true,
            ..BrowserDownloadRecord::default()
        }
    }

    #[test]
    fn speed_and_eta_are_computed_from_progress_samples() {
        let mut state = BrowserDownloadsState::default();
        state.upsert_record(record("a", 0, Some(1000)), 100.0);
        assert_eq!(state.rate("a").unwrap().speed_bps, 0.0);
        assert_eq!(state.rate("a").unwrap().eta_seconds, None);

        state.upsert_record(record("a", 100, Some(1000)), 101.0);
        let rate = state.rate("a").unwrap();
        assert!((rate.speed_bps - 100.0).abs() < 1e-6, "{rate:?}");
        assert!((rate.eta_seconds.unwrap() - 9.0).abs() < 1e-6, "{rate:?}");

        state.upsert_record(record("a", 250, Some(1000)), 102.0);
        let rate = state.rate("a").unwrap();
        assert!((rate.speed_bps - 150.0).abs() < 1e-6, "{rate:?}");
        assert!((rate.eta_seconds.unwrap() - 5.0).abs() < 1e-6, "{rate:?}");

        let mut done = record("a", 1000, Some(1000));
        done.state = BrowserDownloadState::Completed;
        state.upsert_record(done, 103.0);
        assert!(state.rate("a").is_none());
    }

    #[test]
    fn visible_records_filter_and_sort_newest_first() {
        let mut state = BrowserDownloadsState::default();
        let mut old = record("old", 1, Some(2));
        old.started_at = 10;
        let mut new = record("new", 1, Some(2));
        new.started_at = 20;
        new.filename = "report.pdf".into();
        state.apply_snapshot(vec![old, new]);
        let ids: Vec<&str> = state
            .visible_records()
            .into_iter()
            .map(|record| record.id.as_str())
            .collect();
        assert_eq!(ids, vec!["new", "old"]);
        state.search = TextEdit::new("report");
        let ids: Vec<&str> = state
            .visible_records()
            .into_iter()
            .map(|record| record.id.as_str())
            .collect();
        assert_eq!(ids, vec!["new"]);
        state.search = TextEdit::new("nomatch");
        assert!(state.visible_records().is_empty());
    }

    #[test]
    fn active_progress_aggregates_totals() {
        let mut state = BrowserDownloadsState::default();
        let first = record("a", 50, Some(100));
        let second = record("b", 50, Some(100));
        state.apply_snapshot(vec![first, second]);
        assert_eq!(state.active_count(), 2);
        assert!((state.overall_active_progress() - 0.5).abs() < 1e-6);
    }
}
