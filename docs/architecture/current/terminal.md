# 终端

一个终端标签承载终端窗口，每个窗口对应一个 PTY 会话。终端由 libghostty-vt 引擎（Rust）解析并下发帧，前端自绘；现行设计见 [ADR 0057](../../adr/0057-terminal-engine-libghostty-vt.md)和[迁移规格](../../superpowers/specs/2026-12-22-terminal-libghostty-vt-migration-design.md)。

| 层 | 实现入口 | 边界 |
| --- | --- | --- |
| 运行时与账本 | `frontend/src/app/features/terminal/terminalPtyRuntime.ts` · `terminalSessionRegistry.ts` | PTY 创建、激活、终止、会话身份、teardown；账本唯一归属 |
| 传输与尺寸 | `frontend/src/app/features/terminal/terminalTransport.ts` · `terminalResizeController.ts` | WS 二进制协议，rAF 合并尺寸；每帧最多提交一次 |
| 视图与输入 | `frontend/src/app/components/terminal/TerminalView.tsx` · `frontend/src/shared/ipc/terminal-protocol.ts` | WebGL2 主渲染/Canvas2D 降级、IME、选区、搜索、剪贴板、无障碍与协议；数据/绘制模块见 [终端源码参照](../../analysis/adlo/frontend.md#功能簇) |
| 布局与入口 | `frontend/src/app/components/terminal/TerminalPaneGrid.tsx` · `frontend/src/app/features/terminal/terminalPaneLayout.ts` | equal/free 共用 tree 拓扑与 freeRects；右侧与中心共用动作，侧栏管理归属和顺序 |
| 后端与部署 | `adlo/crates/pty/` · `adlo/crates/server/src/pty_ws.rs` · `adlo/crates/server/src/terminal_engine.rs` | Shell、ConPTY、有界 WS 与每会话独占线程的 Terminal/RenderState |

## 生命周期与交互

1. `activatePane` 选活动目标；`attachSession` 等容器可测，以实际字体度量求初始网格，经 WS 创建会话。后端返回首帧，前端挂载后订阅帧/控制事件。创建取消或失败也清理会话；关闭先 kill、退役账本、清目录。没连上报后真实服务时显示不可用，不用 xterm、Vite 假终端或记忆数据充数。
2. 前端只按帧绘制，后端处理输出、查询、图片和动画计时；全量帧用于首屏或恢复，正常按增量和光标局部更新。纯输出不把用户暂停的历史视口抢回底部，产生非空输入则回底。
3. 隐藏、最小化会话不绘制；恢复后请求新帧以及当前滚轮、鼠标形状状态。可见性重挂不向普通 shell 广播隐式 `Text`。resize 经 PTY ack 后切网格，见 [ADR 0069](../../adr/0069-terminal-resize-waits-for-pty-ack.md)。
4. 连续 reflow、整数设备像素网格、宽字符光标、IME 预编辑列移位、几何框线和 WebGL 图集共用 metrics；彩色 emoji 独立成 run 并走彩色纹理批次保留原生 RGB，普通文本仍按前景色 alpha 着色。字体和 DPR 变化会刷新，背景与固定几何不移位；拖动滚动条采用本地目标，不等旧 offset 回包才移动。
5. 输入、快捷键与终端查找有上下文边界：AltGr 与 composing 不误录，保留组合被拒绝。默认查找 `mod+alt+f`、四向分屏 `Alt+Shift+方向键`；活动窗格高亮默认关闭。见 [ADR 0059](../../adr/0059-terminal-cursor-blink-scroll-and-menu-behavior.md)、[ADR 0062](../../adr/0062-terminal-control-replay-and-active-highlight-default.md)。
6. OSC 52/Kitty 只读写文本，仅活动、可见、窗口与输入框同时聚焦的前台会话可用；失焦、切换、卸载撤销权限。宿主 OpenCode 生效时才生成受管 WSL 启动脚本与环境变量，保留用户非强制配置；包装优先执行发行版内原生 ELF `opencode`，找不到时才回退托管 Windows 可执行文件；见 [ADR 0067](../../adr/0067-terminal-osc52-clipboard-bridge.md)、[ADR 0068](../../adr/0068-wsl-hosted-cli-launch.md)。

## 背压、宿主和布局

- PTY 读取按 32 KiB / 8 ms 攒批，硬上限 256 KiB；WS 出站 256 帧有界，过载反压至上游；图片缓存 32 MiB。见 [ADR 0052](../../adr/0052-terminal-output-coalescing-and-backpressure.md)。
- Windows 首选随包 `OpenConsole.exe` + `conpty.dll` 透传，DLL 加载失败才回退 in-box；创建/关闭/尺寸三处使用同一源，不混用它厂 HPCON；宿主版本与补丁来源见 [资源归档](../../../adlo/src-tauri/resources/conpty/VENDORED.md) 与 [补丁记录](../../../adlo/crates/rust-pty/VENDORED.md)。见 [ADR 0050](../../adr/0050-terminal-pty-uses-bundled-openconsole.md)。
- 布局由 paneId 稳定身份管理，split 为 row/column + ratio；拖动改比例并夹最小窗格。均分模式保拓扑，自由模式保留 tree 与独立矩形，互换不丢位置；恢复自动布局不等于自由恢复或重排。见 [ADR 0065](../../adr/0065-terminal-pane-layout-tree-and-restore.md)。右侧返回中心只改宿主；Shell 与工作区可选择独立持久化。WSL 仅手动检测，失效项从可用菜单过滤但保留设置反馈；轮廓与字段见 [终端源码参照](../../analysis/adlo/features/terminal-reference.md)。

## 调试与性能

- 空白/不渲染先查 `[data-terminal-host]` 尺寸、`[data-terminal-view]` 的渲染器和实际 `/pty` 帧，WebGL2 丢失时确认是否回退 Canvas2D。`[adl-terminal]` 是渲染日志前缀；见[会话取证](../../agents/session-evidence.md)。
- `window.__adlPerf` 的开关、滚动文件、字段由 [日志手册](../../development/logs.md) 持有；测量基线与历史见 [性能记录](../../performance/terminal-libghostty-vt-perf.md)。PSReadLine 重折后的 `_initialX` 属上游限制，见 [已知复现](../../knowledge-base/interaction/terminal/psreadline-resize-anchor-2026-12-13.md)。

## 变更时同步

IME、剪贴板、WSL、中心配置、布局与 resize 变动时核对相关 ADR、[术语表](../../../GLOSSARY.md)和 [终端 UI 手册](../../operations/ui-manual/rightpanel/tools/terminal.md)；PTY crate 与只读历史分析入口见 [Rust 源码图](../../analysis/adlo/rust-references.md)。
