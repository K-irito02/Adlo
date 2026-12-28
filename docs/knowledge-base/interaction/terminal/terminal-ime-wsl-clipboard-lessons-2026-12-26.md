# 终端 IME / WSL 托管启动 / OSC 52 剪贴板 / 选择器持久化经验（2026-12-26）

四个终端问题的根因与可复用修复要点（现行架构见 [terminal.md](../../../architecture/features/terminal.md)，决策见 ADR-0061 / 0067 / 0068）：

## 1. IME 预编辑只移纯文本单元格

- 预编辑覆盖层占用列宽时，不能按列号直接把整行所有 cell 右移：背景填充、按整数设备像素绘制的几何字形（块元素 / 受支持框线）与边框保持原位，只有纯文本单元格移位并裁剪行尾溢出。
- 选区、搜索高亮与行选区叠加层必须共用同一份「几何感知列映射」（目标列撞上固定几何字形或越界即丢弃），否则叠加层会画到未移动的几何列或占位空白列上。
- 预编辑光标位置取自隐藏 textarea 的 `selectionStart/End`：方向键可在预编辑内部移动光标并实时重绘覆盖层 caret；组字按键仍不得发给 PTY。

## 2. WSL 内联脚本会被 Windows 侧展开

- `wsl.exe --distribution <d> -- /bin/sh -c <含 $ 的脚本>` 会在 Windows 侧被外层展开，`$shell` 提前变空导致 `exec "" -l` / `Permission denied`；改为把启动脚本预生成在受管数据目录，只向 `wsl.exe` 传 `/bin/sh <Linux 路径>` 纯路径参数。
- 生成 `opencode` 包装（2.x 加 `--standalone`）、Bash 初始化 rc（先 `/etc/profile` + 用户配置，再把受管目录前置到 PATH）与启动脚本；仅在宿主托管实际生效时生成/登记，未生效时不改动 WSL PATH 与用户既有文件。
- 非强制托管环境变量仅在 Linux 当前值为空或未设置时导出以保留用户配置，强制 XDG 隔离变量仍覆盖；所有键写入 `WSLENV` 才可透传给 Windows 子进程。
- Shell 解析对已登记 launcher 走 `--distribution <d> -- /bin/sh <mnt 路径>`，未登记或路径无法转换时保留原参数；内置 Bash 解析到 `wsl.exe` 也须复用同一启动参数（不要漏掉回退分支）。

## 3. OSC 52 剪贴板桥 fail-closed

- libghostty-vt 未注册 `CLIPBOARD_WRITE` / `CLIPBOARD_READ` 时静默忽略 OSC 52；WSL Linux TUI 缺少 X11/Wayland 剪贴板工具时复制粘贴失效。桥接仅处理纯文本，空载荷清空剪贴板，空字符串写入零长度文本表示（与清空到无格式不同），无文本读取与读取失败分别映射为「无内容」与结构化错误结果，列表仅在成功且有文本时声明可用。
- 焦点门控默认必须 fail-closed；焦点更新与编码必须走同一边界（如 `apply_focus`），避免测试绕过命令接线。前端只在终端 active + 可见 + 隐藏输入框聚焦 + 窗口聚焦时上报 `Focus(true)`，并在窗口失焦、session/transport 切换、组件卸载时向旧 transport 撤销焦点；后台/隐藏会话保持不可读写。

## 4. 中心选择器与右侧面板持久化解耦

- 中心「新建终端」选择器的终端类型与绑定工作区使用独立持久键，不读取也不写入右侧面板的 Shell/工作区状态；WSL 引用复位同时清理中心 profile 键。回归测试需直接断言落盘键（un-inject 后 `localStorage` 仍含中心键），仅验证渲染状态无法锁住 persistence。
- 默认值/水合校验在持久化 registry 集中登记，避免组件初始值与右侧面板隐式共享。

## 5. WSL 互操作隐藏旧 conhost 与彩色 emoji（2026-12-28）

- **现象**：WSL 发行版终端中 OpenCode TUI 元素错位、缺字与残影，彩色 emoji 显示为实心白方块；Windows 原生 PowerShell 同版本正常。
- **根因 A（WSL 路径）**：WSL 受管 `opencode` 包装脚本经 WSL 互操作拉起 Windows `opencode.exe`，Windows 控制台程序被 WSL 隐藏的旧 conhost 接管。同一 Adlo 引擎下，PowerShell 直连的 Windows 程序收到 libghostty 应答（DA1 `ESC[?62;22c`、DECRQM `ESC[?2027;2$y`），WSL 互操作收到旧 conhost 应答（DA1 `ESC[?61;6;...c`、DECRQM `ESC[?2027;0$y`），且输出经它重渲染；TUI 拿不到 Adlo 的 grapheme/宽度语义，产生与网格不一致的错位与残留。发行版内已有 Linux 原生 ELF `opencode` 时仍被前面的 Windows 托管 exe 覆盖。
- **根因 B（彩色 emoji）**：WebGL2 文本批次用 `uMode=1` 只取纹理 alpha 乘前景色；彩色 emoji 由白色 `fillText` 在 canvas 产出彩色 RGBA，按 alpha 着色后丢失 RGB 并变成实心前景色块。普通文本必须继续按 alpha 着色，不能整批改成彩色模式。
- **修复**：WSL shim 顶部先按 `PATH` 与 `$HOME/.opencode/bin` 查找可执行 ELF 原生 `opencode`（排除自身目录），命中直接 `exec` 且不导出托管环境变量；找不到原生版本时才回退托管 Windows exe。前端用 `hasColorEmojiCandidate` 把可能彩色的 emoji 单元格独立成 run；WebGL 栅格化后采样像素（通道差或任一通道低于 245 的非白等通道像素）判定彩色 tile，走独立 `uMode=2` 白色顶点色批次保留 RGB；实心光标反色字形同样区分彩色批次。
- **边界**：纯白/近白（各通道 ≥ 245）的等通道 emoji 像素与白色文本字形不可区分，仍按非彩色 tile 走前景色 alpha；更完整的覆盖需要字形来源或元数据判据。
- **验证要点**：同一引擎下 PowerShell 与 WSL 的终端查询应答对照、"WSL 原生 ELF 优先 / 无原生回退 / `$HOME` 命中"三种 shim 脚本实测、WebGL 彩色批次与普通文本批次断言、dev 实例 PowerShell 输出彩色 emoji 截图与语义行。

## 验证接缝

- 前端：preedit 列移位/重叠层跳过固定几何列、焦点上报条件与撤销、中心选择器独立持久化均有删除性 red-proof；Rust：桥错误结果映射表、available 选择条件、OSC 52 空读回复、WSL launcher 参数与 rc/wrapper 文本断言。
- 漏测边界：真实 Windows 剪贴板调用与真实 WebView2/IME、WSL 桌面交互由手动实测覆盖。
