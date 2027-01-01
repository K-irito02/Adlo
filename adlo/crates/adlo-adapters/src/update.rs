//! Pure application-update rules: source order, platform keys, version
//! selection and release-note summarization.
//!
//! This module performs no network I/O, downloads or installation. Manifest
//! fetching, signature verification and installer launch belong to the desktop
//! shell/updater integration; keeping the decision rules here makes them
//! unit-testable without touching the network.

use std::time::Duration;

use adlo_protocol::{UpdateCheckResult, UpdateDecision, UpdateSourceResult, UpdateSourceStateKind};
use semver::Version;

use crate::download_source::{self, DownloadSourceConfig};

/// Update source order: Gitee first (more reliable from mainland China),
/// GitHub as fallback. Order is semantic: on equal versions the first hit wins;
/// when sources report different versions the newest wins (see [`decide`]).
pub const UPDATE_SOURCES: [&str; 2] = [
    "https://gitee.com/K_irito/Adlo/raw/main/release/latest.json",
    "https://github.com/K-irito02/Adlo/releases/latest/download/latest.json",
];

/// Manifest `platforms` key: `OS-ARCH`, e.g. `windows-x86_64`.
/// Unknown combinations return an error instead of guessing a key.
pub fn target_key(os: &str, arch: &str) -> Result<String, String> {
    let os = match os {
        "windows" | "darwin" | "linux" => os,
        other => return Err(format!("unsupported update os: {other}")),
    };
    let arch = match arch {
        "x86_64" | "aarch64" | "i686" | "armv7" => arch,
        other => return Err(format!("unsupported update arch: {other}")),
    };
    Ok(format!("{os}-{arch}"))
}

/// One source's tri-state answer during a single check.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourceState<'a> {
    /// The source reports an available version.
    Update(&'a str),
    /// The source explicitly reports "up to date".
    UpToDate,
    /// The source is unavailable (network/parse/manifest error).
    Unavailable,
}

/// Merged conclusion across sources; the index points into the `states` slice.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Decision {
    /// At least one source says "up to date" and no source reports an update.
    UpToDate,
    /// Selected `states[index]` (`Update`, highest semver wins).
    Found(usize),
    /// Every source was unavailable; this is the only real failure.
    Unavailable,
}

/// Merge multi-source answers:
/// - any `Update` -> pick the highest version;
/// - otherwise any `UpToDate` -> up to date (one source failing must not flip it);
/// - all `Unavailable` -> failure.
pub fn decide(states: &[SourceState<'_>]) -> Decision {
    let mut best: Option<(Version, usize)> = None;
    let mut any_up_to_date = false;
    for (index, state) in states.iter().enumerate() {
        match state {
            SourceState::Update(version) => {
                if let Some(parsed) = parse_version(version) {
                    if best.as_ref().is_none_or(|(current, _)| parsed > *current) {
                        best = Some((parsed, index));
                    }
                }
            }
            SourceState::UpToDate => any_up_to_date = true,
            SourceState::Unavailable => {}
        }
    }
    match best {
        Some((_, index)) => Decision::Found(index),
        None if any_up_to_date => Decision::UpToDate,
        None => Decision::Unavailable,
    }
}

/// Candidate version answered by one source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceCandidate<'a> {
    pub source: &'a str,
    pub version: &'a str,
}

/// Pick the newest candidate across sources; unparseable versions are ignored.
/// Returns `None` when no candidate has a usable version.
pub fn newest_candidate<'a>(
    candidates: &'a [SourceCandidate<'a>],
) -> Option<&'a SourceCandidate<'a>> {
    candidates
        .iter()
        .filter_map(|candidate| {
            parse_version(candidate.version).map(|version| (version, candidate))
        })
        .max_by(|(left, _), (right, _)| left.cmp(right))
        .map(|(_, candidate)| candidate)
}

/// Parse a manifest version, tolerating an optional `v` prefix.
pub fn parse_version(raw: &str) -> Option<Version> {
    Version::parse(raw.trim().trim_start_matches(['v', 'V'])).ok()
}

/// Whether `candidate` is newer than `current`; parse failures count as "not newer".
pub fn is_newer(candidate: &str, current: &str) -> bool {
    match (parse_version(candidate), parse_version(current)) {
        (Some(candidate), Some(current)) => candidate > current,
        _ => false,
    }
}

/// Summarize release notes into plain text for a card: select the section for
/// `language`, strip Markdown markers, keep paragraph line breaks, and truncate
/// on a character boundary with an ellipsis.
///
/// The convention is Chinese first, then `## English` (or `## 英文`):
/// - `language == "en"` with an English section -> only that section;
/// - `language == "zh"` with an English section -> only the Chinese part before it;
/// - no English section -> the whole text (older single-language notes).
pub fn summarize_notes(raw: &str, language: &str, max_chars: usize) -> String {
    let normalized = raw.replace("\r\n", "\n");
    let lines: Vec<&str> = normalized.lines().collect();
    let english_start = lines
        .iter()
        .position(|line| is_english_section_heading(line));
    let selected: &[&str] = match (language, english_start) {
        ("en", Some(index)) => &lines[index + 1..],
        ("zh", Some(index)) => &lines[..index],
        _ => &lines,
    };

    let mut cleaned: Vec<String> = Vec::new();
    for line in selected {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            // Keep at most one blank line between paragraphs; drop leading blanks.
            if cleaned.last().is_some_and(|last| !last.is_empty()) {
                cleaned.push(String::new());
            }
            continue;
        }
        let line = clean_markdown_line(trimmed);
        if !line.is_empty() {
            cleaned.push(line);
        }
    }
    while cleaned.last().is_some_and(|line| line.is_empty()) {
        cleaned.pop();
    }

    truncate_chars(&cleaned.join("\n"), max_chars)
}

/// Language divider heading in release notes: `## English` / `## 英文`.
fn is_english_section_heading(line: &str) -> bool {
    let heading = line.trim().trim_start_matches('#').trim();
    heading.eq_ignore_ascii_case("english") || heading == "英文"
}

/// Strip leading Markdown markers (headings, quotes, list markers) and inline
/// markers (backticks, links, emphasis).
fn clean_markdown_line(line: &str) -> String {
    let head = line
        .trim_start_matches(['#', '>', '*', '-', '+', '`', '_'])
        .trim();
    let inline = clean_inline_markdown(head);
    inline.trim_end_matches(['*', '_', '`']).trim().to_string()
}

/// Inline markers: `` `code` `` drops backticks, `[text](url)` keeps `text`,
/// and `**`/`__`/`~~` pairs are removed.
fn clean_inline_markdown(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut index = 0;
    while index < chars.len() {
        let current = chars[index];
        if current == '`' {
            if let Some(offset) = chars[index + 1..].iter().position(|ch| *ch == '`') {
                out.extend(&chars[index + 1..index + 1 + offset]);
                index = index + offset + 2;
                continue;
            }
        }
        if current == '[' {
            if let Some(close) = chars[index + 1..].iter().position(|ch| *ch == ']') {
                let text_end = index + 1 + close;
                if chars.get(text_end + 1) == Some(&'(') {
                    if let Some(paren) = chars[text_end + 2..].iter().position(|ch| *ch == ')') {
                        out.extend(&chars[index + 1..text_end]);
                        index = text_end + 2 + paren + 1;
                        continue;
                    }
                }
            }
        }
        out.push(current);
        index += 1;
    }
    out.replace("**", "").replace("__", "").replace("~~", "")
}

fn truncate_chars(text: &str, max_chars: usize) -> String {
    if max_chars == 0 {
        return String::new();
    }
    let mut out: String = text.chars().take(max_chars).collect();
    if text.chars().count() > max_chars {
        out.push('…');
    }
    out
}

/// Per-source manifest fetch timeout (matches the legacy updater check).
pub const UPDATE_CHECK_TIMEOUT: Duration = Duration::from_secs(10);
/// Character cap for summarized release notes stored in check results.
pub const NOTES_MAX_CHARS: usize = 8000;

/// Parsed `latest.json` manifest for one target platform.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateManifest {
    pub version: String,
    pub notes: Option<String>,
    pub published_at: Option<String>,
    pub download_url: Option<String>,
}

/// Validate a full target key (`windows-x86_64`) against the known key set.
pub fn validate_target_key(target: &str) -> Result<(), String> {
    let Some((os, arch)) = target.trim().split_once('-') else {
        return Err(format!("unsupported update target: {target}"));
    };
    let key = target_key(os, arch)?;
    if key == target.trim() {
        Ok(())
    } else {
        Err(format!("unsupported update target: {target}"))
    }
}

/// Parse a `latest.json` manifest and select the entry for `target`.
pub fn parse_manifest(raw: &str, target: &str) -> Result<UpdateManifest, String> {
    let value: serde_json::Value =
        serde_json::from_str(raw).map_err(|error| format!("invalid manifest JSON: {error}"))?;
    let raw_version = value
        .get("version")
        .and_then(serde_json::Value::as_str)
        .map(str::trim)
        .filter(|version| !version.is_empty())
        .ok_or_else(|| "manifest is missing version".to_string())?;
    let version = raw_version.trim_start_matches(['v', 'V']);
    if parse_version(version).is_none() {
        return Err(format!("manifest has invalid version: {raw_version}"));
    }
    let platforms = value
        .get("platforms")
        .and_then(serde_json::Value::as_object)
        .ok_or_else(|| "manifest is missing platforms".to_string())?;
    let entry = platforms
        .get(target)
        .ok_or_else(|| format!("manifest does not list target {target}"))?;
    Ok(UpdateManifest {
        version: version.to_string(),
        notes: value
            .get("notes")
            .and_then(serde_json::Value::as_str)
            .map(str::to_string),
        published_at: value
            .get("pub_date")
            .and_then(serde_json::Value::as_str)
            .map(str::to_string),
        download_url: entry
            .get("url")
            .and_then(serde_json::Value::as_str)
            .map(str::to_string),
    })
}

/// One source's fetch result used by the pure evaluator.
#[derive(Debug, Clone)]
pub struct UpdateSourceOutcome {
    pub source: String,
    pub manifest: Result<UpdateManifest, String>,
}

/// Pure multi-source evaluation shared by real checks and unit tests.
pub fn evaluate_update_check(
    current_version: &str,
    language: &str,
    outcomes: &[UpdateSourceOutcome],
    checked_at: u64,
) -> UpdateCheckResult {
    let states: Vec<SourceState<'_>> = outcomes
        .iter()
        .map(|outcome| match &outcome.manifest {
            Ok(manifest) if is_newer(&manifest.version, current_version) => {
                SourceState::Update(manifest.version.as_str())
            }
            Ok(_) => SourceState::UpToDate,
            Err(_) => SourceState::Unavailable,
        })
        .collect();
    let decision = decide(&states);
    let source_results: Vec<UpdateSourceResult> = outcomes
        .iter()
        .zip(states.iter())
        .map(|(outcome, state)| match state {
            SourceState::Update(version) => UpdateSourceResult {
                source: outcome.source.clone(),
                state: UpdateSourceStateKind::Update,
                version: Some((*version).to_string()),
                error: None,
            },
            SourceState::UpToDate => UpdateSourceResult {
                source: outcome.source.clone(),
                state: UpdateSourceStateKind::UpToDate,
                version: outcome
                    .manifest
                    .as_ref()
                    .ok()
                    .map(|manifest| manifest.version.clone()),
                error: None,
            },
            SourceState::Unavailable => UpdateSourceResult {
                source: outcome.source.clone(),
                state: UpdateSourceStateKind::Unavailable,
                version: None,
                error: outcome.manifest.as_ref().err().cloned(),
            },
        })
        .collect();

    match decision {
        Decision::Found(index) => {
            let manifest = outcomes[index]
                .manifest
                .as_ref()
                .expect("decide only selects a fetched manifest");
            let notes = manifest
                .notes
                .as_deref()
                .map(|raw| summarize_notes(raw, language, NOTES_MAX_CHARS))
                .filter(|notes| !notes.is_empty());
            UpdateCheckResult {
                current_version: current_version.to_string(),
                decision: UpdateDecision::UpdateAvailable,
                newest_version: Some(manifest.version.clone()),
                notes,
                download_url: manifest.download_url.clone(),
                source: Some(outcomes[index].source.clone()),
                sources: source_results,
                error: None,
                checked_at,
            }
        }
        Decision::UpToDate => UpdateCheckResult {
            current_version: current_version.to_string(),
            decision: UpdateDecision::UpToDate,
            newest_version: None,
            notes: None,
            download_url: None,
            source: None,
            sources: source_results,
            error: None,
            checked_at,
        },
        Decision::Unavailable => {
            let messages: Vec<String> = outcomes
                .iter()
                .filter_map(|outcome| outcome.manifest.as_ref().err().cloned())
                .collect();
            UpdateCheckResult {
                current_version: current_version.to_string(),
                decision: UpdateDecision::Unavailable,
                newest_version: None,
                notes: None,
                download_url: None,
                source: None,
                sources: source_results,
                error: Some(if messages.is_empty() {
                    "no update sources are configured".to_string()
                } else {
                    messages.join(" | ")
                }),
                checked_at,
            }
        }
    }
}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_millis() as u64)
        .unwrap_or(0)
}

async fn fetch_manifest(
    client: &reqwest::Client,
    source: &str,
    target: &str,
) -> Result<UpdateManifest, String> {
    let response = client
        .get(source)
        .header(reqwest::header::ACCEPT, "application/json")
        .send()
        .await
        .map_err(|error| format!("request failed: {error}"))?;
    let status = response.status();
    if !status.is_success() {
        return Err(format!("HTTP {}", status.as_u16()));
    }
    let bytes = response
        .bytes()
        .await
        .map_err(|error| format!("read manifest failed: {error}"))?;
    let raw = String::from_utf8_lossy(&bytes);
    parse_manifest(&raw, target)
}

/// Fetch every update source over HTTP (through the configured proxy) and
/// merge the answers with [`evaluate_update_check`]. Check-only: no download
/// or installation is performed.
pub async fn check_for_update(
    current_version: &str,
    language: &str,
    target: &str,
    sources: &[String],
    config: &DownloadSourceConfig,
) -> Result<UpdateCheckResult, String> {
    validate_target_key(target)?;
    let client = download_source::build_http_client_with_timeout(config, UPDATE_CHECK_TIMEOUT)
        .await
        .map_err(|error| error.to_string())?;
    let mut outcomes = Vec::with_capacity(sources.len());
    for source in sources {
        let manifest = fetch_manifest(&client, source, target).await;
        outcomes.push(UpdateSourceOutcome {
            source: source.clone(),
            manifest,
        });
    }
    Ok(evaluate_update_check(
        current_version,
        language,
        &outcomes,
        now_ms(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn target_key_accepts_known_platforms() {
        assert_eq!(
            target_key("windows", "x86_64").expect("windows"),
            "windows-x86_64"
        );
        assert_eq!(
            target_key("darwin", "aarch64").expect("mac"),
            "darwin-aarch64"
        );
        assert_eq!(target_key("linux", "armv7").expect("linux"), "linux-armv7");
    }

    #[test]
    fn target_key_rejects_unknown_arch_instead_of_guessing() {
        let err = target_key("windows", "loongarch64").unwrap_err();
        assert!(err.contains("unsupported update arch"));
        assert!(target_key("freebsd", "x86_64").is_err());
    }

    #[test]
    fn update_sources_keep_gitee_then_github_order() {
        assert_eq!(UPDATE_SOURCES.len(), 2);
        assert!(UPDATE_SOURCES[0].contains("gitee.com"));
        assert!(UPDATE_SOURCES[1].contains("github.com"));
        assert!(
            UPDATE_SOURCES
                .iter()
                .all(|source| source.ends_with("latest.json"))
        );
    }

    #[test]
    fn newest_candidate_picks_highest_semver_across_sources() {
        let candidates = [
            SourceCandidate {
                source: "gitee",
                version: "0.1.1",
            },
            SourceCandidate {
                source: "github",
                version: "0.2.0",
            },
        ];
        let picked = newest_candidate(&candidates).expect("candidate");
        assert_eq!(picked.source, "github");
        assert_eq!(picked.version, "0.2.0");
    }

    #[test]
    fn newest_candidate_tolerates_v_prefix_and_skips_garbage() {
        let candidates = [
            SourceCandidate {
                source: "gitee",
                version: "not-a-version",
            },
            SourceCandidate {
                source: "github",
                version: "v0.1.3",
            },
        ];
        let picked = newest_candidate(&candidates).expect("candidate");
        assert_eq!(picked.source, "github");
        assert!(newest_candidate(&[]).is_none());
    }

    #[test]
    fn is_newer_compares_semver_not_string_order() {
        assert!(is_newer("0.10.0", "0.9.0"));
        assert!(!is_newer("0.1.0", "0.1.0"));
        assert!(!is_newer("0.1.0", "0.2.0"));
        assert!(!is_newer("oops", "0.1.0"));
    }

    #[test]
    fn summarize_notes_keeps_all_paragraphs_with_line_breaks() {
        let raw = "## 修复\n- 更新不再丢失\n- 修复崩溃\n\n其余细节见 Release。";
        let summary = summarize_notes(raw, "zh", 400);
        assert_eq!(
            summary,
            "修复\n更新不再丢失\n修复崩溃\n\n其余细节见 Release。"
        );
    }

    #[test]
    fn summarize_notes_picks_language_section_by_heading() {
        let raw = "中文首段\n\n## 修复\n- 修复崩溃\n\n---\n\n## English\n\nThe first English paragraph.\n\n### Fixes\n- Fixed a crash";
        assert_eq!(
            summarize_notes(raw, "zh", 400),
            "中文首段\n\n修复\n修复崩溃"
        );
        assert_eq!(
            summarize_notes(raw, "en", 400),
            "The first English paragraph.\n\nFixes\nFixed a crash"
        );
    }

    #[test]
    fn summarize_notes_falls_back_to_whole_text_without_language_section() {
        let raw = "只有一个语言段的说明。";
        assert_eq!(summarize_notes(raw, "en", 400), "只有一个语言段的说明。");
        assert_eq!(summarize_notes(raw, "zh", 400), "只有一个语言段的说明。");
    }

    #[test]
    fn summarize_notes_truncates_on_char_boundary() {
        let raw = "这是一个非常长的更新说明，用来验证按字符而不是字节截断。";
        let summary = summarize_notes(raw, "zh", 6);
        assert_eq!(summary, "这是一个非常…");
    }

    #[test]
    fn summarize_notes_handles_empty_input() {
        assert_eq!(summarize_notes("   \n\n  ", "zh", 20), "");
        assert_eq!(summarize_notes("中文\n\n## English\n", "en", 20), "");
    }

    #[test]
    fn summarize_notes_strips_inline_markdown() {
        assert_eq!(summarize_notes("修复 `a` 崩溃", "zh", 40), "修复 a 崩溃");
        assert_eq!(
            summarize_notes("[详情](https://example.com) 见说明", "zh", 40),
            "详情 见说明"
        );
        assert_eq!(
            summarize_notes("**重点** 与 ~~旧值~~", "zh", 40),
            "重点 与 旧值"
        );
    }

    #[test]
    fn summarize_notes_matches_local_bilingual_fixture() {
        let raw = include_str!("../tests/fixtures/update/release-notes.md");
        assert_eq!(
            summarize_notes(raw, "zh", 400),
            "中文\n\n修复\n修复崩溃\n\n收尾说明"
        );
        assert_eq!(
            summarize_notes(raw, "en", 400),
            "Fixed\nFixed a crash\n\nClosing note"
        );
    }

    #[test]
    fn decide_prefers_update_over_unavailable() {
        let states = [SourceState::Unavailable, SourceState::Update("0.2.0")];
        assert_eq!(decide(&states), Decision::Found(1));
    }

    #[test]
    fn decide_keeps_up_to_date_when_another_source_fails() {
        let states = [SourceState::UpToDate, SourceState::Unavailable];
        assert_eq!(decide(&states), Decision::UpToDate);
    }

    #[test]
    fn decide_fails_only_when_every_source_is_unavailable() {
        let states = [SourceState::Unavailable, SourceState::Unavailable];
        assert_eq!(decide(&states), Decision::Unavailable);
    }

    #[test]
    fn decide_picks_highest_version_across_sources() {
        let states = [SourceState::Update("0.1.9"), SourceState::Update("0.2.0")];
        assert_eq!(decide(&states), Decision::Found(1));
        let states = [SourceState::Update("0.10.0"), SourceState::Update("0.9.0")];
        assert_eq!(decide(&states), Decision::Found(0));
    }

    fn manifest_json(version: &str, notes: &str) -> String {
        serde_json::json!({
            "version": version,
            "notes": notes,
            "pub_date": "2026-12-28T13:24:34Z",
            "platforms": {
                "windows-x86_64": {
                    "url": "https://example.test/Adlo_0.4.0_x64-setup.exe",
                    "signature": "test-signature"
                }
            }
        })
        .to_string()
    }

    #[test]
    fn parse_manifest_reads_version_notes_and_target_entry() {
        let manifest = parse_manifest(
            &manifest_json("v0.4.0", "## 修复\n- 修好了"),
            "windows-x86_64",
        )
        .expect("manifest");
        assert_eq!(manifest.version, "0.4.0");
        assert_eq!(manifest.notes.as_deref(), Some("## 修复\n- 修好了"));
        assert_eq!(
            manifest.download_url.as_deref(),
            Some("https://example.test/Adlo_0.4.0_x64-setup.exe")
        );
        assert_eq!(
            manifest.published_at.as_deref(),
            Some("2026-12-28T13:24:34Z")
        );
    }

    #[test]
    fn parse_manifest_rejects_missing_target_and_invalid_payloads() {
        let err = parse_manifest(&manifest_json("0.4.0", ""), "darwin-aarch64").unwrap_err();
        assert!(err.contains("does not list target"));
        assert!(parse_manifest("not json", "windows-x86_64").is_err());
        assert!(parse_manifest(r#"{"platforms":{}}"#, "windows-x86_64").is_err());
        assert!(
            parse_manifest(
                r#"{"version":"oops","platforms":{"windows-x86_64":{"url":"x"}}}"#,
                "windows-x86_64"
            )
            .is_err()
        );
    }

    #[test]
    fn validate_target_key_accepts_known_keys_and_rejects_unknown() {
        assert!(validate_target_key("windows-x86_64").is_ok());
        assert!(validate_target_key("darwin-aarch64").is_ok());
        assert!(validate_target_key("linux-armv7").is_ok());
        assert!(validate_target_key("windows-loongarch64").is_err());
        assert!(validate_target_key("").is_err());
    }

    #[test]
    fn evaluate_update_check_picks_newest_and_summarizes_notes_by_language() {
        let outcomes = vec![
            UpdateSourceOutcome {
                source: "gitee".into(),
                manifest: Ok(
                    parse_manifest(&manifest_json("0.3.0", "国内版本"), "windows-x86_64").unwrap(),
                ),
            },
            UpdateSourceOutcome {
                source: "github".into(),
                manifest: Ok(parse_manifest(
                    &manifest_json("0.4.0", "## 中文\n- 修复\n\n## English\n- Fixed"),
                    "windows-x86_64",
                )
                .unwrap()),
            },
        ];
        let zh = evaluate_update_check("0.3.0", "zh", &outcomes, 123);
        assert_eq!(zh.decision, UpdateDecision::UpdateAvailable);
        assert_eq!(zh.newest_version.as_deref(), Some("0.4.0"));
        assert_eq!(zh.source.as_deref(), Some("github"));
        assert_eq!(zh.notes.as_deref(), Some("中文\n修复"));
        assert_eq!(zh.checked_at, 123);
        assert_eq!(zh.sources[0].state, UpdateSourceStateKind::UpToDate);
        assert_eq!(zh.sources[1].state, UpdateSourceStateKind::Update);
    }

    #[test]
    fn evaluate_update_check_treats_missing_target_as_unavailable_and_merges_up_to_date() {
        let unavailable = UpdateSourceOutcome {
            source: "gitee".into(),
            manifest: Err("HTTP 502".into()),
        };
        let up_to_date = UpdateSourceOutcome {
            source: "github".into(),
            manifest: Ok(UpdateManifest {
                version: "0.3.0".into(),
                notes: None,
                published_at: None,
                download_url: None,
            }),
        };
        let result = evaluate_update_check("0.3.0", "en", &[unavailable, up_to_date], 7);
        assert_eq!(result.decision, UpdateDecision::UpToDate);
        assert!(result.error.is_none());
        assert_eq!(result.sources[0].state, UpdateSourceStateKind::Unavailable);
        assert_eq!(result.sources[0].error.as_deref(), Some("HTTP 502"));
        assert_eq!(result.sources[1].state, UpdateSourceStateKind::UpToDate);

        let all_down = evaluate_update_check(
            "0.3.0",
            "en",
            &[
                UpdateSourceOutcome {
                    source: "gitee".into(),
                    manifest: Err("timeout".into()),
                },
                UpdateSourceOutcome {
                    source: "github".into(),
                    manifest: Err("HTTP 404".into()),
                },
            ],
            7,
        );
        assert_eq!(all_down.decision, UpdateDecision::Unavailable);
        assert!(all_down.newest_version.is_none());
        assert_eq!(all_down.error.as_deref(), Some("timeout | HTTP 404"));
    }

    #[test]
    fn evaluate_update_check_reports_up_to_date_for_equal_or_newer_current() {
        let outcome = UpdateSourceOutcome {
            source: "gitee".into(),
            manifest: Ok(UpdateManifest {
                version: "0.3.0".into(),
                notes: Some("ignored".into()),
                published_at: None,
                download_url: None,
            }),
        };
        let result = evaluate_update_check("0.4.0", "zh", &[outcome], 9);
        assert_eq!(result.decision, UpdateDecision::UpToDate);
        assert!(result.notes.is_none());
        assert!(result.sources[0].version.is_some());
    }
}
