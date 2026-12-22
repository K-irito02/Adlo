## 范围

- scope：terminal
- phase：r2
- rev：2
- 范围：manifest `### terminal` 归属的 14 个文件（TerminalView 及其测试、Canvas2D/WebGL 渲染器及其测试、useTerminalMenus、i18n terminal zh-CN/en-US、terminalSlice 及其测试、persisted composite/registry 及其测试）。本轮相对 R2 rev1 仅变更 `terminalWebglRenderer.ts`（删除 `AtlasTile.cssHeight`）与 `TerminalView.tsx`（ResizeObserver 注释），其余 12 个文件按 manifest `Scope changes` 与本轮快照逐字节一致。按 R2 复审收敛口径核对上轮 2 条 low 关闭情况与本次修复是否引入回归/契约错误；未运行测试套件（按删除性推演核对），未启动任何 dev server / 浏览器（无占用端口）。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- F1（low 死代码，`terminalWebglRenderer.ts` `AtlasTile.cssHeight`）：已关闭。`AtlasTile` 接口（`terminalWebglRenderer.ts:32-38`）已删除 `cssHeight` 字段；`rasterizeRun` 返回对象（:131-137）同步删除 `cssHeight: tileHeight / scale` 赋值。渲染路径文本 quad 高度使用 `tile.sh / metrics.dpr`（:585），`cssWidth` 仍在 :598/:609/:620 被下划线/删除线/上划线宽度消费，未误删；全仓检索 `cssHeight` 仅剩 `resize` 内与 `terminalCanvas2dRenderer.ts` 的局部变量（分别用于 `canvas.style.height` 与尺寸比较），无测试或其它模块引用已删字段，未引入回归。
- F2（low 文档，`TerminalView.tsx:1014-1015` ResizeObserver 注释）：已关闭。注释已改为「每帧最多提交一次最新网格（controller 内 rAF 合并）；同时立即按宿主新尺寸重设 backing store 与 CSS 像素尺寸并重绘当前网格，避免旧尺寸画布被拉伸。」与实现一致：observer 回调调用 `controller.requestFit()` + `scheduleDraw()`，随后 `drawNow` 以 `host.getBoundingClientRect()` 小数 CSS 尺寸调用 `renderer.resize(width, height, metrics.dpr)`，两个渲染器的 `resize`（`terminalWebglRenderer.ts:425-447`、`terminalCanvas2dRenderer.ts:51-69`）均显式写入 `canvas.width/height`（backing）与 `canvas.style.width/height`（CSS 像素）。注释不含新的绝对化措辞或遗留「CSS 100%」机制描述；`terminalWebglRenderer.ts:431-433` 的「若 CSS 100% 盒…」属变更理由说明，不构成漂移。

## 新增发现

- 无。本轮 2 处修复均为局部清理/注释收敛，未改变运行时行为契约，未发现本次修复引入的回归或契约错误。

## 结论

- 需修复项：0
- critical/high/medium/low：0 / 0 / 0 / 0
