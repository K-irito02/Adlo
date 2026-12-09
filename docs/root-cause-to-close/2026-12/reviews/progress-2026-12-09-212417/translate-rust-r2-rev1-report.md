## 范围

- scope：translate-rust
- phase：r2
- rev：1
- 文件：`adlo/.cargo/config.toml`、`adlo/crates/fxtranslate/VENDORED.md`、`adlo/crates/fxtranslate/src/gemm.rs`、`adlo/crates/fxtranslate/src/lib.rs`、`adlo/crates/server/src/handlers/translate.rs`、`adlo/crates/translate/src/{bundled,download,lib,manifest,translator}.rs`、`adlo/crates/translate/tests/real_model.rs`、`adlo/scripts/check-vendored-pristine{,.test}.mjs`
- 本轮只做 R2 清理项：死代码、冗余守卫、遗留诊断日志、投机抽象、空转/无效测试。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- 无上一轮主表 finding（R1 rev2 本 scope 为零）。本轮仅按 R2 清单独立复查，未发现回归或契约错误。

## 新增发现

- 无。

## 记录不修

- `fxtranslate/src/gemm.rs` 新增用例 `prepared_b_availability_matches_cpu_kernel_support` 与 `server` 的 `status_reports_the_active_gemm_backend` 均为「实现自我一致性」断言：在支持 AVX2 的机器上把 `PreparedB::new` 的 CPU 门禁删掉、或让 `simd_backend()` 恒返回 `"scalar"`，这两条仍为绿（前者只在无 AVX2 的机器才会因非法指令崩溃）。进程内无法模拟「CPU 不支持」，要变红只能注入可用性谓词——那正是 R2 要避免的投机抽象，故记录不修。
- `adlo/crates/translate/src/translator.rs` 的 `SHORTLIST_HEADER_U64` 与上游 `fxtranslate::shortlist::HEADER_U64` 重复同一布局常量（上游为私有 `const`）。注释已指向 `fxtranslate::shortlist` 模块文档，且校验逻辑本身不与上游解析重复（上游 `from_bytes` 会 panic，校验是必要的边界防护）；为减少 vendored 改动面不改上游可见性。
- `adlo/scripts/check-vendored-pristine.mjs` 把 `src/gemm.rs`、`src/lib.rs` 整文件加入 `ALLOWED`，会同时放过这两个文件内由 `cargo fmt --all` 造成的格式漂移（脚本本身的初衷）。这是脚本错误提示里明示的豁免路径，且当前 vendored 列表仅 `fxtranslate`，新增 crate 时的同名误放行风险已在注释中标注；不引入行级豁免以免扩大脚本范围。
- `gemm::gemm_threads()` / `gemm::prepared_bytes()` 无生产消费方（仅上游 `tests/gemm_parity.rs` 使用），属既有公开 API、不由本轮新增；且本轮给它们的只是 `cpu_supports_kernel()` 前置门禁，删 API 需改动 vendored 面，收益不足。
- `adl-translate::lib.rs` 直接在 crate 根新增自由函数 `simd_backend()`，未走「模块 + `pub use` 桶导出」样式；单行包装函数，属风格问题，不影响行为。
- 无自动化用例从公共入口断言「真实 `lex.*` 文件通过 `validate_shortlist` 并被 `build_engine → with_shortlist` 实际挂载」：`build_engine` 需要真模型（约 49.5 MB），`load_shortlist` 的 4 条用例只覆盖校验逻辑；删掉 `with_shortlist` 接线现有用例不会变红。该路径由开发者在进度文件记录的 A/B 实测覆盖，补测需真模型夹具，暂记录不修。

## 结论

- 需修复项：0
- critical/high/medium/low：各 0
