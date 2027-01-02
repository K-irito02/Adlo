//! Workspace-scoped text file operations, search and lightweight outline
//! extraction. All paths are validated and canonicalized inside the workspace.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use adlo_domain::workspace::validate_relative_path;
use adlo_protocol::{
    WorkspaceFileDocument, WorkspaceFileNameHit, WorkspaceFileNameSearchResponse,
    WorkspaceFileSearchRequest, WorkspaceOutlineItem, WorkspaceSearchHit, WorkspaceSearchResponse,
};
use regex::RegexBuilder;

const MAX_TEXT_BYTES: u64 = 4 * 1024 * 1024;
const MAX_MEDIA_BYTES: u64 = 25 * 1024 * 1024;
const MAX_SEARCH_LIMIT: usize = 500;
const DEFAULT_SEARCH_LIMIT: usize = 200;
const MAX_SEARCH_FILES: usize = 20_000;

fn modified_ms(metadata: &fs::Metadata) -> i64 {
    metadata
        .modified()
        .ok()
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
        .map(|duration| duration.as_millis() as i64)
        .unwrap_or(0)
}

fn display_relative(root: &Path, target: &Path) -> Result<String, String> {
    Ok(target
        .strip_prefix(root)
        .map_err(|_| "invalid: path escapes workspace".to_string())?
        .to_string_lossy()
        .replace('\\', "/"))
}

fn canonical_root(root: &Path) -> Result<PathBuf, String> {
    fs::canonicalize(root).map_err(|error| format!("invalid: workspace root: {error}"))
}

fn resolve_existing(root: &Path, relative: &str) -> Result<(PathBuf, PathBuf, String), String> {
    validate_relative_path(relative).map_err(|error| format!("invalid: {error}"))?;
    if relative.trim().is_empty() {
        return Err("invalid: a relative file path is required".into());
    }
    let root = canonical_root(root)?;
    let target = fs::canonicalize(root.join(relative))
        .map_err(|error| format!("not found: {relative} ({error})"))?;
    if !target.starts_with(&root) {
        return Err("invalid: path escapes workspace".into());
    }
    let display = display_relative(&root, &target)?;
    Ok((root, target, display))
}

fn resolve_new(root: &Path, relative: &str) -> Result<(PathBuf, PathBuf, String), String> {
    validate_relative_path(relative).map_err(|error| format!("invalid: {error}"))?;
    if relative.trim().is_empty() {
        return Err("invalid: a relative file path is required".into());
    }
    let root = canonical_root(root)?;
    let target = root.join(relative);
    if target.exists() {
        return Err(format!("exists: {relative}"));
    }
    let parent = target
        .parent()
        .ok_or_else(|| "invalid: path has no parent".to_string())?;
    let canonical_parent =
        fs::canonicalize(parent).map_err(|error| format!("not found: parent ({error})"))?;
    if !canonical_parent.starts_with(&root) {
        return Err("invalid: path escapes workspace".into());
    }
    let file_name = target
        .file_name()
        .ok_or_else(|| "invalid: path has no name".to_string())?;
    let target = canonical_parent.join(file_name);
    let display = display_relative(&root, &target)?;
    Ok((root, target, display))
}

pub fn read_text_file(root: &Path, relative: &str) -> Result<WorkspaceFileDocument, String> {
    let (_, target, display) = resolve_existing(root, relative)?;
    let metadata = fs::metadata(&target).map_err(|error| error.to_string())?;
    if !metadata.is_file() {
        return Err("invalid: path is not a file".into());
    }
    if metadata.len() > MAX_TEXT_BYTES {
        return Err("invalid: file is too large for text reading".into());
    }
    let bytes = fs::read(&target).map_err(|error| error.to_string())?;
    if bytes.contains(&0) {
        return Err("invalid: binary file is not text".into());
    }
    let content = String::from_utf8(bytes).map_err(|_| "invalid: file is not UTF-8".to_string())?;
    Ok(WorkspaceFileDocument {
        path: display,
        content,
        last_modified_at: modified_ms(&metadata),
    })
}

fn media_mime(path: &str) -> &'static str {
    let lower = path.to_ascii_lowercase();
    let ext = lower.rsplit_once('.').map(|(_, ext)| ext).unwrap_or("");
    match ext {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "bmp" => "image/bmp",
        "svg" => "image/svg+xml",
        "ico" => "image/x-icon",
        "avif" => "image/avif",
        "tif" | "tiff" => "image/tiff",
        "pdf" => "application/pdf",
        "json" => "application/json",
        "html" | "htm" => "text/html; charset=utf-8",
        "mp3" => "audio/mpeg",
        "wav" => "audio/wav",
        "mp4" => "video/mp4",
        "webm" => "video/webm",
        _ => "application/octet-stream",
    }
}

/// Read a bounded binary file inside the workspace for the Files preview
/// surface. The returned MIME is a coarse extension hint, not a trust claim.
pub fn read_media_file(root: &Path, relative: &str) -> Result<(Vec<u8>, String), String> {
    let (_, target, display) = resolve_existing(root, relative)?;
    let metadata = fs::metadata(&target).map_err(|error| error.to_string())?;
    if !metadata.is_file() {
        return Err("invalid: path is not a file".into());
    }
    if metadata.len() > MAX_MEDIA_BYTES {
        return Err("invalid: file is too large for media preview".into());
    }
    let bytes = fs::read(&target).map_err(|error| error.to_string())?;
    Ok((bytes, media_mime(&display).to_string()))
}

pub fn update_text_file(
    root: &Path,
    relative: &str,
    content: &str,
    expected_modified_at: Option<i64>,
) -> Result<WorkspaceFileDocument, String> {
    let (_, target, display) = resolve_existing(root, relative)?;
    let metadata = fs::metadata(&target).map_err(|error| error.to_string())?;
    if !metadata.is_file() {
        return Err("invalid: path is not a file".into());
    }
    if let Some(expected) = expected_modified_at
        && modified_ms(&metadata) != expected
    {
        return Err("conflict: file was modified on disk".into());
    }
    fs::write(&target, content.as_bytes())
        .map_err(|error| format!("invalid: write failed: {error}"))?;
    let metadata = fs::metadata(&target).map_err(|error| error.to_string())?;
    Ok(WorkspaceFileDocument {
        path: display,
        content: content.to_string(),
        last_modified_at: modified_ms(&metadata),
    })
}

pub fn create_file(
    root: &Path,
    relative: &str,
    content: &str,
) -> Result<WorkspaceFileDocument, String> {
    let (_, target, display) = resolve_new(root, relative)?;
    fs::write(&target, content.as_bytes())
        .map_err(|error| format!("invalid: create failed: {error}"))?;
    let metadata = fs::metadata(&target).map_err(|error| error.to_string())?;
    Ok(WorkspaceFileDocument {
        path: display,
        content: content.to_string(),
        last_modified_at: modified_ms(&metadata),
    })
}

pub fn create_folder(root: &Path, relative: &str) -> Result<(), String> {
    let (_, target, _) = resolve_new(root, relative)?;
    fs::create_dir(&target).map_err(|error| format!("invalid: create folder failed: {error}"))
}

pub fn rename_entry(root: &Path, relative: &str, new_name: &str) -> Result<String, String> {
    let (root, target, _) = resolve_existing(root, relative)?;
    validate_relative_path(new_name).map_err(|error| format!("invalid: {error}"))?;
    let components: Vec<_> = Path::new(new_name).components().collect();
    if components.len() != 1 || !matches!(components[0], std::path::Component::Normal(_)) {
        return Err("invalid: new name must be a single path component".into());
    }
    let parent = target
        .parent()
        .ok_or_else(|| "invalid: no parent".to_string())?;
    let next = parent.join(new_name);
    if next.exists() {
        return Err("exists: target already exists".into());
    }
    fs::rename(&target, &next).map_err(|error| format!("invalid: rename failed: {error}"))?;
    display_relative(&root, &next)
}

pub fn delete_entry(root: &Path, relative: &str) -> Result<bool, String> {
    let (root, target, _) = resolve_existing(root, relative)?;
    if target == root {
        return Err("invalid: cannot delete workspace root".into());
    }
    if target.is_dir() {
        fs::remove_dir_all(&target).map_err(|error| format!("invalid: delete failed: {error}"))?;
    } else {
        fs::remove_file(&target).map_err(|error| format!("invalid: delete failed: {error}"))?;
    }
    Ok(true)
}

fn copy_dir(from: &Path, to: &Path) -> Result<(), String> {
    fs::create_dir_all(to).map_err(|error| format!("invalid: copy failed: {error}"))?;
    for entry in fs::read_dir(from).map_err(|error| error.to_string())? {
        let entry = entry.map_err(|error| error.to_string())?;
        let target = to.join(entry.file_name());
        if entry.path().is_dir() {
            copy_dir(&entry.path(), &target)?;
        } else {
            fs::copy(entry.path(), target)
                .map_err(|error| format!("invalid: copy failed: {error}"))?;
        }
    }
    Ok(())
}

pub fn duplicate_entry(root: &Path, relative: &str, new_path: &str) -> Result<bool, String> {
    duplicate_entry_to(root, relative, root, new_path)
}

/// Copy a file or directory from one workspace root into another. Both roots
/// have independent canonicalization and containment checks.
pub fn duplicate_entry_to(
    source_root: &Path,
    relative: &str,
    target_root: &Path,
    new_path: &str,
) -> Result<bool, String> {
    let (_, source, _) = resolve_existing(source_root, relative)?;
    let (_, target, _) = resolve_new(target_root, new_path)?;
    if source.is_dir() {
        copy_dir(&source, &target)?;
    } else {
        fs::copy(&source, &target).map_err(|error| format!("invalid: copy failed: {error}"))?;
    }
    Ok(true)
}

pub fn move_entry(root: &Path, relative: &str, new_path: &str) -> Result<bool, String> {
    move_entry_to(root, relative, root, new_path)
}

/// Move a file or directory into another workspace root.
pub fn move_entry_to(
    source_root: &Path,
    relative: &str,
    target_root: &Path,
    new_path: &str,
) -> Result<bool, String> {
    let (_, source, _) = resolve_existing(source_root, relative)?;
    let (_, target, _) = resolve_new(target_root, new_path)?;
    fs::rename(&source, &target).map_err(|error| format!("invalid: move failed: {error}"))?;
    Ok(true)
}

fn is_excluded(relative: &str, excluded: &[String]) -> bool {
    excluded.iter().any(|pattern| {
        let pattern = pattern.trim().trim_matches('/').replace('\\', "/");
        !pattern.is_empty() && (relative == pattern || relative.starts_with(&format!("{pattern}/")))
    })
}

fn walk_files(
    root: &Path,
    current: &Path,
    excluded: &[String],
    out: &mut Vec<(String, PathBuf)>,
) -> Result<(), String> {
    if out.len() >= MAX_SEARCH_FILES {
        return Ok(());
    }
    let entries = fs::read_dir(current).map_err(|error| error.to_string())?;
    let mut entries: Vec<_> = entries.flatten().collect();
    entries.sort_by_key(|entry| entry.file_name());
    for entry in entries {
        let name = entry.file_name();
        if name == ".git" {
            continue;
        }
        let path = entry.path();
        let Ok(relative) = display_relative(root, &path) else {
            continue;
        };
        if is_excluded(&relative, excluded) {
            continue;
        }
        if path.is_dir() {
            walk_files(root, &path, excluded, out)?;
        } else if path.is_file() {
            out.push((relative, path));
            if out.len() >= MAX_SEARCH_FILES {
                break;
            }
        }
    }
    Ok(())
}

fn search_window(offset: Option<usize>, limit: Option<usize>) -> (usize, usize) {
    (
        offset.unwrap_or(0),
        limit
            .unwrap_or(DEFAULT_SEARCH_LIMIT)
            .clamp(1, MAX_SEARCH_LIMIT),
    )
}

pub fn search_file_names(
    root: &Path,
    query: &str,
    match_case: bool,
    offset: Option<usize>,
    limit: Option<usize>,
    excluded_paths: &[String],
) -> Result<WorkspaceFileNameSearchResponse, String> {
    let root = canonical_root(root)?;
    let query = query.trim();
    let needle = if match_case {
        query.to_string()
    } else {
        query.to_lowercase()
    };
    let mut files = Vec::new();
    walk_files(&root, &root, excluded_paths, &mut files)?;
    let matches: Vec<WorkspaceFileNameHit> = files
        .into_iter()
        .filter_map(|(path, _)| {
            let name = path.rsplit('/').next()?.to_string();
            let haystack = if match_case {
                name.clone()
            } else {
                name.to_lowercase()
            };
            if needle.is_empty() || haystack.contains(&needle) {
                Some(WorkspaceFileNameHit { path, name })
            } else {
                None
            }
        })
        .collect();
    let (offset, limit) = search_window(offset, limit);
    let has_more = offset.saturating_add(limit) < matches.len();
    let hits = matches.into_iter().skip(offset).take(limit).collect();
    Ok(WorkspaceFileNameSearchResponse { hits, has_more })
}

pub fn search_in_files(
    root: &Path,
    request: &WorkspaceFileSearchRequest,
) -> Result<WorkspaceSearchResponse, String> {
    let root = canonical_root(root)?;
    let query = request.query.trim();
    if query.is_empty() {
        return Ok(WorkspaceSearchResponse {
            hits: Vec::new(),
            has_more: false,
        });
    }
    let source = if request.use_regex {
        query.to_string()
    } else {
        regex::escape(query)
    };
    let wrapped = if request.whole_word {
        format!(r"\b{source}\b")
    } else {
        source
    };
    let Ok(pattern) = RegexBuilder::new(&wrapped)
        .case_insensitive(!request.match_case)
        .build()
    else {
        return Ok(WorkspaceSearchResponse {
            hits: Vec::new(),
            has_more: false,
        });
    };
    let mut files = Vec::new();
    walk_files(&root, &root, &request.excluded_paths, &mut files)?;
    let (offset, limit) = search_window(request.offset, request.limit);
    let mut hits = Vec::new();
    let mut seen = 0usize;
    let mut has_more = false;
    'files: for (relative, path) in files {
        let Ok(metadata) = fs::metadata(&path) else {
            continue;
        };
        if metadata.len() > MAX_TEXT_BYTES {
            continue;
        }
        let Ok(bytes) = fs::read(&path) else {
            continue;
        };
        if bytes.contains(&0) {
            continue;
        }
        let Ok(text) = String::from_utf8(bytes) else {
            continue;
        };
        for (index, line) in text.lines().enumerate() {
            if pattern.is_match(line) {
                if seen >= offset && hits.len() < limit {
                    hits.push(WorkspaceSearchHit {
                        path: relative.clone(),
                        line: index + 1,
                        preview: line.trim().chars().take(240).collect(),
                    });
                } else if seen >= offset.saturating_add(limit) {
                    has_more = true;
                    break 'files;
                }
                seen += 1;
            }
        }
    }
    Ok(WorkspaceSearchResponse { hits, has_more })
}

pub fn outline_file(root: &Path, relative: &str) -> Result<Vec<WorkspaceOutlineItem>, String> {
    let document = read_text_file(root, relative)?;
    let mut items = Vec::new();
    for (index, line) in document.content.lines().enumerate() {
        let trimmed = line.trim();
        let (kind, label) = if trimmed.starts_with('#') {
            let label = trimmed.trim_start_matches('#').trim();
            if label.is_empty() {
                continue;
            }
            ("heading", label.to_string())
        } else {
            let mut code = trimmed;
            for prefix in ["pub(crate) ", "pub ", "async ", "unsafe "] {
                code = code.strip_prefix(prefix).unwrap_or(code);
            }
            let Some((keyword, rest)) = code.split_once(char::is_whitespace) else {
                continue;
            };
            let kind = match keyword {
                "fn" | "def" | "function" => Some("function"),
                "struct" => Some("struct"),
                "enum" => Some("enum"),
                "trait" | "interface" => Some("interface"),
                "impl" => Some("impl"),
                "class" => Some("class"),
                "mod" | "module" => Some("module"),
                _ => None,
            };
            let Some(kind) = kind else {
                continue;
            };
            let label: String = rest
                .split(['(', '{', ':', '<', ' ', ';'])
                .next()
                .unwrap_or(rest)
                .trim()
                .chars()
                .take(120)
                .collect();
            (kind, label)
        };
        if !label.is_empty() {
            items.push(WorkspaceOutlineItem {
                id: format!("line-{}", index + 1),
                label,
                kind: kind.to_string(),
                line: index + 1,
            });
        }
    }
    Ok(items)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_file_ops_search_outline_and_conflict_round_trip() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        fs::create_dir_all(root.join("src")).unwrap();
        fs::create_dir_all(root.join("nested")).unwrap();
        let created = create_file(root, "src/main.rs", "fn main() {}\nstruct App;\n").unwrap();
        assert_eq!(created.path, "src/main.rs");
        let created = create_file(root, "nested/note.md", "# Heading\nbody\n").unwrap();
        assert_eq!(created.path, "nested/note.md");
        assert!(create_file(root, "nested/note.md", "x").is_err());
        assert!(create_file(root, "../outside", "x").is_err());
        // Force a past mtime so the update below always gets a distinct
        // timestamp even on filesystems or CI runners with coarse clock ticks.
        let note_path = root.join("nested/note.md");
        fs::OpenOptions::new()
            .write(true)
            .open(&note_path)
            .unwrap()
            .set_modified(UNIX_EPOCH + std::time::Duration::from_secs(1_600_000_000))
            .unwrap();
        let read = read_text_file(root, "nested/note.md").unwrap();
        assert_eq!(read.content, "# Heading\nbody\n");
        let updated = update_text_file(
            root,
            "nested/note.md",
            "changed",
            Some(read.last_modified_at),
        )
        .unwrap();
        assert_eq!(updated.content, "changed");
        assert!(updated.last_modified_at > read.last_modified_at);
        assert!(
            update_text_file(root, "nested/note.md", "stale", Some(read.last_modified_at)).is_err()
        );

        // Use a fresh file path to avoid depending on timestamps in fixtures.
        let outline = outline_file(root, "src/main.rs").unwrap();
        assert_eq!(outline[0].kind, "function");
        assert_eq!(outline[0].label, "main");
        assert_eq!(outline[1].kind, "struct");
        assert_eq!(outline[1].label, "App");
        let files = search_file_names(root, "main", false, None, None, &[]).unwrap();
        assert_eq!(files.hits.len(), 1);
        assert_eq!(files.hits[0].path, "src/main.rs");
        let excluded =
            search_file_names(root, "note", false, None, None, &["nested".into()]).unwrap();
        assert!(excluded.hits.is_empty());
        let content = search_in_files(
            root,
            &WorkspaceFileSearchRequest {
                query: "changed".into(),
                ..WorkspaceFileSearchRequest::default()
            },
        )
        .unwrap();
        assert_eq!(content.hits.len(), 1);
        assert_eq!(content.hits[0].path, "nested/note.md");
        let renamed = rename_entry(root, "nested/note.md", "renamed.md").unwrap();
        assert_eq!(renamed, "nested/renamed.md");
        assert!(duplicate_entry(root, "nested/renamed.md", "nested/copy.md").is_ok());
        assert!(move_entry(root, "nested/copy.md", "moved.md").is_ok());
        assert!(delete_entry(root, "src").unwrap());
        assert!(delete_entry(root, "").is_err());
    }
}
