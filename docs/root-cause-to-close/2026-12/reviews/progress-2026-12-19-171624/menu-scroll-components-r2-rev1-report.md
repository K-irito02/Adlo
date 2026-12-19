## 范围

- scope：menu-scroll-components
- phase：r2
- rev：1
- 文件：`adlo/frontend/src/app/components/{MenuScrollArea,RevealScrollbar}.tsx`、`MenuScrollArea.test.tsx`、`adlo/frontend/src/app/components/settings/{SettingsSelect.tsx,SettingsSelect.test.tsx}`、`adlo/frontend/src/app/hooks/{useRevealScrollbar.ts,useRevealScrollbar.test.tsx}`
- 快照：`.review-diffs/manifest-r2-rev1.md`（仅审本 scope 文件；文档不在范围）

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- R1 rev2 本 scope 主表无 finding，无待关闭项。

## 新增发现

- 无。

### Spec 轴核对

- 对照 `progress-2026-12-19-171624.md` 事项 1：`MenuScrollArea` / `SettingsSelect` 仅保留垂直 controller 与单个 `RevealScrollbar`；`RevealScrollbar` 已移除 `axis` prop 与水平修饰类；`useRevealScrollbar` 保留横轴几何与拖拽供 `HScrollbar`（`TerminalPaneGrid` / `SettingsPanel` / `ClipboardItemViewer`）使用。无缺失、无未要求行为、无范围蔓延。

### Standards 轴核对（R2 清理项）

- 死代码 / 无消费者导出：`MenuScrollArea.tsx` 已移除 `useCallback` 导入与水平 controller；`RevealScrollbar.tsx` 已移除 `RevealScrollbarAxis` 导入、`axis` 参数与水平类名分支；`SettingsSelect.tsx` 已移除水平 controller / ref。`RevealScrollbarAxis` 仍被 hook 自身签名使用，属 API 类型而非死代码；`useRevealScrollbar` 横轴分支有 `HScrollbar` 等生产消费方。
- 多余防御 / 兼容：无旧格式兼容分支；无新增诊断日志或 `console` 调用；`MenuScrollArea` / `SettingsSelect` 的 hover 回调仍用于垂直钩子的进入重测与状态，非空壳。
- 注释与实现一致：`MenuScrollArea.tsx:14-16`、`RevealScrollbar.tsx:8`、`SettingsSelect.tsx:58-60`、`useRevealScrollbar.ts:12-13,24,27,224` 与 `useRevealScrollbar.test.tsx:139` 逐句对照最终实现一致，无绝对断言漂移；未残留已删除的水平 Reveal 条描述。
- 测试有效性（删除性推演，未运行测试）：`MenuScrollArea.test.tsx` 两用例恢复水平 controller / 第二条 `RevealScrollbar` 后分别因条数 1→2、0→1 变红；`SettingsSelect.test.tsx` 两用例恢复水平 controller / 第二条 `RevealScrollbar` 后分别因 0→1、1→2 且类名含 `--horizontal` 变红；用例名与断言一致。`tests-ack-r2-rev1.md` 本 scope 四条说明与实现一致。`useRevealScrollbar.test.tsx` 横轴用例断言 `thumbLength / thumbOffset` 与纵轴用例断言 `thumbStyle` 仍有效。

### 记录不修

- `MenuScrollArea.test.tsx:6-21` 与 `SettingsSelect.test.tsx:11-26` 的 overflow mock helper 形状近似重复，属测试内可选抽取（沿用 R1 判断，不影响有效性）。
- `RevealScrollbar.tsx:4` 的 `REVEAL_SCROLLBAR_ATTR` 导出在外无引用（模块内构造 `REVEAL_SCROLLBAR_SELECTOR` 使用），仅导出面可收窄的风格项，不影响行为/事实。

## 结论

- 需修复项：0
- critical/high/medium/low：各 0。

<!-- 返回前运行：pnpm --dir adlo run review:report -- check <本文件>（退出码 0 才算完成） -->
