## 范围

- scope：prototype
- phase：r1
- rev：1
- 审查文件：`adlo/frontend/prototype/README.md`、`adlo/frontend/prototype/terminal-add-pane/index.html`、`adlo/frontend/prototype/terminal-auto-layout-icon/index.html`（均相对 base `4191d4471` 新增/修改）
- 对照真源：`adlo/frontend/prototype/README.md` 的 throwaway 约定与决策列；需求 `docs/root-cause-to-close/2026-12/progress-2026-12-25-204900.md` 事项 1（原型 A–D、四套共同能力、快捷键「终端」分组）与事项 2（图标候选 A–H、B 选定）。README 决策列与进度记录一致（`terminal-add-pane` = B 四象限直点；`terminal-auto-layout-icon` = B 取景框归位）。
- 核验方式：只读逐行审查；未启动 dev server / 未跑测试套件 / 未占用端口。另用一次性 headless Edge 验证 `file://` 双击打开时 `history.replaceState(null, '', '?…')` 对查询串可用（进程同步退出，无遗留进程，临时文件仅在系统 Temp）。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- 无上一轮 finding。

## 新增发现

- 无。

## 记录不修

- `terminal-add-pane/index.html:2165` 注释写「点击浮层外部关闭 / 切走焦点」，实际由外部 `pointerdown` 与 Esc 关闭（Tab 把焦点移出浮层不会自动关闭）；throwaway 原型且 Esc/点击外部均可用，不影响已验证交互与选型，不修。
- `terminal-add-pane/index.html:1734-1741` D 方案的 `VARIANTS.D.tip` / `tipAttr` 因 D 始终不带 `has-tip` 而不产生 tooltip；事项 1 未要求 D 空闲 tooltip，原型为一次性参考，不修。
- `terminal-add-pane/index.html:2222-2236` 四向盘方向键导航中 `order` 未使用且 `if/else` 两分支等价，属原型内死代码/风格；不改变焦点移动结果，不修。
- `terminal-add-pane/index.html:1513-1515,1562` D 方案用键盘激活 `.ap-edge` 时 `focusWasInAdd` 为假，新建后不把焦点还给按钮；仅影响未选中的原型 D 焦点细节，不修。
- `terminal-auto-layout-icon/index.html:716-731` 原型页左右方向键切换未过滤 Alt/Ctrl/Meta/Shift 修饰键（会拦截如 Alt+←）；单文件 throwaway 原型，不影响选型与图标结论，不修。

## 结论

- 需修复项：0
- critical/high/medium/low：各 0。
