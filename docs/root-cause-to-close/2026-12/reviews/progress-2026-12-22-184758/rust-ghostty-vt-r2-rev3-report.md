## 范围

- scope：rust-ghostty-vt
- phase：r2
- rev：3
- 审查文件（13）：`adlo/crates/ghostty-vt/Cargo.toml`、`build.rs`、`src/{bindings,error,input,lib,render,search,sys,terminal}.rs`、`tests/{engine_contract,vendor_lock}.rs`、`tests/fixtures/opencode_tui_stream.bin`。
- 本轮相较 r2 rev2 仅 `src/search.rs` 有改动（其余 12 个快照 diff 与 rev2 逐字节一致）；复审聚焦上一轮 F1 的关闭确认与修复是否引入回归。
- 只读审查与删除性推演；未运行测试/门禁、未启动 dev server/浏览器，无端口占用。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- F1（`search.rs:150` 不可达成功返回）已关闭：`viewport_matches()` 的 `if code != bindings::Result::OUT_OF_SPACE` 分支已改为 `return Err(Error::Result(code))`（search.rs:148-150），原先不可达的 `return Ok(Vec::new())` 已删除。上方 search.rs:145-147 已提前返回 `NO_VALUE`/`SUCCESS`，因此进入该分支时 `code` 必为非 `SUCCESS`，与旧实现经 `check(code)?` 返回 `Err(Error::Result(code))` 的错误类型与行为逐字节一致；`check` 与 `Error` 在文件内仍有其它使用点，无未使用导入。无新增回归。

## 新增发现

- 无。

## 记录不修

- 沿用 r2 rev1/rev2「记录不修」各项（`terminal.rs:213` 陈旧 `#[allow(dead_code)]`、`terminal.rs:174` 冗余绑定、`render.rs:319-324` 冗余条件、`sys.rs` 排版异常的重复 `// SAFETY:` 注释、`build.rs` 断言文案与重复复制逻辑、`sys.rs` 位深边界检查）：均为纯风格/可选项，本轮未改相关文件，保留原判定。
- 文档/ADR/GLOSSARY 同步（P5 处理）：`docs/**`、`GLOSSARY.md`、`CONTEXT.md` 不在 P4 代码审查范围，留 P5 核对与最终实现的一致性。

## 结论

- 需修复项：0
- critical/high/medium/low：critical 0 / high 0 / medium 0 / low 0
