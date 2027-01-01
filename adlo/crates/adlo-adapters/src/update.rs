//! Pure application-update rules: source order, platform keys, version
//! selection and release-note summarization.
//!
//! This module performs no network I/O, downloads or installation. Manifest
//! fetching, signature verification and installer launch belong to the desktop
//! shell/updater integration; keeping the decision rules here makes them
//! unit-testable without touching the network.

use semver::Version;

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
}
