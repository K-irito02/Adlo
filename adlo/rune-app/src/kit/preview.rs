//! Shared lightweight text/Markdown preview for Files and Changes. Binary,
//! office and media previews are deliberate explicit unsupported states.

use adlo_protocol::Language;
use rune::{El, ScrollSpec, TextStyle, col, el, row};

use crate::design::theme::AdloTokens;
use crate::i18n::t;
use crate::kit::widgets::txt;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PreviewKind {
    Markdown,
    Text,
    Unsupported,
}

pub fn kind_for(path: &str) -> PreviewKind {
    let name = path.rsplit('/').next().unwrap_or(path).to_ascii_lowercase();
    let ext = name.rsplit_once('.').map(|(_, ext)| ext).unwrap_or("");
    match ext {
        "md" | "markdown" => PreviewKind::Markdown,
        "png" | "jpg" | "jpeg" | "gif" | "bmp" | "ico" | "webp" | "avif" | "apng" | "svg"
        | "tif" | "tiff" | "heic" | "heif" | "pdf" | "doc" | "docx" | "docm" | "dotx" | "dotm"
        | "dot" | "xls" | "xlsx" | "xlsm" | "xlsb" | "ods" | "ppt" | "pptx" | "ppsx" | "odp"
        | "mp3" | "wav" | "ogg" | "oga" | "m4a" | "flac" | "aac" | "opus" | "weba" | "wma"
        | "aiff" | "aif" | "mid" | "midi" | "mp4" | "m4v" | "webm" | "mov" | "mkv" | "avi"
        | "ogv" | "wmv" | "flv" | "f4v" | "mpg" | "mpeg" | "3gp" | "3g2" | "zip" | "tar" | "gz"
        | "bz2" | "xz" | "7z" | "rar" | "exe" | "dll" | "so" | "dylib" | "woff" | "woff2"
        | "ttf" | "eot" | "otf" | "bin" | "dat" | "iso" | "dmg" | "odt" | "pot" | "pps" => {
            PreviewKind::Unsupported
        }
        _ => PreviewKind::Text,
    }
}

pub fn is_image_path(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path).to_ascii_lowercase();
    let ext = name.rsplit_once('.').map(|(_, ext)| ext).unwrap_or("");
    matches!(
        ext,
        "png"
            | "jpg"
            | "jpeg"
            | "gif"
            | "bmp"
            | "ico"
            | "webp"
            | "avif"
            | "apng"
            | "svg"
            | "tif"
            | "tiff"
            | "heic"
            | "heif"
    )
}

fn plain_inline(value: &str) -> String {
    let value = value
        .replace("**", "")
        .replace("__", "")
        .replace("~~", "")
        .replace('`', "");
    let mut out = String::with_capacity(value.len());
    let mut index = 0;
    while index < value.len() {
        let rest = &value[index..];
        if rest.starts_with('[')
            && let Some(label_end) = rest[1..].find(']')
        {
            let after_label = 1 + label_end + 1;
            if rest[after_label..].starts_with('(')
                && let Some(url_end) = rest[after_label + 1..].find(')')
            {
                let label = &rest[1..1 + label_end];
                let url = &rest[after_label + 1..after_label + 1 + url_end];
                out.push_str(label);
                if !url.is_empty() {
                    out.push_str(" (");
                    out.push_str(url);
                    out.push(')');
                }
                index += after_label + 1 + url_end + 1;
                continue;
            }
        }
        let Some(ch) = rest.chars().next() else {
            break;
        };
        out.push(ch);
        index += ch.len_utf8();
    }
    out
}

fn table_cells(line: &str) -> Vec<&str> {
    line.trim()
        .trim_matches('|')
        .split('|')
        .map(str::trim)
        .collect()
}

fn is_table_separator(line: &str) -> bool {
    let trimmed = line.trim();
    trimmed.contains('-')
        && trimmed.contains('|')
        && trimmed
            .chars()
            .all(|ch| matches!(ch, '|' | '-' | ':' | ' '))
}

fn markdown_view(content: &str, tokens: AdloTokens, language: Language) -> El {
    let mut root = col()
        .key("files-preview-markdown")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .padding(12.0)
        .gap(8.0)
        .scroll(ScrollSpec::default());
    let mut paragraph: Vec<String> = Vec::new();
    let mut code: Vec<String> = Vec::new();
    let mut in_code = false;
    let mut code_index = 0usize;
    let flush_paragraph = |root: El, paragraph: &mut Vec<String>| -> El {
        if paragraph.is_empty() {
            return root;
        }
        let body = paragraph.join(" ");
        paragraph.clear();
        root.child(
            rune::text(body)
                .font(TextStyle::new(13.0, 400.0))
                .color(tokens.text)
                .wrap(),
        )
    };
    let flush_code = |root: El, code: &mut Vec<String>, code_index: &mut usize| -> El {
        if code.is_empty() {
            return root;
        }
        let body = code.join("\n");
        code.clear();
        let key = format!("files-preview-code-{}", *code_index);
        *code_index += 1;
        root.child(
            col()
                .key(key)
                .w_full()
                .padding(8.0)
                .radius(2.0)
                .fill(tokens.input_bg)
                .border(1.0, tokens.border_subtle)
                .child(
                    rune::text(body)
                        .font(TextStyle::new(11.0, 400.0).mono())
                        .color(tokens.text)
                        .wrap(),
                ),
        )
    };

    let lines: Vec<&str> = content.lines().collect();
    let mut skip_until = 0usize;
    for (line_index, line) in lines.iter().copied().enumerate() {
        if line_index < skip_until {
            continue;
        }
        let trimmed = line.trim();
        if trimmed.starts_with("```") {
            if in_code {
                root = flush_code(root, &mut code, &mut code_index);
                in_code = false;
            } else {
                root = flush_paragraph(root, &mut paragraph);
                in_code = true;
            }
            continue;
        }
        if in_code {
            code.push(line.to_string());
            continue;
        }
        if trimmed.is_empty() {
            root = flush_paragraph(root, &mut paragraph);
            continue;
        }
        if trimmed.starts_with('|')
            && trimmed.ends_with('|')
            && line_index + 1 < lines.len()
            && is_table_separator(lines[line_index + 1])
        {
            root = flush_paragraph(root, &mut paragraph);
            let mut table = col()
                .key(format!("files-preview-table-{line_index}"))
                .w_full()
                .gap(0.0)
                .border(1.0, tokens.border_subtle);
            let mut header_row = row().w_full().padding(4.0).gap(6.0).fill(tokens.input_bg);
            for cell in table_cells(trimmed) {
                header_row = header_row.child(
                    txt(plain_inline(cell), tokens.text, 11.0, 600.0)
                        .grow(1.0)
                        .wrap(),
                );
            }
            table = table.child(header_row);
            let mut next_index = line_index + 2;
            while next_index < lines.len() {
                let row_text = lines[next_index].trim();
                if !(row_text.starts_with('|') && row_text.ends_with('|')) {
                    break;
                }
                let mut row_el = row()
                    .key(format!("files-preview-table-{line_index}-row-{next_index}"))
                    .w_full()
                    .padding(4.0)
                    .gap(6.0)
                    .border_sides([1.0, 0.0, 0.0, 0.0], tokens.border_subtle);
                for cell in table_cells(row_text) {
                    row_el = row_el.child(
                        txt(plain_inline(cell), tokens.text_secondary, 11.0, 400.0)
                            .grow(1.0)
                            .wrap(),
                    );
                }
                table = table.child(row_el);
                next_index += 1;
            }
            root = root.child(table);
            skip_until = next_index;
            continue;
        }
        let hashes = trimmed.chars().take_while(|ch| *ch == '#').count();
        if hashes > 0 && hashes <= 6 {
            let rest = trimmed[hashes..].trim();
            if !rest.is_empty() {
                root = flush_paragraph(root, &mut paragraph);
                let size = match hashes {
                    1 => 20.0,
                    2 => 17.0,
                    3 => 15.0,
                    _ => 13.0,
                };
                root = root.child(
                    rune::text(plain_inline(rest))
                        .font(TextStyle::new(size, 600.0))
                        .color(tokens.text)
                        .wrap()
                        .key(format!("files-preview-heading-{hashes}")),
                );
                continue;
            }
        }
        if trimmed == "---" || trimmed == "***" {
            root = flush_paragraph(root, &mut paragraph);
            root = root.child(el().w_full().h(1.0).fill(tokens.border_subtle));
            continue;
        }
        if let Some(rest) = trimmed
            .strip_prefix("- ")
            .or_else(|| trimmed.strip_prefix("* "))
        {
            root = flush_paragraph(root, &mut paragraph);
            root = root.child(
                row()
                    .w_full()
                    .gap(6.0)
                    .child(
                        rune::text("•")
                            .font(TextStyle::new(13.0, 400.0))
                            .color(tokens.text_secondary),
                    )
                    .child(
                        rune::text(plain_inline(rest))
                            .font(TextStyle::new(13.0, 400.0))
                            .color(tokens.text)
                            .wrap()
                            .grow(1.0),
                    ),
            );
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("> ") {
            root = flush_paragraph(root, &mut paragraph);
            root = root.child(
                rune::text(plain_inline(rest))
                    .font(TextStyle::new(13.0, 400.0))
                    .color(tokens.text_secondary)
                    .wrap(),
            );
            continue;
        }
        paragraph.push(plain_inline(trimmed));
    }
    root = flush_paragraph(root, &mut paragraph);
    if in_code {
        root = flush_code(root, &mut code, &mut code_index);
    }
    if content.trim().is_empty() {
        root = root.child(
            rune::text(t(language, "workspace.previewEmpty"))
                .font(TextStyle::new(12.0, 400.0))
                .color(tokens.text_muted),
        );
    }
    root
}

pub fn view(path: &str, content: &str, tokens: AdloTokens, language: Language) -> El {
    match kind_for(path) {
        PreviewKind::Markdown => markdown_view(content, tokens, language),
        PreviewKind::Text => col()
            .key("files-preview-text")
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .padding(12.0)
            .scroll(ScrollSpec::default())
            .child(
                rune::text(content.to_string())
                    .font(TextStyle::new(11.5, 400.0).mono())
                    .color(tokens.text)
                    .wrap()
                    .key("files-preview-content"),
            ),
        PreviewKind::Unsupported => col()
            .key("files-preview-unsupported")
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .items_center()
            .justify_center()
            .padding(12.0)
            .child(
                rune::text(t(language, "workspace.previewUnsupported"))
                    .font(TextStyle::new(12.0, 400.0))
                    .color(tokens.text_secondary)
                    .wrap(),
            ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn markdown_inline_links_and_preview_categories_are_stable() {
        assert_eq!(
            plain_inline("**bold** [site](https://example.com) `code` ~~old~~"),
            "bold site (https://example.com) code old"
        );
        assert_eq!(kind_for("README.md"), PreviewKind::Markdown);
        assert_eq!(kind_for("src/main.rs"), PreviewKind::Text);
        assert_eq!(kind_for("photo.png"), PreviewKind::Unsupported);
        assert_eq!(kind_for("report.pdf"), PreviewKind::Unsupported);
        assert!(is_image_path("assets/logo.PNG"));
        assert!(!is_image_path("src/main.rs"));
        assert!(is_table_separator("| --- | :---: |"));
        assert!(!is_table_separator("| value | value |"));
        assert_eq!(table_cells("| A | B |"), vec!["A", "B"]);
    }
}
