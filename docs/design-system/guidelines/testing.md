# Testing Strategy

The design system ships with layered coverage. **No public helper may land without a corresponding test.** 门禁以 `.agents/rules/quality-gates.md` 与 `mandatory-testing.md` 为准。

## 1. Rune shell state / theme / i18n

Location: inline `#[cfg(test)]` modules in `adlo/rune-app/src/`（`lib.rs`、`theme.rs`、`i18n.rs` 等），通过 `cargo test -p adlo-rune --lib` 运行。覆盖状态迁移、主题解析/布局常量、词表生成与 en-US 无 CJK、动态数据不翻译等。

## 2. Workspace / editor / browser / terminal regressions

Rune 界面与后端契约分离：界面树/交互由 `adlo-rune --scene <scene> --tree <json>` 与 `e2e:rune` 覆盖；业务与协议由 crate 单测/集成测试覆盖：

| 领域 | 测试入口 | Scope |
| --- | --- | --- |
| Rune 无头场景 | `pnpm --dir adlo run e2e:rune` / `cargo run -p adlo-rune -- --scene <scene> --tree <json>` | 7 个场景渲染树非空、关键节点/文案与启动状态 |
| 工作区/Git/编辑器 | `cargo test -p adl-workspace` · `cargo test -p adl-server` | 树加载、检索、Git 快照、保存/回退、媒体预览、补丁审查 |
| 终端 | `cargo test -p adl-pty` · `cargo test -p adl-server` · `cargo test -p adlo-rune --lib` | WS 协议、合批背压、resize ack、终端帧解码/布局/会话恢复 |
| 浏览器 | `cargo test -p adl-browser-engine`（`--features cef` 可用时）· `cargo test -p adl-browser` · `cargo test -p adlo-rune --lib` | CEF 线协议/扩展/下载/书签、站点缓存、Rune `browser.rs` 解析 |
| 脚本/发布 | `pnpm --dir adlo run test:scripts` | 打包/签名/校验/门禁/工作树脚本 |

When touching editor/diff/preview/terminal/browser behavior, run the affected crate tests plus `cargo test -p adlo-rune --lib`；界面结构改动加 `e2e:rune`。

## 3. Build verification

```powershell
cargo check -p adlo-rune --target wasm32-unknown-unknown   # 桌面/Web 同源编译
cargo check --workspace
pnpm --dir adlo run check:fast
pnpm --dir adlo run check:repo
```

`check:fast` / `check:repo` 覆盖 i18n 漂移、注释断言、死代码、文档/链接与仓库不变量；`cargo check` 覆盖 Rust workspace 编译。

## 4. Visual regression

Visual regression 尚未自动化。以 `quality-gates.md` / `mandatory-testing.md` 的红绿测试、无头场景与人工视觉验收为准；真实窗口的字体、对比度、动画与鼠标命中由用户确认。

## Coverage expectations

| Area | Target |
| --- | --- |
| Rune state/theme/i18n helpers | 关键状态、主题解析与 en-US 边界有单测覆盖。 |
| Headless scenes | 7 个场景均输出非空渲染树并覆盖核心壳布局。 |
| Rust domain crates | 边界/失败/取消/并发路径有单测或集成测试。 |
| Release/tooling scripts | 纯函数与打包/签名/门禁行为由 `test:scripts` 覆盖。 |

## Local commands

```powershell
# Rune shell unit tests
cargo test -p adlo-rune --lib

# Rune headless E2E
pnpm --dir adlo run e2e:rune

# Script / tooling tests
pnpm --dir adlo run test:scripts

# Static gates
pnpm --dir adlo run check:fast
pnpm --dir adlo run check:repo
```
