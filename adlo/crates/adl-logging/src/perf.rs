//! 自动性能遥测的滚动 JSONL 写入器。
//!
//! 语义：按本地时间 2 小时时间窗切分文件（`perf-logs-<YYYYMMDD-HHMMSS>.jsonl`）；
//! 单文件超过上限时在同一时间窗内追加 `-pN` 分片；只保留最近 N 个文件。
//! 写入频率低（前端每 10 秒一行），每行 flush 以保证崩溃后仍可取到最近采样。

use crate::error::{LogError, LogResult};

use chrono::{Local, TimeZone};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

const PERF_LOG_PREFIX: &str = "perf-logs";
/// 2 小时时间窗（秒）。
const PERF_WINDOW_SECS: i64 = 2 * 60 * 60;
/// 单个遥测文件上限（兜底提前切分）。
const PERF_MAX_FILE_BYTES: u64 = 16 * 1024 * 1024;
/// 保留最近文件数（12 × 2h ≈ 24h）。
const PERF_MAX_FILES: usize = 12;

#[derive(Debug, Default)]
struct PerfLogState {
    bucket: i64,
    part: u32,
    has_written: bool,
}

#[derive(Debug)]
pub(crate) struct PerfLog {
    log_dir: PathBuf,
    max_file_bytes: u64,
    max_files: usize,
    state: Mutex<PerfLogState>,
}

impl PerfLog {
    pub(crate) fn new(log_dir: &Path) -> Self {
        Self::with_limits(log_dir, PERF_MAX_FILE_BYTES, PERF_MAX_FILES)
    }

    fn with_limits(log_dir: &Path, max_file_bytes: u64, max_files: usize) -> Self {
        let perf = Self {
            log_dir: log_dir.to_path_buf(),
            max_file_bytes: max_file_bytes.max(1),
            max_files: max_files.max(1),
            state: Mutex::new(PerfLogState::default()),
        };
        // 启动时清理过期分片；失败不影响写入。
        let _ = perf.prune();
        perf
    }

    pub(crate) fn append(&self, line: &str) -> LogResult<()> {
        self.append_at(line, unix_secs(SystemTime::now()))
    }

    fn append_at(&self, line: &str, now_secs: i64) -> LogResult<()> {
        let mut state =
            self.state.lock().map_err(|_| LogError::Session("perf log lock poisoned".into()))?;
        let bucket = now_secs.div_euclid(PERF_WINDOW_SECS) * PERF_WINDOW_SECS;
        let mut part = if state.has_written && state.bucket == bucket { state.part } else { 0 };
        let line_bytes = line.len() as u64 + if line.ends_with('\n') { 0 } else { 1 };

        loop {
            let path = self.path_for(bucket, part);
            let existing = fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
            if existing == 0 || existing.saturating_add(line_bytes) <= self.max_file_bytes {
                break;
            }
            part = part
                .checked_add(1)
                .ok_or_else(|| LogError::Session("perf log part overflow".into()))?;
        }

        let path = self.path_for(bucket, part);
        let rotated = !state.has_written || state.bucket != bucket || state.part != part;
        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)
            .map_err(|e| LogError::Session(format!("open perf log failed: {e}")))?;
        file.write_all(line.as_bytes())
            .map_err(|e| LogError::Session(format!("write perf log failed: {e}")))?;
        if !line.ends_with('\n') {
            file.write_all(b"\n")
                .map_err(|e| LogError::Session(format!("write perf log newline failed: {e}")))?;
        }
        file.flush().map_err(|e| LogError::Session(format!("flush perf log failed: {e}")))?;
        state.bucket = bucket;
        state.part = part;
        state.has_written = true;
        drop(state);

        if rotated {
            let _ = self.prune();
        }
        Ok(())
    }

    fn path_for(&self, bucket: i64, part: u32) -> PathBuf {
        let window = Local.timestamp_opt(bucket, 0).single();
        let stamp = match window {
            Some(dt) => dt.format("%Y%m%d-%H%M%S").to_string(),
            None => bucket.to_string(),
        };
        if part == 0 {
            self.log_dir.join(format!("{PERF_LOG_PREFIX}-{stamp}.jsonl"))
        } else {
            self.log_dir.join(format!("{PERF_LOG_PREFIX}-{stamp}-p{part}.jsonl"))
        }
    }

    /// 只保留最近 `max_files` 个文件（按时间窗 + 分片序号排序）。
    fn prune(&self) -> LogResult<usize> {
        let entries = fs::read_dir(&self.log_dir)
            .map_err(|e| LogError::Session(format!("read perf log dir failed: {e}")))?;
        let mut files: Vec<(String, u32, PathBuf)> = Vec::new();
        for entry in entries.flatten() {
            let path = entry.path();
            let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            let Some(rest) = name
                .strip_prefix(&format!("{PERF_LOG_PREFIX}-"))
                .and_then(|s| s.strip_suffix(".jsonl"))
            else {
                continue;
            };
            let (base, part) = match rest.rsplit_once("-p") {
                Some((base, suffix)) if suffix.chars().all(|c| c.is_ascii_digit()) => {
                    (base.to_string(), suffix.parse::<u32>().unwrap_or(0))
                },
                _ => (rest.to_string(), 0),
            };
            files.push((base, part, path));
        }
        files.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)));
        if files.len() <= self.max_files {
            return Ok(0);
        }
        let remove = files.len() - self.max_files;
        let mut removed = 0usize;
        for (_, _, path) in files.into_iter().take(remove) {
            if fs::remove_file(path).is_ok() {
                removed += 1;
            }
        }
        Ok(removed)
    }
}

fn unix_secs(time: SystemTime) -> i64 {
    time.duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read_all(log_dir: &Path) -> Vec<(String, String)> {
        let mut entries: Vec<(String, String)> = fs::read_dir(log_dir)
            .unwrap()
            .flatten()
            .filter_map(|e| {
                let name = e.file_name().to_string_lossy().into_owned();
                if !name.starts_with("perf-logs-") || !name.ends_with(".jsonl") {
                    return None;
                }
                let content = fs::read_to_string(e.path()).unwrap();
                Some((name, content))
            })
            .collect();
        entries.sort_by(|a, b| a.0.cmp(&b.0));
        entries
    }

    #[test]
    fn rotates_on_two_hour_window_and_appends_newline() {
        let dir = tempfile::tempdir().unwrap();
        let log = PerfLog::new(dir.path());
        log.append_at("{\"a\":1}", 0).unwrap();
        log.append_at("{\"a\":2}", 3600).unwrap();
        log.append_at("{\"a\":3}", PERF_WINDOW_SECS).unwrap();
        let files = read_all(dir.path());
        assert_eq!(files.len(), 2, "same 2h window shares file; next window rotates");
        let first = files.iter().find(|(_, c)| c.contains("\"a\":1")).unwrap();
        assert!(first.1.contains("\"a\":2"));
        assert!(first.1.ends_with('\n'));
        let second = files.iter().find(|(_, c)| c.contains("\"a\":3")).unwrap();
        assert!(!second.1.contains("\"a\":1"));
    }

    #[test]
    fn splits_part_when_single_file_exceeds_cap() {
        let dir = tempfile::tempdir().unwrap();
        let log = PerfLog::with_limits(dir.path(), 24, 10);
        log.append_at("1234567890", 0).unwrap();
        log.append_at("abcdefghij", 1).unwrap();
        log.append_at("klmnopqrst", 2).unwrap();
        let files = read_all(dir.path());
        assert_eq!(files.len(), 2, "cap 24 bytes splits into part files");
        assert!(files.iter().any(|(n, _)| n.contains("-p1.jsonl")));
    }

    #[test]
    fn prunes_oldest_files_beyond_max_files() {
        let dir = tempfile::tempdir().unwrap();
        let log = PerfLog::with_limits(dir.path(), 1024, 3);
        for i in 1..=5 {
            let bucket = i * PERF_WINDOW_SECS;
            log.append_at(&format!("line-{i}"), bucket).unwrap();
        }
        let files = read_all(dir.path());
        assert_eq!(files.len(), 3);
        let joined: String = files.iter().map(|(_, c)| c.as_str()).collect();
        assert!(!joined.contains("line-1"));
        assert!(!joined.contains("line-2"));
        assert!(joined.contains("line-5"));
    }
}
