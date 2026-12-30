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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SyntaxKind {
    Keyword,
    String,
    Comment,
    Number,
}

fn keywords_for(language: &str) -> &'static [&'static str] {
    match language {
        "Rust" => &[
            "fn", "let", "mut", "pub", "use", "mod", "impl", "struct", "enum", "trait", "match",
            "if", "else", "for", "while", "loop", "return", "self", "Self", "crate", "where",
            "async", "await", "move", "ref", "type", "const", "static", "unsafe",
        ],
        "TypeScript" | "JavaScript" => &[
            "function",
            "const",
            "let",
            "var",
            "if",
            "else",
            "for",
            "while",
            "return",
            "import",
            "export",
            "from",
            "class",
            "interface",
            "type",
            "async",
            "await",
            "new",
            "try",
            "catch",
            "throw",
            "switch",
            "case",
            "default",
            "extends",
            "implements",
        ],
        "Python" => &[
            "def", "class", "import", "from", "as", "if", "elif", "else", "for", "while", "return",
            "try", "except", "finally", "with", "lambda", "yield", "async", "await", "pass",
            "raise", "None", "True", "False",
        ],
        "Shell" => &[
            "if", "then", "else", "elif", "fi", "for", "do", "done", "while", "case", "esac",
            "function", "export", "local", "return", "set", "echo",
        ],
        "SQL" => &[
            "SELECT", "FROM", "WHERE", "INSERT", "UPDATE", "DELETE", "CREATE", "TABLE", "JOIN",
            "ON", "GROUP", "BY", "ORDER", "LIMIT", "AND", "OR", "NOT", "NULL", "AS",
        ],
        _ => &["true", "false", "null", "if", "else", "return"],
    }
}

/// Tokenize a single source line into colored byte ranges (strings, comments,
/// numbers and language keywords). Comments run to end-of-line.
pub fn highlight_line(line: &str, language: &str) -> Vec<(usize, usize, SyntaxKind)> {
    let bytes = line.as_bytes();
    let mut out = Vec::new();
    let keywords = keywords_for(language);
    let hash_comment = matches!(language, "Python" | "Shell" | "YAML" | "TOML");
    let mut i = 0usize;
    while i < bytes.len() {
        let c = bytes[i] as char;
        if c == '/' && i + 1 < bytes.len() && bytes[i + 1] == b'/' {
            out.push((i, bytes.len(), SyntaxKind::Comment));
            break;
        }
        if c == '#' && hash_comment {
            out.push((i, bytes.len(), SyntaxKind::Comment));
            break;
        }
        if c == '"' || c == '\'' || c == '`' {
            let quote = bytes[i];
            let start = i;
            i += 1;
            while i < bytes.len() {
                if bytes[i] == b'\\' {
                    i += 2;
                    continue;
                }
                if bytes[i] == quote {
                    i += 1;
                    break;
                }
                i += 1;
            }
            out.push((start, i.min(bytes.len()), SyntaxKind::String));
            continue;
        }
        if c.is_ascii_digit() {
            let start = i;
            while i < bytes.len()
                && (bytes[i].is_ascii_digit()
                    || bytes[i] == b'.'
                    || bytes[i] == b'_'
                    || bytes[i] == b'x'
                    || (bytes[i] as char).is_ascii_hexdigit())
            {
                i += 1;
            }
            out.push((start, i, SyntaxKind::Number));
            continue;
        }
        if c.is_ascii_alphabetic() || c == '_' {
            let start = i;
            while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                i += 1;
            }
            let word = &line[start..i];
            if keywords.contains(&word) {
                out.push((start, i, SyntaxKind::Keyword));
            }
            continue;
        }
        i += 1;
    }
    out
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FoldRegion {
    pub start: usize,
    pub end: usize,
    pub label: String,
}

/// Detect brace/bracket fold regions (line spans are inclusive). Nested regions
/// are reported independently so the caller can collapse any of them.
pub fn fold_regions(content: &str) -> Vec<FoldRegion> {
    let lines: Vec<&str> = content.lines().collect();
    let mut stack: Vec<(usize, usize)> = Vec::new();
    let mut out = Vec::new();
    for (idx, line) in lines.iter().enumerate() {
        let before_depth = stack.len();
        for ch in line.chars() {
            match ch {
                '{' | '[' => stack.push((idx, ch as usize)),
                '}' | ']' => {
                    if let Some((start, opener)) = stack.pop() {
                        let matches = matches!((opener as u8 as char, ch), ('{', '}') | ('[', ']'));
                        if matches && idx > start {
                            out.push(FoldRegion {
                                start,
                                end: idx,
                                label: lines[start].trim().to_string(),
                            });
                        }
                    }
                },
                _ => {},
            }
        }
        if before_depth == stack.len() && stack.is_empty() {
            continue;
        }
    }
    out.sort_by_key(|region| (region.start, region.end));
    out
}

/// Lines visible when the given fold starts are collapsed: the start line is
/// kept, hidden lines following it are removed. Returns `(line_index, text)`.
pub fn visible_folded_lines<'a>(
    content: &'a str,
    regions: &[FoldRegion],
    collapsed: &std::collections::BTreeSet<usize>,
) -> Vec<(usize, &'a str)> {
    let lines: Vec<&str> = content.lines().collect();
    let mut hidden_until: Option<usize> = None;
    let mut out = Vec::new();
    for (idx, line) in lines.iter().enumerate() {
        if let Some(end) = hidden_until {
            if idx <= end {
                continue;
            }
            hidden_until = None;
        }
        out.push((idx, *line));
        if collapsed.contains(&idx)
            && let Some(region) = regions.iter().filter(|r| r.start == idx).max_by_key(|r| r.end)
        {
            hidden_until = Some(region.end);
        }
    }
    out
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
    pub player: Option<rune::Player>,
    pub source_bytes: Option<Vec<u8>>,
    pub pdf_page: u32,
    pub pdf_page_count: u32,
    pub pdf_loading: bool,
    pub pdf_error: Option<String>,
}

impl MediaPreview {
    pub fn matches(&self, workspace_path: &str, relative_path: &str) -> bool {
        self.workspace_path == workspace_path && self.relative_path == relative_path
    }
}

fn count_pdf_pages(bytes: &[u8]) -> usize {
    let needle = b"/Type";
    let mut count = 0usize;
    let mut i = 0usize;
    while i + needle.len() <= bytes.len() {
        if &bytes[i..i + needle.len()] == needle {
            let mut j = i + needle.len();
            while j < bytes.len() && bytes[j].is_ascii_whitespace() {
                j += 1;
            }
            if bytes[j..].starts_with(b"/Page")
                && !bytes.get(j + 5).is_some_and(|byte| byte.is_ascii_alphanumeric())
            {
                count += 1;
            }
            i = j.min(i + 1);
        } else {
            i += 1;
        }
    }
    count
}

/// Best-effort PDF header metadata (version + page count) for metadata preview.
pub fn describe_pdf(bytes: &[u8]) -> String {
    let head = String::from_utf8_lossy(&bytes[..bytes.len().min(1024)]);
    let version = head
        .find("%PDF-")
        .map(|idx| {
            head[idx + 5..]
                .chars()
                .take_while(|c| c.is_ascii_digit() || *c == '.')
                .collect::<String>()
        })
        .filter(|version| !version.is_empty());
    let pages = count_pdf_pages(bytes);
    match (version, pages) {
        (Some(version), pages) => {
            format!("PDF {version} · {pages} 页")
        },
        (None, _) => "PDF（缺少 %PDF- 头）".to_string(),
    }
}

fn le_u16(bytes: &[u8], offset: usize) -> Option<u16> {
    Some(u16::from_le_bytes(bytes.get(offset..offset + 2)?.try_into().ok()?))
}

fn le_u32(bytes: &[u8], offset: usize) -> Option<u32> {
    Some(u32::from_le_bytes(bytes.get(offset..offset + 4)?.try_into().ok()?))
}

/// Parse a RIFF/WAVE header into a readable summary (channels/sample rate/duration).
pub fn describe_wav(bytes: &[u8]) -> Option<String> {
    if bytes.len() < 44 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return None;
    }
    let mut offset = 12usize;
    let mut channels = 0u16;
    let mut sample_rate = 0u32;
    let mut bits = 0u16;
    let mut byte_rate = 0u32;
    let mut data_size = 0u32;
    while offset + 8 <= bytes.len() {
        let id = &bytes[offset..offset + 4];
        let size = le_u32(bytes, offset + 4)? as usize;
        let body = offset + 8;
        if id == b"fmt " && body + 16 <= bytes.len() {
            channels = le_u16(bytes, body + 2)?;
            sample_rate = le_u32(bytes, body + 4)?;
            byte_rate = le_u32(bytes, body + 8)?;
            bits = le_u16(bytes, body + 14)?;
        } else if id == b"data" {
            data_size = size.min(u32::MAX as usize) as u32;
            break;
        }
        offset = body.saturating_add(size).saturating_add(size % 2);
    }
    if channels == 0 || sample_rate == 0 {
        return None;
    }
    let seconds = if byte_rate > 0 { f64::from(data_size) / f64::from(byte_rate) } else { 0.0 };
    Some(format!("WAV 音频 · {} Hz · {channels} 声道 · {bits} bit · {seconds:.1}s", sample_rate))
}

fn id3v1_tag(bytes: &[u8]) -> Option<String> {
    if bytes.len() < 128 {
        return None;
    }
    let tail = &bytes[bytes.len() - 128..];
    if &tail[0..3] != b"TAG" {
        return None;
    }
    let decode = |slice: &[u8]| {
        let end = slice.iter().position(|b| *b == 0).unwrap_or(slice.len());
        String::from_utf8_lossy(&slice[..end]).trim().to_string()
    };
    let title = decode(&tail[3..33]);
    let artist = decode(&tail[33..63]);
    if title.is_empty() && artist.is_empty() {
        None
    } else {
        Some(format!("{artist} - {title}").trim_matches([' ', '-']).to_string())
    }
}

pub fn describe_audio(ext: &str, bytes: &[u8]) -> String {
    if ext == "wav"
        && let Some(summary) = describe_wav(bytes)
    {
        return summary;
    }
    if ext == "mp3"
        && let Some(tag) = id3v1_tag(bytes)
    {
        return format!("MP3 音频 · {tag} · {} 字节", bytes.len());
    }
    format!("{} 音频 · {} 字节", ext.to_ascii_uppercase(), bytes.len())
}

#[cfg(not(target_arch = "wasm32"))]
fn xml_text_fragments(xml: &str) -> String {
    let mut out = String::new();
    let mut rest = xml;
    while let Some(start) = rest.find('<') {
        let before = &rest[..start];
        if !before.trim().is_empty() && !before.contains("<?") {
            out.push_str(&decode_xml_entities(before));
        }
        let Some(end) = rest[start..].find('>') else {
            break;
        };
        let tag = &rest[start + 1..start + end];
        if tag.starts_with("/w:p") || tag.starts_with("/a:p") {
            out.push('\n');
        }
        rest = &rest[start + end + 1..];
    }
    if !rest.trim().is_empty() {
        out.push_str(&decode_xml_entities(rest));
    }
    out.lines().map(str::trim).filter(|line| !line.is_empty()).collect::<Vec<_>>().join(" / ")
}

#[cfg(not(target_arch = "wasm32"))]
fn decode_xml_entities(text: &str) -> String {
    text.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
}

#[cfg(not(target_arch = "wasm32"))]
fn truncate_chars(text: &str, max: usize) -> String {
    let mut out: String = text.chars().take(max).collect();
    if text.chars().count() > max {
        out.push('…');
    }
    out
}

#[cfg(not(target_arch = "wasm32"))]
pub fn describe_office(ext: &str, bytes: &[u8]) -> String {
    use std::io::{Cursor, Read};

    let Ok(archive) = zip::ZipArchive::new(Cursor::new(bytes)) else {
        return "Office 文档（无法读取压缩包）".to_string();
    };
    let mut archive = archive;
    let mut read_entry = |name: &str| -> Option<String> {
        let mut file = archive.by_name(name).ok()?;
        let mut text = String::new();
        file.read_to_string(&mut text).ok()?;
        Some(text)
    };
    match ext {
        "docx" | "doc" => match read_entry("word/document.xml") {
            Some(xml) => {
                let text = xml_text_fragments(&xml);
                if text.is_empty() {
                    "Word 文档（无正文文本）".to_string()
                } else {
                    format!("Word 文档：{}", truncate_chars(&text, 400))
                }
            },
            None => "Word 文档（缺少 word/document.xml）".to_string(),
        },
        "xlsx" | "xls" => {
            let mut strings = Vec::new();
            for name in ["xl/sharedStrings.xml", "xl/worksheets/sheet1.xml"] {
                if let Some(xml) = read_entry(name) {
                    let text = xml_text_fragments(&xml);
                    if !text.is_empty() {
                        strings.push(text);
                    }
                }
            }
            if strings.is_empty() {
                "Excel 表格（无可读文本）".to_string()
            } else {
                format!("Excel 表格：{}", truncate_chars(&strings.join(" / "), 400))
            }
        },
        "pptx" | "ppt" => {
            let mut slides = Vec::new();
            for index in 1..=8 {
                let name = format!("ppt/slides/slide{index}.xml");
                if let Some(xml) = read_entry(&name) {
                    slides.push(xml_text_fragments(&xml));
                }
            }
            slides.retain(|text| !text.is_empty());
            if slides.is_empty() {
                "PowerPoint 演示（无可读文本）".to_string()
            } else {
                format!(
                    "PowerPoint 演示（{} 页）：{}",
                    slides.len(),
                    truncate_chars(&slides.join(" / "), 400)
                )
            }
        },
        _ => "Office 文档（不支持的内容提取）".to_string(),
    }
}

#[cfg(target_arch = "wasm32")]
pub fn describe_office(_ext: &str, _bytes: &[u8]) -> String {
    "Office 文档（浏览器模式暂不支持内容解析）".to_string()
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
        player: None,
        source_bytes: None,
        pdf_page: 0,
        pdf_page_count: 0,
        pdf_loading: false,
        pdf_error: None,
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
    } else if kind == "image" {
        match decode_raster(bytes) {
            Ok((width, height, rgba)) => {
                preview.width = width;
                preview.height = height;
                preview.pixels = Some(rune::Pixels::from_rgba(width, height, rgba));
            },
            Err(error) => {
                preview.note = Some(format!("图像解码失败：{error}"));
            },
        }
    } else if kind == "pdf" {
        preview.note = Some(describe_pdf(bytes));
        preview.pdf_page_count = count_pdf_pages(bytes) as u32;
        preview.source_bytes = Some(bytes.to_vec());
    } else if kind == "audio" {
        preview.note = Some(describe_audio(&ext, bytes));
    } else if kind == "video" {
        preview.note = Some(format!("视频 · {} 字节", bytes.len()));
    } else if kind == "office" {
        preview.note = Some(describe_office(&ext, bytes));
    } else {
        preview.note = Some(format!("{kind} 媒体元数据（内联渲染待后续切片）"));
    }
    preview
}

#[cfg(not(target_arch = "wasm32"))]
fn decode_raster(bytes: &[u8]) -> Result<(u32, u32, Vec<u8>), String> {
    futures::executor::block_on(rune::image::decode_rgba_scaled(
        bytes.to_vec(),
        2048,
        rune::image::ImageLimits::new(),
    ))
    .map_err(|error| error.to_string())
}

#[cfg(target_arch = "wasm32")]
fn decode_raster(bytes: &[u8]) -> Result<(u32, u32, Vec<u8>), String> {
    if let Some((width, height, rgba)) = rune::image::png_rgba_bytes(bytes) {
        return Ok((width, height, rgba));
    }
    Err("浏览器模式仅支持 PNG 内联解码".to_string())
}

/// Render one PDF page to RGBA pixels using the `adlo-pdf-render` helper
/// (Windows `Windows.Data.Pdf`). Desktop only.
#[cfg(not(target_arch = "wasm32"))]
pub fn render_pdf_page_bytes(
    bytes: &[u8],
    page: u32,
    width: u32,
) -> Result<(u32, u32, Vec<u8>), String> {
    use std::io::Write;
    use std::process::{Command, Stdio};

    let helper = find_pdf_render_helper()
        .ok_or_else(|| "PDF 渲染辅助程序 adlo-pdf-render 未找到".to_string())?;
    let mut child = Command::new(&helper)
        .arg(page.to_string())
        .arg(width.to_string())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| format!("启动 PDF 渲染辅助程序失败：{error}"))?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin.write_all(bytes).map_err(|error| format!("写入 PDF 失败：{error}"))?;
    }
    let output = child.wait_with_output().map_err(|error| format!("PDF 渲染失败：{error}"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(if stderr.is_empty() { "PDF 渲染失败".to_string() } else { stderr });
    }
    rune::image::png_rgba_bytes(&output.stdout).ok_or_else(|| "PDF 页面图像解码失败".to_string())
}

#[cfg(not(target_arch = "wasm32"))]
pub fn find_pdf_render_helper() -> Option<std::path::PathBuf> {
    if let Ok(path) = std::env::var("ADLO_PDF_RENDER") {
        let candidate = std::path::PathBuf::from(path);
        if candidate.exists() {
            return Some(candidate);
        }
    }
    let exe = std::env::current_exe().ok()?;
    let mut dir = exe.parent().map(std::path::Path::to_path_buf);
    for _ in 0..3 {
        let Some(current) = dir else {
            break;
        };
        for name in ["adlo-pdf-render.exe", "adlo-pdf-render"] {
            let candidate = current.join(name);
            if candidate.exists() {
                return Some(candidate);
            }
        }
        dir = current.parent().map(std::path::Path::to_path_buf);
    }
    None
}

/// Build a Rune media player for an in-memory audio/video preview. Desktop
/// only (browser mode relies on the wasm media backend, not wired yet).
#[cfg(not(target_arch = "wasm32"))]
pub fn create_media_player(
    relative_path: &str,
    content_type: &str,
    bytes: &[u8],
) -> Option<rune::Player> {
    let ext = relative_path.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    let mime = if content_type.contains('/') && content_type != "application/octet-stream" {
        content_type.to_string()
    } else {
        match ext.as_str() {
            "mp3" => "audio/mpeg",
            "wav" => "audio/wav",
            "ogg" => "audio/ogg",
            "flac" => "audio/flac",
            "m4a" => "audio/mp4",
            "mp4" => "video/mp4",
            "webm" => "video/webm",
            "mov" => "video/quicktime",
            "mkv" => "video/x-matroska",
            _ => "application/octet-stream",
        }
        .to_string()
    };
    let stream = rune::MediaStream::from_bytes(
        std::sync::Arc::from(bytes.to_vec().into_boxed_slice()),
        mime,
        ext,
    );
    let kind = media_kind_for(relative_path);
    match kind {
        Some("audio") => Some(rune::Player::audio_stream(stream)),
        Some("video") => Some(rune::Player::stream(stream)),
        _ => None,
    }
}

#[cfg(target_arch = "wasm32")]
pub fn create_media_player(
    _relative_path: &str,
    _content_type: &str,
    _bytes: &[u8],
) -> Option<rune::Player> {
    None
}

/// Format a media timestamp as `m:ss` (or `h:mm:ss` past an hour).
pub fn format_media_time(seconds: f64) -> String {
    if !seconds.is_finite() || seconds < 0.0 {
        return "0:00".to_string();
    }
    let total = seconds.floor() as u64;
    let hours = total / 3600;
    let minutes = (total % 3600) / 60;
    let secs = total % 60;
    if hours > 0 {
        format!("{hours}:{minutes:02}:{secs:02}")
    } else {
        format!("{minutes}:{secs:02}")
    }
}

pub fn media_time_label(player: &rune::Player) -> String {
    let current = format_media_time(player.time());
    match player.duration() {
        Some(duration) if duration.is_finite() && duration > 0.0 => {
            format!("{current} / {}", format_media_time(duration))
        },
        _ => current,
    }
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
    pub highlight: bool,
    pub collapsed_folds: std::collections::BTreeSet<usize>,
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
            highlight: false,
            collapsed_folds: std::collections::BTreeSet::new(),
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
                if matches!(preview.kind.as_str(), "audio" | "video") {
                    preview.player = create_media_player(relative_path, &content_type, &bytes);
                    #[cfg(target_arch = "wasm32")]
                    {
                        preview.note = Some("浏览器模式暂不支持内联音视频播放".to_string());
                    }
                }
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
            tab.dirty = tab.edit.text != doc.content;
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
        editor.mark_saved(id, &doc("fn main() {} // edited"));
        assert!(!editor.active_tab().unwrap().dirty);
        editor.edit_for(id).text.push_str(" // more");
        editor.mark_saved(id, &doc("fn main() {} // edited"));
        assert!(editor.active_tab().unwrap().dirty);
        assert_eq!(editor.active_tab().unwrap().edit.text, "fn main() {} // edited // more");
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

        #[cfg(not(target_arch = "wasm32"))]
        {
            let gif: [u8; 43] = [
                0x47, 0x49, 0x46, 0x38, 0x39, 0x61, 1, 0, 1, 0, 0x80, 0, 0, 0, 0, 0, 255, 255, 255,
                0x21, 0xF9, 0x04, 0x01, 0, 0, 0, 0, 0x2C, 0, 0, 0, 0, 1, 0, 1, 0, 0, 0x02, 0x02,
                0x44, 0x01, 0, 0x3B,
            ];
            let gif_preview = decode_media_preview("assets/anim.gif", "image/gif", &gif);
            assert_eq!(gif_preview.kind, "image");
            assert_eq!(gif_preview.width, 1);
            assert_eq!(gif_preview.height, 1);
            assert!(gif_preview.pixels.is_some(), "note={:?}", gif_preview.note);
            let bad = decode_media_preview("assets/bad.jpg", "image/jpeg", &[1, 2, 3]);
            assert!(bad.pixels.is_none());
            assert!(bad.note.is_some());
        }
    }

    #[test]
    fn pdf_and_audio_metadata_descriptions() {
        let pdf =
            b"%PDF-1.7\n1 0 obj\n<< /Type /Page >>\nendobj\n2 0 obj\n<< /Type /Page >>\nendobj\n";
        let summary = describe_pdf(pdf);
        assert!(summary.contains("PDF 1.7"), "{summary}");
        assert!(summary.contains("2 页"), "{summary}");
        assert!(describe_pdf(b"not a pdf").contains("缺少"));

        let mut wav = Vec::new();
        wav.extend_from_slice(b"RIFF");
        wav.extend_from_slice(&(36u32 + 192_000).to_le_bytes());
        wav.extend_from_slice(b"WAVE");
        wav.extend_from_slice(b"fmt ");
        wav.extend_from_slice(&16u32.to_le_bytes());
        wav.extend_from_slice(&1u16.to_le_bytes()); // PCM
        wav.extend_from_slice(&2u16.to_le_bytes()); // stereo
        wav.extend_from_slice(&48_000u32.to_le_bytes());
        wav.extend_from_slice(&192_000u32.to_le_bytes()); // byte rate
        wav.extend_from_slice(&4u16.to_le_bytes());
        wav.extend_from_slice(&16u16.to_le_bytes());
        wav.extend_from_slice(b"data");
        wav.extend_from_slice(&192_000u32.to_le_bytes());
        wav.extend_from_slice(&[0u8; 16]);
        let wav_summary = describe_wav(&wav).expect("wav summary");
        assert!(wav_summary.contains("48000 Hz"), "{wav_summary}");
        assert!(wav_summary.contains("2 声道"), "{wav_summary}");
        assert!(wav_summary.contains("1.0s"), "{wav_summary}");

        let mut mp3 = vec![0u8; 200];
        mp3[0] = 0xFF;
        let tail = mp3.len() - 128;
        mp3[tail..tail + 3].copy_from_slice(b"TAG");
        mp3[tail + 3..tail + 8].copy_from_slice(b"Song\0");
        mp3[tail + 33..tail + 39].copy_from_slice(b"Band\0\0");
        let audio = describe_audio("mp3", &mp3);
        assert!(audio.contains("Band - Song"), "{audio}");

        let preview = decode_media_preview("docs/spec.pdf", "application/pdf", pdf);
        assert_eq!(preview.kind, "pdf");
        assert!(preview.note.unwrap_or_default().contains("PDF 1.7"));
    }

    #[test]
    fn media_time_formatting_and_player_creation() {
        assert_eq!(format_media_time(0.0), "0:00");
        assert_eq!(format_media_time(65.9), "1:05");
        assert_eq!(format_media_time(3661.0), "1:01:01");
        assert_eq!(format_media_time(-3.0), "0:00");
        assert_eq!(format_media_time(f64::NAN), "0:00");
        #[cfg(not(target_arch = "wasm32"))]
        {
            let mut wav = Vec::new();
            wav.extend_from_slice(b"RIFF");
            wav.extend_from_slice(&(36u32 + 16).to_le_bytes());
            wav.extend_from_slice(b"WAVEfmt ");
            wav.extend_from_slice(&16u32.to_le_bytes());
            wav.extend_from_slice(&1u16.to_le_bytes());
            wav.extend_from_slice(&1u16.to_le_bytes());
            wav.extend_from_slice(&8000u32.to_le_bytes());
            wav.extend_from_slice(&16000u32.to_le_bytes());
            wav.extend_from_slice(&2u16.to_le_bytes());
            wav.extend_from_slice(&16u16.to_le_bytes());
            wav.extend_from_slice(b"data");
            wav.extend_from_slice(&16u32.to_le_bytes());
            wav.extend_from_slice(&[0u8; 16]);
            let player = create_media_player("media/tone.wav", "audio/wav", &wav).expect("player");
            assert!(player.is_audio());
            assert!(create_media_player("src/main.rs", "text/plain", &wav).is_none());
        }
        #[cfg(target_arch = "wasm32")]
        {
            assert!(create_media_player("media/tone.wav", "audio/wav", &[0u8; 4]).is_none());
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn office_docx_extracts_paragraph_text() {
        use std::io::{Cursor, Write};
        let mut cursor = Cursor::new(Vec::new());
        {
            let mut writer = zip::ZipWriter::new(&mut cursor);
            let options = zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Deflated);
            writer.start_file("word/document.xml", options).unwrap();
            writer
                .write_all(
                    br#"<?xml version="1.0"?><w:document><w:body><w:p><w:r><w:t>Hello</w:t></w:r><w:r><w:t> &amp; World</w:t></w:r></w:p><w:p><w:r><w:t>Second</w:t></w:r></w:p></w:body></w:document>"#,
                )
                .unwrap();
            writer.finish().unwrap();
        }
        let bytes = cursor.into_inner();
        let summary = describe_office("docx", &bytes);
        assert!(summary.contains("Hello & World"), "{summary}");
        assert!(summary.contains("Second"), "{summary}");
        let preview = decode_media_preview("docs/report.docx", "application/octet-stream", &bytes);
        assert_eq!(preview.kind, "office");
        assert!(preview.note.unwrap_or_default().contains("Word 文档"));
        assert!(describe_office("docx", b"not a zip").contains("无法读取"));
    }

    #[test]
    fn highlight_line_marks_keywords_strings_comments_numbers() {
        let tokens = highlight_line("fn main() { let x = 42; // hi", "Rust");
        assert!(
            tokens.iter().any(|t| t.2 == SyntaxKind::Keyword
                && &"fn main() { let x = 42; // hi"[t.0..t.1] == "fn")
        );
        assert!(
            tokens.iter().any(|t| t.2 == SyntaxKind::Keyword
                && &"fn main() { let x = 42; // hi"[t.0..t.1] == "let")
        );
        assert!(tokens.iter().any(
            |t| t.2 == SyntaxKind::Number && &"fn main() { let x = 42; // hi"[t.0..t.1] == "42"
        ));
        assert!(
            tokens.iter().any(|t| t.2 == SyntaxKind::Comment
                && &"fn main() { let x = 42; // hi"[t.0..t.1] == "// hi")
        );
        let py = highlight_line("def f(): return \"x\" # c", "Python");
        assert!(py.iter().any(
            |t| t.2 == SyntaxKind::String && &"def f(): return \"x\" # c"[t.0..t.1] == "\"x\""
        ));
        assert!(py.iter().any(|t| t.2 == SyntaxKind::Comment));
        assert!(highlight_line("plain text", "Text").is_empty());
    }

    #[test]
    fn fold_regions_and_visible_lines_collapse_nested_blocks() {
        let source = "fn a() {\n    if x {\n        1\n    }\n}\nfn b() {}\n";
        let regions = fold_regions(source);
        assert!(regions.iter().any(|r| r.start == 0 && r.end == 4 && r.label == "fn a() {"));
        assert!(regions.iter().any(|r| r.start == 1 && r.end == 3));
        let mut collapsed = std::collections::BTreeSet::new();
        collapsed.insert(0);
        let visible = visible_folded_lines(source, &regions, &collapsed);
        let indices: Vec<usize> = visible.iter().map(|(idx, _)| *idx).collect();
        assert_eq!(indices, vec![0, 5]);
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
