## 范围

- scope：vendored-linker-noise
- phase：r2
- rev：1
- owned 文件：`adlo/crates/fxtranslate/Cargo.toml`、`adlo/crates/fxtranslate/VENDORED.md`
- 只读上下文：`adlo/scripts/check-vendored-pristine.mjs`、`adlo/scripts/vendored-crates.mjs`、`adlo/Cargo.toml`（workspace members / `[workspace.lints]`）、`adlo/rust-toolchain.toml`、`adlo/package.json`（`dev:tauri` 脚本）、`adlo/src-tauri/src/main.rs`、`adlo/crates/server/src/bin/adl-server.rs`
- R2 口径：只审本 diff 引入的死内容 / 冗余 / 失效引用；文档措辞与计数口径（「每次都冒」「验证口径」「两个缺陷」、autolib 清单）已在 R1 留 P5，不重复判需修复。未实跑构建（R2 只读约束）。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- R1 rev1 结论为零 finding（报告 `vendored-linker-noise-r1-rev1-report.md`），无待关闭项。
- 本 rev 两文件 diff 与 `*-r1-rev2.diff` 逐字相同（`Cargo.toml` 新增 3 行注释 + 1 行 `linker_messages = "allow"`；`VENDORED.md` 新增补丁 4 段落 + 同步清单改「四处」），因此 R1 核对过的结论仍适用，未出现因后续修改引入的回归。

## 新增发现

- 无。本轮清理向核对结果：

1. **lint 配置是否与既有结构重复**：不重复。`adlo/Cargo.toml` 的 `[workspace.lints.rust]` 为空、无同名项；`crates/fxtranslate/Cargo.toml:169-186` 的 `[lints.rust]` / `[lints.clippy]` 是既有下游适配表，`linker_messages` 为新条目，未出现同一 lint 在两处同时声明的死配置。`linker_messages` 在当前工具链（`rust-toolchain.toml:2` = 1.97.1）存在，`src-tauri/src/main.rs:5`、`crates/server/src/bin/adl-server.rs:1` 为同 lint 的既有 allow，不会被判 unknown lint。
2. **配置有无消费方**：无死配置。`Cargo.toml:71-74` 声明 `crate-type = ["rlib", "cdylib"]`，cdylib 单元确实会链接并触发 `linker stdout:` 警告（`docs/root-cause-to-close/2026-12/progress-2026-12-10-161241.md:16-22` 记录了口径与 `--allow=linker_messages` 命令行证据），故该 allow 不是无消费说明。
3. **VENDORED.md 补丁 4 有无失效引用**：无。`dev:tauri` 在 `adlo/package.json:9` 存在；`crate-type = ["rlib", "cdylib"]` 与 `Cargo.toml:71-74` 一致；同步清单 `grep -n "linker_messages" Cargo.toml` 可命中 `Cargo.toml:175`；「四处补丁」与补丁 1–4 标题一一对应，5 条 grep 中的差 1 由补丁 3 覆盖 `src/gemm.rs` + `src/lib.rs` 解释，无计数漂移。
4. **与同步清单的一致性**：`check-vendored-pristine.mjs:40-47` 把 `Cargo.toml` 列入 `COMMON_ALLOWED`，本补丁不需要 `PATCH_ALLOWED` 条目，VENDORED.md 也未声称需要，二者不矛盾。
5. **新增文本的绝对断言**：`Cargo.toml:172-174` 与 `VENDORED.md:56-61` 无「必然 / 全部 / 一律」类不可证断言（「MSVC 下」「同仓库已用同名 allow」均可核）；「每次都冒」等措辞仅跟在已留 P5 的 VENDORED.md 段落，未新增。

## 记录不修

- `adlo/crates/fxtranslate/Cargo.toml:172-174` 与紧邻的既有块注释（`:164-168`）有语义重叠：块注释已说明「上游代码原样保留 / 改了无法整体覆盖 / 这里显式豁免」，新增注释再复述「这里按 lint 表豁免…影响整体覆盖」。可压缩为两行（保留 MSVC link.exe 成因 + 仓库先例），属纯风格精简。
- `adlo/crates/fxtranslate/Cargo.toml:174`「避免改动上游 src/ 影响整体覆盖」与 `VENDORED.md:61`「只在 Cargo.toml 豁免、不动上游 `src/`」为同一理由在两处各写一次（代码注释与 vendored 记录各取所需，不构成事实冲突）。
- `adlo/crates/fxtranslate/VENDORED.md:60`「与仓库 `src-tauri` / `adl-server` 的同名 allow 一致」：两处实际写在 `.rs` crate 级属性，这里是 manifest lint 表，位置不同、lint 名相同；如需更精确可写「同一 lint 的 crate 级 `#![allow]` 先例」。措辞问题，留 P5 一并处理。
- `adlo/crates/fxtranslate/VENDORED.md:58`「每次都冒出一条」、`:63`「验证：`cargo tauri dev`…不再出现」、`:8`「两个真实缺陷」、`:66-74` 未覆盖 `Cargo.toml:20-24` 的 `autolib/… = false` 下游适配——均为 R1 已记录的 P5 文档口径项，本轮不重复判需修复。
- 供 P5 参考：补丁 4 的可用性目前只有手动构建证据（`cargo build -p fxtranslate -v` 的 `--allow=linker_messages` 行），无 `dev:tauri` 全量复跑记录；R2 只读约束下不实跑构建。

## 结论

- 需修复项：0
- critical/high/medium/low：各 0。
