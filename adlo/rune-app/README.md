# adlo-rune

Adlo Rune 壳骨架（Slice 4）：同一份 `src/lib.rs` 同时面向桌面与 `wasm32`，通过
`ADL_SERVER_URL`（或 `ADL_SERVER_PORT`）连接本地 `adl-server`，读取 `/health` 与
`/env/status` 并展示服务器与 CEF / Node / Git / Bash 状态。

- 依赖钉版：`rune = { git = "https://github.com/anomalyco/rune", rev = "5696bba4" }`（Rune 为 MIT 许可）。
- 桌面运行：`cargo run -p adlo-rune`（需要 `ADL_SERVER_URL` 或 `ADL_SERVER_PORT`）。
- 无头验证：`adlo-rune --tree tree.json --scene ready`、`adlo-rune --snap snap.png --scene ready --settle`；
  真实服务器：`ADL_SERVER_URL=http://127.0.0.1:<port> adlo-rune --realtime --duration 1.5 --tree tree.json`。
- Web 编译检查：`cargo check -p adlo-rune --target wasm32-unknown-unknown`。
