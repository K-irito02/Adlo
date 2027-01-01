//! Terminal URL link parsing and renderer-side snapshot search.

use adlo_protocol::TerminalSnapshot;
use rune::TextEdit;

use super::state::TerminalUiState;

/// Legacy WebLinks: lowercase `http(s)://` spans in a visible terminal row,
/// ending at whitespace or one of `"`, `'`, `<`, `>`. Ranges are UTF-8 byte
/// offsets for Rune's inline text links.
pub(crate) fn terminal_url_links(line: &str) -> Vec<(std::ops::Range<usize>, String)> {
    let mut links = Vec::new();
    let mut index = 0;
    while index < line.len() {
        let rest = &line[index..];
        let scheme_len = if rest.starts_with("https://") {
            8
        } else if rest.starts_with("http://") {
            7
        } else {
            0
        };
        if scheme_len == 0 {
            if let Some(ch) = rest.chars().next() {
                index += ch.len_utf8();
            }
            continue;
        }
        let start = index;
        let tail_start = start + scheme_len;
        let mut end = tail_start;
        for (offset, ch) in line[tail_start..].char_indices() {
            if ch.is_whitespace() || matches!(ch, '"' | '\'' | '<' | '>') {
                end = tail_start + offset;
                break;
            }
            end = tail_start + offset + ch.len_utf8();
        }
        links.push((index..end, line[index..end].to_string()));
        index = end;
    }
    links
}

/// All clickable links for one rendered terminal row, as UTF-8 byte ranges.
///
/// Visible rows expose OSC 8 hyperlink runs (`snapshot.hyperlinks`) plus the
/// legacy plain-text WebLinks; scrollback rows never expose links (matching
/// the legacy cell hit-testing oracle). Mouse tracking suppresses links so the
/// program receives the click instead of the UI opening a URL.
pub(crate) fn terminal_row_links(
    snapshot: &TerminalSnapshot,
    row_index: usize,
    line: &str,
) -> Vec<(std::ops::Range<usize>, String)> {
    if snapshot.mouse_tracking || row_index < snapshot.scrollback.len() {
        return Vec::new();
    }
    let visible = row_index - snapshot.scrollback.len();
    let chars = line.chars().count();
    if chars == 0 {
        return Vec::new();
    }
    let byte_of = |char_index: usize| -> usize {
        line.char_indices()
            .nth(char_index)
            .map(|(byte, _)| byte)
            .unwrap_or(line.len())
    };
    let mut links: Vec<(std::ops::Range<usize>, String)> = Vec::new();
    if let Some(hyperlinks) = snapshot.hyperlinks.get(visible) {
        for run in &hyperlinks.runs {
            let uri = run.uri.trim();
            if uri.is_empty() {
                continue;
            }
            let start = (run.start as usize).min(chars);
            let end = (run.start as usize)
                .saturating_add(run.length as usize)
                .min(chars);
            if start >= end {
                continue;
            }
            let range = byte_of(start)..byte_of(end);
            if range.is_empty() {
                continue;
            }
            links.push((range, uri.to_string()));
        }
    }
    for (range, url) in terminal_url_links(line) {
        if links
            .iter()
            .any(|(existing, _)| range.start < existing.end && existing.start < range.end)
        {
            continue;
        }
        links.push((range, url));
    }
    links
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TerminalSearchMatch {
    /// Index into `snapshot.scrollback` followed by `snapshot.lines`.
    pub line: usize,
    /// Inclusive/exclusive character offsets in the original line.
    pub start: usize,
    pub end: usize,
}

fn folded_with_origins(text: &str) -> (Vec<char>, Vec<usize>) {
    let mut folded = Vec::new();
    let mut origins = Vec::new();
    for (index, ch) in text.chars().enumerate() {
        for lower in ch.to_lowercase() {
            folded.push(lower);
            origins.push(index);
        }
    }
    (folded, origins)
}

/// Case-insensitive, non-overlapping substring matches on one terminal line.
/// Offsets refer to the original characters so callers can render highlights
/// without changing the terminal text.
pub fn find_line_matches(line: &str, query: &str) -> Vec<(usize, usize)> {
    let folded_query: Vec<char> = query.chars().flat_map(char::to_lowercase).collect();
    if folded_query.is_empty() || query.trim().is_empty() {
        return Vec::new();
    }
    let (folded_line, origins) = folded_with_origins(line);
    let mut matches = Vec::new();
    let mut cursor = 0;
    while cursor + folded_query.len() <= folded_line.len() {
        if folded_line[cursor..cursor + folded_query.len()]
            .iter()
            .eq(folded_query.iter())
        {
            let start = origins[cursor];
            let end = origins[cursor + folded_query.len() - 1] + 1;
            matches.push((start, end));
            cursor += folded_query.len();
        } else {
            cursor += 1;
        }
    }
    matches
}

/// Search the cached scrollback history followed by the visible screen rows.
pub fn search_snapshot(snapshot: &TerminalSnapshot, query: &str) -> Vec<TerminalSearchMatch> {
    let mut matches = Vec::new();
    for (line_index, line) in snapshot
        .scrollback
        .iter()
        .chain(snapshot.lines.iter())
        .enumerate()
    {
        for (start, end) in find_line_matches(line, query) {
            matches.push(TerminalSearchMatch {
                line: line_index,
                start,
                end,
            });
        }
    }
    matches
}

impl TerminalUiState {
    pub fn search_open_for(&self, prefix: &str) -> bool {
        self.search_open && self.search_host.as_deref() == Some(prefix)
    }

    pub fn search_matches(&self) -> Vec<TerminalSearchMatch> {
        self.search_matches_with(self.active_snapshot())
    }

    pub fn search_matches_with(
        &self,
        snapshot: Option<&TerminalSnapshot>,
    ) -> Vec<TerminalSearchMatch> {
        snapshot
            .map(|snapshot| search_snapshot(snapshot, &self.search_input.text))
            .unwrap_or_default()
    }

    pub fn search_effective_current(&self) -> usize {
        self.search_effective_current_for(&self.search_matches())
    }

    pub fn search_effective_current_for(&self, matches: &[TerminalSearchMatch]) -> usize {
        if matches.is_empty() {
            return 0;
        }
        let current = if self.search_index_query == self.search_input.text {
            self.search_current
        } else {
            0
        };
        current.min(matches.len() - 1)
    }

    pub fn close_search(&mut self) {
        self.search_open = false;
        self.search_host = None;
        self.search_input = TextEdit::default();
        self.search_current = 0;
        self.search_index_query.clear();
    }
}
