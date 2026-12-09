## 范围

- scope：translate-ipc-ui
- phase：r1
- rev：2
- 文件：`FirstRunProvisioningWizard.tsx(.test.tsx)`、`firstRunProvisioning.css`、`i18n/{zh-CN,en-US}/environment.ts`、`mock/mock-translate.ts`、`shared/ipc/translate.ts`、`styles/first-run-compat.test.ts`（只看 `*-r1-rev2.diff`）
- 跨处只读参考（不作 owner finding）：`packages/builtin-plugins/translate/panel/index.html`（translate-plugin 归属）、`crates/translate/src/lib.rs`、`crates/fxtranslate/src/{lib.rs,gemm.rs}`、`crates/server/src/handlers/translate.rs`、`crates/fxtranslate/Cargo.toml`（feature 默认值）
- 未启动任何服务 / 端口，未跑测试套件。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- F1 `TranslateStatus` 概述漏 `simdBackend`：**已关闭**。`shared/ipc/translate.ts:57-63` 的接口概述已补「首启向导读 `packs` 里的 `installed` / `totalSize`，并读顶层 `simdBackend` 判断是否提示兼容模式」，与消费点 `FirstRunProvisioningWizard.tsx:749`（写入 state）和 `:1092`（条件渲染）一致；字段注释 `:68-75` 同步存在，未复述读取清单以外的新事实。
- F2 兼容提示把 scalar 窄化为「仅缺 AVX2」：**已关闭**。三处均改为宽口径且与后端语义对齐：
  - 向导 state 注释 `FirstRunProvisioningWizard.tsx:720`：「`"scalar"` 表示没有可用的 SIMD 内核（构建未含或 CPU 缺少所需指令集）」，与 `crates/translate/src/lib.rs:42-49` 的 `simd_backend()`（`gemm_available()` 为假 → `"scalar"`）及 `gemm.rs` 的 `cpu_supports_kernel()`（x86_64 查 `avx2`、aarch64 查 `i8mm`、其余架构假）一致。
  - `i18n/zh-CN/environment.ts:146-147` 与 `i18n/en-US/environment.ts:152-153` 改为「未能启用 SIMD 加速（如 CPU 不支持 AVX2 指令集）」，两语言语义与句式同步，未出现「不支持 AVX2 指令集」的绝对归因残留（全仓检索确认旧文案已归零）。
  - 测试未依赖旧文案：仅断言 `textContent === 'firstRunTranslateModelCompatHint'`（`FirstRunProvisioningWizard.test.tsx:868`），两个语言包各一份 key、无孤儿（`firstRunTranslateModelCompatHint` 仅向导一处消费）。
  - 面板文案作为跨处一致性参考：`panel/index.html:386-387`（zh）与 `:409` 附近（en）与向导两语言逐字一致；不改动其归属结论。

## 新增发现

- 无。rev2 相对 rev1 的实质改动仅 `TranslateStatus` 概述段、向导 state 注释、两语言文案（键盘 diff 对比 rev1/rev2 快照确认其余文件同一 rev 内容未变），未引入新的契约、行为或文案回归。

## 记录不修

- 「速度明显较慢 / noticeably slower」是定性比较而非 brief §8 列举的绝对措辞，上游 `fxtranslate::gemm_available` 的文档同样表述为「still works, but is slower」；标量 vs SIMD 的定量差距进度文件未测，故保留定性措辞（rev1 已存在，非本次新增）。
- 文案把原因归到「当前设备」：「构建未含加速内核」一支只出现在非默认 feature 的开发构建；`crates/fxtranslate/Cargo.toml` 的 `default = ["fast"]`（含 `gemmology`）为发布构建默认，Windows x64 发布物上 `"scalar"` 由 CPU 决定，故设备归因对发布形态成立；类型注释保留「构建未含 / CPU 缺指令集」两支是契约层面的准确描述。
- `mock/mock-translate.ts:17` 返回 `simdBackend: 'unavailable'`（后端不会产出的值）：类型为 `string`，不满足 `=== 'scalar'`，浏览器 mock 下不会误报；rev1 已记录保留，本轮未改。
- 向导用例标题「CPU 无 AVX2 时提示翻译将以兼容模式运行」以 `simdBackend: 'scalar'` 作为触发条件，未直接证明 CPU 条件；标题是场景简称，断言对象（提示块渲染的是兼容模式文案）删掉修复块即变红，rev1 已接受且本轮未改动，若要更精确可改为「simdBackend 为 scalar 时…」（可选优化）。
- `mock/mock-translate.ts:9` 的文档摘要只提 `engineReady: false` 与空语言对，未列 `simdBackend`；该段不是穷举声明，不构成与实现漂移。
- `result.data.simdBackend ?? null`（`FirstRunProvisioningWizard.tsx:749`）：字段类型为必填 `string`，`??` 仅兜底 dev 环境连到旧 `adl-server` 时的缺失响应；`null` 不触发提示。

## 结论

- 需修复项：0
- critical/high/medium/low：0 / 0 / 0 / 0
