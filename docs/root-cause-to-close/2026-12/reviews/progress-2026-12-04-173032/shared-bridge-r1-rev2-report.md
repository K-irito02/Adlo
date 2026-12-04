## 范围

- scope：shared-bridge
- phase：r1
- rev：2（定向复核：只收「上一轮未关闭」与「本次修复引入的回归 / 契约错误」）
- 快照：`.review-diffs/manifest-rev2.md` + 全量 `*-rev2.diff`（未看增量、未复用 rev1 证据）
- 本轮文件（其余只读上下文）：
  - `adlo/frontend/src/shared/ipc/plugin.ts`（`PluginBridge.localSpecDoc`，`:214-225`）
  - `adlo/frontend/src/shared/ipc/__tests__/plugin-parity.test.ts:156-175`（本轮新增两条用例）
  - `adlo/frontend/src/httpBridge.ts:1365-1374`
  - `adlo/frontend/src/tauri-bridge/index.ts:75-76`
  - `adlo/frontend/src/mock/mock-plugin.ts:30-39`
  - `adlo/frontend/src/preview-bridge/index.ts:282-283`
- 只读核对上下文：`tauri-bridge/tauri-shared.ts:6-26`（`invokeIpc` 实参形状）、`kernel/errors.ts:3-16`（`IpcError.code` 为 `ErrorCode | string`）、`PluginsPanel.tsx:401-421`（消费端）、`PluginsPanel.test.tsx:60-63 / 935-989`（stubBridge 打桩）、`vitest.config.ts`（无 `clearMocks`/`restoreMocks`）、`test-setup.ts`、`scripts/review-report.mjs`。
- 未运行测试套件（简报 §1）；测试有效性用删除性推演。未启动 dev server / 浏览器，无端口占用、无后台进程。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- **F1（medium，「浏览器端 `localSpecDoc` 不伪造成功」无机械护栏）— 已关闭。**
  `plugin-parity.test.ts:156-166` 新增用例同时断言 http 与 mock：`expect(result.ok).toBe(false)` + `error.code === 'NOT_SUPPORTED'`，两者都是**公共入口**（`createHttpBridge({baseUrl}).plugin.localSpecDoc()`、`mockPlugin.localSpecDoc()`），不经过 stub。
  - 删除性推演 1：把 `httpBridge.ts:1367-1374` 改成 `localSpecDoc: async () => ({ ok: true, data: 'x' })` → 循环第一项在 `:161` `expect(result.ok).toBe(false)` 变红（`data` 为伪造路径时 `ok` 为 `true`）。
  - 删除性推演 2：把 `mock-plugin.ts:33-39` 改成 `async () => ({ ok: true, data: '' })` → 循环第二项在同一条断言变红。
  - 删除性推演 3（护栏是否真的覆盖 http 分支）：`createHttpBridge` 无构造期副作用（`HttpBridgeOptions` 里的 `ptyClient` / `workspaceEvents` 都是惰性 `??=`，见 `:801-815`），`localSpecDoc` 本体也不发请求；因此其它用例留下的 `fetch` stub 与其 `afterEach(vi.unstubAllGlobals)` 隔离**与该分支无关**，无需 stub 也会执行。若实现被改成走 `call()`，jsdom/Node 的真实 `fetch` 会打到 `127.0.0.1:9999` 并被 `call()` 捕获成 `NETWORK_ERROR`，`:163` 的 `NOT_SUPPORTED` 断言同样变红——方向正确。
  - 标题承诺「instead of a fake path」由 `ok === false` + code 共同兑现，无「只断言一半」。
- **F2（low，mock 复用 `notSupported()` 文案指向无效的「connect to ad-server」补救路径）— 已关闭。**
  `mock-plugin.ts:33-39` 已改为内联专属文案 `[mock] no host filesystem in the mock environment; open the spec on the desktop app`，不再出现 `connect to ad-server`（全仓 `connect to ad-server` 现仅剩 `:49` 的登记表诊断，属该助手自身语义）。
  事实核对：`:31-32` 注释称「本能力连上 ad-server 也不会变可用」成立——`preview-bridge/index.ts:282-283` 在 spread `preferHttpWhenReachable` **之后**把 `localSpecDoc` 显式覆盖为 `http.plugin.localSpecDoc`，可达/不可达都回 `NOT_SUPPORTED`，注释与实现一致。

## 新增发现

- 无。两条新增用例未引入回归 —— 逐项核过：

1. **`vi.mocked(invoke).mockResolvedValueOnce` 的顺序依赖**：`plugin-parity.test.ts` 全文只有 `:169`（本轮新增，localSpecDoc）与 `:196`（rev1 已有，injectContent）两处用到 `invoke`，都先排队一次再消费一次；`createTauriBridge()` 不调用 `invoke`（`tauri-bridge/index.ts:43-51` 只装配闭包，`createTauriWorkspaceBridge` / `createTauriFileSaveBridge` / `createPtyWsClient` 均惰性），所以排队值不会被构造期吃掉。`:169` 与 `:196` 各消费自己的值，无相互污染；用例顺序在文件内是 `:167` 先于 `:188`，两者都只看自己的 `result`，不存在「靠前一条的调用史让后一条变绿」。
2. **`toHaveBeenCalledWith('plugin_local_spec_doc', undefined)` 的实参形状**：`tauri-shared.ts:11` 是 `return await invoke<IpcResult<T>>(cmd, args)`，即显式两参调用（`args` 为 `undefined`，不是省略），与断言一致；同仓既有先例（`tauri-bridge/__tests__/bridge.test.ts:90/137/291`、`storage-parity.test.ts:166/170` 都是 `toHaveBeenCalledWith('<cmd>', undefined)`）证明该写法在本仓可命中。
3. **无新增注释断言**：rev2 新增注释（`plugin.ts:215-219`、`httpBridge.ts:1365-1366`、`tauri-bridge/index.ts:75`、`mock-plugin.ts:30-32`、`preview-bridge/index.ts:282`）均不含 `comment-claims.mjs:13-18` 的正则触发词；快照未生成 `claims-ack` 与本结论一致。
4. **四端接线未漂移**：接口 + tauri（`invokeIpc`）/ http（`NOT_SUPPORTED`）/ mock（`NOT_SUPPORTED` + 专属文案）/ preview（显式覆盖为 `http.plugin.localSpecDoc`，不在 `preferHttpWhenReachable` 的 fallback-first 分支），`plugin-parity.test.ts:21-27` 的键集穷尽用例继续兜住漏端。

## 记录不修

- **F2 的专属文案没有回归锁**：把 `mock-plugin.ts:33-39` 改回 `async () => notSupported()`，`:156-166` 的用例仍全绿（`code` 不变），故「文案不得把排查引向 connect ad-server」这一 F2 修复只有代码可读性、无机械护栏。与 F1 的待遇不对称；属可选加固（例如加一条 `expect(result.error.message).not.toContain('ad-server')`），不改变行为，按简报 §7 降噪不入主表。
- **preview 端没有直接的 `localSpecDoc` 用例**：`preview-bridge/index.ts:283` 是字面引用 `http.plugin.localSpecDoc`（同一函数对象），语义上已有 rev2 的 http 用例覆盖；若要在 `preview-bridge-index.test.ts` 补一条「preview.plugin.localSpecDoc 回 NOT_SUPPORTED」，属可选加固。
- **同文件两条 `mockResolvedValueOnce` 队列无 reset**：`vitest.config.ts` 未开 `clearMocks`，`afterEach` 只 `unstubAllGlobals`。当前证据下无假绿（每条用例都断言自己的 `result`），但若某条 tauri 用例将来不再调用 `invoke`，残留的排队值会串到下一条、把失败信息指向错误用例。rev1 已有该写法（`:196`），本轮只是多了第二个使用者；属存量测试卫生，建议下次给该文件加 `beforeEach(() => vi.mocked(invoke).mockReset())`。
- **`for … of` 合并断言两个实现**（`:160-165`）：失败信息不区分 http / mock，排查时需先看 `data` 形状。纯诊断可读性。
- `IpcErrorCode`（`shared/ipc/shared.ts`）仍缺 `NOT_SUPPORTED`，`IpcResult.error.code` 是 `ErrorCode | string`（`kernel/errors.ts:3-6`）故无类型漏洞；`httpBridge.ts:184` 已有 `NOT_SUPPORTED_CODE` 常量与多处使用者。这是 rev1 已记录的预存缺口，rev2 未扩大，仍建议随 P5 或独立事项统一补齐。
- 插件域现在多出第三种「浏览器不可用」能力（`localSpecDoc`），而 `docs/adr/0047-plugin-dual-end-consistency-exceptions.md:13` 仍写「登记**两处**显式一致性例外」，`SPEC.md §10` 为同一真源。属 `docs/**` 事实漂移，按简报 §1/§6 不在 R1/R2 范围，留给 P5（`domain-modeling`）同步，不据此判需修复。

## 结论

- 需修复项：0
- critical/high/medium/low：0 / 0 / 0 / 0
