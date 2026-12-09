## 范围

- scope：plugin-contract
- phase：r2
- rev：4
- 文件：`shared/ipc/plugin.ts`、`shared/ipc/translate.ts`、`shared/ipc/__tests__/plugin-parity.test.ts`、`shared/ipc/__tests__/plugin-capability.test.ts`、`httpBridge.ts`、`mock/mock-plugin.ts`、`mock/mock-translate.ts`、`preview-bridge/index.ts`、`tauri-bridge/index.ts`、`app/stores/StoreState.ts`、`app/stores/actions/pluginActions.ts`、`app/stores/actions/__tests__/pluginActions.test.ts`
- 审查类型：R2 rev4 定向复核。主表只收「上轮 finding 未关闭」与「本轮修复引入的回归 / 契约错误」。
- 取证方式：工作区源码绝对路径读取 + 全仓 `grep` 零消费核实 + `.review-diffs/*-rev4.diff` 对照。未跑测试/门禁/`git diff`，未启动 dev server 或浏览器（无占用端口，无后台进程）。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- **F1（`TranslateStatus` 注释称 `progress`「无前端读取点」失实，并与同文件 `:81` 自相矛盾）→ 已关闭**。`translate.ts:60-62` 现为「首启向导只读 `packs` 里的 `installed` / `totalSize`；翻译面板经插件总线读 `progress` 判断「是否正在下载」。`engineReady` 当前无消费方，保留是为了让 TS 类型与后端响应形状一致。」逐句核验：
  - **「首启向导只读 `packs` 里的 `installed` / `totalSize`」为真**：`FirstRunProvisioningWizard.tsx:729` 调 `bridge.status()`，`:733-739` 只从 `result.data.packs` 取 `installed` / `totalSize`，全程不碰 `progress` / `engineReady`。
  - **「翻译面板经插件总线读 `progress` 判断『是否正在下载』」为真且链路描述准确**：面板 `index.html:399/410` 的 `call()` 走 `window.parent.postMessage({ kind: 'request', … })`；宿主侧 `PluginSandbox.tsx:69-70` 把 `status` 交给 `PluginBusHost`，`plugin-bus.ts:256-265` 的 `translate.status` 分支以 `(data) => data` 原样转发；面板 `index.html:506` 取 `data = await call('translate.status', {})`、`:513` `progress: data?.progress ?? null`、`:494` `else if (state.progress) { modelState.textContent = text.modelDownloading; }` —— 确为「经插件总线」读 `progress`，且只判真值（是否 `null`）决定文案。
  - **「`engineReady` 当前无消费方」为真**：`grep '\.engineReady|engineReady\s*[!=?&|]'` 于 `adlo/frontend/src` 生产代码零命中；全仓 `engineReady` 命中仅限 `mock-translate.ts:9/15` 的 mock 构造、`translate.ts:61/67` 的注释与声明、`handlers/translate.rs:115` 的后端写入、`crates/server/tests/translate.rs:23` 的后端断言、`FirstRunProvisioningWizard.test.tsx:233/784/857/901` 的测试 fixture。前端无任何读取点。
  - **不再自相矛盾**：`:81` 的「期间可轮询 `status` 读 `progress`」与新的 `:60-61` 结论一致（都承认 `progress` 有消费方），本轮矛盾已消除。
  - **`TranslateProgress` 明细字段表述保持正确**：`:46-47` 仍写「明细字段（`done` / `total` / `current` / `fraction`）当前无前端读取点」，与「面板只判 `progress` 真值」并不冲突——面板不读任何子字段，`grep '\.fraction'` / `\.done` / `\.current` 于翻译链路零命中；`progress?.total` 唯一命中 `UpdateNotificationCard.tsx:37` 属更新域的 `appUpdateProgress`，与 `TranslateProgress` 无关。

## 新增发现

- 无。本轮为纯注释措辞修正，未改实现、未改类型、未增删导出。

## 记录不修

- **不建议为消除「零读取」而删除字段**：本仓明文要求 TS 形状镜像 Rust 序列化形状——`docs/development/adding-an-ipc-domain.md:77`「改了 Rust 序列化字段，没同步 TS 形状 → 运行时 `undefined`（契约测试可拦）」；`engineReady` 等字段是后端 serde 结构的直镜像（`handlers/translate.rs:113-118`），前端零读取本身不影响行为。本轮继续采用「保留字段 + 准确注释」的处置，方向一致。
- **`TranslateStatus` 仍未镜像后端 `source` 字段（pre-existing，非本轮引入）**：后端 `handlers/translate.rs:98/117` 返回 `source`（`mirrorBase` / `allowDefaultFallback` / `order`），TS `TranslateStatus`（`translate.ts:64-69`）没有它，前端亦零读取。故注释里的「保留以镜像后端响应形状」对上文所列字段成立、对整个响应形状并不完整。补齐属新能力、删除属改后端契约，均超出清理轮范围，登记给 P5 / 后续能力票。
- **`/translate/purge` 路由仍无客户端（跨 scope，交 plugin-backend）**：`crates/server/src/router.rs:62` 注册、`handlers/translate.rs:377-384` 实现、`crates/server/tests/translate.rs:243/257` 自测仍在；前端最后一个调用方（`httpBridge.purgePluginData`）已在 rev2 删除，卸载时的模型清理实际由 `handlers/plugin.rs:220` 的 `purge_translate_data` 内部完成。文件不属本 scope，只登记不产出 finding；请主代理转交，或补「供外部/诊断调用」注释。
- **本轮未引入新的失效注释 / 死代码 / 未使用 import**：`*-rev4.diff` 中 `httpBridge.ts` 与 `mock/mock-plugin.ts` 无新增行；`translate.ts` 仅 `:53-56` 注释块措辞变更（rev4 diff 的 `+` 行即新文案）；`mock/mock-translate.ts` 仍为三方法且 `satisfies TranslateBridge` 成立；`plugin.ts` 的 `builtin` / `installedAt` / `ActivationReport` / `InjectionReport.tabId` 注释未再变动（rev3 已核实通过）。
- **`recordConsent` / `reconsent` 全仓仍零残留**：`grep 'recordConsent|reconsent|recordPluginConsent|PluginConsent'` 于 `adlo/frontend/src` 无命中。
- **`pluginActions.ts` 的 15 处 `@reads` 复审无回归**：与各函数体一致（`setPluginStatus:128` / `setPluginGrants:150` 为「无」）。
- **`httpBridge.ts:1137-1141` 的 `onFileChanged` 日志**为 pre-existing、属 workspace 域，本轮未改，继续留给对应 scope。

## 结论

- 需修复项：0
- critical/high/medium/low：0 / 0 / 0 / 0
