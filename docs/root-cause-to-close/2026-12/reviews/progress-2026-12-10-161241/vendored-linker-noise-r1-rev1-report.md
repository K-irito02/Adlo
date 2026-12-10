## 范围

- scope：vendored-linker-noise
- phase：r1
- rev：1
- owned 文件：`adlo/crates/fxtranslate/Cargo.toml`、`adlo/crates/fxtranslate/VENDORED.md`
- 只读上下文：`adlo/scripts/vendored-crates.mjs`、`adlo/scripts/check-vendored-pristine.mjs`（含 `.test.mjs`）、`adlo/.cargo/config.toml`、`adlo/crates/translate/Cargo.toml`、`adlo/Cargo.toml`（workspace members）、`adlo/src-tauri/src/main.rs`、`adlo/crates/server/src/bin/adl-server.rs`、`docs/root-cause-to-close/2026-12/progress-2026-12-10-161241.md`（仅作背景，不审文档事实）
- 本轮未实跑构建：`shell` 工具在本会话被拒绝，无法执行 `cargo build -p fxtranslate -v` 复核；结论基于源码 + 进度文件记录的 verbose 证据。建议主代理在门禁轮用 `cargo clean -p fxtranslate; cargo build -p fxtranslate -v` 复核 `--allow=linker_messages` 仍在该单元的 rustc 命令行上。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- 无上一轮 finding（首轮 R1）。

## 新增发现

- 无。

核对证据（用于支撑“无 finding”）：

1. **lint 能否作用到 cdylib**：能。`fxtranslate` 是 workspace 成员（`adlo/Cargo.toml:28`），Cargo 对每个包单元读取该包 `[lints]` 并以 `--allow=linker_messages` 附加到**该包的 rustc 调用**；`--crate-type rlib --crate-type cdylib` 出现在同一次调用里（progress 文件第 22 行原样记录了 `--crate-name fxtranslate … --crate-type rlib --crate-type cdylib … --allow=linker_messages`，exit=0）。`linker_messages` 由这次调用的链接阶段触发，故 allow 覆盖 DLL 链接噪声。同一 lint 的已知先例：`src-tauri/src/main.rs:5` 与 `crates/server/src/bin/adl-server.rs:1` 的 crate 级 allow。
2. **是否应改 src**：不应。给 `src/lib.rs` 加 `#![allow(linker_messages)]` 会新增一处上游源码补丁，须登记 `PATCH_ALLOWED` 并削弱“整体覆盖升级”能力；`Cargo.toml` 属 `COMMON_ALLOWED`（`check-vendored-pristine.mjs:40-47`，`check-vendored-pristine.test.mjs:40-45` 用用例锁定），且该文件早已承载同类下游适配（`missing_docs`、`unsafe_op_in_unsafe_fn` 与 `[lints.clippy]` 项）。选择 Cargo.toml 与既有结构一致。
3. **补丁登记完整性**：本补丁未改任何 `.rs/.cpp/.h`，不需要 `PATCH_ALLOWED` 条目；`PATCH_ALLOWED` 仍只需补丁 3 的两个文件（`:55-58`）。VENDORED.md 的“四处补丁”与补丁 1–4 一一对应；grep 清单为 5 条是因为补丁 3 覆盖 `src/gemm.rs` + `src/lib.rs` 两个文件，不是计数漂移。
4. **与门禁脚本的交互**：`check-comment-claims.mjs:133,140` 跳过 vendored 路径与 `.md`，新增 Cargo.toml 注释不触发断言门禁（本轮也无 `claims-ack-r1-rev1.md`，符合预期）。`cargo:clippy`（`adlo/package.json:91`）带 `-- -D warnings`，但 clippy 走 `--emit=metadata` 不链接，`linker_messages` 不会在门禁触发；该 lint 本身仍为 warn 级，allow 不会把错误降级（link 失败仍由 `error:` 路径失败）。
5. **双端/运行期**：纯 Rust 构建配置，无 IPC、无前端/mock 影响；`linker_messages` 只影响构建日志。
6. **既有注释与事实**：Cargo.toml 新增注释中“同仓库 src-tauri 与 adl-server 已用同名 allow 处理”与源码一致（两处均存在）；“避免改动上游 src/ 影响整体覆盖”与实际 diff（仅 Cargo.toml/VENDORED.md）一致。

## 记录不修

- `VENDORED.md:58`“`dev:tauri` 构建**每次都**冒出一条 warning”是绝对化措辞：progress 第 16 行记载只有 `build-stage-sidecar.ps1:66` 设 `-C target-feature=+crt-static` 导致全量重编/重链接时才出现；未重链接的构建不会冒。文档措辞，留 P5。
- `VENDORED.md:63`“验证：`cargo tauri dev`（或 `dev:tauri`）构建日志不再出现该 warning”读作已完成验证，但本轮可查证据是 `cargo build -p fxtranslate -v`（progress 第 21–22 行），未见完整 `dev:tauri` 复跑记录。属文档证据口径，留 P5（改写为“复核方法”或补记实跑方式）。
- `VENDORED.md:8`“上游 0.5.0 在 Windows / MSVC 上有**两个**真实缺陷”与现有 4 个补丁的计数口径不一致（补丁 3 是运行时 CPU 门禁、补丁 4 是链接噪声，均非“SIMD 静默失效”缺陷）。该句为 pre-existing，本次新增补丁 4 后更易误读，留 P5 统一口径。
- `VENDORED.md` 同步清单（`:66-74`）只覆盖 4 个补丁的 grep，未覆盖 Cargo.toml 既有的 `autolib/autobins/autoexamples/autotests/autobenches = false` 下游适配（`Cargo.toml:20-24`）；整体覆盖 tarball 后漏改会让 `cargo clippy --all-targets` 拉进上游 examples/tests 失败（`vendored-crates.mjs:26-32` 说明该排除的必要性）。pre-existing 文档缺口，留 P5。
- 有据保留：`linker_messages = "allow"` 会连带吞掉本 crate cdylib 链接时真实的 link.exe stdout 通告。判据：该 cdylib 在本仓库无消费方（全仓 grep `fxtranslate.dll/.so/.dylib` 仅 `VENDORED.md:57` 一处；上游 `Cargo.toml.orig:15-18` 亦说明 native 构建无人链接它），且与 `src-tauri` / `adl-server` 既有做法同构，grilling 已定 A1。保留不改。

## 结论

- 需修复项：0
- critical/high/medium/low：各 0。
