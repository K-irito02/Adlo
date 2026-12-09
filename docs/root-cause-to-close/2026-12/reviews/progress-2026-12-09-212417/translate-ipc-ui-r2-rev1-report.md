## 范围

- scope：translate-ipc-ui
- phase：r2
- rev：1
- 文件（只读 `*-r2-rev1.diff`）：`app/features/environment/FirstRunProvisioningWizard.tsx` / `FirstRunProvisioningWizard.test.tsx` / `firstRunProvisioning.css`、`app/i18n/{zh-CN,en-US}/environment.ts`、`mock/mock-translate.ts`、`shared/ipc/translate.ts`、`styles/first-run-compat.test.ts`
- 跨处只读参考（不作 owner finding）：`packages/builtin-plugins/translate/panel/index.html`（translate-plugin 归属）、`crates/{translate,fxtranslate,server}` 的 `simd_backend`/`gemm_available`/status handler、`httpBridge.ts`、`preview-bridge/index.ts`、`tauri-bridge/`、`styles/regions/harness-version.css`
- 未启动服务 / 端口，未跑测试套件；结论中的删除性推演均为读代码推演 + `src/styles/testing/cssRules.ts` 解析口径核对。
- 需求真源：`docs/root-cause-to-close/2026-12/progress-2026-12-09-212417.md` 事项 1（scalar 回退 + 两处提示）与事项 4（蓝底直角、强制开关已恢复）。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- 无上一轮 finding（R1 rev2 结论为「需修复项：0」）。
- 复核 R1 rev2 的「记录不修」项仍成立：`engineReady` 无消费方属既有字段（非本轮引入）；`mock` 的 `'unavailable'`、`result.data.simdBackend ?? null`、向导用例标题口径、颜色为「用户显式要求」均与本轮代码一致，本轮未见由修复引入的回归。

## 新增发现

- 无。

## 本轮专项结论（R2 聚焦项）

1. **死代码 / 四端**：`simdBackend` 的生产方为 `crates/server/src/handlers/translate.rs:119`（值来自 `adl_translate::simd_backend()`），TS 契约为 `shared/ipc/translate.ts:75`（必填 `string`），消费方为向导 `FirstRunProvisioningWizard.tsx:1092` 与插件面板 `panel/index.html:541`。四端实现齐备：HTTP 端 `httpBridge.ts:1455-1465` 原样透传响应；Tauri 端经 `...http` 继承；Preview 端 `preferHttpWhenReachable(http.translate, mock.translate)`（`preview-bridge/index.ts:328-332`）；Mock 端 `mock/mock-translate.ts:17`。字段非死代码。`engineReady` 仅后端与测试产出、前端零读取（`grep engineReady` 仅命中定义、mock 与测试 fixture），属本轮之前既有字段，注释已声明「保留以镜像后端形状」，按既有结论记录不修。
2. **重复实现**：向导 `model.simdBackend === 'scalar'`（`FirstRunProvisioningWizard.tsx:1092`）与面板 `data?.simdBackend !== 'scalar'`（`panel/index.html:541`）是同一条件的两种写法。面板是 opaque-origin 独立文档（自带 `:root` token 与内联脚本，不经前端打包器），前端 TS 侧当前仅向导一个消费方，不存在可共享且不引入新抽象层的落点；`'scalar'` 的语义在 `shared/ipc/translate.ts:68-75` 有契约级说明，后端 `crates/translate/src/lib.rs:47-49` 为唯一生产源。记录理由，不新增共享常量/helper。
3. **遗留诊断与临时样式**：本轮 diff 内无 `console.*` / `[DBG]` / `TODO` / `FORCE_COMPAT*` 残留（全仓检索 `FORCE_COMPAT` 零命中）；`.adl-fr-optional__compat` 唯一消费者为向导提示块，`.adl-fr-optional__progress`、`.adl-fr-optional__hint--small` 无任何 CSS 定义与渲染点（仅测试断言其不存在），无死 CSS。
4. **防御与取值**：`?? null` 仅在响应缺字段（陈旧 adl-server / 旧桥）时兜底，`null` 不满足 `=== 'scalar'` 不会误提示，属 IPC 边界的正当防御；`mock` 的 `'unavailable'` 不在真实取值集合内但同样不触发提示，且 mock 无引擎时给 `'scalar'` 反而会让「翻译仍可使用」的提示失真，保留更合理。
5. **测试有效性**：`first-run-compat.test.ts` 无恒真断言——规则缺失时 `ruleBody` 返回 `null`，`not.toBeNull()` 即红；删 `border-radius: 0`、删深色覆盖、改任一声明字符串都会让对应 `toContain` 红。向导侧：删提示块 → `findByTestId` 超时红；去掉/反转 `=== 'scalar'` → 同一次 phase-done 提交里提示块会无条件出现，布局用例 `FirstRunProvisioningWizard.test.tsx:834` 的 absence 断言即红（该块与提示在同一 JSX 子树，不依赖 status 异步落定）。

## 记录不修

- `engineReady`（`shared/ipc/translate.ts:62,67`）无前端消费方：非本轮引入，注释已声明为镜像后端响应形状的契约字段（brief §5.10 例外：TS 类型直镜像 Rust serde 形状）。
- `mock/mock-translate.ts:17` 的 `simdBackend: 'unavailable'`：值不在后端产出集合（`'avx2'`/`'i8mm+neon64'`/`'wasm-simd128'`/`'scalar'`），但类型为 `string`、不满足 `=== 'scalar'`，浏览器 mock 下不会误报兼容模式；mock 摘要注释未列该字段不构成穷举声明。R1 rev2 已记录保留，本轮复核仍成立。
- `FirstRunProvisioningWizard.tsx:749` 的 `?? null`：仅在 dev 连到旧 `adl-server`（缺字段）时兜底，无测试覆盖但不会造成误提示；与同函数既有 `pack?.totalSize ?? 0` 的边界写法一致，属 IPC 边界校验。
- 同一「压暗蓝 + accent 8% 底」公式分处声明：`styles/regions/harness-version.css:26-39,464`（`--harness-note-fg` + 8% 底）与 `firstRunProvisioning.css:308-324`（`--adl-fr-compat-fg` + 8% 底）逐值一致（72%/62% 与 8%），注释已标明来源；提升为公共 token 属设计系统层变更，超出本修复范围（纯样式/可选优化）。
- `.adl-fr-optional__compat`（`firstRunProvisioning.css:308-320`）重复声明了与 `.adl-fr-optional__hint`（`:299-304`）相同的 `margin: 0; font-size: 11px; line-height: 1.5`：纯样式重复，规则自身可独立生效（去掉基类不影响外观），无行为风险。
- 向导用例标题「CPU 无 AVX2 时提示翻译将以兼容模式运行」（`FirstRunProvisioningWizard.test.tsx:837`）以 `simdBackend: 'scalar'` 作为输入：标题是场景简称，断言锁住的是「提示块渲染兼容模式文案」，R1 rev2 已接受，本轮未改动。
- `first-run-compat.test.ts:2-4` 头部注释「四处契约」为当前 4 条断言的计数：现时准确，但属会随用例增减漂移的计数写法，建议下次触碰该文件时改为指向用例本身（纯注释风格，不改变行为）。
- `FirstRunProvisioningWizard.tsx:731-737` 的 `if (!bridge) return;` 与「旧宿主 / 浏览器模式的旧桥」注释：本轮未改动；`window.digitalLife?.<domain>` 是本仓桥接边界既有写法（同文件 `:568` 同样处理 env 域），按既有边界模式保留。

## 结论

- 需修复项：0
- critical/high/medium/low：0 / 0 / 0 / 0
