# Adlo · 阿洛

[中文](./README.md) | English

A desktop app that brings workspaces, editor, terminal, and a built-in browser into a single window.

GitHub: [Releases](https://github.com/K-irito02/Adlo/releases/latest) · [Issues](https://github.com/K-irito02/Adlo/issues)  
Gitee: [Releases](https://gitee.com/K_irito/Adlo/releases) · [Issues](https://gitee.com/K_irito/Adlo/issues)

![Adlo main window](./docs/assets/screenshots/main-en-US.png)

## What it is

Adlo · 阿洛 is a desktop app built with Rust + Rune. After opening a workspace, you can browse the file tree, edit code, run terminal commands, use the built-in browser, and review Git changes in one interface.

## Highlights

### Workspace and editor

- Multiple workspaces, file tree, and outline parsing
- File search with paged results, ignore rules, and workspace binding
- Rune text editor, file preview, and diff view (inline / side-by-side)
- Markdown preview embeds images, audio, video, and PDF (relative, workspace-root, absolute, and `file://` paths)
- Save flow: Ctrl+S, idle autosave, and external change guards

### Terminal

- Multi-session PTY backed by a libghostty-vt engine (Rust) with Rune-native frame decoding and colored-cell rendering
- Multiple panes per terminal tab, even / free layouts, ratio and pixel dragging
- Persisted layouts and annotations

### Built-in browser

- Desktop CEF 158.1.0 OSR engine (`adlo/browser-engine`) and a restricted iframe fallback on the Web
- Tabs, bookmarks, history, and downloads
- Site metadata cache

### Git

- Change inspection, patch preview / apply / rollback
- Snapshots and worktree switching

### System and storage

- Clipboard history, system monitor, OS credential store
- Unified data root, shown in Settings → Storage
- Chinese and English UI, light and dark themes

## Download and install

- Requires Windows x64
- Installer: NSIS (.exe), signed; SHA-256 checksums published with each release
- App data root: resolved from `adl-server --data-dir` and `storage-locator.json`; Settings → Storage shows the current path
- First launch runs environment preparation (Node / Git / Bash / CEF / DSH / OpenCode) and needs network access; mirrors can be configured in settings

Linux and macOS are not supported yet.

## Quick start (development)

Requirements: Node.js 24.15+, pnpm 12.x+, Rust 1.85+

| Mode | Command (run in `adlo/`) | Description |
| --- | --- | --- |
| Rune desktop | `pnpm run dev` | Starts isolated `adl-server` and runs the Rune desktop shell |
| Rune browser preview | `pnpm run dev:web` | wasm32 preview + isolated `adl-server` (needs the `wasm32-unknown-unknown` target and matching `wasm-bindgen-cli`) |
| Desktop + preview | `pnpm run dev:both` | Starts desktop and browser preview on one isolated backend; data, ports and logs stay isolated per worktree/run |
| Release build | `pnpm run build` | Stages release `adl-server`, Rune shell and helper binaries |
| Installer | `pnpm run rune:package:release && pnpm run rune:nsis -- --package rune-app/package --build` | Stages the release package and builds the NSIS installer (without `--build` it only generates the `.nsi` script) |

## Tech stack

| Layer | Technology |
| --- | --- |
| Desktop shell | Rune (Rust native, desktop/Web shared source) |
| Backend | Rust + tokio + rusqlite + adl-server |
| UI | Rune components + `adl-server` HTTP/WS contracts |

## Repository layout

| Directory | Purpose |
| --- | --- |
| [adlo/](./adlo/) | Implementation workspace: Rust + Rune desktop/Web shell and `adl-server` |
| [docs/](./docs/) | Architecture, development constraints, knowledge base |
| [docs/analysis/adlo/](./docs/analysis/adlo/) | Source map for Adlo (progressive index) |
| `references/` | External reference sources (fetched locally, not tracked) |

## Documentation

- [AGENTS.md](./AGENTS.md) — Governance and coding standards
- [CONTRIBUTING.md](./CONTRIBUTING.md) — Contribution guide
- [GLOSSARY.md](./GLOSSARY.md) — Domain glossary
- [CONTEXT.md](./CONTEXT.md) — Architecture and implementation notes
- [adlo/README.md](./adlo/README.md) — Implementation workspace quick start
- [docs/knowledge-base/README.md](./docs/knowledge-base/README.md) — Lessons learned index

## License

[MIT](./LICENSE) © 2026 K-irito02
