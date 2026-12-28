# adlo-rune

Adlo Rune 壳骨架（Slice 4）：同一份 `src/lib.rs` 同时面向桌面与 `wasm32`，通过
`ADL_SERVER_URL`（或 `ADL_SERVER_PORT`）连接本地 `adl-server`，使用
`/health`、`/env/status`、`/env/install`、`/env/recheck`、`/env/select-source`
以及 `/dsh/source-status`、`/opencode/source-status`：

- **首启运行准备**：固定顺序 `node → git → bash → cef → dsh → opencode`；
  node/git/cef 由宿主托管安装（`/env/install` + 轮询 `/env/status`），bash 在宿主 Git 就绪后验证，
  dsh/opencode 从 source-status 检测系统/宿主已装；完成后可钉定宿主来源。
- **设置 · 环境 → 基础依赖**：展示六项依赖状态/版本/路径；CEF 行为只读（无来源下拉/安装/卸载/自定义路径），
  保留每行刷新（`/env/recheck`）与全量重新检测。
- **文件与变更**：读取 `/workspace/current`、`/workspace/tree`、`/workspace/git/status`，
  展示当前工作区文件树（扁平限深/限数）与 Git 分支 + staged/unstaged/untracked/conflicts 变更列表，
  支持刷新。
- **终端**：native 通过 `/pty` WebSocket 连接 `adl-server`（`create` → `created`、二进制渲染帧
  `WIRE_RENDER_FRAME` 解码为屏幕行、`input` 发送回车输入、`resize` 尺寸调整、断线自动 1s 重连与手动重连）；
  输入框使用 Rune `TextEdit`，自带 IME 组合输入；wasm 端显示「Web 端终端待接入」占位。
- **浏览器**：native 通过本地 socket（`ADLO_BROWSER_ENGINE_SOCKET`，默认临时目录
  `adlo-browser-engine.sock`）连接 `adl-browser-engine --listen`，发送 `hello`（`extensions: true`、
  `software_frames: true`）与 `open_tab`（初始 URL 取 `ADLO_BROWSER_URL`）；消费 `cpu_frame`
  （base64 BGRA 转 RGBA `Pixels` 并通过 `El::pixels_fit` 绘制）、`shared_frame`（记录 D3D11 共享纹理句柄）、
  `tab_update`（含标题、加载状态、`can_go_back` / `can_go_forward`）、扩展事件、下载事件
  （按 id 去重更新状态/字节数/路径/错误）与错误；地址栏可发送 `navigate`，
  `browser-back` / `browser-forward` / `browser-reload` 发送后退/前进/刷新；
  连接后自动请求并展示书签（`browser-bookmarks`/`browser-bookmark-*`）、历史
  （`browser-history`/`browser-history-*`）、站点规则（`browser-site-rules`/`browser-site-rule-*`）
  与 CDP 账本摘要（`browser-cdp`），`browser-add-bookmark` 收藏当前页、`browser-clear-history`
  清空历史；断线自动 1s 重连。
- **无头场景**：`--scene wizard`（待处理项）、`--scene ready`（设置页就绪态）、
  `--scene workspace`（文件与变更）、`--scene terminal`（终端场景输出）、`--scene browser`（浏览器帧场景）、`--scene error`。
- 依赖钉版：`rune = { git = "https://github.com/anomalyco/rune", rev = "5696bba4" }`（Rune 为 MIT 许可）。
- 桌面运行：`cargo run -p adlo-rune`（需要 `ADL_SERVER_URL` 或 `ADL_SERVER_PORT`）。
- 无头验证：`adlo-rune --tree tree.json --scene wizard`、`adlo-rune --snap snap.png --scene ready --settle`；
  真实服务器：`ADL_SERVER_URL=http://127.0.0.1:<port> adlo-rune --realtime --script script.json --duration 2.5 --tree tree.json`。
- Web 编译检查：`cargo check -p adlo-rune --target wasm32-unknown-unknown`（安装/来源写入在 Web 端暂不支持）。
