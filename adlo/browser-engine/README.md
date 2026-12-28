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
- `src/extensions.rs` — extension action snapshot / shim metrics wire types.
- Optional dependency feature `cef` pins `cef = "=158.1.0"` and
  `cef-dll-sys = "=158.1.0"`; default build compiles without CEF.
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

1. Port the CEF OSR host loop (CEF initialize/launch, browser/tab lifecycle,
   D3D11 shared-texture frame transport, input/IME forwarding) under the `cef`
   feature.
2. Port the local-socket IPC server and trust/handshake (`HostMsg::Hello` →
   `EngineMsg::Ready`) from OpenCode's engine.
3. Replace the skeleton exit path with the real host loop and wire the
   packaging pipeline (`browser-engine:fetch-cef` → `browser-engine:assemble`
   → `browser-engine:package` → `adl-env::providers::cef`).
