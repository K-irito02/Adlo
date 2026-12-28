# 终端快捷键隔离、输入协议与渲染几何补充决策

## 背景

libghostty-vt 迁移与 Ghostty 行为对齐（ADR 0057–0059）之后，真实 OpenCode TUI 与 Microsoft Pinyin 环境中仍暴露出输入/渲染细节问题：

- 终端查找硬编码 `Ctrl+Shift+F`，与 Microsoft Pinyin 的简繁切换快捷键重叠；全局快捷键与键位录制未跳过 IME composing，也不识别系统/输入法保留组合。
- 仅光标移动/显示隐藏时 libghostty-vt 返回 `Dirty::False`，后端直接丢帧；win32 输入协议与 DEC `?2026h/l` 同步输出未完整接线；未配对的 keyup release 会发给 win32 应用；OpenCode 用 OSC 22 请求默认鼠标指针但宿主未读取。
- 浮点 `cellWidth` 与字体抗锯齿导致块字符/相邻字形缝隙；`┃`/`╹` 等框线字符走字形时有行间锯齿；宽字符光标只画 1 格且不反色；IME 预编辑的画布光标块盖住首字母；光标闪烁相位不随移动/输入重置。

## 决定

1. **快捷键与系统/IME 隔离**：终端查找纳入可配置命令 `terminal.search`，默认 `mod+alt+f`（避开 Microsoft Pinyin 默认 `Ctrl+Shift+F` 简繁切换）；全局快捷键与键位录制跳过 `isComposing`/keyCode 229；系统/IME 保留组合（`mod+shift+f`、`ctrl+space`、`shift+space`、`ctrl+.` 等，Windows `meta` 即 Win 组合）在录制时拒绝并显示 warning toast；`AltGraph`（AltGr 第三层字符输入）既不匹配任何应用快捷键，也不能被录制（`recordKeybind` 返回 null、搜索捕获跳过）。
2. **终端渲染几何**：网格按整数设备像素吸附并记录 `glyphScaleX` 将字形水平缩放到整格；WebGL 图集使用 `NEAREST` 采样并在 prepare 阶段预打包本帧文本 run 与实心 block 光标反色字形 tile；Block Elements 与受支持的 Box Drawing `ARMS` 子集（含 `┃`、`╹`、同粗细直线/半线/转角/T/十字）按整数设备像素矩形绘制，其余框线字符回退字体字形。2026-12-28 修订：可能渲染为彩色 emoji 的单元格单独成 run，栅格化按像素判定彩色 tile（通道差或非白等通道黑/灰像素）并以彩色纹理批次保留原生 RGB，普通字形继续按前景色 alpha 着色；实心光标反色字形同样区分彩色批次。
3. **光标、IME 与指针**：IME 预编辑期间隐藏画布光标，在预编辑覆盖层文本末尾绘制 DOM 光标块；光标落在宽字符首/尾格时覆盖 2 格并用单元格背景色重绘反色字形；光标位置/样式帧变化与键盘输入/粘贴/组字提交重置闪烁为可见并重启 600ms 节拍；OSC 22 鼠标形状经后端 `mouseShape` 控制事件转发，前端按「非 mouseTracking 时链接优先 > OSC 22 请求 > mouseTracking 默认 default / 普通文本默认 text」应用；`mouseTracking` 切换不再残留旧 I-beam。2026-12-25 修订：IME 预编辑在渲染层占用光标处列宽（预编辑文本列数 + 末尾光标 1 列），当前行后续单元格右移并在行尾裁剪溢出，选区/搜索/行选区叠加同步右移；2026-12-26 修订：右移只作用于纯文本单元格，背景填充、几何字形（块元素/受支持框线）与边框保持原位，选区/搜索/行选区叠加层共用同一几何感知列映射并跳过固定几何列；预编辑光标跟随隐藏输入框的输入法选区（方向键可在预编辑内移动光标），组字按键仍不发送 PTY；后端屏幕缓冲与 PTY 提交协议不变。
4. **输入/输出协议补齐**：终端引擎仅在客户端提供 win32 元数据且终端启用 `?9001h` 时发送 win32 键记录，keyup release 仅对已实际发送 press/repeat 的按键发送；图片剪贴板粘贴发送成对 legacy Ctrl+V press+release（无 win32 元数据，不登记 keyup 配对）；引擎响应 `?2026h/l` 暂缓出帧并以 150ms 超时兜底；`Dirty::False` 但光标变化的帧以 `dirty=0`、0 行部分帧发送。

## 考虑过的替代方案

- **保留 `Ctrl+Shift+F` 作为默认终端查找**：与大量中文用户的输入法简繁切换直接冲突，触发系统动作同时被应用拦截；改为可配置命令并默认 `Ctrl+Alt+F`，用户仍可按需改绑。
- **拦截系统/IME 保留组合后仍允许录制**：会产生保存后永不触发的死绑定并误导用户；录制期直接拒绝并提示更明确。
- **把 AltGr 仅从匹配侧排除但允许录制**：同样形成永不触发的死绑定；匹配、录制与搜索捕获三处共享同一 AltGraph 判定。
- **只给终端的 `text`/`default` 指针做 CSS 兜底**：忽略应用通过 OSC 22 请求的 `pointer`/`progress`/`not-allowed` 等形状且模式切换会残留旧光标；改为转发完整 OSC 22 形状。
- **把全部 Box Drawing 字符都几何化**：双线/虚线/混合粗细/斜线尚无对应矩形模型，强行几何化会破坏字形；只几何化 `ARMS` 子集，其余保持字体回退。
- **在预编辑起点显示实心画布光标**：会垫/盖第一个预编辑字符；改为隐藏画布光标并由覆盖层末尾 caret 呈现。

## 后果

- 默认终端查找为 `Ctrl+Alt+F`，可在设置 → 快捷键（`terminal.search`）改绑；`Ctrl+Shift+F` 不再被 Adlo 拦截；录制保留组合给出 warning toast 且不保存。
- 块字符、`┃`/`╹` 蓝杠、宽字符反色光标、IME 末尾 caret 在真实浏览器/PTY 探针中与 PowerShell/预期逐像素一致；OSC 22 形状事件 `mouseShape` 在四端桥接协议中可用；IME 预编辑期间占位文本/已确认文本随预编辑右移、背景填充/几何字形/边框保持原位，光标可在预编辑内随方向键移动。
- 单帧所需图集 tile 超过一张 2048 图集容量时 `prepareFrameTiles` 4 次重启后仍会回退主循环栅格化并在重置后重建；图集容量属既有边界。

## 相关

- 前序：[0057 终端引擎迁移到 Rust 原生 libghostty-vt](./0057-terminal-engine-libghostty-vt.md)、[0058 终端连续 resize 与滚动交互按 Ghostty 模型收敛](./0058-terminal-continuous-resize-and-smooth-scroll.md)、[0059 终端光标闪烁、输入回底、拖拽增益与菜单外点关闭对齐 Ghostty 默认](./0059-terminal-cursor-blink-scroll-and-menu-behavior.md)（0059 的预编辑光标表现由本 ADR 修订）
- 架构：[终端](../../architecture/features/terminal.md)
- UI 手册：[终端工具面板](../../operations/ui-manual/rightpanel/tools/terminal.md)
- 进度记录：[progress-2026-12-23-223416.md](../root-cause-to-close/2026-12/progress-2026-12-23-223416.md)
