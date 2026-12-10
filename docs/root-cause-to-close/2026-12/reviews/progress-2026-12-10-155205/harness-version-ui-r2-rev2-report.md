## 范围

- scope：harness-version-ui；phase：`r2`；rev：`2`
- 本轮目标：定向复核 rev1 的两条 low（F1 RO 锚点判空、F2 CSS 文件头注释），并确认修复未引入新的注释失真；`HarnessVersionCard.tsx` 本轮注释（跨 scope 术语清理）归本 scope。
- **环境偏差（需主代理知悉）**：`.review-diffs/` 下不存在 `manifest-r2-rev2.md`，也没有任何 `*-r2-rev2.diff`（快照只到 rev1）。因此本轮以**工作树当前源码**为唯一证据，用文件 mtime 界定改动面：`HarnessVersionCard.tsx`（23:02:21）、`harness-version.css`（22:56:47）、`hooks/useHarnessVersionChannelMenu.ts`（22:56:38）三个文件为本轮改动；其余 scope 文件 mtime 为 17:41–22:18，未动。`manifest-r2-rev1.md` 与 rev1 diff 仅作「改动前」对照读取，不复用其结论。
- 未实跑测试与门禁（静态阅读 + 删除性推演）；未启动 dev server / 浏览器 / headless Chrome，未占用端口，无后台进程残留。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- **F1 [low][死代码] ResizeObserver 锚点判空分支不可达 —— 已关闭。**
  - `useHarnessVersionChannelMenu.ts:163-166` 现为 `const anchor = anySizer?.closest('.adl-settings-panel') ?? document.documentElement;` + `if (typeof ResizeObserver === 'undefined') { return; }`，`|| !anchor` 已删除；`anchor` 仍被 `:168 observer.observe(anchor)` 消费，无未使用变量。
  - 回退语义未被破坏：`anySizer` 为 `null` 时 `anchor` 仍落到 `document.documentElement`（该分支可达，非死代码），面板锚点在 `:163` 优先命中。
  - 对照 rev1 快照（`…useHarnessVersionChannelMenu.ts-r2-rev1.diff:102-103`，旧行为 `if (typeof ResizeObserver === 'undefined' || !anchor)`）确认改动正是上轮建议，且 `ResizeObserver` 判空保留（`:360-372` 的 jsdom 用例依赖它提前返回）。
  - 该修复为纯清理，无可观察行为差异，`HarnessVersionCard.structure.test.tsx:320-358`（断言重测锚点落在设置面板）在改前改后同样通过，不要求新增回归用例。

- **F2 [low][文档] CSS 文件头把当前提示色误写成 `var(--text-muted)` —— 已关闭。**
  - `harness-version.css:7-8` 现为「块内统一的提示小字色用 `--harness-note-fg`（旧压暗蓝推导逐字恢复，用户已批准），作用于 `__row-warn` 与 `__version-menu-item-current` 两处规则，见下方注释。」括号配对完整，旧值 `var(--text-muted)` 的误导叙述已删除。
  - 「两处规则」可证：全落点检索 `var(--harness-note-fg)` 只有 `:291`（`.adl-harness-version small.adl-harness-version__row-warn`）与 `:460`（`__version-menu-item-current`）两处消费；`:24-31` 为 token 定义（含 Portal 菜单面板），与本句「定义/使用」口径不冲突。
  - 「逐字恢复」可证：`:25` `72% + --text-secondary`、`:30` 暗色 `62% + --text-muted`，与 `docs/root-cause-to-close/2026-10/progress-2026-10-29-144633.md:55` 记载的旧 `--dsh-note-fg` 值一致；「见下方注释」指向 `:18-22`，两段对「提示小字 + 当前版本菜单项共用一个值」的叙述一致，无覆盖性矛盾。

## 新增发现

- 无。

## 记录不修

- `HarnessVersionCard.tsx:37` / `:80` 的术语已随之改为「OpenCode 的会话库隔离开关」，与 `OpencodeSettings.tsx:337-341`（`systemManaged` 直接隐藏该行）及 `:129` 注释一致；该文件内 `终端注入` / `终端可用性` 零命中，跨 scope 清理无残留。
- `HarnessVersionCard.tsx:152`「后端只有整快照重载口（`load` 三腿并发）」与 `harnessVersionBridge.ts:66`「三份数据一次返回」同口径，不构成失真；属基线文本、非本轮引入，不动。
- 该文件其余注释（`disabled = busy || !available`、`refreshAll` 忙碌门、冷启动骨架 `system` 不含管理三行、测量尺挂卡外避免 `:last-child` 收边失效）逐条与实现一致，未发现新的注释漂移。
- 本轮两处修复分别是死代码清理与注释文本修正，删除性推演不适用（F1 无可观察行为差异、F2 为注释），测试套件对其不提供也不需要回归保护。

## 结论

- 需修复项：0
- critical/high/medium/low：各 0 / 0 / 0 / 0
