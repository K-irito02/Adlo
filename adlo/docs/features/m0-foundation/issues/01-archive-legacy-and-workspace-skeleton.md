# 01: 归档旧实现并建立空 workspace

**What to build:** 在开始任何新实现前确保旧 Rune/后端实现完整移入备份并从工作区移除，同时建立只包含新文档与五个成员骨架的干净 workspace：四个后端 crate（`adlo-protocol`、`adlo-domain`、`adlo-adapters`、`adlo-server`）与单一 Rune 应用 crate（`adlo-rune`，桌面可执行 `adlo`）均可编译，模块说明齐备，新命名前缀 `adlo` / `ADLO_` 生效。

**Blocked by:** None (can start immediately)

**Status:** done (2026-12-31)

- [x] 旧实现（workspace 配置、crate 源码、Rune 应用、浏览器引擎、前端包、资源、工具链与编辑器配置，含未提交 WIP）完整归档到备份目录的独立子目录，保留旧相对路径且不覆盖已有备份
- [x] 若归档已执行，核对备份文件完整、关键路径可读，且工作区无缺口
- [x] 构建产物（构建目录、依赖目录、缓存与日志）不搬运、不进入新骨架
- [x] 新 workspace 含 protocol / domain / adapters / server 与 rune-app 最小骨架，`cargo check --workspace` 通过
- [x] 每个 crate 与模块有职责、入口、禁止事项与允许依赖的说明
- [x] 工作区无旧 `adl` 源码或旧命名残留；所有新标识使用 `adlo` / `ADLO_` 前缀
- [x] `git status` 清晰反映归档删除与新骨架；未自动提交或推送

**Evidence (2026-12-31):**

- 备份目录 `legacy-slot1-rune` 清点 `backup_files=600`；关键路径全部存在：`adlo/Cargo.toml`、`adlo/rune-app/Cargo.toml`、`adlo/rune-app/src/lib.rs`、`adlo/crates/adl-env/src/lib.rs`、`adlo/crates/server/src/lib.rs`、`adlo/resources/env-baseline.json`、`adlo/resources/cef-required-files.json`。
- 新 `adlo/` 只有 `Cargo.toml`、`Cargo.lock`、`rust-toolchain.toml`、`crates/`（四个后端 crate）、`rune-app/`、`scripts/`、`docs/`，以及未入库的构建缓存；旧源码与旧治理文件未拷回。移除了本地旧的 `adlo/.adl-logs` 缓存目录。
- 五个成员：`adlo-protocol`、`adlo-domain`、`adlo-adapters`、`adlo-server`、`adlo-rune`（bin `adlo`）。每个 crate 都有 README（职责/入口/禁止/依赖/测试命令），每个源码模块有 `//!` 说明。
- `cargo check --workspace`、`cargo test --workspace`（65 项通过）、`cargo clippy --workspace --all-targets -- -D warnings` 均通过；`cargo check -p adlo-rune --target wasm32-unknown-unknown` 通过。
- 新代码/脚本中 `\badl[-_]|\bADL_` 检索无结果；未见旧源码文件。工单收口时 `git status --short` 仅显示新骨架与 `.gitignore` 变更；随后用户明确授权提交与推送。
