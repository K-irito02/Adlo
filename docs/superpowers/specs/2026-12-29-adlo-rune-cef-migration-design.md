# Adlo 迁移 Rune 壳 + CEF 离屏浏览器，并把 CEF 纳入环境基础依赖（2026-12-29）

> 状态：规格已定（2026-12-29 grilling 两轮拍板），待用户批准计划后实施。
> 关联 ADR：[0071](../adr/0071-rune-shell-and-immediate-webview2-removal.md)、[0072](../adr/0072-cef-osr-engine-and-adlo-release-chain.md)、[0073](../adr/0073-cef-as-env-base-dependency.md)。
> 进度：`docs/root-cause-to-close/2026-12/progress-2026-12-29-023639.md`。
> 计划：`docs/superpowers/plans/2026-12-29-adlo-rune-cef-migration.md`。

## 1. 背景与用户决定（不再重问）

用户已决定（详见 2026-12-28 handoff `handoff-2026-12-29-0150-adlo-rune-cef.md` 与本轮 grilling）：

1. Adlo 桌面 UI 改为 **Rune**（Rust GPU 原生 UI 框架，`anomalyco/rune`），替代当前 React/Tauri WebView 桌面壳。
2. 桌面浏览器改为 **CEF 离屏 sidecar（OSR）**：帧作为共享纹理进 Rune 场景，不再保留 WebView2 窗口式子 HWND；Agent 能力沿用 OpenCode 的受控 CDP 账本思路。
3. **CEF 是应用环境基础依赖**，不是按需下载：右侧设置面板「环境 → 基础依赖」有 CEF 行；首启「运行准备」与 Node/Git/Bash 同层级下载安装。
4. 本轮 grilling 拍板的实现级决策：

| 编号 | 决策 | 结论 |
| --- | --- | --- |
| D1 | 首个交付/顺序 | **CEF 环境基础依赖与 Rune 壳/CEF OSR 浏览器同批推进**；同批内按依赖顺序分片落盘 |
| D2 | CEF 版本基线 | 钉 **CEF `158.1.0`（CEF `158.0.7`，OpenCode `ENGINE_REVISION = 77`）**；参考 `anomalyco/opencode` `dev@71b3473c` |
| D3 | CEF 分发与信任 | **Adlo 自建发布链**：裁剪移植 OpenCode MIT 源码（保留版权/许可声明），Adlo 构建/签名/发布引擎索引并做 SHA-256（+ 可行时 Authenticode）校验 |
| D4 | 底层 CEF 构建包 | 取 **`anomalyco/cef-builds` 钉版 `158.1.0` 归档**（与 OpenCode 一致，含其自定义编解码）；许可与责任写入规格 |
| D5 | 平台范围 | **Windows x64 先行**；状态/配置/发布索引结构预留后续平台 |
| D6 | 首启顺序与失败语义 | `node → git → bash → cef → dsh → opencode`；CEF 始终安装宿主托管；首次 + 3 次重试（退避 1s/3s/8s），失败跳过不阻塞首启；环境组续接横幅可重试 |
| D7 | CEF 设置行语义 | **只读状态行**（仅宿主托管，无来源下拉/自定义路径/安装/卸载/重装）；保留状态/版本/路径、刷新（recheck）、复制诊断、runbook；缺失时安装入口只在首启向导与续接横幅 |
| D8 | WebView2 过渡期处理 | **直接移除 WebView2** 桌面浏览器路径（接受浏览器功能短暂缺失） |
| D9 | 旧浏览器数据 | **不迁移任何旧数据**；旧 WebView2 代码与用户本机旧 profile/UDF 数据一并清理 |
| D10 | 代码复用与维护 | 裁剪移植 OpenCode MIT `browser-pane`/`browser-engine`；Rune 钉 `dev` rev；Adlo 自担升级与 fork 维护 |
| D11 | Rune 迁移范围 | **桌面 + Web 同期迁移**（共用 Rune 源码，Web 走 `wasm32`）；Web 端浏览器保留 iframe/受限降级，CEF 只在桌面 |
| D12 | 同批落地节奏 | 同一规格/同一批次内按依赖顺序分片；**第一批即移除 WebView2**，随后补 Rune 与 CEF 浏览器功能 |

## 2. 目标

- 首启运行准备把 CEF 作为基础依赖准备完成（宿主托管），设置「环境 → 基础依赖」出现只读 CEF 行；不依赖用户先打开浏览器。
- Adlo 桌面与 Web 共用 Rune 源码完成壳层迁移；桌面浏览器使用 CEF 158.1.0 OSR sidecar，帧与浮层在 Rune 同一 GPU 场景共排 z-order；Web 端浏览器走 iframe/受限降级。
- 旧桌面 WebView2 浏览器路径与本机旧浏览器数据彻底移除，不留回退路径。
- 不改变 Adlo 既有 Rust 后端资产（`adl-server`、SQLite、存储、终端引擎、Harness 版本管理等），Rune UI 经本地 HTTP/WS 或同进程服务消费。

## 3. 非目标（本规格首期不做）

- 不迁移任何旧 WebView2 浏览器数据（标签/书签/历史/下载/Profile/Cookies）。
- 不支持 macOS/Linux 的 CEF 引擎发布（结构预留，后续另立规格）。
- 不在 Web 端运行 CEF（浏览器内无法运行 CEF sidecar）。
- 不做企业离线包分支（`custom` 来源已按 D7 取消，离线分发后续另议）。
- 不重写 `adl-server`/Rust 后端领域逻辑；仅做 Rune 壳接入所需的最小边界调整。

## 4. CEF 作为环境基础依赖（需求详述）

### 4.1 描述符（单一真源）

`adlo/frontend/src/shared/env-deps.json` 新增 `cef` 条目，Rust `adl-env` 编译期共享同一 manifest：

- `key = "cef"`，`uiKey = "cef"`，`wireShape = "dependency"`，`block = "runtime"`（在 bash 之后、dsh/opencode 之前显示/安装）。
- `sourceModes = ["host"]`（仅宿主托管；满足 manifest 不变量 `hosted !== null ⇔ sourceModes 包含 host`）。`installable = true`，`versionless = false`，`baselineField = "cef.version"`。
- `hosted = { "name": "env-hosted/cef", "marker": "<CEF 引擎入口相对标记>" }`（与 provider 一致，建议 `OpenCode Browser Engine/...` 改为 Adlo 命名 `Adlo Browser Engine/adlo-browser-engine.exe` 或等价稳定 marker；实现时在规格基线中钉死唯一真源）。
- `officialUrl = "https://github.com/anomalyco/cef-builds"` 或 Adlo 发布页（`officialLinkKey` 成对提供），`runbook = "env-cef"`，`detectable = true`，`recheckable = true`。
- i18n key：`zh-CN` / `en-US` 的 `environment.ts` 新增 `environmentDepCef` / `environmentDepCefDesc` / `environmentDepCefHint` / 对应官方链接 key；全量核对旧“五项/六项依赖”文案与测试计数（不得硬编码数字漂移）。

### 4.2 基线（`env-baseline.json` 与 `adl-env::baseline`）

`adlo/src-tauri/resources/env-baseline.json` 新增 `cef` 段（结构由 `adl-env::baseline::CefBaseline` 定义并校验）：

- `version`（既有 CEF 三段版本，如 `158.0.7`）与 `engine_revision`（`77`）——拼接成引擎完整版本 `158.0.7.77`，与 OpenCode `Version` 语义一致。
- Adlo 自身发布索引地址与信任规则（默认钉版索引 URL、SHA-256 或发布者规则）；首期 Windows x64 必填，其余平台字段可空并给出 `unsupported platform` 状态。
- `sha256` 必须是 64 位小写十六进制（与现有 node/git 校验一致）；加载失败时报 `Config` 错误，不静默降级。

### 4.3 状态与检测

- `EnvStatus` wire 结构与 Rust `StatusSections`/`EnvStatus` 新增 `cef: DependencyState` 节（camelCase `cef`）；`EnvSourcesConfig` 新增 `cef: DepSource`（默认 `Host` 或 `Auto` 解析为 Host；仅允许 hosted，无 custom）。
- 检测 `env-hosted/cef` 下已安装版本：存在完整引擎文件（入口 exe + 必要 DLL/资源 marker）且版本满足基线 → `effective = host`、`origin = bundled`、`meetsBaseline = true`、`installedVersion = "158.0.7.77"`、`path = <入口>`。缺失/不完整 → `effective = none`、`meetsBaseline = false`。
- `/env/recheck` 可重检集合包含 `cef`（`recheckable: true`）；`/env/recheck` 只探测请求依赖并合并缓存的既有语义不变（ADR-0009）。
- `EnvStatus` 畸形体校验（`envStatusCache.ts::isWellFormedEnvStatus`）通过 descriptor manifest 自动覆盖 `cef`；前端若缺失 `cef` 字段即视为版本错配。

### 4.4 安装与卸载语义

- 新增 `adl-env/src/providers/cef.rs`（Rust）：
  - `detect(root) -> Detection`（宿主安装目录完整性/版本）。
  - `install(root, baseline, download, task) -> Result<Installed, AppError>`：读取 Adlo 发布索引（开发/测试支持 `file:` 本地索引或钉版本地 fixture），下载 CEF runtime + wrapper 归档（或合并包，按发布索引格式决定），校验大小 + SHA-256（+ 发布者规则），解包到暂存目录，原子切换进 `env-hosted/cef/<version>/`，写入 `selected.txt` 与信任记录 marker；全程复用 `adl-hosted` 的进度 task 模型（`env-cef-install`）。
  - 失败清理暂存、保留旧版本；磁盘空间/内存不足/中断按 `AppError` 结构化错误暴露（不 panic）。
  - 卸载 `uninstall` 实现保留 provider 能力与 API（`env-cef-uninstall`），但按 D7 设置 UI 不暴露卸载入口；后续需要时可直接启用。
- `crates/server/src/handlers/env.rs`：
  - `parse_dep` 覆盖 `"cef"`；`EnvStatus`/`DetectedStates`/`collect_states`/`probe_deps` 扩展 `cef`；`install_inner` 增加 `"cef"` 分支并调用 `spawn_cef_install`；`validate_uninstall` 允许 `cef`（`installable` 为真）；`/env/select-source` 对 `cef` 仅接受 `host`（其他 mode 4xx `no-system-source` 或现有校验拒绝）；`/env/set-custom-path` 拒绝 `cef`（`no-custom-path`）。
  - 注释中旧“六 dependency sections / 5 项依赖”等数字同步核对修正；新增测试覆盖 `cef` 的 status 畸形校验、recheck、busy/失败语义。
- `adl-env` 的 `deps.rs`/`config.rs` 按 JSON 自动派生索引与 `slot_mut`；`EnvSourcesConfig` 新增字段并兼容缺省（默认 host/auto）。
- `env_path` 注入不新增 CEF 路径（CEF 不是命令行工具，由 Rune/浏览器引擎按数据根解析）。

### 4.5 首启运行准备（`FirstRunProvisioningWizard.tsx`）

- `ITEM_IDS` 改为 `['node', 'git', 'bash', 'cef', 'dsh', 'opencode']`；`labelFor`/`metaFor` 增加 CEF 标签与 i18n；`previewItems`/`initialItems` 自动覆盖 6 项。
- `runProvisioning` 首检：`env.data.cef.effective === 'host' && meetsBaseline` → `done` + `t.firstRunHostedNote`；否则走 `installEnvItem('cef')`（复用既有 `env.install(id)` → 轮询 `env-cef-install` → `waitEnvTask` 逻辑；把 `'cef'` 加入 `waitEnvTask` 的 dep 类型与 `markEnvDone`/`installEnvItem` 参数）。
- 完成阶段来源钉定：只对 node/git/bash/cef 中 `done && !system` 项调用 `env.selectSource(id, 'host')`；CEF 不提供系统兜底（`applySystemFallback` 仍只适用于 node/git/bash）。
- 失败项仍跳过并继续后续项；`envWizardSkippedAt` 与续接横幅自动生效；重试入口继续经环境组「重新运行向导」/续接横幅。
- 头部注释与 `CONTEXT.md` 的“五项/固定顺序”说明同步更新。

### 4.6 设置面板「环境 → 基础依赖」只读 CEF 行

- CEF 行由 descriptor manifest 派生并显示在 `runtime` 块（bash 之后）；`EnvDepRow` 对只读行：
  - 显示：名称、描述、状态灯、版本、路径（如有）、缺失态文案（使用 descriptor `missingStatusKey` 与 i18n）。
  - 隐藏：来源下拉、自定义路径输入、安装/重装/卸载按钮。
  - 保留：行内刷新（`recheck(['cef'])`）、复制诊断（含 CEF 状态与 runbook）、runbook 查看、官方链接；诊断单 `buildAgentDiagnostic` / `ENV_READY_TOTAL` 等计数自动纳入 `cef`（`ENV_DEPENDENCY_KEYS.length`）。
- 聚合条 `n/N 就绪` 分母随 manifest 自动变为 6 个版本依赖（node/git/bash/cef/webview2/adlserver；如 webview2 后续随 WebView2 移除另行收缩，见 §6）。
- 浏览器模式下：按既有“仅桌面可变更、只读配置可用”约定处理只读 CEF 行（安装类不可用、刷新/复制诊断/runbook 可用，mock 桥同语义）。
- 新增 `features/environment/runbooks/env-cef.md`（固定五段：症状/检测命令/安装步骤/装后回填/回滚；正文唯一真源）、`runbooks/index.ts` 与 `docs/runbooks/README.md` 索引登记；`runbooks.test.ts`、`descriptorConsumers.test.tsx`、`EnvironmentSettings.test.tsx`、`FirstRunProvisioningWizard.test.tsx`、`diagnostic.test.ts` 同步增补断言。

## 5. 浏览器与壳迁移（Rune + CEF OSR）

### 5.1 架构边界

- **桌面壳**：新增 Rune 应用目标（Rust，依赖 `rune` 钉 `dev` rev；与现有 Rust crates 同仓/或新 workspace 成员），承载窗口、菜单、托盘、终端、编辑器、文件/变更面板、设置、首启向导、浏览器 pane；Web 端同源码编到 `wasm32`（Rune Web：WebGPU/CPU Canvas、JSPA/JSPI 基线按 Rune WEB.md）。不运行在 Tauri WebView DOM 中。
- **后端**：保留 `adl-server` 与现有 Rust crates（env、dsh、opencode、browser 数据/站点元数据/书签/历史存储等）；Rune UI 走现有 HTTP bridge/本地服务（必要时同进程服务），不重造业务后端。
- **桌面浏览器**：`adlo/browser-engine`（从 OpenCode `apps/browser-engine` 裁剪移植）作为 CEF 158.1.0 OSR sidecar，本地 socket 协议 + Windows D3D11 共享纹理帧进 Rune 场景；`Rune browser-pane`（从 OpenCode `crates/browser-pane` 裁剪移植）负责协议/帧/输入转发/IME/上下文池/权限门/下载/CDP 账本。
- **Web 端浏览器**：不在 Web 端使用 CEF；保留 iframe/受限降级；不支持 iframe 的站点可外部打开（与既有浏览器模式语义一致）。
- **移除 WebView2**：第一批移除桌面 WebView2 池/子 HWND/相关 Tauri 命令与 capability、WebView2 依赖与旧浏览器数据（D8/D9/D12）。Web 端 iframe 保留。移除范围与残留清单以「全仓零引用 + 测试/构建通过」为准；用户本机旧 WebView2 profile/UDF 目录按 D9 一并清理（实现时提供明确路径清单与安全确认，不误删非 Adlo 数据）。
- **许可**：OpenCode 与 Rune 均 MIT；移植文件保留版权与许可声明并登记 `THIRD_PARTY_NOTICES`/项目 notices（见现有 `notices:generate` 流程）；`anomalyco/cef-builds` 的自定义编解码与 CEF/Chromium 许可责任在 ADR-0072 与实现记录中写明。

### 5.2 引擎发布链（Adlo Browser Engine）

- 构建：Adlo 以 `anomalyco/cef-builds` 钉版 `158.1.0`（CEF `158.0.7`）归档为输入，构建 `adlo-browser-engine`（wrapper + CEF runtime 资源），输出 Windows x64 归档与元数据（版本 `158.0.7.77`、大小、SHA-256、签名者）。
- 发布：Adlo 自己的发布索引（本地开发 `file:`/loopback 索引；正式版发布到 Adlo 更新源），字段对齐 OpenCode `source.rs` 的 split 包语义（`windows-x64-cef` + `windows-x64-wrapper`，或首期合并包，但需在实现规格中钉死并兼容 fallback）。
- 信任：发布索引 + 归档 SHA-256 校验；Windows 正式构建额外校验 Authenticode 发布者（Adlo 签名身份）；安装记录 `trust` marker，仅当当前构建信任规则接受该记录时才允许运行引擎；与 OpenCode `accepts_install` 语义一致。
- 与环境基础依赖的衔接：首启 `cef` 安装直接消费同一发布索引/信任规则与解包流程；浏览器 pane 启动时只使用已安装、完整且受信任的引擎（不再自行按需下载）。

### 5.3 浏览器能力对等清单（迁移后需逐项验收）

以现有 `docs/architecture/current/builtin-browser.md` 为准：中心/面板标签池、Profile/UDF（共享/独占/静默）、下载与历史记录、书签与导入导出、站点元数据镜像与失败墓碑、智能体站点/链接拦截、默认浏览器接管、系统媒体卡片、浏览器菜单/DevTools/清理/缩放、Agent 控制面（标签注册表/事件账本/受控 CDP 账本/InputGuard/PromptGate/隐藏页面截图）。不迁移旧数据（D9）。

## 6. 实施分片（同批、依赖顺序）

按 D12 在**同一批次内**分片，每片独立验收、通过门禁后再进下一片；按用户选择第一批即执行 WebView2 移除（接受浏览器短暂缺失）：

1. **Slice 0（决策落盘）**：本 spec + ADR 0071–0073 + 进度 + 计划 + GLOSSARY 术语。
2. **Slice 1（立即移除 WebView2 与旧浏览器数据）**：按清单移除桌面 WebView2 浏览器池/桥/命令/能力/依赖与旧数据清理；保留 Web 端 iframe；全仓零引用与测试/构建通过。
3. **Slice 2（CEF 环境基础依赖）**：后端 provider/status/install/recheck/baseline + manifest + 首启向导 + 只读设置行 + runbook/i18n + 测试（可用本地 fixture 索引，不依赖真实网络/CEF 大包下载）。
4. **Slice 3（Adlo Browser Engine 发布链 + 移植）**：移植 `browser-pane`/`browser-engine`，本地构建/打包/索引 fixture，协议与信任单测。
5. **Slice 4（Rune 壳骨架 desktop + web）**：Rune 工程骨架接 `adl-server`、窗口/主题/终端/设置/首启/IME/无障碍切片；无头工具验证 + Web `wasm32` 编译。
6. **Slice 5（CEF OSR 浏览器集成与对等）**：Rune browser-pane 帧/输入/IME/菜单共排 z-order、ContextPool、下载/权限/CDP 账本、Adlo 浏览器功能对等逐项验收。
7. **Slice 6（收尾）**：文档同步（GLOSSARY/CONTEXT/架构文档/ADR 索引/runbook 索引/许可 notices）、桌面真机验证、P3→P4 门控、R1/R2 审查、P6 清理与提交。

## 7. 验收标准

- 首启向导顺序为 `node → git → bash → cef → dsh → opencode`；CEF 安装走宿主托管、支持进度/重试/失败跳过；已安装则直接就绪；断网/校验失败不崩溃且可在环境组续接重试。
- 设置「环境 → 基础依赖」CEF 行为只读状态行：展示状态/版本/路径；保留刷新/复制诊断/runbook；无来源下拉/自定义路径/安装/卸载/重装。
- `/env/status` 含 `cef` 节且畸形校验覆盖；`/env/recheck` 对 `cef` 独立可重检且不联动其它块；旧 ADR-0009 语义保持不变。
- WebView2 桌面浏览器路径与旧数据清理完成（零残留引用、构建通过）；Web 端 iframe 降级保留。
- CEF 引擎从 Adlo 发布索引经校验/解包/信任记录安装到宿主目录；引擎在 Rune 场景中渲染帧并可被菜单/对话框覆盖；基础浏览器能力按 §5.3 清单逐项验收。
- Rune 桌面与 Web（wasm32）共用源码可编译；桌面真机与 Web 冒烟通过；无未解 ERROR 日志。
- 测试：新增/修改均有先红后绿证据与删除性推演（回归用例）；前后端定向测试与最终 `check:changed` / Rust fmt+clippy+lib 通过。

## 8. 风险与责任边界

- **Rune 预发布、钉 `dev` rev、不收外部 PR、单线程帧**：Adlo 承担升级/fork 维护与单线程帧纪律（重活后置、`Latest`、虚拟列表）。
- **CEF 供应链与许可**：`anomalyco/cef-builds` 自定义编解码构建、CEF/Chromium/编解码许可需核对并写入 notices；Adlo 自建发布链承担签名、回滚、安全补丁与索引可用性。
- **移除 WebView2 后功能空窗**：用户已明确接受（D8/D12）；分批补 Rune 壳与 CEF 浏览器对等，期间以可运行的应用核心功能为先。
- **365k 行前端 + 699 测试文件迁移**：按切片推进、不一次性全量翻译；每片以可运行/可验收为出口。
- **Web 端 Rune 基线（JSPI/WebGPU/无系统字体发现等）**：Web 端浏览器走 iframe 降级，CEF 仅桌面；Web 壳功能对等随 Slice 4/5 验收。
