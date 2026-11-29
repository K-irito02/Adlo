# harness-card — R1 rev3 定向复审报告

## 范围

- scope：`harness-card`；本轮只核对 rev2 主表 2 条 low 的关闭与回归。
- 只读审查：未改源码/配置/测试；未运行 git、测试、门禁；未启动服务（无端口）。
- 证据来源：`harnessVersionOps.ts:160-194`、`harnessVersionOps.test.ts:27-71`；并回读 `maybeDispose`（`:57-66`）与 `getRowError`（`:131-149`）确认生产实现未随本轮改动。
- 方法：删除性推演（不实跑 vitest）。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

1. **rev2-F1（`getHarnessVersionOpsStore` 注释与共享语义相反）— 已关闭。** `harnessVersionOps.ts:181` 现为「不同 `opsKey` 隔离，同一 `opsKey` 的多个桥实例共享（重挂恢复依赖此语义）」，与实现一致：store 只按解析后的键索引（`:182-189`），`resolveHarnessVersionOpsKey` 对同一 `opsKey` 的任意桥对象返回同一字符串（`:167-179`），而生产适配器声明固定 `opsKey`（dsh/opencode）。无绝对断言超标或不可证措辞。
2. **rev2-F2（回收契约无测试锁）— 已关闭。** `harnessVersionOps.test.ts:40-54` 已改名并同时锁定两半：
   - 有行内错误、无订阅者、空闲 → `getHarnessVersionOpsStore('ops-row-error')` 必须是**同一实例**（`:47`）且错误可读回（`:48`）；
   - `clearRowError` 后（空闲且无错误）→ 重取必须是**新实例**（`:52`），并断言新实例无该错误（`:53`）。
   删除性推演：移除 `maybeDispose` 的调用（或让条件恒假）→ `:52` 的 `not.toBe(store)` 失败；把回收改回「空闲即删」→ `:47` 的 `toBe(store)` 失败。两条断言分别覆盖回收与保留，标题「keeps row errors without subscribers and disposes only when idle and clean」与断言一致。
3. **回归检查 — 无。** 本轮生产代码只改了该处注释；`maybeDispose` 条件、代际逻辑（`nextLoadGeneration` / `applySnapshotIfLatest`）、`getRowError` 自有属性读取、`run` 的 `rowKey: string | null` 与 slot 传 `null` 均与 rev2 一致，未发现行为变化。
4. **测试副作用检查 — 无实质影响。** 该用例结束后 `stores` 中残留一个无订阅、无错误的 `ops-row-error` 新实例（回收只在退订/降 busy/清错误/重置时触发），属测试进程内的固定键孤立对象；不与其他用例的键（`ops-generation` / `ops-prototype` / 卡片用例的 transient 键与专用 opsKey）冲突，不影响断言或生产行为。

## 新增发现

无。

## 记录不修

以下均为 rev1/rev2 已记录、本轮未触及的存量项，维持原判断：

- `describeHarnessVersionError` 的 `CANCELLED` 分支从唯一消费方不可达（`run` 先过滤 `cancelled`）。
- `harnessVersionUpdateNotice.ts:14` 「格式不合法返回 null」对 `''` / `'1..2'` 不成立（候选受真值守卫，不可达）。
- `HarnessVersionOpsSnapshot` 仅模块内使用却导出；`useHarnessVersionData.ts:240` 注释行首缺空格（纯格式）。
- 行内错误按版本号保留后，若版本已从通道列表消失，错误既不可见也无法点 × 关闭（键数量固定为 dsh/opencode，内存影响可忽略）。
- 共享 `busy` 为布尔而非计数器：插槽若忽略 `disabled` 并发调 `run`，先结束者会提前置 false（rev1 起的既有设计）。
- 跨 scope 提示：`dshVersionBridge.ts:77-93` 的 `recentError()` 可能取到上一条无关错误，交由 `dsh-opencode-adapters` scope 判断。
- 进度文件措辞属 P5 文档范围。

## 结论

- 需修复项：0
- 明细：critical/high/medium/low 各 0/0/0/0；rev2 两条 low 均关闭。
- 本轮零问题：rev2 主表 2 条 low 均已按建议关闭，未引入回归或新的契约/注释不符。
