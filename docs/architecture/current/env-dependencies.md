# 环境依赖

Rune 桌面壳与 Web 模式共用 `adl-server` 的 `/env/*` 端点，经 `rune-app/src/transport.rs` / `settings_ui.rs` 消费。依赖描述符、来源偏好与基线是检测、安装、诊断共用的事实。

## 来源与安装

`environment` 设置页由 `adl-env` 基线与 `resources/env-baseline.json` 派生状态；依赖是 node、git、bash、cef、webview2、adlserver、netprobe。`net` 从 netprobe 导出，`model` 只是凭据引导，不算检测项。CEF 为宿主托管基础依赖（无系统源/自定义路径），设置中只读并保留刷新/诊断/runbook。`adl-env` 解析 `auto`（宿主优先）、`system`、`host`，强制来源缺失返回 `none`，不静默降级。版本基线、下载目标的 SHA-256 来自打包资源；Node 或 Git 的系统版本需满足要求。相应依赖和配置细节由 `adl-env` 与资源数据持有。

- Node 使用官方归档；Git 首选 PortableGit（含 Bash），最终归档验证合格才落位。安装候选做 128 KiB Range 探测，按响应速度选序；逐源流式尝试、进度上报有字节依据。固定哈希优先，镜像清单只作已披露的回退边界；不把官方镜像当作独立签名。
- `adl-hosted` 管理版本目录、原子切换、adopt、安装锁、可轮询任务；任务经 `StagingSession` 收敛 stage：取消、校验失败、解压或执行失败走清理，成功才 commit 移交。强杀/崩溃遗留的临时文件不是已覆盖能力，见 [未闭合机会](../reviews/reusable-ledger.md)。
- 卸载只接受托管目录内合法 semver，选中版删除后回退或清空，防穿越。代理解析与下载源的模型见 [CONTEXT](../../../CONTEXT.md#download-source)；关键取舍见 [ADR 0007](../../adr/0007-auto-preference-vs-resolved-source.md)和 [ADR 0063](../../adr/0063-environment-installer-source-probe-and-streaming-progress.md)。

## HTTP 与任务快照

| 路由 | 行为 |
| --- | --- |
| `GET /env/status` | 六依赖、当前任务、数据根与 `dshReady`；空闲缓存 2s，活动任务复用依赖快照只推进 `task`，缓存冷时探测一次；结束由 `RunGuard` 失效 |
| `POST /env/install` | 接受依赖及可选版本并启动异步任务，进度从状态读取 |
| `POST /env/uninstall` | 守卫版本后移除并报告 `removing` 阶段 |
| `POST /env/select-source` | 解析 `auto` / `system` / `host` |
| `POST /env/set-custom-path` | 设置显式路径并参与校验/注入 |
| `POST /env/recheck` | 按需重检；未知项、`netprobe` 返回 `InvalidInput`，有缓存时只合并请求项，冷缓存可能全量刷新 |

实现在 `adl-server` 的 [handler](../../../adlo/crates/server/src/handlers/env.rs)；Rune 客户端 `rune-app/src/transport.rs` / `settings_ui.rs` 消费端点并按 [IPC 接线清单](../../development/adding-an-ipc-domain.md)保持相同形状。`RunGuard`、状态缓存和操作归属由后端持有；UI 不把快照缓存误当持久状态。

## PATH 与就绪口径

`path_env::path_dirs` 生成受管目录，在启动及安装、卸载、来源/路径变更后应用。内部 Git、DSH 的 `spawn_node_direct("node")` 与新终端继承服务端进程环境；不回溯既有 PTY，不修改用户系统环境。切换来源先移除上一轮 `APPLIED`，`join_paths` 失败保留原 PATH 并告警。`auto` 优先宿主然后自定义路径；`system`/`custom` 按指定目录解析，未指定则保持系统行为。PortableGit 的 Bash 与 Git host 同源；内置 Bash Shell 选择器仍保留其既有优先级。

就绪统计含可检测依赖与网络，排除模型引导。`dshReady` 只看 Node。首次启动六项任务顺序为 Node → Git → Bash → CEF → DSH → OpenCode（CEF 宿主托管、失败跳过不阻塞并可续接）；`adl-server` 与 WebView2 仍作为应用运行基础依赖处理（WebView2 保留系统检测与诊断行）。功能界面、runbook 与诊断说明的具体布局、URL 和开关见 [开发操作手册](../../development/guide.md#环境日志与本地状态)。`adl-server` 用静态 CRT 随包，构建前后由 staging 脚本校验。环境设计依据见 [ADR 0012](../../adr/0012-env-dependency-path-injection.md)、[ADR 0073](../../adr/0073-cef-as-env-base-dependency.md)与 [环境依赖实施进度](../../root-cause-to-close/2026-10/progress-2026-10-23-230432.md)。
