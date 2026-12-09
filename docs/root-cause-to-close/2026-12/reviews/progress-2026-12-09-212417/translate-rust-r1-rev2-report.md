## 范围

- scope：translate-rust
- phase：r1
- rev：2
- 文件：`adlo/crates/fxtranslate/{VENDORED.md,src/gemm.rs,src/lib.rs}`、`adlo/crates/translate/{src/lib.rs,src/manifest.rs,src/translator.rs,src/bundled.rs,src/download.rs,tests/real_model.rs}`、`adlo/crates/server/src/handlers/translate.rs`、`adlo/.cargo/config.toml`、`adlo/scripts/check-vendored-pristine{,.test}.mjs`
- 需求真源：`docs/root-cause-to-close/2026-12/progress-2026-12-09-212417.md` 事项 1（运行时 SIMD 门禁）、事项 2（启用词法短表）
- 按 rev≥2 收敛规则复审：主表只收「上一轮主表 finding 未关闭」与「本次修复引入的回归 / 契约错误」。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- F1（medium，短表损坏路径只改措辞未落到实现）：已关闭。`translator.rs:351-413` 新增 `load_shortlist` + `validate_shortlist`：先按布局算 `(6 + wordToOffsetSize) * 8 + shortListsSize * 4 == bytes.len()`（`SHORTLIST_HEADER_U64` 由 `translator.rs:344` 定义），再要求各偏移单调不减且 `<= shortListsSize`；溢出均走 `checked_*`/`try_from` 返回 `Err`，失败 `tracing::warn!` 后返回 `None`，`build_engine`（`:335-339`）据此保留全词表引擎。布局与 `fxtranslate/src/shortlist.rs:9-16` 的 6×u64 头 + 偏移表 + 候选表一致；校验通过后 `from_bytes` 的每个索引都必然在界内（header ≥ 48、偏移 `(6+i)*8 ≤ len`、候选段 `sl_start + s*4 == len`），未发现 off-by-one。删除性推演：去掉校验后「截断」用例会在 `from_bytes` 越界 panic、「长度不符 / 偏移越界」用例会返回 `Some`，三条用例都会变红；校验失败路径返回 `None` 而非 panic（`shortlist_loader_rejects_*`，`translator.rs:565-589`）。文档同步改为「读取失败或格式不自洽（头部长度 / 偏移越界）」（`translator.rs:323-327`、`manifest.rs:244`），与实现逐句相符。
- F2（low，`gemm_threads` / `backend` 注释漂移）：已关闭。`gemm.rs:62-64` 改为 `0` = 「kernel unavailable (not compiled in, or the current CPU cannot execute it)」，与 `:66-68` 的 `!cpu_supports_kernel()` 分支一致；`gemm.rs:84-89` 首句改为「Reported from the compiled shim when the CPU can run it, otherwise from the build target」，并明确 `Reports the *build* kernel; runtime usability is cpu_supports_kernel`，与 `:90-102` 的硬编码回退一致。字面量 `"avx2"` / `"i8mm+neon64"` 与 `build.rs:62-84` 的 arch→flag 映射一致，且 `gemmology_simd` 只在该两 arch 置位（`build.rs:122-127`），不存在第三 arch 误报；scalar/wasm 两个 `mod imp` 也补齐了 `cpu_supports_kernel`（`gemm.rs:230-233`、`:403-407`），统一导出（`:459`）完整。
- F3（low，status 用例只断言存在性）：已关闭。`handlers/translate.rs:487-498` 改为 `assert_eq!(value["simdBackend"].as_str(), Some(adl_translate::simd_backend()))`：字段缺失时 `as_str()` 为 `None` 必然不等；字段接错来源（固定串 / 错内核名）在 `simd_backend()` 为 `"avx2"` 的机器上会红。字段来源见 `:119`。
- F4（low，VENDORED 同步步骤漏 `src/lib.rs` + ALLOWED 全局性）：已关闭。`VENDORED.md:40` 补丁 3 标题改为 `src/gemm.rs` + `src/lib.rs`，`:57-60` 同步步骤新增 `grep -n "gemm_available" src/lib.rs`，且「三处补丁」计数与补丁 1/2/3 一致（`:11`、`:26`、`:40`）。`check-vendored-pristine.mjs:46-51` 在 ALLOWED 扩项处写明「按 crate 相对路径匹配、不区分 crate；当前 vendored 名单里只有 fxtranslate；新增 vendored crate 时须改为按 crate 限定」，与 `vendored-crates.mjs:21`（仅 `adlo/crates/fxtranslate`）相符；新增用例 `check-vendored-pristine.test.mjs:44-49` 锁定 `src/gemm.rs` / `src/lib.rs` 为允许，并把原「扩展名识别」用例的 `src/lib.rs` 换成 `src/weights.rs`（`:32`），该用例仍然有效。

## 新增发现

- 无。本次修复未引入回归或契约错误；逐项核对：四个 `mod imp` 下 `PreparedB::new` 与 `cpu_supports_kernel` 的一致性由 `gemm.rs:465-471` 用例覆盖（wasm/标量两支分别恒为 `Some/true`、`None/false`）；短表测试临时目录按 pid + 原子序号隔离（`translator.rs:544-553`）；`PackPaths` / `ResolvedPack` 新增字段的所有构造点（manifest、translator、download、real_model）均已补齐，无编译面遗漏。

## 记录不修

- `crates/fxtranslate/tests/gemm_parity.rs:169-173`（不在本轮快照）注释「Sourced from the compiled shim … can't be faked from Rust」在旧 CPU 上被 `backend()` 的 Rust 字面量分支弱化；但 `REQUIRE_SIMD` 下所有 shape 都会被 `PreparedB::new` 跳过，`matches_scalar_across_shapes`（`:141-167`）仍会失败，不产生假绿，不重开该非本轮文件。
- 短表校验未覆盖 `firstNum` 是否在词表范围内、候选 id 是否小于词表大小（`Engine::argmax_restricted` 用 `logits[c]` 索引）；这两类损坏不属 F1 所述「头部长度 / 偏移越界」，行内注释已用括号限定范围，且真实文件在下载阶段过 sha256；留作后续可选的更严校验。
- `manifest.rs:237` `PackPaths` 结构体文档仍写「三个关键文件路径」（新增可选 `shortlist` 后未提及）；rev1 已记录为措辞优化，本轮不重开。
- `gemm.rs:93` 与 `VENDORED.md:50` 称其服务「构建期门禁（如 gemm_parity 的 REQUIRE_SIMD）」；`gemm_parity` 实际是测试期入口（`build.rs` 那半才是构建期）。属既有措辞，改动会扩大 vendored fork diff，本轮不重开。
- `build_engine` 的 `.with_shortlist` 接线本身没有直接用例（F1 建议的「真模型 + 损坏短表路径」用例未加）；现有 4 条用例锁住加载器，删掉 `validate_shortlist` 会变红，但删掉 `with_shortlist` 调用不会被发现。

## 结论

- 需修复项：0
- critical/high/medium/low：0 / 0 / 0 / 0
