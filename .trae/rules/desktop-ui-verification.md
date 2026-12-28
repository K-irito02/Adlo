---
description: Desktop UI verification workflow - must restart app after UI changes
globs: adlo/frontend/**
alwaysApply: false
---

# 桌面端 UI 验证

## 核心规则

修改桌面端 UI 后，必须重新运行应用以验证效果。**主观 UI/UX 验收由用户完成；CSS 选择器、层叠关系、主题 token 或布局变更还必须做机械计算样式验证**：用 `node adlo/scripts/ui-probe.mjs --url <预览地址> --selector <css> --props <属性>` 读取亮暗两套计算值（`--theme light|dark`），涉及动效时加 `--reduced-motion`；或使用环境内置 browser 工具的 `getComputedStyle`；不能只靠截图/肉眼。

需要读**真实已运行的 WebView2**（有用户数据、无法用新 Edge 复现）时，先按下方 CDP 端口启动，再 `--attach <端口>`（可用 `--url` 过滤 target）；长注入脚本用 `--eval-file` / `--eval-after-load-file`，任意 JS 结果用 `--eval-json`，不必再写临时 CDP 脚本或把 JSON 塞进 CSS 自定义属性。

任意表达式 / 真实悬停 / 拖拽已有 `node adlo/scripts/cdp-eval.mjs --port <cdp端口> --file <js>`（或 `--expr`、`--hover`、`--drag-from/--drag-to`）可用；读计算样式、主题、点击链路再优先 `ui-probe --attach`。

> **合成指针 ≠ 原生命中证据**：CDP `Input.dispatchMouseEvent` 直接注入主 WebView，绕过 WebView2 子窗口的 OS 层命中；本机 dev 实例上 `setPointerCapture` 还可能在合成指针后立即触发 `lostpointercapture`。涉及原生子 WebView 遮挡 / 命中 / 拖拽（例如中区与右侧面板浏览器 WebView 之间的接缝点击带）时，`cdp-eval --drag-*` / `ui-probe` 只能证明布局、bounds、计算样式与 DOM 事件，不能证明真实鼠标会落到正确子窗口；命中证据用 `pnpm run e2e`（`desktop-e2e-wdio`）或给用户编号步骤实测（用户当「手」），并在进度文件注明。
>
> **主题取证竞态**：`ui-probe --theme` 设置 `data-theme` 后会等 CSS transition 结束再读，但 `--attach` 改的是真实窗口，应用自身主题同步可能与 `dataset.theme` 抢写（退出时恢复逻辑也会还原窗口）；亮暗 token 取证优先用 `dev:preview` 的 spawn 模式（独立浏览器窗口，先等应用挂载），`--attach` 仅用于必须读取真实窗口状态的场景，并确认结束前主题已恢复。

## 适用范围

| 路径                    | 说明       |
| ----------------------- | ---------- |
| `frontend/src/**/*.tsx` | React 组件 |
| `frontend/src/**/*.css` | 样式文件   |

## 验证流程

1. 修改 UI 代码
2. 运行 `pnpm --dir frontend run dev` 或 `cargo tauri dev`
3. 验证视觉效果与交互功能
4. **双端验证**：在 Tauri 桌面和浏览器模式下分别确认功能一致

### 状态类样式探针（无真实数据时）

挂起/禁用/拖拽等状态类可能在没有真实数据时看不到。用 `--eval-after-load` 注入一对有/无状态类的节点，再读计算样式；主题无关的 `opacity`/`filter` 一次即可，主题相关属性按亮暗两套各跑一次：

```powershell
node adlo/scripts/ui-probe.mjs --url http://127.0.0.1:5174 --eval-when "#app > *" `
  --eval-after-load 'document.body.insertAdjacentHTML("beforeend","<div class=\"adl-center-tab\"><span class=\"adl-center-tab__icon\"></span><span class=\"adl-center-tab__label\"></span></div><div class=\"adl-center-tab is-suspended\"><span class=\"adl-center-tab__icon\"></span><span class=\"adl-center-tab__label\"></span></div>")' `
  --selector ".adl-center-tab .adl-center-tab__icon" `
  --selector ".adl-center-tab.is-suspended .adl-center-tab__icon" `
  --props opacity,filter
```

亮暗两套用 `--theme light|dark`，窄视口用 `--viewport 720x900`；`--focus <选择器>` 可验证 `:focus-visible` 背景；`--reduced-motion` 可验证降动效。

把 `is-suspended` 换成目标状态类即可；报告里记录端口与命令，结束后终止预览服务。亮暗两套与 reduced-motion 各跑一次。

**并行探针端口**：`ui-probe` spawn 模式默认自动分配空闲 CDP 端口并在 stderr 打印 `[ui-probe] using CDP port=<n>`；显式 `--port` 被占用会直接报错（改用 `--attach <端口>` 或省略 `--port`）。并行运行多个探针时不要共用固定端口；若需显式端口或 `--attach`，每个进程必须使用不同端口（2026-12-17 实测并行 `--theme light|dark` 共用 9333 会串台返回错误主题/几何数据）。

**纯 CSS 审查轮次复用实例**：diff 无 Rust 变更时 `check:review` / `check:changed` 会跳过 cargo/clippy；可在后续审查/清理轮次保留运行中的 dev 实例用 Vite HMR 重新取证（`ui-probe --attach <桌面 CDP 端口>` 或再跑浏览器探针），仅当需要 cargo/clippy 或报 `PermissionDenied` 时再 `dev:stop`。

**注入节点要被 `--hover` / `--focus` 命中**：给注入容器加 `position:fixed; right/bottom; z-index:99999`。默认静态定位会被应用外壳盖住，`Input.dispatchMouseEvent` 落在外壳上，`:hover` 永不生效（2026-11-26 实测：音量胶囊停在 32×32，抬高 z-index 后才读到 44×170）。

**布局探针不要放到视口外**：`content-visibility: auto`（例如 `.adl-multitree-scroll`）会让 `left:-10000px` 的离屏注入跳过布局，`getBoundingClientRect` / `scrollHeight` 读到的是内容高度（2026-12-09 实测：400px 结构量成 24px）。要量矩形/滚动高度时，把注入容器留在视口内再隐藏：
`position:fixed; left:0; top:0; visibility:hidden; pointer-events:none`；不要用 `left:-10000px`。只验证 `:hover` / `:focus` 时仍可用视口外或抬高 z-index 的做法。

### 可选自动化冒烟

桌面-only 交互（标题栏/面板开合、窗口几何、真实 IPC）可先跑 `pnpm run e2e`（命令与前置见 [commands.md](commands.md#测试命令)，流程见技能 `desktop-e2e-wdio`）。**自动化通过 ≠ 视觉验收通过**：仍须按上方清单在真实窗口内人工确认。

### 样式回归锁

改/新增 CSS 时，凡是「被改回去就会出错」的关键约束（flex 方向、居中、层叠顺序、宽度上限），在 `frontend/src/styles/*.test.ts` 补一条规则锁：

- 复用 `src/styles/testing/cssRules.ts` 的 `findRuleGroups` / `ruleBody`（单一真源，禁止复制解析实现）；既有 13 个样式锁可作范例。
- 锁只钉声明字符串，真实级联仍按上一节的 `getComputedStyle` 取证；两层各管一半。
- 交付前做删除性推演：删掉该声明，锁必须变红。`check:changed` 只改 CSS 时会跑 `src/styles` 下的样式锁，因此这是日常门禁能覆盖到的退化路径。
- 机械门禁：`check:changed` 在检测到 `frontend/src/**/*.css` 变更时运行 `adlo/scripts/check-ui-evidence.mjs`，要求同轮变更的进度文件含 `ui-probe` / `getComputedStyle` 证据（或 `ui-evidence-allow: <理由>`）；`adlo/scripts/check-css-guard-tests.mjs` 在 `check:repo` / pre-commit / `check:changed` 校验样式守卫测试声明环境并引用 `cssRules.ts`。

## 验证手段排障

- **内置 browser 工具**：`screenshot` 要求桌面窗口可见；报 `needs visible tab` 时改用
  `getComputedStyle` 断言，不要反复重试。标签 ID 会过期，操作前用 `tabs.list` 重取；
  `evaluate` 的入参名是 `script`。
- **面板浏览器连不上 dev 应用**：`pnpm dev*` 的窗口带实例令牌，把启动行打印的地址粘进 Review
  面板页会拿到 CORS 报错或 502 —— 这是设计使然，不是服务坏了。要读真实窗口按下面的 CDP 端口走，
  或把用户当「手」（编号步骤 + 预期日志）。
- **Review 面板页的时间轴可能恒为 0**：即使 `document.visibilityState === 'visible'`，面板内嵌页的
  `document.timeline.currentTime` 也可能一直停在 0（未合成/被遮挡），此时任何 `getAnimations()`
  读数都不可信 → 换 CDP 或真实窗口，不要在面板页上反复断言。
- **动画类改动**：窗口不可见时浏览器会冻结动画时钟（`getAnimations()` 的 `currentTime` 恒为 0），
  中间帧无法测量。开屏已提供 dev-only 钩子：`?adl-splash-at=<ms>` 定格时间轴、
  `?adl-motion=reduce` 复现 reduced-motion；新增其它长动画时按同样方式加钩子再验证。
- **「定格了一帧」≠「动画在走」**：定格钩子只把时间轴钉到某个毫秒，不能证明动画真在推进。要证明活性
  用采样：临时在组件里打 `[DBG-<name>]`，读 `getAnimations({ subtree: true })` 的 `playState` 与
  `currentTime`（0/400/1600/2800ms 各一次），经调试日志落到 `.adl-logs/debug-logs.txt`；判据是
  `playState === 'running'` 且 `currentTime` 递增；只靠肉眼/截图无法区分「没播」与「播了但内容透明」。

### 真实 WebView2 的 CDP 验证（不改源码）

桌面壳启动时会写入并覆盖 `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS`（参数串来自共享常量 `webview2_args.rs`），直接设置该环境变量无效。打开 CDP 端口用启动器识别的变量：

```powershell
$env:ADL_WEBVIEW_DEBUG_PORT = '9222'
pnpm --dir adlo run dev:tauri
# 另一个终端
Invoke-RestMethod http://127.0.0.1:9222/json
```

- 启动器把 `--remote-debugging-port=<端口>` 追加到共享参数串一次；主窗口、面板、中心区与静默 WebView 共享同一份参数，不会触发 `0x8007139F`。
- 需要核对进程实际写入的参数串时，看启动日志 `.adl-logs/app-*.log` 的 `webview2 startup args` 行（含 `args=...` 字段）。
- 发布构建默认忽略 `ADL_WEBVIEW_DEBUG_PORT`；需要用户在正式版配合复现时，同时设置 `ADL_WEBVIEW_DEBUG_ALLOW_RELEASE=1`（见 [session-evidence.md](../../docs/agents/session-evidence.md)）。
- 只在需要时设置；验证完执行 `Remove-Item Env:ADL_WEBVIEW_DEBUG_PORT` 并重启应用。
- **不要把 `--remote-debugging-port` 写进源码或 `tauri.conf.json`**：CDP 端口会把页面暴露给本机其它进程；`check:changed` 的 source hygiene 会拦截这类提交。
- 端口被占用时换一个；连接后仍按核心规则读 `getComputedStyle` / 真实点击，不要用截图或肉眼代替。

## 验证清单

修改 UI 后必须在 Tauri 桌面和浏览器模式下分别验证：

| 验证项                                              | 差异说明                                                  |
| --------------------------------------------------- | --------------------------------------------------------- |
| 窗口控制按钮                                        | Tauri: 可实际操作; 浏览器: 仅显示                         |
| 标题栏拖拽                                          | Tauri: 可拖拽; 浏览器: 不可拖拽                           |
| 拖拽打开工作区                                      | Tauri: `onDragDropEvent`; 浏览器: HTML5 `dragover`/`drop` |
| 主题/语言切换                                       | 两模式一致                                                |
| 文件树/变更面板                                     | Tauri: Rust 后端; 浏览器: Preview API                     |
| 终端面板（多会话/Shell 切换/命令执行）              | Tauri: Rust PTY; 浏览器: Node.js `child_process.spawn`    |
| Tooltip 方案（自定义组件/原生 `title`）双端一致检查 | 两模式一致                                                |
| 终端主题同步 / 空状态按钮组                         | 两模式一致                                                |

## jsdom 与真实浏览器的断言边界

`jsdom` 不实现浏览器的焦点修正与布局引擎，以下断言在 jsdom 中「恒真/恒假」，会形成假信心：

| 断言类型 | jsdom 表现 | 真实浏览器（Chromium/WebView2） |
| --- | --- | --- |
| 元素 `disabled` 后焦点去向 | 焦点仍停留在元素上 | 焦点被移到 `<body>`（模态框外） |
| `dialog.contains(document.activeElement)` | 恒真（不会失焦） | `disabled` 后恒假 |
| `Tab` 是否逃出模态框 | 无焦点遍历顺序语义 | 按可聚焦元素集合真实遍历 |
| `pointer-events: none` / `opacity` 计算值 | 需真实样式表加载 | 需把 `styles/index.css` 全量注入 |

1. **焦点/键盘可达性/模态框契约**类断言必须在真实 Chromium 中验证（Playwright，`channel: msedge` 与 WebView2 同引擎）；jsdom 只用于锁属性存在与否与逻辑分支。
2. 真实浏览器验证时注入**完整** `styles/index.css`（缺某个 region 文件会因 `z-index`/定位缺失误报），用 esbuild/vite 打包真实组件而非重写简化版。
3. 结论必须附实测输出（`activeElement` 等计算值），不得仅凭 jsdom 通过宣称无障碍正确；需要不可重复点击时用 `aria-disabled` + `pointer-events: none`。

## 相关文件

- [mandatory-testing.md](./mandatory-testing.md)
- [quality-gates.md](./quality-gates.md)
- [design-system.md](./design-system.md)
- 技能 `desktop-e2e-wdio`（`adlo/e2e/` 的自动化冒烟）
