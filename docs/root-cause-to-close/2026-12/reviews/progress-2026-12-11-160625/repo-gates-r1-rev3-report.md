## 范围

- scope：repo-gates
- phase：r1
- rev：3
- 文件：`adlo/scripts/vendored-crates.mjs`、`adlo/scripts/check-vendored-pristine.mjs`、`adlo/scripts/check-source-hygiene.mjs`、`adlo/scripts/check-unsafe-safety.mjs`
- 本轮 rev2→rev3 的实际改动只有 `vendored-crates.mjs:35-40` 的注释；另三个脚本与 rev1/rev2 逐字节相同。
- 只读复算：`cargo tree --workspace --depth 0 --exclude rust-pty`、`cargo tree -p rust-pty --depth 0`（在 `adlo/` 下）；读取 `Cargo.toml` 的 `members` / `[patch.crates-io]`、`check-rust-changed.mjs:187-219`。未启动 dev server / 浏览器 / CDP，未占用端口，未跑测试套件。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- rev2 F1（low，注释把「登记成 `--exclude`」的代价写成「每次门禁多一条告警」，漏掉按 crate 运行时的 lint 损失）：**已关闭**。逐句核对最终注释（`vendored-crates.mjs:35-40`）：
  1. 「非成员本来就不会被 `--workspace --all-targets` 选中」——成立：`adlo/Cargo.toml:3-31` 的 `members` 不含 `crates/rust-pty`；复跑 `cargo tree --workspace --depth 0 --exclude rust-pty` 输出 `warning: excluded package(s) rust-pty not found in workspace <adlo 路径>` 后正常列出成员根、退出码 0，说明它本来就不在 workspace 选择集里。
  2. 「登记成 vendored 包后，workspace 级 clippy 只会多一条 `excluded package(s) … not found in workspace` 告警」——成立且已收窄到 workspace 级：`check-rust-changed.mjs:201-203` 只在 `workspaceLevel || dirs.length === 0` 分支为 `vendoredPackages()` 追加 `--exclude`，实测 cargo 对该弃项只报警告（上条复算）。
  3. 「按 crate 运行时 `clippyArgs` 会把 `-p rust-pty` 一并跳过（丢掉当下可用的 lint）」——成立：`:205-211` 对命中目录取包名后 `if (vendoredPackages().includes(pkg)) continue`，args 只剩 `["clippy"]` 时 `:212-216` 打印 `clippy skipped`；当前未登记时该路径确实生成 `cargo clippy -p rust-pty --all-targets -- -D warnings`，且 `cargo tree -p rust-pty --depth 0` 可解析该包、`crates/rust-pty` 下无 `examples/` / `benches/` / 集成测试目录（`autotests = false`），即这条 lint 当下可用、不会因上游 tests 编译失败。
  - 结论句「故不登记」与两条代价（workspace 级告警成本、按 crate lint 损失）一致，不再把覆盖损失写成纯告警。

## 新增发现

- 无。rev3 只改注释措辞；`check-source-hygiene.mjs` / `check-unsafe-safety.mjs` / `check-vendored-pristine.mjs` 相对 rev1 无新改动，`vendored-crates.mjs` 的 `VENDORED_CRATES` / `VENDORED_PACKAGES` 数据未变，未发现修复引入的回归。

## 复核要点（非 finding）

- 语法与边界：`VENDORED_CRATES` 增项后 `isVendoredCratePath` 仍是「目录本身或 `/` 前缀」，不会误伤 `crates/rust-pty-fork` 之类同前缀兄弟目录（`vendored-crates.test.mjs:16-22` 口径不变）。
- `PATCH_ALLOWED` 与 `crates/rust-pty/VENDORED.md` 的补丁清单一致：补丁 1–2 为 `src/windows/conpty.rs`、`src/windows.rs`、`src/lib.rs`，补丁 3（`Cargo.toml` 删 `[dev-dependencies]`）落在 `COMMON_ALLOWED`；`check-vendored-pristine` 只比 git base（新增文件为 `A` 不计为改上游源码），登记本身不引入网络依赖。
- `check-source-hygiene` 的 vendored 豁免仍只覆盖 literal `\n`、debug 日志、legacy-compat 三条（`:283-291`、`:304-316`）；`U+FFFD` / mojibake / BOM（`:292-300`）与 debug-port（`:301-303`）在 guard 外，对每个文件照常生效，与 `:259-261` 的注释一致。
- `check-unsafe-safety` 的 vendored 豁免只作用于 `changedRustFiles` 过滤（`:118-125`），不改变其它判定；补丁新增 `unsafe` 由人工评审兜底（当前 `conpty.rs` 的补丁 `unsafe` 块均带 `// SAFETY:`，rev1 已核，本轮未变）。
- `isVendoredCratePath` 用的 `relative` 是仓库相对路径（`check-source-hygiene.mjs:247-248`），与 `VENDORED_CRATES` 的 `adlo/crates/...` 前缀一致，登记后确实命中。

## 记录不修

- 注释引用的告警文案是意译：cargo 实际输出用反引号包裹包名并附带工作区路径（`excluded package(s) rust-pty not found in workspace <adlo 路径>`），注释写成单引号且省略路径；不影响语义，可选。
- 上轮「记录不修」仍成立：vendored 豁免使补丁新增 `unsafe` 与 literal `\n` / debug 标签不进门禁（当前补丁 `unsafe` 均有 `// SAFETY:`）；`crates/rust-pty` 非成员，`cargo fmt --all` / `cargo clippy --workspace` 不覆盖它，与 `crates/fxtranslate` 的既有策略一致。
- `adlo/AGENTS.md` 的「在 `vendored-crates.mjs` 登记目录与包名」与本次「只登记目录、不登记包名」存在措辞级出入（包名登记的目的对非成员不适用，代码注释已说明理由）；属治理文档，留给 P5 同步。

## 结论

- 需修复项：0
- critical/high/medium/low：0 / 0 / 0 / 0
