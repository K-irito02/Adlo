# Workspace And Retrieval

## Current Scope

Workspace state now includes:

- detected root path
- detected workspace type
- lightweight Git snapshot
- latest session summary
- controlled file read / search / outline access for the active workspace
- checkpoint-safe path resolution for workspace-relative file operations
- disposable repo-map and extension summaries persisted as retrieval snapshots

Retrieval remains worker-owned and continues to store only externally visible status and repo-map metadata.

## Branch Operations

- Workspace Git branch actions are owned by the workspace domain and exposed through typed Tauri Commands; the WebView never shells out to Git directly.
- The status bar can list local branches, switch branches, and create a new branch from either the current branch or a selected base branch.
- Branch switching is disabled when no active workspace is bound.
- If a switch or cross-base branch creation would discard local changes, the UI requires explicit confirmation and the backend auto-stashes local changes before continuing.
- After a branch change, the shell refreshes workspace tree, Git snapshot, retrieval snapshot, and open file content to keep preview and desktop behavior aligned.

## Bulk Git Actions

- The changes navigator's workspace menu exposes stage-all / unstage-all / discard-all / commit / push / pull over `/workspace/git/*`.
- Bulk and remote endpoints require an explicit `workspacePath` (missing → `INVALID_INPUT`); they never fall back to the active workspace, because discard-all is destructive in a multi-workspace setup.
- Commit requires a non-empty message. Push uses the configured upstream; without one it prefers `origin`, then a single remote, and forces `-u` tracking. Pull is `--ff-only` and surfaces Git's stderr verbatim.
- Local Git operations run without a timeout (hooks may be slow); only push/pull run under the network timeout and kill the process tree on expiry.
- Unborn repositories (`git init` without commits) have their index cleared before `clean -fd`, so discard-all also discards staged entries. A corrupt/unresolvable HEAD is reported instead of being treated as unborn.

## Change Preview Content Types

- Text changes stream through `read_change_preview`; media/office changes read bytes through `read_media_file` and reuse the file-panel renderers (native video/audio/image, docx/pdf/xlsx/pptx).
- Both chains share the `preview:` request generation, so a cancelled preview cannot be resurrected by a late disk read.
- Unsupported renderers offer "open in center browser tab / right browser panel" only for WebView2-native extensions and only in the desktop shell (browser-mode iframes block `file://`).

## Runtime Rules

- Workspace identity, session summary, and retrieval snapshot stay separate in storage.
- Git snapshot collection is best-effort and must not block opening a workspace if Git is unavailable.
- Retrieval status is converted into a persisted task summary for the governance shell.
- The WebView never receives arbitrary filesystem access; it can only call structured `read_file`, `search`, and `outline` Tauri Commands against the active workspace.
- In pure browser preview, the renderer still does not read the filesystem directly. It calls the preview backend (adl-server via `preview-bridge/`, http-first with fallback) exposing the same workspace tree / file read / search / outline surfaces; behavior stays consistent across both shells.
- Retrieval/indexing status remains available in the shell, but the inline composer status bar no longer renders the `indexed` token; retrieval visibility moves to better-scoped retrieval/workspace surfaces.

## Workspace Tree And Search Ignore

- The file panel's primary tree path loads one directory at a time: `list_tree_children` (and the preview `listTreeChildren` mirror) returns every direct entry of the workspace root or a requested relative directory with no global node budget; entries mirror Windows Explorer (including `.git`, `node_modules`, `out`, build outputs), symlink/junction directories resolve to target type and expand under an ancestor cycle guard, and symlink directories inside `node_modules` stay listed without eagerly expanding their target to avoid pnpm symlink-farm multiplication. Refresh, watcher invalidation, ignore-tree loading, path reveal and "expand all" share this path; "expand all" only opens the first level.
- The compatibility full-tree interface still returns the complete tree without node-count truncation; the 64MB cache row limit only decides whether a snapshot is persisted and never truncates a response.
- Search filtering is layered per workspace: built-in protection (`.git`, Adl log/cache dirs, `debug-logs*.txt`) → manual excluded paths → `.gitignore` switch/chain. Rejected directories are pruned during traversal; content search and backend file-name search scopes use the same semantics, and the preview service mirrors the Rust backend.
- Content search runs as a single-pass DFS (`crates/workspace/src/search.rs`): each directory's `.gitignore` is loaded on entry and maintained in an active rule stack (root→deeper, 64-file active-chain cap, each file read bounded to 64 KB without a stat call); a directory rejected by built-in/manual/`.gitignore` rules is pruned before descending and its `.gitignore` is never read. Filter order stays built-in → manual → `.gitignore` → text extension; candidate files stream-scan in order and stop at `limit + 1` matches (exact `hasMore`) or cancellation, while keeping the 50,000-candidate cap. `search_in_files` loads `.gitignore` only for the explicit paths' ancestor directories (memoized per call) and keeps path normalization / symlink-escape checks; both paths share the streaming line/window accumulator without per-file metadata. See the progress file for the synthetic 2k-directory measurement (read_dir 4004→2001 miss / 4004→2 early, `.gitignore` reads 3→1, metadata 20004→0).
- The workspace tree cache accepts rows up to 64MB so a complete large tree can be cached; oversized rows skip disk caching without truncating the returned tree, and there is no global node-count budget. Root watchers ignore only built-in protection plus temp suffixes and report ordinary project-directory changes. See [ADR-0056](../../adr/0056-full-file-tree-and-layered-search-ignore.md).

## Git Visualization Commit Year

- `first_commit_year` (drives `useYearBounds` and the Git visualization time-range floor) queries the earliest root commit reachable from HEAD (`git log --max-parents=0 --format=%aI HEAD`) instead of the latest commit (`--reverse --max-count=1` selects the newest commit before reversing). Multiple roots take the earliest year; empty repository / non-repository / timeout / unparseable output return `null`. The git call reuses the workspace git helper (strips inherited `GIT_*` repo-locator env vars, 30 s timeout).
- Desktop `POST /workspace/git-vis/first-commit-year` and browser preview `GET /workspace/git-vis-first-commit-year` (served by `frontend/dev/previewWorkspaceService`) return the same `number | null`; preview git subprocesses that read the repository go through `gitSpawnOptions`, stripping inherited `GIT_*` repo-locator env vars (the `git --version` binary probe does not touch a repository).
- 墙钟实测（2026-12-27，slot-2 工作树，4440 提交，Windows，5 次）：旧命令 `git log --reverse --format=%aI --max-count=1` 中位 252.0 ms（289.8/223.6/406.4/252.0/242.4），新命令 `git log --max-parents=0 --format=%aI HEAD` 中位 257.6 ms（257.6/337.2/279.7/252.6/248.3）；收益是正确性，不宣称性能提升。

## Present Limits

- File watching is `notify`-driven (`crates/workspace/src/watch.rs`) with click-to-revalidate and stale-row marking; deep incremental reconciliation is best-effort.
- Checkpoint storage records restorable payload bundles plus metadata (see Task Governance).
- Git snapshot currently focuses on branch and dirty-state summary, not full history context.
- Search is currently text matching with a paged window (`SearchWindow` offset/limit + exact `hasMore`), not backed by vector retrieval or AST indexing.
