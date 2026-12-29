# Contributing

## Scope Discipline

- 先确认变更属于当前范围（见 `AGENTS.md` 与 `.agents/rules/phase-boundary.md`）
- 若变更扩大权限边界、`adl-server` 暴露面或持久化真相源，必须先补文档再改代码

## Required Checks

提交前至少完成：

- `cargo fmt --all -- --check`
- `cargo clippy -p adlo-rune --all-targets -- -D warnings`
- `cargo test -p adlo-rune --lib`
- `cargo check -p adlo-rune --target wasm32-unknown-unknown`
- `pnpm --dir adlo run check:fast`
- `pnpm --dir adlo run test:scripts`
- 涉及完整仓库时：`pnpm --dir adlo run check:all`（需用户批准）

本地运行桌面壳：`pnpm --dir adlo run dev`（脚本会构建并启动隔离 `adl-server`，再 `cargo run -p adlo-rune`）。

## Windows Rust Toolchain Notes

- Windows 开发默认使用 `stable-x86_64-pc-windows-msvc`。
- 若 `rustup`/`cargo` 在 Windows 上出现半安装或组件回滚，优先在当前终端跳过代理或清理代理环境变量后再重试。
- 国内网络建议在当前终端临时设置 Rust 镜像，再执行安装：

```powershell
Remove-Item Env:HTTP_PROXY -ErrorAction SilentlyContinue
Remove-Item Env:HTTPS_PROXY -ErrorAction SilentlyContinue
Remove-Item Env:ALL_PROXY -ErrorAction SilentlyContinue
Remove-Item Env:NO_PROXY -ErrorAction SilentlyContinue
$env:RUSTUP_DIST_SERVER="https://rsproxy.cn"
$env:RUSTUP_UPDATE_ROOT="https://rsproxy.cn/rustup"
rustup set profile minimal
rustup toolchain install stable-x86_64-pc-windows-msvc
rustup default stable-x86_64-pc-windows-msvc
rustup target add x86_64-pc-windows-msvc
```

- `minimal` profile 足够支撑 `cargo check` / `cargo test --workspace`；`rustfmt` 与 `clippy` 可在工具链恢复后单独安装。
- `vcvars64.bat` / `VsDevCmd.bat` 报错本身不构成失败结论；以 `cargo test --workspace`、`cargo check --workspace` 的实际结果为准。

## Must-Sync Docs

以下变更必须同步 `docs/architecture/current/` 和必要的规划文档：

- 技术栈变化（Cargo 依赖、Rune 版本、`adl-server` 契约）
- Rune 打包/安装器变化（`package-rune.mjs`、`package-rune-nsis.mjs`、`rune.conf.json`）
- 安全边界变化（HTTP/WS 端点、权限、凭据存储）
- SQLite schema、迁移或恢复策略变化
- Workspace / Retrieval 责任边界变化
- UI 主题、国际化、状态真相源变化

## 双端一致性原则

所有功能必须在 **Rune 桌面应用** 和 **Rune 浏览器模式**（经 `adl-server` HTTP/WS 真实后端）下保持一致：

1. 新增 `adl-server` HTTP/WS 端点时，必须同步实现 Rune 客户端（`rune-app/src/transport.rs` 等）并在浏览器模式可用或明确降级。
2. 新增 UI/UX 变更后，需双端验证；桌面端用 `pnpm --dir adlo run dev`，浏览器端通过 Web 构建与真实 `adl-server` 验证。
3. 条件渲染仅允许平台能力差异（原生文件对话框、系统媒体会话、PDF 光栅化辅助进程等），其余功能必须双端行为一致。

## Change Summary Template

提交说明至少覆盖：

- 变更内容
- 为什么改
- 验证方式（cargo / node test / check:fast / check:repo）
- 文档同步
- 残余风险

## 新增 `adl-server` 端点清单

1. 在 `crates/kernel` 或对应域 crate 定义请求/响应类型（`#[derive(Serialize, Deserialize)]`）。
2. 在 `crates/server/src/handlers/<domain>.rs` 实现，返回 `Result<T, AppError>`。
3. 在 `crates/server/src/router.rs` 注册路由。
4. 在 `rune-app/src/transport.rs`（或对应域客户端）增加类型化调用，并保证浏览器模式可降级或可用。
5. 补充单测与必要的 Rune 无头场景测试。
