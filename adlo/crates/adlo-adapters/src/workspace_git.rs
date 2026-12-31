//! Read/write Git adapter backed by the system `git` executable.
//!
//! Every invocation uses fixed argv (no shell) and a canonical workspace root.
//! Status parsing uses porcelain v1 with NUL separators so spaces and non-ASCII
//! paths stay intact. A missing repository is a valid `is_repo = false`
//! snapshot; missing Git or a failing command is an explicit error.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::{SystemTime, UNIX_EPOCH};

use adlo_domain::workspace::validate_relative_path;
use adlo_protocol::{
    GitSnapshot, WorkspaceChangeKind, WorkspaceChangePreview, WorkspaceChangeStatus,
};

use crate::workspace_files::read_text_file;

const UNMERGED: [(u8, u8); 7] = [
    (b'D', b'D'),
    (b'A', b'U'),
    (b'U', b'D'),
    (b'U', b'A'),
    (b'D', b'U'),
    (b'A', b'A'),
    (b'U', b'U'),
];

const MAX_PREVIEW_TEXT_BYTES: usize = 4 * 1024 * 1024;

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis() as i64)
        .unwrap_or(0)
}

fn canonical_dir(root: &Path) -> Result<PathBuf, String> {
    let canonical = fs::canonicalize(root).map_err(|error| {
        format!(
            "workspace path is unavailable: {} ({error})",
            root.display()
        )
    })?;
    if !canonical.is_dir() {
        return Err(format!(
            "workspace path is not a directory: {}",
            root.display()
        ));
    }
    Ok(canonical)
}

fn run_git(root: &Path, args: &[&str]) -> Result<Output, String> {
    Command::new("git")
        .arg("-C")
        .arg(root)
        .args(args)
        .env("GIT_OPTIONAL_LOCKS", "0")
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("LC_ALL", "C")
        .output()
        .map_err(|error| format!("git unavailable: {error}"))
}

fn stderr_text(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).trim().to_string()
}

fn command_error(context: &str, output: &Output) -> String {
    let detail = stderr_text(output);
    if detail.is_empty() {
        format!("{context}: git exited with {}", output.status)
    } else {
        format!("{context}: {detail}")
    }
}

fn require_git_success(root: &Path, args: &[&str], context: &str) -> Result<(), String> {
    let output = run_git(root, args)?;
    if output.status.success() {
        Ok(())
    } else {
        Err(command_error(context, &output))
    }
}

fn stdout_line(output: &Output) -> Option<String> {
    let text = String::from_utf8_lossy(&output.stdout);
    text.lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .map(str::to_string)
}

fn normalize_relative_path(relative_path: &str) -> Result<String, String> {
    let normalized = relative_path.replace('\\', "/");
    validate_relative_path(&normalized).map_err(|error| format!("invalid: {error}"))?;
    if normalized.trim().is_empty() {
        return Err("invalid: a workspace-relative file path is required".into());
    }
    Ok(normalized)
}

fn git_head_present(root: &Path) -> Result<bool, String> {
    let output = run_git(root, &["rev-parse", "--verify", "--quiet", "HEAD"])?;
    Ok(output.status.success())
}

fn workspace_prefix(root: &Path) -> Result<String, String> {
    let output = run_git(root, &["rev-parse", "--show-prefix"])?;
    if !output.status.success() {
        return Err(command_error("inspect git workspace prefix", &output));
    }
    Ok(stdout_line(&output).unwrap_or_default())
}

fn strip_workspace_prefix(snapshot: &mut GitSnapshot, prefix: &str) {
    if prefix.is_empty() {
        return;
    }
    for list in [
        &mut snapshot.staged,
        &mut snapshot.unstaged,
        &mut snapshot.untracked,
        &mut snapshot.conflicts,
    ] {
        for path in list.iter_mut() {
            if let Some(stripped) = path.strip_prefix(prefix) {
                *path = stripped.to_string();
            }
        }
    }
}

fn is_inside_repo(root: &Path) -> Result<bool, String> {
    if root.join(".git").exists() {
        return Ok(true);
    }
    let output = run_git(
        root,
        &["rev-parse", "--is-inside-work-tree", "--is-bare-repository"],
    )?;
    if !output.status.success() {
        let detail = stderr_text(&output).to_ascii_lowercase();
        if detail.contains("not a git repository") || detail.contains("not a git dir") {
            return Ok(false);
        }
        return Err(command_error("inspect git repository", &output));
    }
    let stdout = String::from_utf8_lossy(&output.stdout);
    Ok(stdout.lines().any(|line| line.trim() == "true"))
}

fn empty_snapshot() -> GitSnapshot {
    GitSnapshot {
        is_repo: false,
        branch: None,
        head: None,
        ahead: None,
        behind: None,
        staged: Vec::new(),
        unstaged: Vec::new(),
        untracked: Vec::new(),
        conflicts: Vec::new(),
        captured_at: now_ms(),
    }
}

fn is_unmerged(x: u8, y: u8) -> bool {
    UNMERGED.contains(&(x, y))
}

fn parse_tracking_header(header: &str) -> (Option<String>, Option<i32>, Option<i32>) {
    let header = header.strip_prefix("## ").unwrap_or(header).trim();
    if header == "HEAD (no branch)" || header.is_empty() {
        return (None, None, None);
    }
    if let Some(branch) = header
        .strip_prefix("No commits yet on ")
        .or_else(|| header.strip_prefix("Initial commit on "))
    {
        return (
            Some(branch.trim().to_string()).filter(|name| !name.is_empty()),
            None,
            None,
        );
    }
    let (branch_part, tracking_part) = match header.split_once(" [") {
        Some((branch, rest)) => (branch, Some(rest)),
        None => (header, None),
    };
    let branch = branch_part
        .split("...")
        .next()
        .unwrap_or(branch_part)
        .trim();
    let mut ahead = None;
    let mut behind = None;
    if let Some(rest) = tracking_part {
        let text = rest.trim_end_matches(']');
        for part in text.split(',') {
            let part = part.trim();
            if let Some(value) = part.strip_prefix("ahead ") {
                ahead = value.trim().parse::<i32>().ok();
            } else if let Some(value) = part.strip_prefix("behind ") {
                behind = value.trim().parse::<i32>().ok();
            }
        }
    }
    (
        Some(branch.to_string()).filter(|name| !name.is_empty()),
        ahead,
        behind,
    )
}

/// Parse `git status --porcelain=v1 -z --branch --untracked-files=all`.
/// Kept separate from process spawning so the XY matrix and rename continuation
/// records are covered by fast unit tests.
pub fn parse_porcelain(stdout: &[u8]) -> Result<GitSnapshot, String> {
    let mut snapshot = GitSnapshot {
        is_repo: true,
        branch: None,
        head: None,
        ahead: None,
        behind: None,
        staged: Vec::new(),
        unstaged: Vec::new(),
        untracked: Vec::new(),
        conflicts: Vec::new(),
        captured_at: 0,
    };
    let records = stdout
        .split(|byte| *byte == 0)
        .filter(|record| !record.is_empty());
    let mut skip_continuation = false;
    for record in records {
        if skip_continuation {
            skip_continuation = false;
            continue;
        }
        if record.starts_with(b"## ") {
            let header = String::from_utf8_lossy(record);
            let (branch, ahead, behind) = parse_tracking_header(&header);
            snapshot.branch = branch;
            snapshot.ahead = ahead;
            snapshot.behind = behind;
            continue;
        }
        if record.len() < 4 || record[2] != b' ' {
            return Err(format!(
                "unexpected git status record: {}",
                String::from_utf8_lossy(record)
            ));
        }
        let x = record[0];
        let y = record[1];
        if !matches!(
            x,
            b' ' | b'M' | b'A' | b'D' | b'R' | b'C' | b'T' | b'U' | b'?' | b'!'
        ) || !matches!(
            y,
            b' ' | b'M' | b'A' | b'D' | b'R' | b'C' | b'T' | b'U' | b'?' | b'!'
        ) {
            return Err(format!(
                "unexpected git status code in record: {}",
                String::from_utf8_lossy(record)
            ));
        }
        let path = String::from_utf8_lossy(&record[3..]).replace('\\', "/");
        if matches!((x, y), (b'?', b'?') | (b'!', b'!')) {
            if (x, y) == (b'?', b'?') {
                snapshot.untracked.push(path);
            }
            continue;
        }
        let conflicted = is_unmerged(x, y);
        if conflicted {
            snapshot.conflicts.push(path.clone());
        }
        if x != b' ' && x != b'?' && x != b'!' {
            snapshot.staged.push(path.clone());
        }
        if y != b' ' && y != b'?' && y != b'!' {
            snapshot.unstaged.push(path);
        }
        if matches!(x, b'R' | b'C') || matches!(y, b'R' | b'C') {
            skip_continuation = true;
        }
    }
    Ok(snapshot)
}

/// Capture a status snapshot for a workspace. Explicit command failures are
/// errors; only a non-repository path short-circuits to an empty snapshot.
pub fn capture_git_status(root: &Path) -> Result<GitSnapshot, String> {
    let root = canonical_dir(root)?;
    if !is_inside_repo(&root)? {
        return Ok(empty_snapshot());
    }
    let output = run_git(
        &root,
        &[
            "status",
            "--porcelain=v1",
            "-z",
            "--branch",
            "--untracked-files=all",
        ],
    )?;
    if !output.status.success() {
        return Err(command_error("read git status", &output));
    }
    let mut snapshot = parse_porcelain(&output.stdout)?;
    snapshot.is_repo = true;
    snapshot.captured_at = now_ms();
    let prefix = workspace_prefix(&root)?;
    strip_workspace_prefix(&mut snapshot, &prefix);

    let head = run_git(&root, &["rev-parse", "--short", "HEAD"])?;
    if head.status.success() {
        snapshot.head = stdout_line(&head);
    }
    if snapshot.branch.is_none() {
        let branch = run_git(&root, &["branch", "--show-current"])?;
        if branch.status.success() {
            snapshot.branch = stdout_line(&branch);
        }
    }
    Ok(snapshot)
}

fn git_head_file_exists(root: &Path, repo_path: &str) -> Result<bool, String> {
    let spec = format!("HEAD:{repo_path}");
    let output = run_git(root, &["cat-file", "-e", &spec])?;
    if output.status.success() {
        return Ok(true);
    }
    let head = run_git(root, &["rev-parse", "--verify", "--quiet", "HEAD"])?;
    if !head.status.success() {
        return Ok(false);
    }
    let detail = stderr_text(&output).to_ascii_lowercase();
    if detail.contains("does not exist")
        || detail.contains("not a valid object name")
        || (detail.contains("path") && detail.contains("not"))
    {
        return Ok(false);
    }
    Err(command_error("inspect HEAD file", &output))
}

fn git_show_text_file(root: &Path, repo_path: &str) -> Result<String, String> {
    let spec = format!("HEAD:{repo_path}");
    let output = run_git(root, &["show", &spec])?;
    if !output.status.success() {
        return Err(command_error("read HEAD file", &output));
    }
    if output.stdout.len() > MAX_PREVIEW_TEXT_BYTES {
        return Err("invalid: file is too large for text reading".into());
    }
    if output.stdout.contains(&0) {
        return Err("invalid: binary file is not text".into());
    }
    String::from_utf8(output.stdout).map_err(|_| "invalid: file is not UTF-8".to_string())
}

/// Read the HEAD base and workspace-current text for one changed file.
/// The path must be a changed file in the real snapshot; deleted files keep
/// `currentExists = false` and still return their HEAD content.
pub fn read_change_preview(
    root: &Path,
    relative_path: &str,
) -> Result<WorkspaceChangePreview, String> {
    let root = canonical_dir(root)?;
    let normalized = relative_path.replace('\\', "/");
    validate_relative_path(&normalized).map_err(|error| format!("invalid: {error}"))?;
    if normalized.trim().is_empty() {
        return Err("invalid: change preview requires a file path".into());
    }
    let snapshot = capture_git_status(&root)?;
    if !snapshot.is_repo {
        return Err("invalid: active workspace is not a Git repository".into());
    }
    let status = if snapshot.conflicts.iter().any(|path| path == &normalized) {
        WorkspaceChangeStatus::Conflicted
    } else if snapshot.untracked.iter().any(|path| path == &normalized) {
        WorkspaceChangeStatus::Untracked
    } else if snapshot.unstaged.iter().any(|path| path == &normalized) {
        WorkspaceChangeStatus::Modified
    } else if snapshot.staged.iter().any(|path| path == &normalized) {
        WorkspaceChangeStatus::Staged
    } else {
        return Err(format!("not found: change preview for {normalized}"));
    };

    let target = root.join(&normalized);
    let current_exists = match fs::symlink_metadata(&target) {
        Ok(_) => {
            let canonical = fs::canonicalize(&target)
                .map_err(|error| format!("not found: {normalized} ({error})"))?;
            if !canonical.starts_with(&root) {
                return Err("invalid: path escapes workspace".into());
            }
            if !canonical.is_file() {
                return Err(format!(
                    "invalid: change preview requires a file path: {normalized}"
                ));
            }
            true
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => false,
        Err(error) => return Err(format!("not found: {normalized} ({error})")),
    };
    let current_content = if current_exists {
        read_text_file(&root, &normalized)?.content
    } else {
        String::new()
    };

    let prefix = workspace_prefix(&root)?;
    let repo_path = format!("{prefix}{normalized}");
    let base_exists = git_head_file_exists(&root, &repo_path)?;
    let base_content = if base_exists {
        git_show_text_file(&root, &repo_path)?
    } else {
        String::new()
    };
    if !base_exists && !current_exists {
        return Err(format!(
            "not found: change preview source is unavailable: {normalized}"
        ));
    }
    let change_kind = match (base_exists, current_exists) {
        (false, true) => WorkspaceChangeKind::Added,
        (true, false) => WorkspaceChangeKind::Deleted,
        _ => WorkspaceChangeKind::Modified,
    };
    Ok(WorkspaceChangePreview {
        path: normalized,
        change_kind,
        status,
        base_exists,
        current_exists,
        base_content,
        current_content,
    })
}

/// Initialize only `root/.git` (idempotent, no network, no file changes).
/// Returns the authoritative snapshot after initialization.
pub fn init_git_repository(root: &Path) -> Result<GitSnapshot, String> {
    let root = canonical_dir(root)?;
    if !root.join(".git").exists() {
        let output = run_git(&root, &["init", "--quiet"])?;
        if !output.status.success() {
            return Err(command_error("initialize git repository", &output));
        }
    }
    capture_git_status(&root)
}

/// Stage one changed file (including deletions and untracked files).
pub fn stage_git_file(root: &Path, relative_path: &str) -> Result<GitSnapshot, String> {
    let root = canonical_dir(root)?;
    let path = normalize_relative_path(relative_path)?;
    require_git_success(&root, &["add", "-A", "--", &path], "stage git file")?;
    capture_git_status(&root)
}

/// Unstage one file without touching the working tree. Unborn repositories
/// have no HEAD for `restore --staged`, so remove only the index entry.
pub fn unstage_git_file(root: &Path, relative_path: &str) -> Result<GitSnapshot, String> {
    let root = canonical_dir(root)?;
    let path = normalize_relative_path(relative_path)?;
    if git_head_present(&root)? {
        require_git_success(
            &root,
            &["restore", "--staged", "--", &path],
            "unstage git file",
        )?;
    } else {
        require_git_success(
            &root,
            &[
                "rm",
                "-r",
                "-f",
                "--cached",
                "--ignore-unmatch",
                "--",
                &path,
            ],
            "unstage git file without HEAD",
        )?;
    }
    capture_git_status(&root)
}

/// Stage every non-ignored change, including untracked files and deletions.
pub fn stage_git_all(root: &Path) -> Result<GitSnapshot, String> {
    let root = canonical_dir(root)?;
    require_git_success(&root, &["add", "-A"], "stage all git changes")?;
    capture_git_status(&root)
}

/// Unstage everything while keeping working-tree content intact.
pub fn unstage_git_all(root: &Path) -> Result<GitSnapshot, String> {
    let root = canonical_dir(root)?;
    if git_head_present(&root)? {
        require_git_success(
            &root,
            &["restore", "--staged", "--", "."],
            "unstage all git changes",
        )?;
    } else {
        require_git_success(&root, &["reset"], "unstage all git changes without HEAD")?;
    }
    capture_git_status(&root)
}

/// Discard one changed file. Tracked files are restored from HEAD; new staged
/// or untracked files are removed from the index and worktree. The caller must
/// obtain explicit user confirmation before invoking this destructive action.
pub fn discard_git_file(root: &Path, relative_path: &str) -> Result<GitSnapshot, String> {
    let root = canonical_dir(root)?;
    let path = normalize_relative_path(relative_path)?;
    let snapshot = capture_git_status(&root)?;
    if !snapshot.is_repo {
        return Err("invalid: active workspace is not a Git repository".into());
    }
    let changed = snapshot
        .staged
        .iter()
        .chain(snapshot.unstaged.iter())
        .chain(snapshot.untracked.iter())
        .chain(snapshot.conflicts.iter())
        .any(|item| item == &path);
    if !changed {
        return Err(format!("not found: no changes for {path}"));
    }
    let prefix = workspace_prefix(&root)?;
    let repo_path = format!("{prefix}{path}");
    let in_head = git_head_present(&root)? && git_head_file_exists(&root, &repo_path)?;
    if in_head {
        require_git_success(
            &root,
            &[
                "restore",
                "--source=HEAD",
                "--staged",
                "--worktree",
                "--",
                &path,
            ],
            "discard tracked file changes",
        )?;
    } else {
        if snapshot.staged.iter().any(|item| item == &path) {
            require_git_success(
                &root,
                &[
                    "rm",
                    "-r",
                    "-f",
                    "--cached",
                    "--ignore-unmatch",
                    "--",
                    &path,
                ],
                "discard new staged file index entry",
            )?;
        }
        require_git_success(
            &root,
            &["clean", "-f", "--", &path],
            "remove untracked file during discard",
        )?;
    }
    capture_git_status(&root)
}

/// Discard every non-ignored local change. With HEAD, tracked files restore
/// first and only then are untracked files cleaned; without HEAD the index is
/// cleared before cleaning. The caller must confirm this destructive action.
pub fn discard_git_all(root: &Path) -> Result<GitSnapshot, String> {
    let root = canonical_dir(root)?;
    if git_head_present(&root)? {
        require_git_success(
            &root,
            &[
                "restore",
                "--source=HEAD",
                "--staged",
                "--worktree",
                "--",
                ".",
            ],
            "discard all tracked changes",
        )?;
    } else {
        require_git_success(
            &root,
            &["rm", "-r", "-f", "--cached", "--ignore-unmatch", "--", "."],
            "clear index during discard-all without HEAD",
        )?;
    }
    require_git_success(
        &root,
        &["clean", "-fd"],
        "remove untracked files during discard-all",
    )?;
    capture_git_status(&root)
}

/// Create a local commit from staged content. `stage_all` mirrors the legacy
/// dialog option and stages every change before committing. Never pushes.
pub fn commit_git_changes(
    root: &Path,
    message: &str,
    stage_all: bool,
) -> Result<GitSnapshot, String> {
    let root = canonical_dir(root)?;
    let message = message.trim();
    if message.is_empty() {
        return Err("invalid: commit message is empty".into());
    }
    if stage_all {
        require_git_success(&root, &["add", "-A"], "stage all before commit")?;
    }
    require_git_success(&root, &["commit", "-m", message], "commit git changes")?;
    capture_git_status(&root)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn git(root: &Path, args: &[&str]) {
        let status = Command::new("git")
            .arg("-C")
            .arg(root)
            .args(args)
            .status()
            .expect("spawn git");
        assert!(status.success(), "git {args:?} failed");
    }

    fn repo() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        git(dir.path(), &["init", "--quiet"]);
        git(
            dir.path(),
            &["config", "user.email", "adlo@example.invalid"],
        );
        git(dir.path(), &["config", "user.name", "Adlo Test"]);
        dir
    }

    #[test]
    fn porcelain_matrix_handles_conflicts_untracked_and_renames() {
        let raw = b"## main...origin/main [ahead 2, behind 1]\0M  staged.txt\0\x20M changed.txt\0?? new.txt\0UU conflict.txt\0R  renamed.txt\0old.txt\0";
        let snapshot = parse_porcelain(raw).unwrap();
        assert_eq!(snapshot.branch.as_deref(), Some("main"));
        assert_eq!(snapshot.ahead, Some(2));
        assert_eq!(snapshot.behind, Some(1));
        assert_eq!(
            snapshot.staged,
            ["staged.txt", "conflict.txt", "renamed.txt"]
        );
        assert_eq!(snapshot.unstaged, ["changed.txt", "conflict.txt"]);
        assert_eq!(snapshot.untracked, ["new.txt"]);
        assert_eq!(snapshot.conflicts, ["conflict.txt"]);
    }

    #[test]
    fn detached_and_unborn_headers_are_explicit() {
        let detached = parse_porcelain(b"## HEAD (no branch)\0 M a.txt\0").unwrap();
        assert!(detached.branch.is_none());
        let unborn = parse_porcelain(b"## No commits yet on main\0?? a.txt\0").unwrap();
        assert_eq!(unborn.branch.as_deref(), Some("main"));
        assert!(unborn.head.is_none());
    }

    #[test]
    fn non_repo_is_an_empty_snapshot_and_init_is_idempotent() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("readme.txt"), "hello").unwrap();
        let before = capture_git_status(dir.path()).unwrap();
        assert!(!before.is_repo);
        assert!(before.staged.is_empty() && before.untracked.is_empty());
        assert!(before.captured_at > 0);

        let after = init_git_repository(dir.path()).unwrap();
        assert!(after.is_repo);
        assert_eq!(after.untracked, ["readme.txt"]);
        assert!(dir.path().join(".git").is_dir());
        let again = init_git_repository(dir.path()).unwrap();
        assert!(again.is_repo);
        assert_eq!(again.untracked, ["readme.txt"]);
        assert!(capture_git_status(&dir.path().join("missing")).is_err());
    }

    #[test]
    fn status_reports_staged_unstaged_untracked_and_branch() {
        let dir = repo();
        fs::write(dir.path().join("a.txt"), "one").unwrap();
        fs::write(dir.path().join("b.txt"), "two").unwrap();
        git(dir.path(), &["add", "a.txt", "b.txt"]);
        git(dir.path(), &["commit", "-q", "-m", "initial"]);
        fs::write(dir.path().join("a.txt"), "changed").unwrap();
        fs::write(dir.path().join("c.txt"), "staged").unwrap();
        git(dir.path(), &["add", "c.txt"]);
        fs::write(dir.path().join("d.txt"), "untracked").unwrap();
        fs::remove_file(dir.path().join("b.txt")).unwrap();
        let snapshot = capture_git_status(dir.path()).unwrap();
        assert!(snapshot.is_repo);
        assert!(snapshot.branch.is_some());
        assert!(snapshot.head.is_some());
        assert_eq!(snapshot.staged, ["c.txt"]);
        assert_eq!(snapshot.unstaged, ["a.txt", "b.txt"]);
        assert_eq!(snapshot.untracked, ["d.txt"]);
        assert!(snapshot.conflicts.is_empty());
    }

    #[test]
    fn nested_workspace_paths_are_relative_to_the_workspace_root() {
        let dir = repo();
        let nested = dir.path().join("packages").join("demo");
        fs::create_dir_all(&nested).unwrap();
        fs::write(nested.join("a.txt"), "one\n").unwrap();
        git(dir.path(), &["add", "."]);
        git(dir.path(), &["commit", "-q", "-m", "nested"]);
        fs::write(nested.join("a.txt"), "two\n").unwrap();
        let snapshot = capture_git_status(&nested).unwrap();
        assert_eq!(snapshot.unstaged, ["a.txt"]);
        let preview = read_change_preview(&nested, "a.txt").unwrap();
        assert_eq!(preview.path, "a.txt");
        assert_eq!(preview.base_content, "one\n");
        assert_eq!(preview.current_content, "two\n");
    }

    #[test]
    fn change_preview_covers_added_modified_deleted_and_invalid_paths() {
        let dir = repo();
        fs::write(dir.path().join("modified.txt"), "before\n").unwrap();
        fs::write(dir.path().join("deleted.txt"), "remove me\n").unwrap();
        fs::write(dir.path().join("clean.txt"), "clean\n").unwrap();
        git(dir.path(), &["add", "."]);
        git(dir.path(), &["commit", "-q", "-m", "initial"]);

        assert!(read_change_preview(dir.path(), "clean.txt").is_err());
        fs::write(dir.path().join("modified.txt"), "after\n").unwrap();
        fs::write(dir.path().join("untracked.txt"), "new file\n").unwrap();
        fs::write(dir.path().join("staged.txt"), "staged\n").unwrap();
        git(dir.path(), &["add", "staged.txt"]);
        fs::remove_file(dir.path().join("deleted.txt")).unwrap();

        let modified = read_change_preview(dir.path(), "modified.txt").unwrap();
        assert_eq!(modified.change_kind, WorkspaceChangeKind::Modified);
        assert_eq!(modified.status, WorkspaceChangeStatus::Modified);
        assert!(modified.base_exists && modified.current_exists);
        assert_eq!(modified.base_content, "before\n");
        assert_eq!(modified.current_content, "after\n");

        let added = read_change_preview(dir.path(), "untracked.txt").unwrap();
        assert_eq!(added.change_kind, WorkspaceChangeKind::Added);
        assert_eq!(added.status, WorkspaceChangeStatus::Untracked);
        assert!(!added.base_exists && added.current_exists);
        assert_eq!(added.base_content, "");
        assert_eq!(added.current_content, "new file\n");

        let staged = read_change_preview(dir.path(), "staged.txt").unwrap();
        assert_eq!(staged.change_kind, WorkspaceChangeKind::Added);
        assert_eq!(staged.status, WorkspaceChangeStatus::Staged);

        let deleted = read_change_preview(dir.path(), "deleted.txt").unwrap();
        assert_eq!(deleted.change_kind, WorkspaceChangeKind::Deleted);
        assert_eq!(deleted.status, WorkspaceChangeStatus::Modified);
        assert!(deleted.base_exists && !deleted.current_exists);
        assert_eq!(deleted.base_content, "remove me\n");
        assert_eq!(deleted.current_content, "");

        assert!(read_change_preview(dir.path(), "../escape.txt").is_err());
        assert!(read_change_preview(dir.path(), "").is_err());
        fs::write(dir.path().join("binary.txt"), [0u8, 1, 2]).unwrap();
        assert!(read_change_preview(dir.path(), "binary.txt").is_err());
        assert!(read_change_preview(dir.path(), "missing.txt").is_err());
    }

    #[test]
    fn preview_rejects_non_repositories() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("a.txt"), "hello").unwrap();
        let error = read_change_preview(dir.path(), "a.txt").unwrap_err();
        assert!(error.contains("not a Git repository"), "{error}");
    }

    #[test]
    fn stage_unstage_discard_and_commit_round_trip() {
        let dir = repo();
        fs::write(dir.path().join("tracked.txt"), "base\n").unwrap();
        git(dir.path(), &["add", "tracked.txt"]);
        git(dir.path(), &["commit", "-q", "-m", "initial"]);
        fs::write(dir.path().join("tracked.txt"), "changed\n").unwrap();
        fs::write(dir.path().join("new.txt"), "new\n").unwrap();

        let staged = stage_git_file(dir.path(), "tracked.txt").unwrap();
        assert_eq!(staged.staged, ["tracked.txt"]);
        assert!(staged.unstaged.is_empty());
        let unstaged = unstage_git_file(dir.path(), "tracked.txt").unwrap();
        assert!(unstaged.staged.is_empty());
        assert_eq!(unstaged.unstaged, ["tracked.txt"]);
        assert_eq!(unstaged.untracked, ["new.txt"]);

        let staged = stage_git_all(dir.path()).unwrap();
        assert_eq!(staged.staged, ["new.txt", "tracked.txt"]);
        assert!(staged.unstaged.is_empty());
        assert!(staged.untracked.is_empty());
        let unstaged = unstage_git_all(dir.path()).unwrap();
        assert!(unstaged.staged.is_empty());
        assert_eq!(unstaged.unstaged, ["tracked.txt"]);
        assert_eq!(unstaged.untracked, ["new.txt"]);
        assert!(dir.path().join("new.txt").exists());

        let _ = stage_git_file(dir.path(), "new.txt").unwrap();
        let discarded_new = discard_git_file(dir.path(), "new.txt").unwrap();
        assert!(!dir.path().join("new.txt").exists());
        assert!(discarded_new.untracked.is_empty());
        assert!(discarded_new.staged.is_empty());
        let discarded_tracked = discard_git_file(dir.path(), "tracked.txt").unwrap();
        assert!(!discarded_tracked.is_repo || discarded_tracked.unstaged.is_empty());
        assert_eq!(
            fs::read_to_string(dir.path().join("tracked.txt"))
                .unwrap()
                .replace("\r\n", "\n"),
            "base\n"
        );

        let before_head = capture_git_status(dir.path()).unwrap().head.unwrap();
        fs::write(dir.path().join("tracked.txt"), "second\n").unwrap();
        fs::write(dir.path().join("added.txt"), "added\n").unwrap();
        let committed = commit_git_changes(dir.path(), "  second commit  ", true).unwrap();
        assert_ne!(committed.head.as_deref(), Some(before_head.as_str()));
        assert!(committed.staged.is_empty());
        assert!(committed.unstaged.is_empty());
        assert!(committed.untracked.is_empty());
        assert!(commit_git_changes(dir.path(), "   ", false).is_err());
        assert!(commit_git_changes(dir.path(), "nothing staged", false).is_err());
        assert!(stage_git_file(dir.path(), "../escape").is_err());
    }

    #[test]
    fn unborn_repo_file_and_all_git_actions_are_safe() {
        let dir = tempfile::tempdir().unwrap();
        git(dir.path(), &["init", "--quiet"]);
        fs::write(dir.path().join("one.txt"), "1\n").unwrap();
        fs::write(dir.path().join("two.txt"), "2\n").unwrap();

        let staged = stage_git_file(dir.path(), "one.txt").unwrap();
        assert_eq!(staged.staged, ["one.txt"]);
        let unstaged = unstage_git_file(dir.path(), "one.txt").unwrap();
        assert!(unstaged.staged.is_empty());
        assert_eq!(unstaged.untracked, ["one.txt", "two.txt"]);
        assert!(dir.path().join("one.txt").exists());
        let _ = stage_git_all(dir.path()).unwrap();
        let unstaged = unstage_git_all(dir.path()).unwrap();
        assert!(unstaged.staged.is_empty());
        assert_eq!(unstaged.untracked, ["one.txt", "two.txt"]);

        let _ = stage_git_all(dir.path()).unwrap();
        let discarded = discard_git_file(dir.path(), "one.txt").unwrap();
        assert!(!dir.path().join("one.txt").exists());
        assert_eq!(discarded.staged, ["two.txt"]);
        let discarded = discard_git_all(dir.path()).unwrap();
        assert!(!dir.path().join("one.txt").exists());
        assert!(!dir.path().join("two.txt").exists());
        assert!(discarded.staged.is_empty());
        assert!(discarded.untracked.is_empty());

        let non_repo = tempfile::tempdir().unwrap();
        fs::write(non_repo.path().join("x.txt"), "x").unwrap();
        assert!(stage_git_file(non_repo.path(), "x.txt").is_err());
    }

    #[test]
    fn discard_all_restores_tracked_and_removes_untracked_directories() {
        let dir = repo();
        fs::write(dir.path().join("tracked.txt"), "base\n").unwrap();
        git(dir.path(), &["add", "tracked.txt"]);
        git(dir.path(), &["commit", "-q", "-m", "initial"]);
        fs::write(dir.path().join("tracked.txt"), "changed\n").unwrap();
        fs::create_dir_all(dir.path().join("nested")).unwrap();
        fs::write(dir.path().join("nested").join("new.txt"), "new\n").unwrap();

        let snapshot = discard_git_all(dir.path()).unwrap();
        assert_eq!(
            fs::read_to_string(dir.path().join("tracked.txt"))
                .unwrap()
                .replace("\r\n", "\n"),
            "base\n"
        );
        assert!(!dir.path().join("nested").exists());
        assert!(snapshot.staged.is_empty());
        assert!(snapshot.unstaged.is_empty());
        assert!(snapshot.untracked.is_empty());
    }

    #[test]
    fn conflicts_are_reported_and_staging_a_resolution_clears_them() {
        let dir = repo();
        fs::write(dir.path().join("conflict.txt"), "base\n").unwrap();
        git(dir.path(), &["add", "conflict.txt"]);
        git(dir.path(), &["commit", "-q", "-m", "initial"]);
        let main_branch = capture_git_status(dir.path())
            .unwrap()
            .branch
            .expect("initial branch");
        git(dir.path(), &["checkout", "-q", "-b", "feature"]);
        fs::write(dir.path().join("conflict.txt"), "feature\n").unwrap();
        git(dir.path(), &["add", "conflict.txt"]);
        git(dir.path(), &["commit", "-q", "-m", "feature"]);
        git(dir.path(), &["checkout", "-q", &main_branch]);
        fs::write(dir.path().join("conflict.txt"), "main\n").unwrap();
        git(dir.path(), &["add", "conflict.txt"]);
        git(dir.path(), &["commit", "-q", "-m", "main"]);
        let merge = Command::new("git")
            .arg("-C")
            .arg(dir.path())
            .args(["merge", "feature"])
            .status()
            .unwrap();
        assert!(!merge.success(), "merge must conflict");
        let snapshot = capture_git_status(dir.path()).unwrap();
        assert_eq!(snapshot.conflicts, ["conflict.txt"]);
        let preview = read_change_preview(dir.path(), "conflict.txt").unwrap();
        assert_eq!(preview.status, WorkspaceChangeStatus::Conflicted);
        fs::write(dir.path().join("conflict.txt"), "resolved\n").unwrap();
        let staged = stage_git_file(dir.path(), "conflict.txt").unwrap();
        assert!(staged.conflicts.is_empty());
        assert!(staged.staged.contains(&"conflict.txt".to_string()));
    }
}
