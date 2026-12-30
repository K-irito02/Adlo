# 环境依赖 Runbooks（索引）

`adlo/resources/runbooks/` 是 runbook 正文的唯一真源，随打包资源发布并由 Rune 壳经
`include_str!` 内联进「复制给助手」诊断单；本文件仅为索引，**不存放 runbook 正文**。

## 现状

当前共 7 份 runbook：

| 依赖 | 文件 |
| --- | --- |
| `node` | [`env-node.md`](../../adlo/resources/runbooks/env-node.md) |
| `git` / `bash` | [`env-git-bash.md`](../../adlo/resources/runbooks/env-git-bash.md) |
| `cef` | [`env-cef.md`](../../adlo/resources/runbooks/env-cef.md) |
| `webview2` | [`env-webview2.md`](../../adlo/resources/runbooks/env-webview2.md) |
| `adlserver` | [`env-adlserver.md`](../../adlo/resources/runbooks/env-adlserver.md) |
| `net` | [`env-net-download.md`](../../adlo/resources/runbooks/env-net-download.md) |
| `model`（凭据引导） | [`env-model-credential.md`](../../adlo/resources/runbooks/env-model-credential.md) |

环境依赖诊断由 `adlo/rune-app/src/settings_ui.rs` 的环境设置页（`/env/*` HTTP 接口 + `adl-env` crate）提供；
`adl-env` 的依赖描述符（`adlo/resources/env-deps.json` / `crates/adl-env/src/deps.rs`）按 `runbook` 字段映射到对应文件。

## 结构约定

每份 runbook 固定五段，顺序一致：

1. `症状`
2. `检测命令`
3. `安装步骤`
4. `装后回填`
5. `回滚`

## Bash 来源（PortableGit 含 Bash）

宿主托管的 Git 资产是 **PortableGit**，自带 `bin/bash.exe`，所以 Git 的宿主副本
同时提供 Bash。Bash 也可来自：系统完整 Git for Windows（`<Git>\bin\bash.exe`）、
WSL、MSYS2，或用户在设置组手动填写的路径。宿主 Git 安装失败时 Bash 会连带不可用，
这是预期行为。

## 复制载荷

「复制给助手」输出一份 **Markdown 诊断单**（不是 JSON 外套 JSON），正文顺序：

1. **给你的任务** — 分类、修复步骤、验证方式、禁止删除个人文件/关闭安全软件等约束。
2. **应用与运行环境** — 应用版本、运行模式（Rune 桌面或 Web）、界面语言、生成时间、UA、数据根。
3. **问题项** — 未就绪项优先；模型凭据只作为引导行，不参与就绪计数。
4. **原始检测数据** — 一个 ```` ```json ```` 代码块，字段为
   `{ dep, label, baseline, dataDir, status, context }`；`status` 是真实对象（单依赖为对应段，
   `all` 为整包 `EnvStatus`，`net` 为 `netprobe`，`model` 为合成的
   `{ ciTokenConfigured, dshReady }`），`context` 含应用版本/模式/语言/时间/UA。
5. **应用内置排障手册** — runbook 原文去掉 YAML frontmatter，标题整体降两级后内联。
6. **期望回复格式** — 诊断结论 → 修复步骤 → 验证方式。

- `baseline: string | null` — 该依赖的基线版本。`bash` / `adlserver` 的 wire 是空串，载荷归一为 `null`；
  `net` / `model` 没有 `baselineVersion` 字段，载荷固定 `null`；`all` 聚合为 `null`。
- 依赖映射：`node → env-node`、`git / bash → env-git-bash`、`cef → env-cef`、`webview2 → env-webview2`、
  `adlserver → env-adlserver`、`net → env-net-download`、`model → env-model-credential`。
- `dep = "all"` 时只拼接**未就绪项**的 runbook（Git 与 Bash 共用一份时只出现一次）；
  网络未连通会收录 `env-net-download`；模型行没有可检测就绪信号，不参与 `all` 聚合。

## 内容红线

- 中文为主，命令与路径按原样保留。
- 只出现官方来源：nodejs.org、Git for Windows 官方发布页、微软 WebView2 官方下载页、
  `registry.npmjs.org`、`anomalyco/cef-builds`；
  dsh 的模型配置入口按界面泛化描述，不写死内部地址。
- 凭据一律用占位符 `<你的 Key>`；禁止真实 Key、个人目录、内网域名与本机地址。
- 自动化守卫：`adl-env` 的依赖描述符测试校验 `runbook` 字段与已知依赖一致；
  `check-docs-links` 校验本索引链接指向已跟踪的 runbook 文件。
