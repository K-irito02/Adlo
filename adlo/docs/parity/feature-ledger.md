# 功能对等账本（Feature Ledger）

> 旧版 Oracle：`main` / `slot-2` 的 Tauri + React 桌面（只读）。新设计允许视觉差异；**功能与工作流等价**是硬门槛。
> 状态：`待开始` → `进行中` → `部分` → `接近` → `对等（已验证）`；未给出验证证据不得标「对等」。
> 对应规格与工单：M0 见 [m0-foundation/spec.md](../features/m0-foundation/spec.md) 与 `issues/`，M1 见 [m1-shell-settings-environment/spec.md](../features/m1-shell-settings-environment/spec.md) 与 `issues/`。

## M0/M1 范围

| ID | 能力 | 旧版 Oracle 参考 | 新落点（计划） | 状态 | 验证 / 备注 |
| --- | --- | --- | --- | --- | --- |
| F-01 | 壳布局与区域划分 | `frontend/src/app/regions/*`、`styles/regions/*` | `rune-app/src/shell/*`（M1 框架态） | 对等（已验证） | 四区/左三区/右五区 key 由 `scene-smoke.mjs` 与 `cargo test -p adlo-rune --lib shell_scene...` 断言；`rune-app/tests/golden/shell-{light,dark}.png`；640×480 不溢出单测；`scripts/scene-smoke.mjs` |
| F-02 | 设置导航框架（12 组） | `frontend/src/app/components/settings/*` | `rune-app/src/features/settings` | 对等（已验证） | 12 组 key 与中英文切换由 `general_theme_language_and_reset_change_immediately`、`scene-smoke.mjs` 验证；其余 10 组显示 `settings-page-*` 真实占位页；`settings-general-{light,dark}.png` |
| F-03 | 设置 · General（主题/语言/偏好） | `settings` / `/app/preferences` | `adlo-domain/settings` + `features/settings/view` | 对等（已验证） | 服务端 `preferences_survive_restart_and_reset_restores_defaults` 覆盖读/改/重启/非法值/重置；`general_theme_language...` 与真实服务脚本（主题 light、语言 zh-CN 写入服务端）通过；UI reducer/Effect 单测；`settings-general-{light,dark}.png` |
| F-04 | 设置 · Environment（依赖状态/来源/安装） | `features/environment/*`、`crates/adl-env` | `adlo-domain/environment` + `adlo-adapters` + `features/environment` | 对等（已验证） | 固定六项状态/四来源/校验/不静默回退纯测与 fixture 测；真实服务契约覆盖状态六项、来源持久化、自定义路径、CEF fixture、安装/卸载/取消/冲突/失败重试与进度事件；`settings-environment-{light,dark}.png`。宿主安装从 `ADLO_INSTALL_SOURCE_DIR/<dep>` 或有效系统副本真实复制，无源时返回可重试失败，不伪造成功；M1 不含远程下载器 |
| F-05 | CEF 来源选择（auto/system/host/custom） | 旧版仅 host；参考 `env` 来源解析 | `adlo-domain/environment` + `features/environment` | 对等（已验证） | `cef_validation_requires_all_files_and_version`、`cef_system_probe_uses_env_fixture...`、`cef_host_and_custom_sources...` 与真实服务 CEF fixture 契约；`ADLO_CEF_PATH`/`CEF_PATH` + 常见 CEF 目录探测、12 必需文件、158.1.0 基线、未安装/无效原因且不静默回退；UI 行内 `invalid_path` 反馈由真实服务脚本与场景树验证 |
| F-06 | 首启环境向导（6 项顺序/重试/进度） | `features/environment/FirstRunProvisioningWizard` | `features/environment` + `trajectory` | 对等（已验证） | 固定顺序与逐项 retry/skip 由 `wizard_runner_advances_after_failure_and_skips_ready_dependencies` 及 `wizard_scene_lists_six_ordered_steps...` 验证；真实服务 `wizard_dismissed_and_completed_state_persists_across_restarts` 覆盖首次启动/关闭/重开/完成/跨重启；向导与环境页共用 `EnvironmentUiState`；`wizard-{light,dark}.png` |
| F-07 | WebView2 彻底移除 | 旧 `webview2` 环境项 | 新协议/域/UI/基线均无 | 对等（已验证） | 六依赖列表固定且 `scripts/scene-smoke.mjs` 对整棵场景树做取消引用的 grep 断言；`rg -i` 对新代码目录无该标识符（测试用分段拼接构造，不新增字面量）；协议/领域/适配器/UI 测试均断言未知依赖被忽略 |
| F-08 | 健康检查 / 应用信息 / WebSocket 事件 | `adl-server` health/env routes | `adlo-protocol` + `adlo-server` | 对等（已验证） | 真实二进制 6 项契约测试（health/错误码/WebSocket 信封/20s 心跳参数/ping-pong/重启数据根）；`base` 场景真实服务显示 `base-connection-status=已连接` 与 `titlebar-events=事件流: 已连接`，原始树见 `.screenshots/live2-base-tree.json` 与 `docs/parity/visual-parity/base/{light,dark}/tree.json` |
| F-09 | 验证基座（无头场景/组件画廊/视觉差分/账本） | 旧 Vitest/设计系统 | `adlo/scripts` + `rune-app` scenes | 对等（已验证） | `cargo test --workspace` 65 通过；`node --test scripts/scripts.test.mjs` 6 通过；`scripts/scene-smoke.mjs` 6 场景通过；`scripts/golden.mjs` 12 张 golden 逐字节匹配；`scripts/visual-parity.mjs` 生成 12 个场景/主题的新图与报告（旧 Oracle 不可自动化，明确 degraded，手动/URL/命令入口与成功路径由脚本测试覆盖）；`docs/parity/visual-parity/report.json` |

## 后续领域（按切片推进）

| ID | 能力 | 旧版 Oracle 参考 | 新落点（计划） | 状态 |
| --- | --- | --- | --- | --- |
| F-10 | 工作区 / 多工作区 / 文件树 | `features/file-tree`、`multi-workspace` 等 | `adlo-domain/workspace` + `features/workspace` | 待开始 |
| F-11 | 文件操作 / 搜索 / 大纲 | `workspace/*` | 同上 | 待开始 |
| F-12 | 编辑器（多标签/高亮/折叠/查找/保存冲突） | `features/editor` | `features/editor` | 待开始 |
| F-13 | Diff / 补丁审查 / 预览（Markdown/PDF/Office/媒体） | `diff-viewer`、`patch-review`、`preview` | `features/editor` + `features/preview` | 待开始 |
| F-14 | 终端（多标签/分屏/壳/搜索/WSL/会话恢复） | `features/terminal` | `adlo-domain/terminal` + `features/terminal` | 待开始 |
| F-15 | 浏览器（CEF OSR/标签/下载/书签/历史/站点规则/CDP） | `features/browser` | `adlo-domain/browser` + `features/browser` | 待开始 |
| F-16 | Harness（DSH/OpenCode 版本管理与运行态） | `features/{harness,dsh,opencode}` | `adlo-domain/harness` + `features/harness` | 待开始 |
| F-17 | 插件系统与面板 | `features/plugins`、`packages/plugin-sdk` | `adlo-domain/plugin` + `features/plugins` | 待开始 |
| F-18 | Git 可视化 | `features/git-visualization` | `adlo-domain/gitvis` + `features/gitvis` | 待开始 |
| F-19 | 剪贴板历史与查看器 | `features/clipboard-history` | `adlo-domain/clipboard` + `features/clipboard` | 待开始 |
| F-20 | 系统监控 | `features/system-monitor` | `adlo-domain/sysmon` + `features/sysmon` | 待开始 |
| F-21 | 关于 / 更新 / 通知 / 开屏 | `features/about`、`components/StartupOverlay` | `features/about` / `features/update` | 待开始 |
| F-22 | 桌面原生能力（对话框/剪贴板/媒体会话/单实例/更新） | `src-tauri/src/*` | `adlo-adapters` + `rune-app/platform` | 待开始 |
| F-23 | Web/wasm 双端与移动端远程连接 | `preview-bridge`、`rune-app` wasm | `transport` + `platform` + `features` | 待开始 |

## 视觉差分记录（新设计允许）

- M0/M1 的 12 个场景/主题（`base`、`gallery`、`shell`、`settings-general`、`settings-environment`、`wizard` × `light`/`dark`）由 `node adlo/scripts/visual-parity.mjs` 生成新版截图、树摘要与报告，输出在 [visual-parity/](./visual-parity/report.json)。当前旧 Tauri 桌面 Oracle 没有可自动化的无头截图入口，报告状态为 `degraded` 并给出 `--manual-old` / `--oracle-url` / `--oracle-cmd` 三种旧图输入方式；不伪造旧图、不静默成功。脚本自身测试覆盖有旧图时生成 `old.png`/`new.png`/`diff.png`/`report.json` 与像素差异比例的成功路径。
- 有意视觉差异（场景：`base` 连接页、`gallery`、`shell`、`settings-general`、`settings-environment`、`wizard`）：沿用旧版亮暗中性灰与蓝色品牌气质，但改为 Rune 原生细线框架与 Inter 排版；右侧面板内部导航/工具条/侧边栏采用 30/40px 紧凑基线；工具切换图标使用简洁 ASCII 标记；环境依赖行与向导采用单列可滚动布局以适配 640×480 最小窗口；首启向导以不阻塞主壳的叠层呈现。以上均为允许范围内的新设计，旧版仅作为功能/工作流 Oracle。
- 后续场景沿用相同输出约定：`new.png` 由当前 `adlo` 无头场景直接生成；旧图由调用方提供；差分仅报告不阻断，`--strict` 可用于评审门禁。
