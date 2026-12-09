## 范围

- scope：plugin-contract
- phase：r1
- rev：4
- 文件：`app/stores/actions/__tests__/pluginActions.test.ts`（本轮唯一被修复文件）；只读复核 context 为 `pluginActions.ts:200-239`（`refreshPluginLists` 的代际守卫实现）
- 说明：按简报 §6「复审收敛（rev≥2）」，本轮只核 rev3 主表唯一 finding（F1 格式门禁）的关闭情况，以及该修复是否引入回归；rev2 三条（合并刷新代际锁、`consented` 注释、bridge 注释）已在前轮关闭，本轮不重审。
- 快照：`.review-diffs/manifest-rev4.md`（66 文件，`plugin-contract` 11 文件）；`*-rev4.diff` 共 60 份、`changed-files-rev4.txt` 与 rev3 逐字节相同，说明本轮无源码增删，只有 rev3 之后的格式化落地。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- **F1 [medium，新增回归用例未过 Prettier / ESLint，`check:review` 红] 已关闭**。实跑证据（均在工作区 `adlo/frontend` 下，非推演）：
  - `npx prettier --check src/app/stores/actions/__tests__/pluginActions.test.ts` → `Checking formatting... All matched files use Prettier code style!`，退出码 0（rev3 该命令为 `[warn]` + 退出码 1）。
  - `npx eslint --max-warnings 0 --no-warn-ignored src/app/stores/actions/__tests__/pluginActions.test.ts` → 无任何输出，退出码 0（rev3 为 2 个 `prettier/prettier` warning、退出码 1）。
  - 本轮 scope 内其余 10 个文件一并复跑 `prettier --check` 与 `eslint --max-warnings 0`：全部通过（退出码 0），确认格式化只动了目标文件、未波及其它契约文件。
  - 原报错点已折行为 Prettier 形态：`pluginActions.test.ts:304-307` 的 `resolveMergedList?.({ ok: true, data: [...] })` 展开为多行对象；`:308-319` 的 builtin 墓碑对象同样展开为多行（`id/name/version/installed/dismissed` 各占一行）。
- **断言内容未被格式化改动**（逐字核对工作区源码 + 快照）：
  - 新用例 `ignores a stale merged-refresh response that lands after a newer single-channel refresh`（`:269`）仍以两条断言同时锁两个频道——`pluginActions.test.ts:323` `expect(useAppStore.getState().plugins.some((p) => p.id === 'ghost.plugin')).toBe(false);`、`:324` `expect(useAppStore.getState().pluginBuiltins).toHaveLength(0);`。
  - 用脚本把 `*-rev4.diff` 的 6 个 hunk 后像逐行还原并与工作区文件比对：`hunks checked: 6, total lines: 254`，`RESULT: post-image == working file (exact)`——即快照 post-image 与当前工作区逐字节一致，格式化未夹带语义/断言改动。
  - 删除性推演仍成立（不因格式化失效）：删 `pluginActions.ts:223-225` 的 `delete patch.plugins` → `:323` 因幽灵插件落地必红；删 `:226-228` 的 `delete patch.pluginBuiltins` → `:324` 因墓碑复活（长度 1）必红；两频道各自独立被锁。

## 新增发现

- 无。本轮修复为纯格式化（`prettier --write` 等价），未改断言、未改实现、未新增/删除任何 scope 文件（`changed-files-rev4.txt` 与 rev3 逐字节相同，60/60 `*-rev4.diff` 也与 rev3 一致），无回归面。

## 记录不修

- **rev3 / rev4 快照来源已澄清，无需重生成**：`*-rev4.diff` 与 `*-rev3.diff` 逐字节相同（60/60 SHA256 一致），因 rev3 快照（5:04:44 生成）晚于格式化写盘（`pluginActions.test.ts` mtime 5:04:15），已包含本轮修复；rev4 是对同一工作区状态的重新快照。故 rev4 快照可作为本轮的取证依据，rev3 报告里「快照先于修复」的提示对本轮不再适用。
- 实跑证据（非全量门禁）：单文件 `npx vitest run src/app/stores/actions/__tests__/pluginActions.test.ts` → 16 passed；`npx tsc --noEmit` → 退出码 0；`prettier --check` / `eslint --max-warnings 0` 对 scope 全部 11 文件通过。未运行 `check:review` / `check:changed` / 全量 vitest / cargo test（按简报留给主代理）。未启动 dev server 或浏览器，未占用端口，无后台进程残留；临时比对脚本写在 `%TEMP%\opencode\verify-hunk.mjs`，未落源码树。

## 结论

- 需修复项：0
- critical/high/medium/low：0 / 0 / 0 / 0
