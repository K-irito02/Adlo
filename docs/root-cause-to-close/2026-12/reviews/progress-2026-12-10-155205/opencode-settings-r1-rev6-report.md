## 范围

- scope：opencode-settings
- phase：r1
- rev：6
- 审查文件（`manifest-r1-rev6.md` 的 opencode-settings 归属，18 个）：`features/opencode/OpencodeSettings.tsx`、`OpencodeSettings.test.tsx`、`__tests__/opencodeVersionBridge.test.ts`、`__tests__/OpencodeSourceSummaryCard.test.tsx`、`features/opencode/opencodeVersionBridge.ts`、`components/settings/settingsSearchIndex.ts`、`stores/slices/uiSliceTypes.ts`、`i18n/{zh-CN,en-US}/opencode.ts`、`shared/ipc/opencode.ts`、`shared/settings-reset/*`、`mock/mock-opencode.ts`、`tauri-bridge/tauri-opencode.ts`、`httpBridge.ts`、`environment/FirstRunProvisioningWizard.test.tsx`、`storage-settings/__tests__/ToolPathsBlock.test.tsx`。
- 本轮 rev6 实际改动只有 2 个文件（其余 16 个与 rev5 逐字节相同，diff 尺寸一致，沿用已关闭结论）：`features/opencode/opencodeVersionBridge.ts`（两处注释重写）、`__tests__/opencodeVersionBridge.test.ts`（新增 prefetch 回归用例）。代码逻辑（代际守卫、patch 写回）与 rev5 一致，未改。
- 只读上下文（非本 scope，不产出 finding）：`features/harness/harnessVersionOps.ts`（`nextLoadGeneration` / `applySnapshotIfLatest` / `getHarnessVersionOpsStore` 语义）、`features/harness/harnessVersionBridge.ts`（快照类型）、`components/settings/SettingsPanel.tsx:59`、`features/environment/FirstRunProvisioningWizard.tsx:579-580`、`OpencodeSettings.tsx:261-262/:353`（prefetch / reset / patch 的生产调用点）。
- 需求真源：`docs/root-cause-to-close/2026-12/progress-2026-12-10-155205.md` 事项 5。
- 本会话未启动 dev server / 浏览器 / headless Chrome，未运行任何测试套件（按简报 §1 走删除性推演）；无端口占用。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- **F1（low，`prefetch` 的 epoch 守卫无回归保护）→ 已关闭。**
  - 用例存在且从公共入口进入：`__tests__/opencodeVersionBridge.test.ts:138-157`「reset 之后在途的旧 prefetch 不得把缓存写回来」。`makeBridge()` 的 `raw` 挂到 `window.digitalLife.opencode`（`:140`），`raw.getSourceStatus` 卡在 gate（`:145-148`），`prefetchOpencodeSnapshot()`（`:150`）在 gate 未放行时启动，随后 `resetOpencodeSnapshotCache()`（`:151`）→ `release()` → `await prefetch` → 断言 `peekOpencodeSource()` 为 `null`（`:155`）。断言对象是模块缓存真值，不是内部字段或私有方法。
  - 时序成立：`prefetch` 的 `const epoch = cacheEpoch`（实现 `:103`）在 IIFE 首个 `await` 之前同步执行，因此捕获的是 reset 之前的代际；`beforeEach`（用例 `:13-15`）已清空缓存，`prefetch` 不会被 `cachedSnapshot !== null` 提前 return。
  - 删除性推演成立：删掉 `opencodeVersionBridge.ts:110` 的 `&& epoch === cacheEpoch` 后，旧 `sourceStatus()` 会在 reset 之后写回 `cachedSnapshot`，`:155` 的 `toBeNull()` 变红；删掉 `:133` 的 `cacheEpoch += 1`（守卫仍在）时代际相等，同样写回 → 同样变红。即该用例同时钉住「prefetch 守卫」与「reset 推进代际」两个方向，与 F1 的诉求一致。
- **F2（low，`cacheEpoch` 注释漏 prefetch/reset、`patch` 注释方向写反）→ 已关闭（实质问题）。**
  - `cacheEpoch` 注释（`opencodeVersionBridge.ts:66-71`）已改写为「本地写入（会话库开关）与 `reset` 各调用一次代际自增，并直接改写/清空缓存」，补上了 rev5 漏掉的 reset；受守卫入口也补到 `load` / `loadFast` / `prefetchOpencodeSnapshot` 三处，与实际代码逐处相符（`:110`、`:279`、`:307` 均有代际比较）。「直接改写/清空缓存」对应 patch 的 `cachedSnapshot = { ...cachedSnapshot!, sourceExtra }`（`:156`）与 reset 的 `cachedSnapshot = null`（`:131`），无过度承诺。
  - `patchOpencodeIsolatedSessionDb` 注释（`:141-148`）方向已改正为「仍在途的旧读落定时因代际不匹配被跳过；版本卡 ops 快照用新代际写回，后落地的旧代际写回会被 `applySnapshotIfLatest` 丢弃」。核对 `harnessVersionOps.ts:77-101`：`nextLoadGeneration()` 先自增再传入，`applySnapshotIfLatest` 仅在 `generation === loadGeneration` 时发布，故后落地的旧代际确被丢弃；描述与实现一致（rev5 的「先落地」错误表述已不存在）。
  - 附带核对：`patch` 新增的 ops 写回（`:157-164`）与 rev5 相同，`getHarnessVersionOpsStore('opencode')` 与适配器 `opsKey: 'opencode'`（`:233`）同键，ops 写回对象取当前 `ops` 快照而非旧闭包值，未见把旧读数写回的问题；本轮未改该逻辑，不构成回归。

## 新增发现

- 无。

## 记录不修

- `cacheEpoch` 注释仍以「`load` / `loadFast` / `prefetchOpencodeSnapshot`」枚举受守卫入口，简报 §5.8 建议的「不枚举、指向定义处」未被采纳。当前枚举与代码完全一致（不构成错误注释），故不入主表；但它已连续两轮随实现同步（rev5 补 `load`/`loadFast`、rev6 补 `prefetch`），后续再加读取入口仍需改注释，可在下次顺手收成「任一更早发起的读取」表述。
- 新用例 `:156` 的 `delete window.digitalLife` 放在断言之后，断言失败时会残留全局；同文件其余用例不读该全局，无实际串扰，属可选加固（`afterEach` 清理）。
- `prefetch` 的正向路径（缓存为空 + 读取全部成功 → 写入 `cachedSnapshot` / `writePersistedMode`）仍无用例，本条负向用例在「prefetch 完全不再写缓存」时也会通过；F1 要求的「删除修复即变红」已满足，正向兜底属可选补强。
- `load` 的 `lastSource`（`:265`）与 `writePersistedMode`（`:266`）仍在代际守卫外，仅 reset/在途 load 的窄竞态下会把来源偏好写回 localStorage（下一次 load 自愈）；rev4 前既有写法，rev5 已记录，本轮未改动，维持不修。

## 结论

- 需修复项：0
- critical/high/medium/low：0 / 0 / 0 / 0
