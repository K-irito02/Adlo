---
name: run-project-surfaces
description: 启动 Adlo 的三种运行模式（浏览器预览、Tauri 桌面、双端并行），按工作树分配稳定 dev 端口（5173+N）并校验实例令牌，统一管理子进程生命周期。当用户要求运行、启动或预览应用时使用。
---

# 启动项目界面

通过 `adlo/scripts/run-project-surface.mjs` 启动 Adlo，该脚本自动探测空闲端口、启动 Vite 开发服务器，并按需启动 Tauri 桌面应用。

## 三种模式

| 模式        | 命令                                      | 行为                                                                     |
| ----------- | ----------------------------------------- | ------------------------------------------------------------------------ |
| **browser** | `pnpm run dev:browser`                    | 仅启动 Vite，不启动 adl-server；业务域走 mock/降级，可能白屏，仅适合纯前端静态检查。真实 UI 验证用 `dev:preview`        |
| **tauri**   | `pnpm run dev:tauri`（或 `pnpm run dev`） | 启动 Vite + Tauri 原生桌面窗口（`dev` 为默认命令，等同于 `dev:tauri`）   |
| **both**    | `pnpm run dev:both`                       | 同时启动 Vite + Tauri 桌面窗口，浏览器预览保持可用（适合双端一致性验证） |

模式参数别名：`app`、`external` 均等价于 `tauri`。

所有命令从**当前工作树**的 `adlo/` 目录执行；先在仓库根用 `git rev-parse --show-toplevel` 确认位置，不要使用其它工作树或主工作树的路径。

## 端口选择

- 每个工作树有**稳定首选端口**：主工作树 `5173`、`slot-N` → `5173+N`；被占用时顺延到下一个空闲端口（最多探测 20 个，仍无空位则交给系统分配）。
- `--port` / `--host`（转发参数，形如 `--port 6000` 或 `--port=6000`）与 `ADL_PORT` / `PORT` / `ADL_HOST` 可显式指定；**显式端口被占用时直接报错**——绝不静默顺延，那会让窗口加载另一个工作树的前端。
- 解析到的端口同时用于 Vite 与 Tauri 的 `devUrl`；Vite 侧 `strictPort: true`，端口被占即失败。
- Vite 就绪以实例令牌为准：启动器请求 `GET /__adl_dev_instance__`，只有回显本次令牌（`ADL_DEV_TOKEN`）才继续；同端口上是别人的 dev server 会立即报错。
- 桌面应用进程**不继承** `ADL_PORT` / `PORT` / `ADL_DEV_TOKEN`，因此可以在 App 内嵌终端里直接启动另一个工作树（父实例的端口不会串进来）。
- 直接运行 `pnpm run frontend:dev`（裸 `vite`）不经过启动器：端口恒为 `5173` 或显式 `ADL_PORT`，且 `strictPort` 下被占用即失败；并行场景请用 `pnpm run dev:browser`（纯前端）或 `dev:preview`（需要业务数据）。

## 启动与停止

- **启动**：实例令牌校验通过（最多 30 秒）后输出 `[adl-run] frontend ready at <url>`。
- **停止**：用 `pnpm run dev:stop` 精准终止本槽位；`Ctrl+C` 同样清理进程树。
- **收尾**：`dev:status` → `dev:stop` → 再 `dev:status` 确认端口释放；`cargo` 报 `PermissionDenied` 时同样先走这两步（桌面实例会锁 `target/debug` 二进制）。
- **长驻命令**：不要依赖 shell 默认 timeout（会误杀已构建的 app），后台启动按文末日志 + PID 流程。
- **Tauri 前置**：Rust 工具链可用（`cargo`），必要时补 `$env:Path`。

## 规则

- 优先采用用户明确要求的模式；除非用户明确要求或验证需要，否则不要同时启动两个界面。
- 将输出中 `[adl-run]` 显示的本地 URL **以纯文本**形式报告给用户，不要用反引号包裹，以便 IDE 内置浏览器点击打开。
- 启动后**不要替用户**打开该 URL/占用 Review 面板，由用户自行点击；若 P3/P4 需要真实渲染证据（如 CSS `getComputedStyle`），可以自行打开验证，结束后关闭会话并按 P6 清理截图/产物。
- 若 Trae IDE 内置浏览器功能因本地环境问题不可用，明确告知用户，并保持本地预览服务器继续运行。
- 验证 Tauri 桌面模式时，确认 Tauri 进程确实在运行（可通过 `[adl-run]` 日志输出确认），不要仅凭命令退出就认为启动成功。

## Agent 视觉验证已知问题

- **`dev:browser` 白屏**：该模式只起 Vite，不注入 `VITE_ADL_SERVER_URL`，前端会落到兜底 `http://127.0.0.1:61234`（见 `frontend/src/httpBridge.ts`），业务调用失败后可能只剩调试按钮。需要真实数据 / 设置 / 面板时用 `dev:preview`（会先起 adl-server 再绑 URL）。
- **`dev:preview` 控制台的 CORS / `ERR_PROXY_CONNECTION_FAILED`**：adl-server 已对所有响应发送 `Access-Control-Allow-Origin: *`（`crates/server/src/router.rs`）。这类报错通常是本机系统代理拦截，先看 `[adl-bridge] … falls back` 警告判断业务域是否降级，不要据此改代码。
- **取计算样式优先 `ui-probe.mjs`**：`node scripts/ui-probe.mjs --url <预览地址> --selector <css> --props <属性>`（无头 Edge/Chrome CDP，不占用 Review 面板）。**SPA 冷启动先 `--wait-for '#app .adl-shell'`**（Vite 首次编译常 >6s，固定 `--settle` 会读到空壳并误判「应用没启动」）；悬停/聚焦态加 `--hover <触发元素选择器>` 或 `--focus <选择器>`；伪元素加 `--pseudo`；没有真实指针入口的状态（`:active` / `:focus-visible`）加 `--force-pseudo '<选择器>=hover,active'`（退出前自动恢复）；亮暗两套用 `--theme light|dark`，窄视口用 `--viewport 720x900`。探针会先 `scrollIntoView` 再移动真实指针/聚焦并读 `getComputedStyle`。内置 browser 工具用于点击/填表/网络/控制台；`screenshot` 需要桌面窗口可见，窗口不可见时会失败，不要把它当作样式取证手段。
- **首次运行准备挡住预览**：`dev:preview` 使用新数据目录时会弹出「首次运行准备」，可能卡在 Git/Node 下载。开发/视觉验证会话可在启动前设置 `$env:VITE_ADL_SKIP_FIRST_RUN='1'`（仅 `import.meta.env.DEV` 生效；显式「继续向导」仍会打开），或使用已准备好的数据目录。不要用手工 DOM 隐藏遮罩代替。
- **长 HMR 后静态资源/图表不渲染**：长会话反复 HMR 后，可能出现动态导入 `ERR_PROXY_CONNECTION_FAILED`、右侧面板错误边界、或 `ParentSize` 高度为 0 导致热力图空白。先 `pnpm run dev:stop` 再重启 `dev:preview`、重开/刷新 tab，再判断是否为代码回归。
- **`dev:preview` 首次构建**：没有预构建 `target/debug/adl-server.exe` 时会走 `cargo run` 冷编译（数分钟）；先看 `[adl-dev]` 日志确认 `adl-server bound` 与 `frontend ready at`，不要误判为启动失败。
- **视觉验证顺序**：重启 dev server → 打开新 tab → 切到目标面板 → 等目标 DOM 出现 → 再读 `getComputedStyle`。不要在旧 HMR tab 上直接下结论。
- **开屏层会挡住命中检测**：后台标签的 `.adl-splash` 可能保持 `display:block; pointer-events:auto; z-index:9999`，`document.elementFromPoint` 会命中 `.adl-splash__grid`，导致拖拽/落点类自动化全部失效（按钮 `click()` 却正常）。驱动前先 `tabs.focus` 并轮询等待 `.adl-splash` 消失（或仅本次会话内注入 `display:none` 探针），再计算坐标。

## 常见错误

| 错误                             | 修正                                                               |
| -------------------------------- | ------------------------------------------------------------------ |
| 从错误路径运行（如其他项目目录） | 切换到当前工作树的 `adlo/` 后执行                                  |
| 使用 `npm run` 而非 `pnpm run`   | 本项目使用 pnpm 作为包管理器                                       |
| 直接调用 `cargo tauri dev`       | 使用包装脚本，以便端口被正确探测和共享                             |
| 用反引号包裹 URL                 | 以纯文本输出，使 IDE 可点击                                        |
| 启动后用 agent-browser 打开 URL  | 不要替用户打开；P3/P4 的自动化验证可以打开，结束后关闭并清理产物   |
| Tauri 模式下 Rust 工具链不可用   | 先设置 PATH：`$env:Path = "$env:USERPROFILE\.cargo\bin;$env:Path"` |
| 仅凭命令退出就认为桌面模式已启动 | 验证 `[adl-run]` 日志确认 Tauri 进程实际运行                       |
| Tauri 窗口空白、标题栏拖拽失效   | 参见下方「adl-server 二进制缺失排查」                              |

## 故障排查：adl-server 二进制缺失（桌面窗口空白）

### 症状

Tauri 桌面窗口启动后界面完全空白（仅剩一个空壳容器），且标题栏无法用鼠标拖拽移动窗口。终端日志出现：

```
[adl-shell] adl-server binary not found; desktop runs system-only (business over HTTP unavailable). Build it with `cargo build -p adl-server`.
```

### 根因

`target/<profile>/adl-server.exe`（浏览器/桌面共用业务引擎二进制）不存在。常见诱因：

- 近期执行过 `cargo clean` / `cargo prune` / `clean-target.ps1 -Full`，清掉了全部构建产物（含 `adl-server.exe`）。
- 首次全量构建尚未完成该二进制。

桌面壳启动时 `AdServerHandle::spawn` 找不到二进制 → 进入 system-only 模式（`base_url: None`）。前端 `main.tsx` 回退到默认地址 `http://127.0.0.1:61234` 创建 httpBridge，而该端口无服务监听 → 所有业务 HTTP 调用 `Failed to fetch` → `bootstrap()` 中途抛异常，`appInfo` 永不写入 store → i18n `t` 永不加载 → 渲染停在 `!t` 空白壳分支，TitleBar 未渲染故无拖拽区。

`debug-logs.txt`（项目根 `.adl-logs/`）中典型残留：单条 `[UnhandledRejection] Failed to fetch`。

### 修复

```powershell
cargo build -p adl-server
```

然后重启应用。这是 `cargo clean` 的预期副作用，**不是应用代码回归**，无需改动任何源码。

### 预防

- 磁盘清理用 `cargo prune`（`cargo clean` 别名）后，若需继续桌面开发，先重建 `adl-server` 再启动。
- 启动后确认日志出现 `[adl-shell] adl-server bound at http://127.0.0.1:<port>`；仅出现 not-found 警告即二进制缺失。

## Agent 后台启动（无交互终端时）

Agent 不能按 `Ctrl+C` 守护进程：OpenCode 用 shell 后台模式，其它 harness 按下列方式：

1. `Start-Process <pnpm.cmd> -ArgumentList "run","dev:preview" -WorkingDirectory "<worktree>/adlo" -RedirectStandardOutput <log> -RedirectStandardError <err> -WindowStyle Hidden`
2. 工具可能立即返回 `ChildProcess.kill` —— 这是 harness 断开包装进程，**不是启动失败**；不要重复启动。
3. 下一次调用轮询 `<log>` 中的 `[adl-run] frontend ready at` / `adl-server bound`，再打开页面或跑 playwright。
4. 结束用 `pnpm run dev:stop`（按工作树路径精准停止）；若需按 PID 收尾，先用 `dev:status` 定位本槽位，不要按进程名误杀其它槽位。

详见 [playwright-cli 经验](../root-cause-to-close/references/playwright-cli-experience.md) §3「后台启动」。

## 相关

- 包装脚本实现：`adlo/scripts/run-project-surface.mjs`
- 真实渲染探针：`adlo/scripts/ui-probe.mjs`；用法与状态参数见上文「取计算样式优先」。
- 常用命令速查：[commands.md](../../rules/commands.md)
