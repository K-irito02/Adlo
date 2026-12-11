## 范围

- scope：repo-gates
- phase：r2
- rev：1
- 文件：`adlo/scripts/{vendored-crates.mjs,check-vendored-pristine.mjs,check-source-hygiene.mjs,check-unsafe-safety.mjs}`
- 只读复算：用三个门禁自身导出的判据对 `adlo/crates/rust-pty` 全目录复算（临时脚本写在 `$env:TEMP`，未写源码树）——`unsafe {` 53 处，缺 `// SAFETY:` 4 处（`src/unix/pty.rs:463`、`src/windows/pipes.rs:33/41/42`）；literal `\n` 命中 1 处（`src/lib.rs:23`，上游 doc 示例）+ `README.md:26`（`.md` 不在检查集）；debug tag 0、兼容措辞 0。另核对 `crates/rust-pty/VENDORED.md` 补丁清单、`adlo/AGENTS.md:99`、`check-comment-claims.mjs:133/140`、`check-rust-changed.mjs:201-216`。未跑测试套件，未启动服务、未占端口。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- 无未关闭 finding。R1 rev3 结论为 0；其 rev2 F1（注释把「登记成 vendored 包」的代价写成只有告警）**已关闭**：`vendored-crates.mjs:35-40` 本轮未变，三种代价（非成员本就不被 `--workspace --all-targets` 选中 / workspace 级多一条 `excluded package(s) … not found in workspace` / 按 crate 运行时 `clippyArgs` 跳过 `-p rust-pty`）与 `check-rust-changed.mjs:201-216` 的分支一致。

## 新增发现

- 无。清理面（死代码 / 冗余守卫 / 多余防御 / 应删或降级的诊断日志）无命中：本轮四个脚本改动都是「登记项 + 豁免条件」，没有可删的死分支；也没有新增 console 输出（既有 `ADL_HYGIENE_DEBUG`、`clippy skipped` 提示不在本轮 diff）。

## 复核要点（非 finding）

1. **重复说明：无。** `vendored-crates.mjs` 三段各说一件事——`:1-18` 边界原则、`:23-32` 包名排除的理由（上游 examples/tests 编不过）、`:35-40` rust-pty 为何**不**登记包名；`VENDORED_PACKAGES` 仍只有 `fxtranslate`。各消费者各留 2–3 行本地理由并指向真源（`check-source-hygiene.mjs:259-261`、`check-unsafe-safety.mjs:122-123`、`check-comment-claims.mjs:35-37`），与既有形状一致，合并只会丢掉就近上下文。
   - 唯一近同文的是 `vendored-crates.mjs:10-11` 与 `check-comment-claims.mjs:35-36` 的「上游英文注释把绝对化措辞当常规用语…」：后者不在本轮 diff，两处都需要就近上下文，记录不改。
2. **更窄豁免（只豁免 `PATCH_ALLOWED` 文件）：不建议本轮改，方向是反的。**
   - 需要豁免的是**未打补丁的上游原文**（下次整体覆盖时它们全部变 `M`，上游英文注释/示例不可改写）；收窄成「只豁免我们改过的文件」会让最该接受门禁约束的补丁文件反而最宽，且下次 re-vendor 命中未打补丁文件时仍要返工。
   - 实现上要把握 `check-vendored-pristine` 的 `PATCH_ALLOWED` 引进卫生门禁，等于第二份「哪些是我们的补丁」真源，跨脚本耦合。
   - 今日命中恰好都在 `src/lib.rs`（本身在 `PATCH_ALLOWED` 内），所以「只豁免补丁文件」今天也会是绿的——绿的理由是巧合，不是语义；以今天的数据做收窄决策会误判。
3. **两个豁免都是承重的，不是 speculative generality。**
   - `check-unsafe-safety`：rust-pty 53 个 `unsafe {` 里 4 个没有 `// SAFETY:`（`src/unix/pty.rs:463`、`src/windows/pipes.rs:33/41/42`），首次导入全部算新增；没有这条过滤 `check:repo` 必红。
   - `check-source-hygiene`：`src/lib.rs:23` 的 `//! master.write_all(b"echo hello\n")` 会被 `findLiteralEscapedNewlines` 判为 literal `\n`（无反引号包裹，inline-code 豁免不生效）。
4. **注释语义**：`check-unsafe-safety.mjs:122-124` 的「补丁新增的 unsafe 仍按常规评审」指人工评审（门禁跳过整个 vendored 文件，不检查补丁新增行），与实现相符；若担心被读成「门禁仍会查」，下一轮可顺手写成「由代码评审核对」，不影响本轮结论。
5. **`PATCH_ALLOWED` 与 `crates/rust-pty/VENDORED.md` 对齐**：补丁 1 → `src/windows/conpty.rs`，补丁 2 → `src/windows.rs` + `src/lib.rs`，三项逐一对应；补丁 3（`Cargo.toml` 删 `[dev-dependencies]`）走 `COMMON_ALLOWED`，`.cargo_vcs_info.json` / `Cargo.toml.orig` 也已在 `COMMON_ALLOWED`。
6. **测试是否覆盖新增分支**：
   - 单测只覆盖纯函数（3 个 `*.test.mjs`），两个新过滤写在 `main()` 内联，没有可测的导出点——与既有 `thirdPartySkill` 过滤同形状；提成导出谓词属可选重构，不是本轮缺陷。
   - 删掉 `VENDORED_CRATES` 的 rust-pty 项**只在本次分支上**会红：rust-pty 的 11 条绝对断言当前靠 `check-comment-claims` 的 vendored 豁免（`:133`/`:140`）才不红，而该门禁只看 changed 文件。合并后单独删登记不红，直到下次 re-vendor（rust-pty 文件变 `M`）才由同一豁免缺失变红——延迟检测。
   - `PATCH_ALLOWED` 的 rust-pty 项今天**休眠**：导入是 `A` 状态，`check-vendored-pristine` 只在 `M` 时读它；删掉它今天无门禁/用例变红，下一次上游整体覆盖（补丁文件变 `M`）时才红。属延迟检测而非静默丢失，可接受。

## 记录不修

- `adlo/AGENTS.md:99` 只写「（成员另登包名）」，未点出「非成员路径依赖不登记」；与实现不冲突、理由在脚本注释里，属治理文档 → P5。R1 rev3 记的「登记目录与包名」措辞出入在当前文本（只写「成员另登包名」）上已不成立。
- R1 rev3 已记录：注释里的 cargo 告警文案是意译（实际输出带反引号与工作区路径，不影响语义）。

## 结论

- 需修复项：0
- critical/high/medium/low：0 / 0 / 0 / 0
