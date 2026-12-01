# 终端整屏空白：WebGL 叠加渲染层被“统一画布底色”盖住（2026-12-01）

> 症状：中间区 / 右侧面板新建终端标签、新增窗格后**整块空白，没有命令提示符**；
> 已开启的旧终端同样空白。引入 `@xterm/addon-webgl` 之前正常。
> 结论：**渲染层叠放问题**，数据链路完全正常。根因是仓库 CSS 给“所有 canvas”上底色，
> 刷到了 WebGL 渲染器新增的**叠加渲染层画布**上，把它变成盖住文字的不透明色板。

## 一、先证明“哪一层坏了”

日志（trace）显示 8 个 PTY 会话全部创建成功，各自读到 `16 → 56 → 217 → 405` 字节的 shell 初始化流，
首包 16 B 恰为 `ESC[?9001h` + `ESC[?1004h`。

决定性判据：后端收到前端发来的 `\x1b[I` / `\x1b[O` 焦点上报帧。xterm 只在
`decPrivateModes.sendFocus` 为真时发这两个序列，而该位**只能由输出流里的 `DECSET 1004` 置位**
（`CoreBrowserTerminal._handleTextAreaFocus`）。⇒ 输出已写进对应 xterm 并被解析，
**缓冲区里有提示符**，空白发生在绘制/可见性层。

浏览器内进一步取证（WebView2 + CDP；dev 下可用 `import('/src/…/terminalXtermPool.ts')`
拿到与页面同一个模块实例，从而直接读池内 `Terminal`）：

| 检查 | 结果 |
| --- | --- |
| `buffer.active` 文本 | `PS E:\…\slot-2> `，光标 (6,2) |
| 画布尺寸 | 175×345 = 25 列 × 23 行，与 PTY 出生几何一致 |
| WebGL 上下文 | 未丢失、`getError()=0`、视口正确、字形图集 512×512 已有非透明像素 |
| 屏幕像素 | 8/8 窗格纯色空白 |
| `elementFromPoint` | 命中 `.xterm-link-layer` |

## 二、机制

1. `@xterm/addon-webgl` 的 `BaseRenderLayer` 会给每个渲染层挂一张画布，类名 `xterm-${id}-layer`
   （实测链接层 `xterm-link-layer`），并加内联 `z-index: 2`，**位于主画布（`z-index: auto`）之上**。
   该层只画链接下划线，其余像素透明。
2. 仓库 `terminal-panel.css` 的 `.adl-terminal-canvas .xterm canvas { background: var(--bg-terminal) }`
   是“给所有 canvas 统一上底色”的写法（WebGL 之前唯一画布就是主画布，故无害）。WebGL 之后这条规则
   同时命中了叠加层，把它刷成不透明整屏色板 → 盖住文字。
3. 引入 WebGL 之前默认渲染器是 `DomRenderer`（`CoreBrowserTerminal._createRenderer`），文字在 DOM 里，
   **不存在渲染层画布**，所以同一条 CSS 无害。

修复（一行选择器）：底色只落主画布。

```css
.adl-terminal-canvas .xterm canvas:not([class*='-layer']) {
  background: var(--bg-terminal);
}
```

不要改成“把叠加层设为 `background: transparent` 再保留统一底色”——叠加层与主画布是同级兄弟，
统一底色规则仍在，后续任何新渲染层都会重演同一故障。

## 三、验证方式（可复用）

- **像素为准**：`Page.captureScreenshot` 取合成结果，深浅两套主题各验一次；改完先 `Page.reload`
  清掉调试期写过的内联覆盖。
- **端到端输入**：CDP `Input.dispatchKeyEvent` 键入 `echo ok` + Enter，缓冲区出现 `ok` 与新提示符。
- **隔离验证**：只把 `.xterm-link-layer` 背景改透明，问题立刻消失 → 锁定根因层，而不是“改了就好了”。

## 四、守卫用例的两个坑（比 bug 本身更容易复发）

1. **按选择器字符串猜**必留洞：裸 `canvas`、选择器组、`:is(canvas, …)`、`.xterm-link-layer` 直写、
   `!important` 都能绕过“找某条规则”的断言。要用**真实选择器匹配**：jsdom 里搭出 xterm 结构
   （主画布无类名 + `canvas.xterm-link-layer`），对每条声明了不透明底色的规则执行
   `overlay.matches(selector)`（整组选择器交给 `matches`，手工按逗号切会在 `:is(a, b)` 的括号里切错）。
2. **负向断言必须自证**：`toEqual([])` 在枚举器或检测函数退化时静默通过。两端都要钉住——
   真用例先断言“枚举结果里确实有那条已知规则”，再用「原始 bug 写法」跑一遍同一条管道，
   断言它被报出来（自检用例）。检测函数本身也要按 CSS 语义取**同一规则内最后一条** `background` 声明。

## 五、环境坑

- jsdom 环境下 `import.meta.url` 不是 file 协议，`readFileSync(new URL(..., import.meta.url))` 会抛
  “URL must be of scheme file”；`?raw` 在 vitest 的 CSS 处理下拿不到内容。按 `process.cwd()`
  解析（vitest 根为 `frontend/`），缺文件会 ENOENT 而不是静默空串。
- 本仓 `main.rs` 启动时会 `set_var("WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS", …)` 覆盖同名环境变量，
  想用 `--remote-debugging-port` 取证必须临时改这行（收尾还原），直接 export 无效。
