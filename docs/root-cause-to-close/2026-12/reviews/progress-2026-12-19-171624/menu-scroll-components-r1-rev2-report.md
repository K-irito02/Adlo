## 范围

- scope：menu-scroll-components
- phase：r1
- rev：2
- 文件：`adlo/frontend/src/app/components/{MenuScrollArea,RevealScrollbar}.tsx`、`MenuScrollArea.test.tsx`、`adlo/frontend/src/app/components/settings/{SettingsSelect.tsx,SettingsSelect.test.tsx}`、`adlo/frontend/src/app/hooks/{useRevealScrollbar.ts,useRevealScrollbar.test.tsx}`
- 快照：`.review-diffs/manifest-r1-rev2.md`（仅审 rev2 最新全量 diff；文档不在范围）

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- 上轮（rev1）主表无 finding。
- rev1「记录不修」的 `useRevealScrollbar.ts` 横轴 `thumbStyle` 无消费者分支：本轮已改为返回 `{}` 并同步注释；`HScrollbar`（唯一横轴消费者）只读 `thumbLength / thumbOffset`，行为不变。

## 新增发现

- 无。

### Spec 轴核对

- 需求真源核对：菜单卡片仅垂直滚动——`MenuScrollArea.tsx` 只保留垂直 controller 与单个 `RevealScrollbar`；`SettingsSelect.tsx` 只保留垂直 controller 与单个 `RevealScrollbar`；`RevealScrollbar.tsx` 移除 `axis` prop 与 `--horizontal` 类；`useRevealScrollbar` 横轴仍为 `HScrollbar` 提供几何与拖拽。无缺失、无未要求行为、无范围蔓延。
- rev2 变更（横轴 `thumbStyle` 改 `{}`）：全仓生产代码仅 `RevealScrollbar.tsx` 读取 `thumbStyle`，其全部消费方均为垂直轴；横轴 `HScrollbar` 及其消费方（`TerminalPaneGrid` / `SettingsPanel` / `ClipboardItemViewer`）均不读取 `thumbStyle`。无回归。

### Standards 轴核对

- 判断项 / 硬违规：无新增 i18n 文本、无 IPC / 双端差异、无安全或权限面变化。
- 注释与实现一致：`useRevealScrollbar.ts:224` 与接口注释 `:27` 所述「横轴消费者（HScrollbar）使用 thumbLength / thumbOffset」与 `HScrollbar.tsx:25` 一致；`MenuScrollArea.tsx:15-16`、`SettingsSelect.tsx:58-60`、`RevealScrollbar.tsx:8` 与最终实现一致，无绝对断言漂移。
- 测试有效性（删除性推演，未运行测试套件）：`MenuScrollArea.test.tsx` 两用例在恢复水平 controller / 第二条 `RevealScrollbar` 后分别因数量 1→2、0→1 变红；`SettingsSelect.test.tsx` 两用例分别因 0→1、1→2 且类名含 `--horizontal` 变红；`useRevealScrollbar.test.tsx` 本轮仅改注释，现有断言仍验证横轴 `thumbLength / thumbOffset` 与纵轴 `thumbStyle`。`tests-ack-r1-rev2.md` 中同 scope 四条说明与实现一致。

### 记录不修

- `MenuScrollArea.test.tsx:6-21` 与 `SettingsSelect.test.tsx:11-26` 的 overflow mock helper 形状近似重复，属测试内可选抽取，不影响有效性（沿用上一轮判断）。

## 结论

- 需修复项：0
- critical/high/medium/low：各 0。

<!-- 返回前运行：pnpm --dir adlo run review:report -- check <本文件>（退出码 0 才算完成） -->
