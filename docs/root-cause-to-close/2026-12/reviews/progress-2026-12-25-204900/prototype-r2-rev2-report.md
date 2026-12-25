## 范围

- scope：prototype
- phase：r2
- rev：2
- base：`4191d4471cc545a20a7f152024e799b9db0fe710`（manifest-r2-rev2）
- 审查文件（3）：`adlo/frontend/prototype/README.md`、`adlo/frontend/prototype/terminal-add-pane/index.html`、`adlo/frontend/prototype/terminal-auto-layout-icon/index.html`
- 方式：只读通读工作区三文件，并以 rev1 / rev2 快照 diff 逐行比对确认本轮只包含 R2 rev1 F1/F2/F3 的清理改动；未修改源码/配置，未跑测试、未启动 server/浏览器、未占用端口（仅在 `%TEMP%\opencode` 下写过一次性 diff 对比脚本）。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- F1（terminal-add-pane 死代码组）— **已关闭**：
  - `DIRECTIONS` 四项现仅保留 `verb` / `short`（1401-1406）；消费点 `addPane`（1553）、`renderMenu`（1683/1686/1688）、`updateDpad`（1753-1754）、`setDirectHover`（1780-1782）、`renderEdgeOverlay`（1936-1938）均只读这两个字段；`.ap-menu__sub` 已删，实际输出的 `.ap-menu__foot` 保留规则与生产者（814-820 / 1695）。
  - `.ap-add-btn.is-active` 已删（538-541 仅 `.ap-add-btn.is-open`），生产者 `renderAddControl` 1730 行按 `isOpen` 输出 `is-open`。
  - `state.autoLayout` 及 `.is-auto` 切换已删：`state`（1446-1458）、`addPane`、`closePane`、`restoreAutoLayout`、`renderStage`、`resetExample` 中均无 `autoLayout` / `is-auto` 残留；`applyAutoLayout` 仍被 `closePane` / `restoreAutoLayout` 调用。
  - D 方案死 tip 已删：`VARIANTS.D` 无 `tip`（1428-1432），`renderAddControl` 中 `v === 'D' ? ''` 仅为避免输出 `data-tip="undefined"`（1724-1725），A/C 仍输出 `has-tip` + `data-tip`。
  - 四向盘方向键导航已简化（2207-2213）：仅按 `KEY_TO_DIR[event.key]` 聚焦对应 `.ap-dir`，`order` / `currentDir` / 等价分支已删，行为与清理前一致（原两分支均赋 `dir`）。
- F2（terminal-auto-layout-icon 死代码组）— **已关闭**：
  - `.tb__label` 规则已删（现 188 行为 `.grid`），全文件无 `tb__label`。
  - `toolbarHtml(candidate)`（591）已去掉未读的 `caption` 选项，三处调用（616/639/643）只传 `candidate`，两处 swatch 文案仍保留在模板中。
  - `tb__btn--target` 已删（595 为普通 `tb__btn`）。
  - `card.dataset.id = c.id` 已删（card 构建 621-668），选择仍走闭包 `choose`，卡片 `id` 仅由 `.card__id` 文本展示。
- F3（注释漂移）— **已关闭**：2153 行注释改为「文档级：点击浮层外部关闭（Esc 关闭见下方 keydown 监听）」，与实现（pointerdown 外部关闭 2154-2174、document keydown Escape 2194-2205）逐句相符。

## 新增发现

- 无。

## 行为保持核对（无回归）

- `terminal-add-pane` A/B/C/D 渲染路径（1699-1742、1798-1867）：A 点击 `togglePopover` + 四向盘；B 指针象限 `dirFromPoint`、键盘 `detail === 0` 回退四向盘、方向键直接 `addPane`；C 菜单四行与焦点循环；D 投放模式与 `.ap-edge` 覆盖层；均与 rev1 快照一致。
- 图标原型 8 卡网格、工具栏实时预览与底部切换条：`RESTORE_ICONS` 8 项字段（`id/name/meta/tag/tagWarn/why/pros/body`）全部有读取点；卡片 click / Enter / Space 的 `choose` 与 `aria-pressed` 逻辑未变。
- `README.md` 决策列（`terminal-add-pane` B 四象限直点、`terminal-auto-layout-icon` B 取景框归位，均 2026-12-25）与进度记录一致；rev1→rev2 该文件逐字节无变化。

## 记录不修

- 延续 rev1 的四条：D 键盘激活后焦点不归还、图标原型方向键未过滤修饰键、`renderChrome` 重设相同 `aria-label`、原型整体不做常量拆分/去重等重构。
- 可选风格项（非死字段/选择器）：`renderAddControl` 1719 行 `isOpen` 三元默认分支 `: state.popoverOpen` 对 B 分支只求值不被使用（B 分支不读 `isOpen`）；pre-existing、无行为影响，保留。

## 结论

- 需修复项：0
- critical/high/medium/low：各 0。
