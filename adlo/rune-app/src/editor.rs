//! Editor / diff / preview state for the Rune shell (Slice 3).

use rune::TextEdit;

use crate::workspace::{ChangePreview, FileDocument, OutlineItem};

pub fn language_for(path: &str) -> &'static str {
    let ext = path.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    match ext.as_str() {
        "rs" => "Rust",
        "ts" | "tsx" => "TypeScript",
        "js" | "jsx" | "mjs" | "cjs" => "JavaScript",
        "json" => "JSON",
        "toml" => "TOML",
        "md" | "markdown" => "Markdown",
        "css" => "CSS",
        "html" | "htm" => "HTML",
        "yml" | "yaml" => "YAML",
        "py" => "Python",
        "sh" | "bash" => "Shell",
        "sql" => "SQL",
        _ => "Text",
    }
}

pub fn is_markdown_path(path: &str) -> bool {
    let ext = path.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    matches!(ext.as_str(), "md" | "markdown")
}

pub fn media_kind_for(path: &str) -> Option<&'static str> {
    let ext = path.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    match ext.as_str() {
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "svg" | "bmp" => Some("image"),
        "pdf" => Some("pdf"),
        "mp3" | "wav" | "ogg" | "flac" | "m4a" => Some("audio"),
        "mp4" | "webm" | "mov" | "mkv" => Some("video"),
        "doc" | "docx" | "xls" | "xlsx" | "ppt" | "pptx" | "odt" | "ods" | "odp" => Some("office"),
        _ => None,
    }
}

pub fn is_media_path(path: &str) -> bool {
    media_kind_for(path).is_some()
}

#[derive(Default)]
pub struct MediaPreview {
    pub loading: bool,
    pub error: Option<String>,
    pub workspace_path: String,
    pub relative_path: String,
    pub kind: String,
    pub content_type: String,
    pub bytes_len: usize,
    pub width: u32,
    pub height: u32,
    pub pixels: Option<rune::Pixels>,
    pub note: Option<String>,
}

impl MediaPreview {
    pub fn matches(&self, workspace_path: &str, relative_path: &str) -> bool {
        self.workspace_path == workspace_path && self.relative_path == relative_path
    }
}

pub fn decode_media_preview(relative_path: &str, content_type: &str, bytes: &[u8]) -> MediaPreview {
    let kind = media_kind_for(relative_path).unwrap_or("binary").to_string();
    let mut preview = MediaPreview {
        loading: false,
        error: None,
        workspace_path: String::new(),
        relative_path: relative_path.to_string(),
        kind: kind.clone(),
        content_type: content_type.to_string(),
        bytes_len: bytes.len(),
        width: 0,
        height: 0,
        pixels: None,
        note: None,
    };
    let ext = relative_path.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    if ext == "png" {
        match rune::image::png_rgba_bytes(bytes) {
            Some((width, height, rgba)) => {
                preview.width = width;
                preview.height = height;
                preview.pixels = Some(rune::Pixels::from_rgba(width, height, rgba));
            },
            None => {
                preview.note = Some("PNG 解码失败".to_string());
            },
        }
    } else if ext == "svg" {
        match rune::image::svg_rgba(bytes, 512) {
            Ok((width, height, rgba)) => {
                preview.width = width;
                preview.height = height;
                preview.pixels = Some(rune::Pixels::from_rgba(width, height, rgba));
            },
            Err(_) => {
                preview.note = Some("SVG 渲染失败".to_string());
            },
        }
    } else {
        preview.note = Some(format!("{kind} 媒体元数据（内联渲染待后续切片）"));
    }
    preview
}

pub struct EditorTab {
    pub id: u64,
    pub workspace_path: String,
    pub relative_path: String,
    pub edit: TextEdit,
    pub saved_content: String,
    pub dirty: bool,
    pub outline: Vec<OutlineItem>,
    pub markdown_preview: bool,
    pub last_modified_at: i64,
}

impl EditorTab {
    pub fn language(&self) -> &'static str {
        language_for(&self.relative_path)
    }

    pub fn is_markdown(&self) -> bool {
        is_markdown_path(&self.relative_path)
    }

    pub fn media_kind(&self) -> Option<&'static str> {
        media_kind_for(&self.relative_path)
    }
}

#[derive(Default)]
pub struct DiffState {
    pub workspace_path: String,
    pub relative_path: String,
    pub preview: Option<ChangePreview>,
    pub error: Option<String>,
    pub loading: bool,
    pub side_by_side: bool,
}

pub struct EditorState {
    pub tabs: Vec<EditorTab>,
    pub active: Option<u64>,
    next_id: u64,
    pub diff: DiffState,
    pub media: MediaPreview,
    pub word_wrap: bool,
    pub line_numbers: bool,
    pub find_input: TextEdit,
    pub find_query: String,
}

impl Default for EditorState {
    fn default() -> Self {
        Self {
            tabs: Vec::new(),
            active: None,
            next_id: 1,
            diff: DiffState { side_by_side: true, ..Default::default() },
            media: MediaPreview::default(),
            word_wrap: false,
            line_numbers: true,
            find_input: TextEdit::new(""),
            find_query: String::new(),
        }
    }
}

impl EditorState {
    pub fn activate_existing(&mut self, workspace_path: &str, relative_path: &str) -> bool {
        if let Some(tab) = self
            .tabs
            .iter()
            .find(|tab| tab.workspace_path == workspace_path && tab.relative_path == relative_path)
        {
            self.active = Some(tab.id);
            true
        } else {
            false
        }
    }

    pub fn active_tab(&self) -> Option<&EditorTab> {
        let id = self.active?;
        self.tabs.iter().find(|tab| tab.id == id)
    }

    pub fn active_tab_mut(&mut self) -> Option<&mut EditorTab> {
        let id = self.active?;
        self.tabs.iter_mut().find(|tab| tab.id == id)
    }

    pub fn edit_for(&mut self, id: u64) -> &mut TextEdit {
        let index = self.tabs.iter().position(|tab| tab.id == id).unwrap_or(0);
        &mut self.tabs[index].edit
    }

    pub fn recompute_dirty(&mut self, id: u64) {
        if let Some(tab) = self.tabs.iter_mut().find(|tab| tab.id == id) {
            tab.dirty = tab.edit.text != tab.saved_content;
        }
    }

    pub fn open_document(
        &mut self,
        workspace_path: &str,
        relative_path: &str,
        doc: FileDocument,
        outline: Vec<OutlineItem>,
    ) -> u64 {
        if let Some(tab) = self
            .tabs
            .iter_mut()
            .find(|tab| tab.workspace_path == workspace_path && tab.relative_path == relative_path)
        {
            if !tab.dirty {
                tab.edit = TextEdit::new(doc.content.clone());
                tab.saved_content = doc.content;
                tab.last_modified_at = doc.last_modified_at;
            }
            tab.outline = outline;
            tab.markdown_preview = false;
            self.active = Some(tab.id);
            return tab.id;
        }
        let id = self.next_id;
        self.next_id += 1;
        self.tabs.push(EditorTab {
            id,
            workspace_path: workspace_path.to_string(),
            relative_path: relative_path.to_string(),
            edit: TextEdit::new(doc.content.clone()),
            saved_content: doc.content,
            dirty: false,
            outline,
            markdown_preview: false,
            last_modified_at: doc.last_modified_at,
        });
        self.active = Some(id);
        id
    }

    pub fn open_media_tab(&mut self, workspace_path: &str, relative_path: &str) -> u64 {
        if self.activate_existing(workspace_path, relative_path) {
            if let Some(id) = self.active {
                return id;
            }
        }
        let id = self.next_id;
        self.next_id += 1;
        self.tabs.push(EditorTab {
            id,
            workspace_path: workspace_path.to_string(),
            relative_path: relative_path.to_string(),
            edit: TextEdit::new(""),
            saved_content: String::new(),
            dirty: false,
            outline: Vec::new(),
            markdown_preview: false,
            last_modified_at: 0,
        });
        self.active = Some(id);
        id
    }

    pub fn begin_media(&mut self, workspace_path: &str, relative_path: &str) {
        self.media = MediaPreview {
            loading: true,
            workspace_path: workspace_path.to_string(),
            relative_path: relative_path.to_string(),
            kind: media_kind_for(relative_path).unwrap_or("binary").to_string(),
            ..Default::default()
        };
    }

    pub fn apply_media(
        &mut self,
        workspace_path: &str,
        relative_path: &str,
        result: Result<(String, Vec<u8>), String>,
    ) {
        if !self.media.matches(workspace_path, relative_path) {
            return;
        }
        match result {
            Ok((content_type, bytes)) => {
                let mut preview = decode_media_preview(relative_path, &content_type, &bytes);
                preview.workspace_path = workspace_path.to_string();
                self.media = preview;
            },
            Err(error) => {
                self.media.loading = false;
                self.media.error = Some(error);
            },
        }
    }

    pub fn close_tab(&mut self, id: u64) {
        let Some(index) = self.tabs.iter().position(|tab| tab.id == id) else {
            return;
        };
        self.tabs.remove(index);
        if self.active == Some(id) {
            self.active =
                self.tabs.get(index.min(self.tabs.len().saturating_sub(1))).map(|tab| tab.id);
        }
    }

    pub fn save_payload(&self) -> Option<(String, String, String, u64)> {
        let tab = self.active_tab()?;
        Some((tab.workspace_path.clone(), tab.relative_path.clone(), tab.edit.text.clone(), tab.id))
    }

    pub fn mark_saved(&mut self, id: u64, doc: &FileDocument) {
        if let Some(tab) = self.tabs.iter_mut().find(|tab| tab.id == id) {
            tab.saved_content = doc.content.clone();
            tab.edit = TextEdit::new(doc.content.clone());
            tab.dirty = false;
            tab.last_modified_at = doc.last_modified_at;
        }
    }

    pub fn open_diff(&mut self, workspace_path: &str, relative_path: &str) {
        self.diff = DiffState {
            workspace_path: workspace_path.to_string(),
            relative_path: relative_path.to_string(),
            preview: None,
            error: None,
            loading: true,
            side_by_side: self.diff.side_by_side,
        };
    }

    pub fn apply_diff(
        &mut self,
        workspace_path: &str,
        relative_path: &str,
        result: Result<ChangePreview, String>,
    ) {
        if self.diff.workspace_path != workspace_path || self.diff.relative_path != relative_path {
            return;
        }
        self.diff.loading = false;
        match result {
            Ok(preview) => {
                self.diff.preview = Some(preview);
                self.diff.error = None;
            },
            Err(error) => {
                self.diff.preview = None;
                self.diff.error = Some(error);
            },
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DiffTag {
    Same,
    Removed,
    Added,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiffLine {
    pub tag: DiffTag,
    pub text: String,
}

/// Minimal LCS line diff used by the inline diff view and tests.
pub fn diff_lines(base: &str, current: &str) -> Vec<DiffLine> {
    let base_lines: Vec<&str> = base.lines().collect();
    let current_lines: Vec<&str> = current.lines().collect();
    if base_lines.len() * current_lines.len() > 250_000 {
        let mut out = Vec::new();
        out.extend(
            base_lines
                .iter()
                .map(|line| DiffLine { tag: DiffTag::Removed, text: (*line).to_string() }),
        );
        out.extend(
            current_lines
                .iter()
                .map(|line| DiffLine { tag: DiffTag::Added, text: (*line).to_string() }),
        );
        return out;
    }
    let rows = base_lines.len() + 1;
    let cols = current_lines.len() + 1;
    let mut dp = vec![0u32; rows * cols];
    for i in (0..base_lines.len()).rev() {
        for j in (0..current_lines.len()).rev() {
            dp[i * cols + j] = if base_lines[i] == current_lines[j] {
                dp[(i + 1) * cols + j + 1] + 1
            } else {
                dp[(i + 1) * cols + j].max(dp[i * cols + j + 1])
            };
        }
    }
    let mut out = Vec::new();
    let (mut i, mut j) = (0, 0);
    while i < base_lines.len() && j < current_lines.len() {
        if base_lines[i] == current_lines[j] {
            out.push(DiffLine { tag: DiffTag::Same, text: base_lines[i].to_string() });
            i += 1;
            j += 1;
        } else if dp[(i + 1) * cols + j] >= dp[i * cols + j + 1] {
            out.push(DiffLine { tag: DiffTag::Removed, text: base_lines[i].to_string() });
            i += 1;
        } else {
            out.push(DiffLine { tag: DiffTag::Added, text: current_lines[j].to_string() });
            j += 1;
        }
    }
    while i < base_lines.len() {
        out.push(DiffLine { tag: DiffTag::Removed, text: base_lines[i].to_string() });
        i += 1;
    }
    while j < current_lines.len() {
        out.push(DiffLine { tag: DiffTag::Added, text: current_lines[j].to_string() });
        j += 1;
    }
    out
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MarkdownKind {
    Heading,
    Code,
    List,
    Paragraph,
    Blank,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MarkdownLine {
    pub kind: MarkdownKind,
    pub level: usize,
    pub text: String,
}

/// Lightweight Markdown preview model for the Rune shell (headings/code/lists).
pub fn markdown_lines(content: &str) -> Vec<MarkdownLine> {
    let mut out = Vec::new();
    let mut in_code = false;
    for line in content.lines() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("```") {
            in_code = !in_code;
            out.push(MarkdownLine {
                kind: MarkdownKind::Code,
                level: 0,
                text: trimmed.to_string(),
            });
            continue;
        }
        if in_code {
            out.push(MarkdownLine { kind: MarkdownKind::Code, level: 0, text: line.to_string() });
            continue;
        }
        if line.trim().is_empty() {
            out.push(MarkdownLine { kind: MarkdownKind::Blank, level: 0, text: String::new() });
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix('#') {
            let level = rest.chars().take_while(|c| *c == '#').count() + 1;
            let text = rest.trim_start_matches('#').trim().to_string();
            out.push(MarkdownLine { kind: MarkdownKind::Heading, level, text });
            continue;
        }
        if trimmed.starts_with("- ") || trimmed.starts_with("* ") {
            out.push(MarkdownLine {
                kind: MarkdownKind::List,
                level: 0,
                text: trimmed[2..].to_string(),
            });
            continue;
        }
        out.push(MarkdownLine { kind: MarkdownKind::Paragraph, level: 0, text: line.to_string() });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn doc(content: &str) -> FileDocument {
        FileDocument { path: "src/main.rs".into(), content: content.into(), last_modified_at: 1 }
    }

    #[test]
    fn editor_tabs_open_dirty_save_close() {
        let mut editor = EditorState::default();
        let id = editor.open_document("/repo", "src/main.rs", doc("fn main() {}"), vec![]);
        assert_eq!(editor.active, Some(id));
        editor.edit_for(id).text.push_str(" // edited");
        editor.recompute_dirty(id);
        assert!(editor.active_tab().unwrap().dirty);
        assert!(editor.save_payload().is_some());
        editor.mark_saved(id, &doc("fn main() { }"));
        assert!(!editor.active_tab().unwrap().dirty);
        let reopened = editor.open_document("/repo", "src/main.rs", doc("fn main() { }"), vec![]);
        assert_eq!(id, reopened);
        assert_eq!(editor.tabs.len(), 1);
        editor.close_tab(id);
        assert!(editor.active.is_none());
        assert!(editor.tabs.is_empty());
    }

    #[test]
    fn diff_lines_marks_removed_added_and_same() {
        let lines = diff_lines("a\nb\nc\n", "a\nx\nc\n");
        assert!(lines.iter().any(|l| l.tag == DiffTag::Same && l.text == "a"));
        assert!(lines.iter().any(|l| l.tag == DiffTag::Removed && l.text == "b"));
        assert!(lines.iter().any(|l| l.tag == DiffTag::Added && l.text == "x"));
        let big = diff_lines(&"x\n".repeat(600), &"y\n".repeat(600));
        assert_eq!(big.len(), 1200);
    }

    #[test]
    fn media_kinds_and_png_preview_decode() {
        assert!(is_media_path("assets/logo.png"));
        assert!(is_media_path("docs/spec.pdf"));
        assert!(is_media_path("media/clip.mp4"));
        assert!(is_media_path("report.docx"));
        assert!(!is_media_path("src/main.rs"));
        assert_eq!(media_kind_for("notes.md"), None);
        let png = rune::image::encode_png_rgba8(2, 1, &[255, 0, 0, 255, 0, 255, 0, 255])
            .expect("encode png fixture");
        let preview = decode_media_preview("assets/a.png", "image/png", &png);
        assert_eq!(preview.kind, "image");
        assert_eq!(preview.width, 2);
        assert_eq!(preview.height, 1);
        assert!(preview.pixels.is_some());
        assert!(preview.note.is_none());

        let mut editor = EditorState::default();
        editor.begin_media("/repo", "assets/a.png");
        assert!(editor.media.loading);
        let id = editor.open_media_tab("/repo", "assets/a.png");
        assert_eq!(editor.active, Some(id));
        editor.apply_media("/repo", "assets/a.png", Ok(("image/png".into(), png)));
        assert!(!editor.media.loading);
        assert!(editor.media.matches("/repo", "assets/a.png"));
        assert!(editor.media.pixels.is_some());
        editor.apply_media("/repo", "other.png", Err("ignored".into()));
        assert!(editor.media.error.is_none());
    }

    #[test]
    fn markdown_lines_classify_headings_code_lists() {
        let lines = markdown_lines("# Title\n\ntext\n- item\n```\ncode\n```\n");
        assert_eq!(lines[0].kind, MarkdownKind::Heading);
        assert_eq!(lines[0].level, 1);
        assert_eq!(lines[0].text, "Title");
        assert!(lines.iter().any(|l| l.kind == MarkdownKind::List && l.text == "item"));
        assert!(lines.iter().any(|l| l.kind == MarkdownKind::Code && l.text == "code"));
        assert!(is_markdown_path("docs/a.md"));
        assert_eq!(language_for("src/main.rs"), "Rust");
    }
}
