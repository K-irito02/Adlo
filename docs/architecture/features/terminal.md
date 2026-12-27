# 终端（Terminal）

> 术语以 [GLOSSARY.md](../../../GLOSSARY.md) 的「终端」分组为准：终端标签承载多个终端窗口，每个窗口对应一个终端会话（PTY shell）。
> 当前终端栈已从 xterm.js 全量迁移到 **libghostty-vt**（Rust 后端终端引擎 + 前端自建渲染器），详见 ADR 0057 与 [规格](../../superpowers/specs/2026-12-22-terminal-libghostty-vt-migration-design.md)。本文只做当前实现的文件地图与生命周期索引。

## 文件地图

| 层          | 文件                                                                                                                                                                                                                                                                              | 职责                                                                                                                                                                                                                                             |
| ----------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| 运行时单例  | `frontend/src/app/features/terminal/terminalPtyRuntime.ts`                                                                                                                                                                                                                        | PTY 创建/kill/激活、`pwd`/终止事件订阅、标签目录与输入缓冲                                                                                                                                                                                       |
| 会话账本    | `frontend/src/app/features/terminal/terminalSessionRegistry.ts`                                                                                                                                                                                                                   | created / live / retired 身份与 dims；teardown 策略的唯一账本                                                                                                                                                                                    |
| 传输适配    | `frontend/src/app/features/terminal/terminalTransport.ts`、`shared/ipc/pty-ws.ts`                                                                                                                                                                                                 | 桌面/浏览器共用的 `/pty` WebSocket 客户端：行为一致的终端命令、控制事件与二进制渲染/图片帧                                                                                                                                                       |
| 终端时钟    | `frontend/src/app/features/terminal/terminalTiming.ts`                                                                                                                                                                                                                            | PTY 就绪轮询与帧调度常量                                                                                                                                                                                                                         |
| 尺寸控制    | `frontend/src/app/features/terminal/terminalResizeController.ts`                                                                                                                                                                                                                  | rAF 合并尺寸请求，每帧至多提交一次最新网格（无冻结窗口；对标 Ghostty 连续 resize）                                                                                                                                                               |
| 视图 Hook   | `frontend/src/app/features/terminal/useTerminalPtyLifecycle.ts`、`useTerminalPaneController.ts`                                                                                                                                                                                   | 启动单例、活动标签激活 effect、转发输入/缩放/kill；面板与中心共用的窗格动作                                                                                                                                                                      |
| 视图组件    | `components/terminal/TerminalView.tsx`、`TerminalPaneView.tsx`                                                                                                                                                                                                                    | 单窗口渲染（WebGL2 主 / Canvas2D 降级）、输入与 IME 覆盖层（含几何感知预编辑列移位与随输入法选区移动的光标）、选区/复制粘贴、可配置查找栏、始终开启的无障碍语义层、错误提示                                                                                                  |
| 模型        | `features/terminal/model/terminalScreen.ts`、`terminalCursor.ts`、`terminalGlyphWidth.ts`、`terminalSelection.ts`、`terminalImageCache.ts`                                                                                                                                        | 帧/差分应用、光标呈现解析（闪烁/失焦空心/预编辑隐藏）、字符列宽（宽字符/emoji）、选区计算、Kitty 图片有界缓存                                                                                                                                    |
| 渲染器      | `features/terminal/renderer/terminalWebglRenderer.ts`、`terminalCanvas2dRenderer.ts`、`terminalFont.ts`、`terminalRendererTypes.ts`、`terminalCursorGeometry.ts`、`terminalGlyphGeometry.ts`、`terminalBlockGlyphs.ts`、`terminalBoxDrawingGlyphs.ts`、`terminalImageGeometry.ts` | 文本 run tile 图集（局部 `texSubImage2D` 上传与整帧预打包）、连字 shaping、整数设备像素网格与 `NEAREST` 采样、块元素/`ARMS` 框线几何、宽字符 2 格反色光标、颜色/选区/搜索/Kitty 图层绘制                                                         |
| 输入/快捷键 | `features/terminal/terminalInput.ts`、`shared/keybinds.ts`、`app/hooks/useKeyboardShortcuts.ts`、`useKeyCapture.ts`、`app/commands/defaultCommands.ts`、`features/terminal/useTerminalSplitShortcuts.ts`                                                                          | DOM 键事件→PTY/win32 键元数据（repeat/release、AltGraph 过滤）、终端查找（设置 → 快捷键可改绑，默认 `mod+alt+f`）、四向分屏快捷键（默认 `Alt+Shift+方向键`，仅终端上下文且输入框/可编辑控件不拦截）、系统/输入法保留组合拒绝录制、composing 跳过 |
| 协议        | `shared/ipc/terminal-protocol.ts`、`shared/ipc/pty.ts`、`shared/ipc/pty-ws.ts`                                                                                                                                                                                                    | 二进制帧解码：渲染帧 `0x01`（全量/脏行差分/`dirty=0` 纯光标部分帧、palette、cursor、placement 元数据）与图片像素帧 `0x02`；控制事件含 `mouseShape`                                                                                               |
| 性能计数    | `features/terminal/terminalPerfCounters.ts`、`app/utils/appPerfMetrics.ts`                                                                                                                                                                                                        | 帧/字节/绘制耗时/可见性计数，接入 `window.__adlPerf` 与 `perf-logs-*.jsonl`                                                                                                                                                                      |
| 网格/布局   | `components/terminal/TerminalPaneGrid.tsx`、`features/terminal/useTerminalPaneLayout.ts`、`terminalPaneLayout.ts`                                                                                                                                                                 | `mode + tree + freeRects` 布局、均分/自由模式、切分树与边界段拖拽（预览同步全部边界段）、按标签持久化                                                                                                                                            |
| 布局卡片    | `components/terminal/TerminalLayoutCard.tsx`                                                                                                                                                                                                                                      | 自定义布局：迷你图同源、交换位置、双击标注（不再提供排序重排）                                                                                                                                                                                   |
| 工具栏/菜单 | `features/terminal/TerminalPanel.tsx`（右侧）、`features/center/CenterTerminalView.tsx`（中心）、`components/terminal/TerminalAddPaneButton.tsx`、`TerminalShellSelector.tsx`、`useTerminalMenus.ts`                                                                              | 布局模式、恢复自动布局、增加终端（四象限直点/键盘方向键直分）、Shell/工作区绑定（含已注入 WSL 发行版）、中心新建终端选择器（终端类型/绑定工作区独立持久化）、更多操作；菜单项单行省略并提供 title                                                                                                                                                        |
| 状态        | `stores/slices/terminalSlice.ts`、`terminalSliceTypes.ts`                                                                                                                                                                                                                         | 标签/窗口/会话身份与持久化字段（含注入 WSL 列表、最近检测快照，以及中心选择器独立键 `adl:terminal.centerProfile` / `adl:terminal.centerWorkspaceId`）                                                                                                                                                                                                                   |
| WSL 检测与注入 | `crates/adl-env/src/wsl.rs`、`crates/server/src/handlers/env.rs`、`features/terminal/wslProfileGuard.ts`、`features/terminal-settings/TerminalSettings.tsx` | 手动检测（有界超时/退出码分类）、注入开关与失效守卫、三处菜单同源选项与设置组展示（ADR-0066）；宿主托管 OpenCode 生效时生成/登记 WSL 启动脚本（ADR-0068） |
| 侧栏标签树  | `features/workspace-terminal/useTerminalTabDnd.ts`、`terminalTabDnd.ts`、`terminalWorkspaceIds.ts`                                                                                                                                                                                | 标签行插入/工作区放入、跨工作区移动与顺序持久化                                                                                                                                                                                                  |
| 后端引擎    | `crates/server/src/terminal_engine.rs`、`crates/ghostty-vt/`                                                                                                                                                                                                                      | 每会话独占 OS 线程持有 `libghostty-vt` Terminal/RenderState；输出解析、帧编码、搜索/选区、Kitty 图片与动画定时、OSC 52 / Kitty 剪贴板桥（仅文本、仅聚焦会话，ADR-0067）                                                                                                                                   |
| 后端 PTY    | `crates/pty/src/*`、`crates/server/src/pty_ws.rs`                                                                                                                                                                                                                                 | 壳层解析（含 WSL 受管启动脚本参数）、ConPTY 会话、WS 帧/控制通道与背压                                                                                                                                                                                                      |
| ConPTY 宿主 | `crates/rust-pty`（vendored 补丁）、`src-tauri/resources/conpty/<arch>/`                                                                                                                                                                                                          | 外挂 OpenConsole 透传；加载失败回退 in-box（见下节）                                                                                                                                                                                             |
| 测试        | `features/terminal/__tests__/`、`components/terminal/__tests__/`、`crates/server/tests/pty_ws.rs`                                                                                                                                                                                 | 运行时、协议、渲染器/图片、布局、工具栏；后端 S1/S2 集成测试                                                                                                                                                                                     |

## 生命周期

1. 新建标签/窗口 → `activatePane` 收口所有激活。
2. `attachSession` 等待容器可测 → 按与 `TerminalView` 相同的字体度量 `proposeTerminalGrid` 得到出生尺寸 → `pty.create`（创建 WS 会话，由 `adl-server` 启动独占引擎线程）。
3. 成功后写 store `sessionId`（运行时会话账本）→ `TerminalView` 挂载并通过 bridge transport 订阅 `/pty` 的渲染帧与事件；首屏由后端全量帧补齐。
4. kill 只清 PTY 与运行时账本并标记窗格 `terminated`（保留已知会话 id 供状态展示）；再次激活会退役旧会话并创建新 PTY，新 `TerminalView` 以新 sessionId 重建画面。
5. 关闭窗口/标签时调用 `pty.kill`、退役会话账本、清理标签目录；替换失败、创建期间窗口被关或抛异常同样回收新会话。

## 尺寸策略

- **连续 resize（对标 Ghostty）**：`ResizeObserver` / 窗口 resize / 字体度量变化触发按 rAF 合并的 `requestFit`，每个动画帧至多测量并提交一次最新网格（同尺寸去重），不设静默冻结窗口。`TerminalView` 同时在 rAF 中按宿主新尺寸重设画布 backing store 与 CSS 像素尺寸并重绘旧网格，随后后端 reflow 帧按到达顺序连续收敛；拖拽时内容跟随宽度连续重排。视觉与交互模型见 ADR 0058。
- **渲染与几何**：后端 `RenderState` 按引擎实际列/行输出全量或脏行差分（含仅光标/可见性变化的 `dirty=0`、0 行部分帧）；`TerminalScreen.applyFrame` 维护视口行、颜色、光标与图片 placement（全量帧直接复用帧内行数据避免整屏空白 cell 预分配），渲染器在 rAF 中按共享 metrics 绘制。网格按整数设备像素吸附（`cellHeight/baseline` 同理）并记录 `glyphScaleX` 将字形水平缩放铺满整格；画布 backing 取 `round(CSS × dpr)`，canvas CSS 尺寸显式设为 `backing / dpr` 保证 1:1 设备像素；WebGL2 图集使用 `NEAREST` 采样并在 prepare 阶段统一预打包本帧文本 run 与实心 block 光标反色字形 tile（溢出重置后从头重排），按 tile 原生设备尺寸 1:1 绘制；Canvas2D 文本起点/基线同样吸附设备像素。Block Elements（U+2580–U+259F）与受支持的 Box Drawing `ARMS` 子集（`┃`/`╹`/同粗细直线/半线/转角/T/十字）按整数设备像素矩形绘制，其余框线字符回退字体字形；`drawNow` 检测 `devicePixelRatio` 变化后重测字体 metrics。
- **最小化/隐藏/视口坍缩**：`shouldFitTerminal` 跳过零尺寸/隐藏/坍缩视口测量（最小化实测 144×19，容器被 CSS 最小尺寸托到约 200×120），恢复可见后由 ResizeObserver / `visibilitychange` / 窗口 `resize` 重新收敛；隐藏视图不绘制，后端隐藏会话按 200 ms 节流帧发送；重新可见（`SetHidden(false)`）时除全量帧外重放当前 `scrollbar`（含 `mouseTracking`）与已宣布的 OSC 22 `mouseShape`，未请求过 OSC 22 的普通 shell 不广播隐式 `Text`（ADR-0062）。
- **滚动与滚轮交互**：垂直滚动条拖拽采用本地乐观浮点 offset（不等待后端回包）、指针移动按 rAF 合并，每帧至多发送一个 `scroll row` 且目标行变化才发送；拖拽位移应用 1.5× 增益以缩短长 scrollback 的拖动距离。拖动中后端旧 offset 不覆盖本地拇指，松手后保持预览到目标行确认（500ms 超时兜底），点击轨道即时本地定位。滚轮/触控板 delta 在 rAF 内累加合并为一次 `scroll delta`；鼠标跟踪模式 four/five 保持不变。
- **光标与焦点**：后端引擎默认开启光标闪烁（`DEFAULT_CURSOR_BLINK=true`，`reset`/RIS 后保持）；前端聚焦且终端请求闪烁时按 600ms 半周期实心/隐藏切换（`resolveTerminalCursor` 对标 Ghostty `renderer/cursor.zig` 优先级：视口缺失不渲染 → IME 预编辑期间隐藏画布光标 → 显式隐藏 → 失焦空心 `block-hollow` 静态可见 → 闪烁相位 → 终端样式）。IME 预编辑期间由预编辑覆盖层文本末尾的 DOM 光标块呈现光标；宽字符（含宽 emoji/区域指示符）首格或 `wideTail` 尾格的光标覆盖 2 格，实心 block 光标以单元格背景色重绘反色字形。光标位置/样式帧变化与键盘输入/粘贴/组字提交把闪烁相位重置为可见并重启 600ms 节拍；程序关闭 mode 12 时实心静止且不产生周期重绘；失焦/窗口失焦时停止闪烁定时器。鼠标指针按「非 mouseTracking 时链接优先 → OSC 22 请求形状 → mouseTracking 默认 `default` / 普通文本默认 `text`」应用，后端 `mouseShape` 控制事件与模式切换即时重算，不再残留旧 I-beam；视图重挂/重新可见后由后端重放当前控制状态（ADR-0062）。
- **输入与快捷键**：终端查找为可配置命令（设置 → 快捷键「终端查找」），默认 `mod+alt+f`（避开 Microsoft Pinyin `Ctrl+Shift+F` 简繁切换）；全局快捷键与录制跳过 composing/keyCode 229，录制系统/输入法保留组合时 warning 拒绝，`AltGraph`（AltGr 第三层字符）不匹配也不录制。win32 键记录仅在终端 `?9001h` 且客户端提供元数据时启用；keyup release 只对已发送 press/repeat 的按键发出，图片剪贴板粘贴发送成对 legacy Ctrl+V press+release 且不由 keyup 再发 release。输出侧支持 DEC `?2026h/l` 同步输出暂缓出帧（150ms 超时兜底）；纯输出不回底、用户输入/粘贴回底规则见下。
- **输入回底**：`Key`/`Text`/`Paste` 向 PTY 产生非空数据时，若视口不在底部则引擎先滚动到最底并强制全量帧（对齐 Ghostty `scroll-to-bottom` 默认 `keystroke, no-output`）；仅输出到达而用户停在历史视口时不抢回底部。
- **IME 预编辑与文本重排**：组字期间预编辑覆盖层占用光标列起的列宽（预编辑文本列数 + 末尾光标 1 列），WebGL2/Canvas2D 在渲染层仅把当前行后续纯文本单元格右移并裁剪行尾溢出；背景填充、几何字形（块元素/受支持框线与边框）保持原位；选区、搜索高亮与行选区叠加层共用同一几何感知列映射并跳过固定几何列。预编辑光标位于覆盖层内并跟随隐藏输入框的输入法选区（方向键可在预编辑内移动光标），组字按键不发送 PTY；后端屏幕缓冲与 PTY 提交协议保持不变，提交/取消后恢复原行渲染。
- **终端剪贴板桥（OSC 52 / Kitty clipboard）**：后端引擎注册剪贴板写/读回调，把文本类协议请求转接到宿主系统剪贴板：只接受标准文本表示，空载荷清空剪贴板，空字符串写入零长度文本表示（区别于清空到无格式），无文本读取与读取失败区分；错误按拒绝/不支持/忙/IO 结果映射，列表仅在成功且有文本时声明可用。门控 fail-closed：会话默认不可访问宿主剪贴板，仅活动、可见、输入框聚焦且窗口聚焦的前台终端的焦点事件放行；窗口失焦、会话/传输切换与视图卸载时撤销旧焦点，后台/隐藏会话读写被拒绝（ADR-0067）。
- **WSL 托管 CLI 启动**：宿主托管 OpenCode 生效时，后端在受管数据目录生成 WSL 启动脚本、`opencode` 包装与 Bash 初始化脚本（读取 `/etc/profile` 与用户配置后把托管目录前置到会话 PATH）；WSL Shell 解析把 `/bin/sh <Linux 路径>` 启动脚本作为 `wsl.exe --distribution` 参数，未登记或路径无法转换时保持原参数，内置 Bash 解析到 `wsl.exe` 时同样走该启动参数。非强制环境变量仅在发行版内未设置/为空时导出以保留用户值，强制 XDG 隔离变量仍覆盖并写入 `WSLENV`；宿主托管未生效时不改动 WSL PATH 与用户既有文件（ADR-0068）。
- **工具栏菜单外点关闭**：「更多操作」/ Shell 菜单在 `document` 捕获阶段监听 `pointerdown` 判断外点；终端画布 `pointerdown` 的 `preventDefault` 会抑制兼容 `mousedown`，因此不再依赖冒泡的 `mousedown`。
- **PSReadLine 限制**：放宽已折行的提示符后，PSReadLine 缓存的 `_initialX` 仍可能把输入写到旧列；终端侧无法恢复（上游 `#3637`，Windows Terminal/VS Code 同样复现）。边界与临时规避见 [psreadline-resize-anchor-2026-12-13.md](../../knowledge-base/interaction/terminal/psreadline-resize-anchor-2026-12-13.md)。

## 输出链路（Windows ConPTY）

PTY 由 `adl-pty` 经 rust-pty 创建。宿主实现有两套，按可用性选择：

- **外挂 OpenConsole（首选）**：`adl-pty` 的 `ensure_conpty_library()` 在首次建会话前从 `<exe_dir>/resources/conpty/<arch>/conpty.dll` 加载 Microsoft 的 `conpty.dll`（`<arch>` = `x64`/`arm64`/`x86`，当前随包只有 `x64`），同目录必须有 `OpenConsole.exe`。该宿主把子进程的 VT 输出**逐字节透传**，不做 conhost 差分重绘。
- **in-box conhost（回退）**：DLL 缺失/加载失败时 `warn` 并继续用 kernel32 的实现；终端仍可用，但会重新出现「重绘 vs TUI 自绘」的残影。

约束：

- 创建/关闭/调整三个函数必须**同源**（外挂 `HPCON` 不能交给 in-box 释放或 resize）；vendored `rust-pty` 在进程内只解析一次并在三处共用。
- `dwFlags` 固定 0：该版 OpenConsole 默认即 passthrough；历史 `0x8` 已改名 `GLYPH_WIDTH_GRAPHEMES`，不要按老资料传。
- 资源随 `bundle.resources` 分发；资产来源与校验值见 `src-tauri/resources/conpty/VENDORED.md`，补丁见 `crates/rust-pty/VENDORED.md`，源码锁见 `crates/pty/tests/conpty_passthrough.rs`。

### 输出合批与背压

| 层         | 行为                                                                                                  | 位置                                                                                      |
| ---------- | ----------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------- |
| PTY 读取   | 按 32 KiB / 8 ms 攒批（硬上限 256 KiB），EOF 前先发尾批再发 `terminated`                              | `crates/pty/src/coalesce.rs`、`session_manager.rs`                                        |
| 引擎线程   | 每会话独占线程消费有界命令队列；输出写入 libghostty-vt；按 rAF/节流条件出帧，隐藏会话 200 ms 帧间隔   | `crates/server/src/terminal_engine.rs`                                                    |
| WS 出站    | **有界**队列（256 帧）；队满时阻塞投递反向暂停引擎与 PTY 读取；发送任务整批 `feed` + 一次 `flush`     | `crates/server/src/pty_ws.rs`                                                             |
| 前端帧处理 | 只在可见视图 rAF 中应用/绘制；WebGL2 主渲染、上下文不可用或丢失降级 Canvas2D；图片缓存 32 MB 有界淘汰 | `TerminalView`、`terminalWebglRenderer`、`terminalCanvas2dRenderer`、`terminalImageCache` |

### resize 顺序与 PTY 确认

- **引擎延迟切网格**：`EngineCommand::Resize` 只记录待应用 resize 并发送 `PtyOp::Resize`，不立即调用本地网格调整、不置强制帧；收到 `ResizeApplied`（含失败）后才按既有单元格度量调整本地网格并置强制全量帧，失败记录 warn 且不切网格（ADR 0069）。
- **reader 先排空旧几何输出**：`PtyCommand::Resize` 先投递合批器旧输出，再在同一把 master 锁内执行 `drain_before_resize`：排空已完成的取消/在途读取结果、无在途读时同步读空管道缓冲直到 `PeekNamedPipe` 报空（50 ms wall-clock 预算）、在途读以 5 ms wall-clock 预算/1 ms 轮询等待落地（不探测同步管道，避免 `PeekNamedPipe` 与在途 `ReadFile` 互锁）、各退出路径返回前复检 `Ready`；之后才 `m.resize` 并 `emit_resized`。超预算未落地、管道无可读字节或剩余缓冲字节按 resize 后流处理。
- **vendored 能力与源码锁**：`crates/rust-pty` 补丁 4 提供 `take_ready_read` / `read_in_progress` / `read_available_now`；同步步骤见 `crates/rust-pty/VENDORED.md`，源码锁见 `crates/pty/tests/conpty_passthrough.rs`。helper 单测覆盖在途读等待、退出前复检、`Ready` 竞态、无固定上限读空与预算退出；引擎用例锁定 ack 前按旧网格解析、ack 后按新网格裁切，集成 `pty_ws_resize_updates_grid_and_emits_matching_frame` 覆盖真实同步管道 resize。

## 浏览器模式

- 浏览器预览与 Tauri 桌面共用同一 `adl-server` `/pty` WebSocket 协议与后端引擎。
- 浏览器模式要求 `adl-server` 可达（`resolveAdlServerBaseUrl()` + `/health` 探针）：可达时走真实后端；不可达时 `preview-pty-bridge` 明确返回不可用错误（终端窗格显示不可用提示），不保留 xterm 或 Vite 假终端兜底。
- `TerminalView` 经 `window.digitalLife.pty.subscribeFrames/subscribeEvents` 接收二进制帧与控制事件；图片像素帧 `0x02` 经控制事件通道分发。

## 布局持久化

- `terminalPaneLayoutStore` 按标签 id 保存 `mode`（equal/free）、`tree`（切分拓扑树：叶子 = paneId 或末行空位占位 `null`；分支 = `row` 左右 / `column` 上下 + ratio，两模式都保留）与 `freeRects`（自由模式按 paneId 键控的归一化矩形；进入自由模式时从 tree 派生初始几何）。
- 均分模式的窗格矩形与边界段由 `tree` 派生（每个 split 节点一条段，路径 `r` / `r.0` / `r.1` 写到 `data-divider-path`）；四向分屏用 `splitLeaf` 替换目标叶；边界拖拽 `dragTreeDivider` 只改目标节点比例并按最小窗格尺寸夹取，拖拽期按最新树刷新全部窗格与全部边界段，取消/卸载恢复基准树几何。
- 「恢复自动布局」保留当前 `tree` 拓扑并把各分割节点比例递归设为 0.5（同层均分）；自由模式点击时切回 equal 并按保留的树拓扑均分；自由模式点「均分」按 `tree` 原比例恢复原布局。
- 活动窗口高亮默认关闭（store 初始值、持久化回退与网格 prop 一致）；用户可在「更多操作」菜单开启并持久化，显式持久化 `true` 重启后仍开启（ADR-0062）。
- 自定义布局卡片只在 equal 模式提供，交换窗格在树中互换叶子身份（自由模式同步交换 `freeRects`），标注同样按标签持久化；旧版按槽位拖拽排序已移除。
- 旧版 v0.1.11 `equal` 网格的 `colFractions`/`rowFractions` 读盘换算为同比例网格树（末行空位保留为 `null` 占位叶），旧 `free` 模式的 `rects` 保留为 `freeRects` 并用旧网格比例建树（ADR-0065）。
- 右侧终端侧栏的终端标签支持指针拖拽：标签行上下半区为目标标签前/后插入（可跨工作区并写回目标 workspaceId），拖到工作区头/空白区为放入该工作区末尾；`sortOrder` 与 `workspaceId` 写回持久化标签数组。经中心显示再返回右侧面板只改 `location`，不改所属工作区。
- 中心终端「新建终端」选择器的终端类型与绑定工作区各自独立持久化（`adl:terminal.centerProfile` / `adl:terminal.centerWorkspaceId`），不读取也不写入右侧终端面板的 Shell/工作区字段；WSL 引用失效复位同时清理中心选择器 profile，失效工作区按现有守卫回退默认目录。

## 调试入口

- dev 模式在 DevTools Performance 面板看 `adl:terminal:*` 标记（`path` 含 attach/pty-return 等）。
- 性能采样本地测试构建默认开启、dev 需显式请求（ADR 0060；正式发布编译期关闭，ADR 0056）：每 10 s 采样并写 `<logs>/perf-logs-*.jsonl`（2h 时间窗 / 最近 12 文件 / 16MiB 分片）。手动入口 `window.__adlPerf` 的 `snapshot()` / `start(ms)` / `stop()` / `samples()` / `reset()`。字段口径与基准见 [terminal-libghostty-vt-perf.md](../../performance/terminal-libghostty-vt-perf.md)。
- 尺寸/渲染器日志统一前缀 `[adl-terminal]`（`console.debug`，`!TEST` 门控）；终端配置/错误见应用日志与浏览器控制台。
- 「终端空白 / 画不出东西」：先用 CDP `Runtime.evaluate` 检查 `[data-terminal-host]` 尺寸、`[data-terminal-view]` 的 `data-renderer` 与 `window.__adlPerf.snapshot().terminals`；再对比 `/pty` 是否收到二进制帧（渲染帧首字节 `0x01`、图片帧 `0x02`）。WebGL2 不可用或 context lost 会自动降级 Canvas2D，仍失败时检查 canvas 上下文与帧订阅。
- 后端日志与调试端口见 [session-evidence.md](../../agents/session-evidence.md)；`ui-probe.mjs` / `cdp-eval.mjs` 用法见 [commands.md](../../../../.agents/rules/commands.md)。

## 行为变更影响面索引

> 改动下表中的终端行为时，按表同步对应 ADR、GLOSSARY、操作手册与分析/沉淀文档，避免 P5 靠全仓 grep 重建影响面。`docs/analysis/adlo/features/terminal-system.md` 仅是 xterm 时期历史分析，不随现行行为更新。

| 行为域 | 决策 / 架构 | 手册 / 分析与沉淀 |
| --- | --- | --- |
| IME 预编辑列移位与光标 | ADR 0059、0061；本文「IME 预编辑与文本重排」 | `docs/operations/ui-manual/rightpanel/tools/terminal.md`；GLOSSARY「终端渲染器」 |
| OSC 52 / Kitty 剪贴板桥 | ADR 0067；本文「终端剪贴板桥」 | ui-manual terminal.md；GLOSSARY「终端剪贴板桥」；`docs/analysis/adlo/features/rust-crates.md`、`docs/analysis/adlo/03-package-index.md` |
| WSL 受管启动 / 宿主托管 CLI | ADR 0005、0010、0066、0068 | ui-manual terminal.md；GLOSSARY「WSL 托管启动」「终端注入」；`docs/analysis/adlo/features/rust-crates.md`、`docs/analysis/adlo/03-package-index.md`；`docs/knowledge-base/interaction/terminal/` |
| 中心新建终端选择器持久化 | ADR 0066 修订；本文「布局持久化」 | ui-manual terminal.md；GLOSSARY「中心新建终端选择器」「终端 Shell 类型」 |
| 终端引擎 / 渲染器 / 布局 / 快捷键 | ADR 0050、0057–0062、0065、0069 | 本文文件地图；`docs/knowledge-base/interaction/terminal/`；`docs/analysis/adlo/features/terminal-system.md` 仅作历史溯源 |
| resize 顺序 / PTY 确认 | ADR 0069；本文「resize 顺序与 PTY 确认」 | `docs/knowledge-base/interaction/terminal/terminal-resize-ack-drain-2026-12-27.md`；`crates/rust-pty/VENDORED.md` |
