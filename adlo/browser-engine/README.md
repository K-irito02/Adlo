# Adlo Browser Engine

CEF `158.1.0` (CEF `158.0.7`, engine release `158.0.7-77`) OSR sidecar and
local-socket host protocol for Adlo. Adapted from OpenCode Desktop's MIT
`apps/browser-engine` and `crates/browser-pane` (see `NOTICE.md`).

## Build features

- Default features are empty. `cargo build -p adlo-browser-engine` and
  `cargo test -p adlo-browser-engine` compile the protocol, local-socket line
  server, extension verification, browser-data store and wire state machine
  without CEF, CMake, Ninja or any download.
- `--features cef` enables the real CEF OSR runtime and pins
  `cef = "=158.1.0"` + `cef-dll-sys = "=158.1.0"`. Building that feature
  requires CMake >= 3.19, Ninja, the MSVC toolchain and the pinned CEF `158.0.7`
  binary distribution (`CEF_PATH`, or the cache populated by
  `scripts/fetch-cef-build.mjs`).

## Binary CLI

Binary: `adlo-browser-engine` (crate `adlo-browser-engine`).

| Invocation | Purpose |
| --- | --- |
| `--version` / `-V` | Print `adlo-browser-engine 158.0.7-77`. |
| `--describe` | Print JSON identity: name `Adlo Browser Engine`, `engine_revision: 77`, `cef_version: 158.0.7`, `cef_build: 158.1.0`, `version: 158.0.7-77`. |
| `--verify-stage <dir>` | Check that `<dir>` contains every path from `resources/cef-required-files.json` (12 files under `Adlo Browser Engine/`); prints `{stage, ok, missing}` and exits 1 when anything is missing. |
| `--listen <socket> [--profile <dir>] [--extension <crx>]...` | Serve the newline-JSON host protocol on a local socket (AF_UNIX / Windows UDS). Default build serves the protocol state machine; `--features cef` pumps the real CEF browser session and runs each `--extension` CRX3 through verification/unpacking. |
| `--cef-smoke [url] [profile-dir] [timeout-ms]` | (`cef` feature) Initialize windowless CEF, open one tab, pump the message loop, print a JSON report (`ok`, `frames`, `first_frame`, loading/callback counts, downloads). |
| `--cef-selftest` | (`cef` feature) Print the CEF API hash and argument-construction check JSON. |

Environment: `ADLO_CEF_SOFTWARE=1` forces software compositing in the CEF OSR
path. `--listen` without `--profile` uses a temp profile
(`adlo-browser-engine-profile`).

## Wire protocol

- Transport: local socket (Windows UDS via `uds_windows`); one JSON object per
  line (`\n`-delimited), framed by `protocol::encode_line`.
- Handshake: host sends `HostMsg::Hello` (protocol version, software-frame
  preference) and engine replies `EngineMsg::Ready` with Chromium major (`158`),
  PID and capability flags. In default builds `downloads`/`extensions` are off;
  with `--features cef` they are advertised and `software_frames` echoes the
  host request.
- Messages (`src/wire/`): `HostMsg` commands cover tab lifecycle
  (`open_tab`, `close_tab`, `focus_tab`, `navigate`, `back`/`forward`/`reload`/
  `stop`, `resize`, input/pointer/wheel/key events, `set_zoom`,
  `set_audio_muted`, `set_inspect`, `clear_site`), frames (`cpu_frame` with
  base64 BGRA8 payload; `shared_frame` variant kept for host compatibility but
  never emitted — Windows D3D11 shared textures are read back to `cpu_frame`),
  downloads (`adlo-page-downloads`), bookmarks/history/site rules
  (`browser_data.rs` under `<profile>/browser/`), extensions
  (`install_extension`, `reload_extension`, uploads staged under
  `adlo-page-uploads/<tab_id>/`) and CDP (`cdp_call`, `typed_cdp_call`,
  `cdp_ledger` → `cdp_response`, `cdp_event`, `cdp_ledger_state`).
- State lives in `EngineState` (`src/engine_state.rs`) and persists in
  `<profile>/`; with `--features cef`, `CefSession` bridges the same messages to
  real CEF handlers (Display/Load/Download/Render/DevTools).
- `src/main.rs` identity tests pin `--describe`/baseline values to
  `resources/env-baseline.json`; bundle verification uses
  `resources/cef-required-files.json`.

## Staging and runtime expectations

1. `node scripts/fetch-cef-build.mjs` caches/verifies the pinned CEF `158.0.7`
   Windows x64 minimal archive.
2. `node scripts/assemble-browser-engine-stage.mjs --cef <extracted> --wrapper
   <adlo-browser-engine.exe> --wrapper-dll <adlo-browser-engine.dll> --out
   <stage>` builds `<stage>/Adlo Browser Engine/` with the 12 required files and
   writes `<stage>/VERSION` = `158.1.0`.
3. `node scripts/package-browser-engine.mjs --stage <stage> --out <dir>`
   validates the stage and emits `adlo-browser-engine-windows-x64.zip` +
   `index.json` (package `version` = engine release `158.0.7-77`).

Current `adlo-domain`/`adlo-adapters` CEF contract:
`CEF_BASELINE = "158.1.0"` and `CEF_REQUIRED_FILES` (same 12 paths). Note the
two version numbers deliberately differ: the engine release/identity is
`158.0.7-77` (`cef.version` + `engine_revision`), while `CEF_BASELINE` and the
distribution `VERSION` are the CEF build `158.1.0` (`cef_build`). Do not write
`158.0.7-77` into `VERSION`: `meets_baseline("158.0.7-77", "158.1.0")` compares
`158.0.7 < 158.1.0` and reports the distribution as outdated. Hosted installs
land under `env-hosted/cef/<VERSION>` and are validated by
`validate_cef_distribution`, which requires all 12 files plus `VERSION` (or a
numeric version directory name).

## Source map

- `src/main.rs` — CLI entrypoint, identity/describe/stage verification, CEF smoke hooks.
- `src/protocol.rs` — line framing/base64 and wire constants (`MOD_*`, `CPU_SHM_PROTOCOL_VERSION`).
- `src/wire/` — `HostMsg`/`EngineMsg` definitions and device types.
- `src/server.rs` / `src/engine_state.rs` — local-socket line server, handshake and engine state machine.
- `src/browser_data.rs` — persistent bookmarks, history, site rules, CDP ledger.
- `src/downloads.rs` — download ledger/progress, 5 MiB cap and wire events.
- `src/extensions.rs` — CRX3 RSA/ECDSA verification, unpacking, manifest/extension-id binding and reload.
- `src/cef_runtime.rs` — (`cef` feature) CEF runtime, OSR tab manager, message pump and CEF callbacks.
- `src/shared_texture_readback.rs` — (`cef` + Windows) D3D11 shared-texture → BGRA8 staging readback.
