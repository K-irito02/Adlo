# Adlo Browser Engine

CEF `158.1.0` (`158.0.7`, engine revision `77`) OSR sidecar wrapper for Adlo,
adapted from OpenCode Desktop's MIT `apps/browser-engine` and
`crates/browser-pane` (see `NOTICE.md`).

## Current state (Slice 3 in progress)

- `src/main.rs` — wrapper entrypoint: `--version`, `--describe`,
  `--verify-stage <dir>`; identity pinned to `env-baseline.json`.
- `src/protocol.rs` — wire constants (`MOD_*`, `CPU_SHM_PROTOCOL_VERSION`),
  shared enums and newline-JSON framing helpers.
- `src/wire/` — ported `HostMsg` / `EngineMsg` wire message definitions and
  device types.
- `src/extensions.rs` — extension action snapshot / shim metrics wire types,
  CRX3 RSA/ECDSA verification, unpacked payload extraction, `manifest.json`
  parsing and public-key binding for unpacked extension ids.
- Optional dependency feature `cef` pins `cef = "=158.1.0"` and
  `cef-dll-sys = "=158.1.0"`; default build compiles without CEF.
- `--listen <socket> --profile <dir> [--extension <crx>]...` (feature `cef`):
  serves the newline-JSON host protocol on a local socket while pumping the CEF
  message loop. Each `--extension` CRX3 is verified with the production
  RSA/ECDSA verifier, unpacked to `<profile>/extensions/<id>` (with the CRX
  public key injected into `manifest.json`), registered in the session registry
  and passed to CEF via `--load-extension` on the browser command line. Each
  verified CRX is persisted to `<profile>/extensions/installed/<id>.crx` and
  re-verified/reloaded on later startups without `--extension`.
- `reload_extension` re-reads `<profile>/extensions/installed/<id>.crx`,
  re-verifies the CRX3 signature/id, unpacks into a staging directory, swaps it
  over the live unpacked directory, updates the registry manifest/action and
  replies `extension_reloaded { ext_id, ok, error }`. Chromium serves updated
  page resources after a tab reload/reopen; manifest/permission changes also
  take effect on the next engine start.
- Windows D3D11 shared-texture OSR frames: `on_accelerated_paint` reads CEF's
  NT shared texture back to BGRA8 through a D3D11 staging texture
  (`shared_texture_readback.rs`) and forwards it as a regular `cpu_frame`, so the
  Rune browser pane displays GPU-path frames; fallback emits `shared_frame`.
- Persistent browser data (`browser_data.rs`, under `<profile>/browser/`):
  bookmarks (`add_bookmark` / `remove_bookmark` / `list_bookmarks` →
  `bookmarks_state`), visited history auto-recorded from committed main-frame
  addresses with title updates (`list_history` / `clear_history` →
  `history_state`), and site permission rules (`set_site_rule` /
  `remove_site_rule` / `list_site_rules` / `sync_site_permissions` /
  `reset_permission` → `site_rules_state`). `cdp_call` / `typed_cdp_call` enter
  the in-memory `CdpLedger` (cleared per tab close; queried by `cdp_ledger` →
  `cdp_ledger_state`). Each tab registers a CEF `DevToolsMessageObserver` and
  dispatches `cdp_call` / `typed_cdp_call` via `BrowserHost::send_dev_tools_message`;
  `on_dev_tools_method_result` emits `cdp_response` and completes the ledger
  entry, while `on_dev_tools_event` records and emits `cdp_event`.
- CEF `DisplayHandler` forwards main-frame address changes and page titles;
  `LoadHandler` forwards loading state; `Back` / `Forward` / `Reload` / `Stop` /
  `FocusTab` drive the real CEF browser, and `CefSession::pump` syncs
  `can_go_back` / `can_go_forward` into `TabSnapshot` updates.
- CEF `DownloadHandler` keeps page downloads under
  `<profile>/opencode-page-downloads/file_<n>_<name>` (5 MiB cap, too-large
  downloads canceled), emits `download` wire events (`pending` / `completed` /
  `failed` with `too_large` / `canceled` / interrupt reason) and reports
  `downloads` / `last_download` in `--cef-smoke`.
- `--cef-smoke <url> [profile-dir] [timeout-ms]` (feature `cef`): initializes the
  real CEF runtime with windowless rendering + external message pump, opens an
  offscreen browser, pumps the CEF message loop, and prints a JSON report
  (`loaded`, `loading_events`, `frames`/`shared_frames`, `first_frame`,
  `first_shared_texture`, callback counts). Desktop GPU mode takes the D3D11
  shared-texture path by default; `ADLO_CEF_SOFTWARE=1` forces the Skia software
  OSR path (`disable-gpu` + `disable-gpu-compositing`) for CPU frames.

## Build prerequisites for the `cef` feature

`cargo check -p adlo-browser-engine --features cef` compiles `cef-dll-sys`,
which requires **CMake (>= 3.19)**, **Ninja**, the MSVC toolchain and the pinned
CEF `158.0.7` binary distribution (`CEF_PATH` or the cache populated by
`browser-engine:fetch-cef`). On this machine CMake 4.5.2 and Ninja 1.13.2 are
installed via MSYS2 under `D:\msys64\ucrt64\bin` (wrappers in `D:\DevTools\bin`,
both on the user PATH). The default build (the wrapper skeleton, protocol and
local socket handshake) does not need CMake.

## Next steps

1. Persist installed extension CRX files across engine restarts and expose
   extension install/reload over the host protocol.
2. Complete browser feature parity (downloads, bookmarks, history, site rules,
   CDP ledger) and wire the Rune browser pane to shared-texture frame transport.
3. Wire the packaging pipeline (`browser-engine:fetch-cef` →
   `browser-engine:assemble` → `browser-engine:package` →
   `adl-env::providers::cef`).
