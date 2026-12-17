# run-project-surfaces 故障排查

## adl-server 二进制缺失（桌面窗口空白）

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
