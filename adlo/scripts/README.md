# adlo/scripts

验证脚本，供本地门禁与 M0/M1 工单取证使用：

- `lib/scenes.mjs` + `scenes/{shell,leftbar,files,changes,terminal,settings,browser_plugins,m2_settings}.mjs`：单一场景清单，描述 55 个场景与 120 个 golden 用例（主题/尺寸/脚本）、smoke 必需 key 与特殊校验 hook；Round 28 新增 browser（landing/导航器书签/历史/搜索/下载/书签对话框/删除确认）、plugins-navigator、R5–R8 设置页、DSH 端口冲突与通知中心场景。`golden.mjs` 与 `scene-smoke.mjs` 均从该清单派生，并保持原有输出顺序与脚本路径。
- `golden.mjs`：用无头 `--scene/--theme/--size/--scale/--snap` 生成场景截图并与 `rune-app/tests/golden` 的 golden 比较；`--update` 显式更新 golden，视觉变化需在功能对等账本说明。支持 `--only SCENE[,CASE...]`（逗号分隔子串，兼容完整场景名）、`--domain NAME`、`--jobs N`（默认 `min(4, availableParallelism())`，`--jobs 1` 串行）与 `--list`；并行时输出仍按清单顺序打印，失败信息与退出码不变。
- `scene-smoke.mjs`：无头场景树与 accessibility 断言。支持 `--only`、`--domain`、`--jobs N`（同上）与 `--list`；输出按场景清单顺序打印。
- `visual-parity.mjs`：生成旧 Oracle / 新版 / 差异图与 `report.json`。旧 Oracle 不可自动运行时显式输出 `degraded` 报告；可用 `--manual-old DIR`、`--oracle-url BASE` 或 `--oracle-cmd CMD` 提供旧截图。像素差异仅报告不阻断，`--strict` 可让降级失败。
- `check.mjs`：依次运行源码文件大小 guard、格式检查、clippy、workspace 测试、脚本测试、wasm32 check、`cargo build -p adlo-rune --bin adlo`（为 smoke/golden 生成最新 `target/debug/adlo`）、场景 smoke 与 golden 回归。`--skip-wasm` / `--skip-tests` / `--skip-smoke` / `--skip-golden` 用于跳过对应步骤；`--fast` 是快速 Rust 回路（file-size guard + fmt + clippy + `cargo test -p adlo-rune --lib`，跳过 workspace 测试、脚本测试、wasm、smoke、golden），默认全量门禁步骤不变。
- `check-file-size.mjs` + `file-size-baseline.json`：执行 module-layout 的 ≤800 行规则；新建生产 `.rs` 文件超限失败，现有超限文件 frozen in baseline 只能减小不能增长；`--list` 列出超限文件，`--max N` 调整阈值。
- `run-logged.mjs`：长命令落盘包装；完整 stdout/stderr 写到 `adlo/target/logs/<name>.log`，终端只回显最后 `--tail` 行，支持 `--timeout`/`--log-file`/`--shell`。
- `dev.mjs`：隔离 dev 实例启动器（`pnpm --dir adlo run dev` / `dev:status` / `dev:stop`）：默认构建并同时启动 `adlo-server` + `adlo` 桌面，桌面退出或 Ctrl+C 时回收后端；每实例状态、数据根与日志在 `adlo/.adlo-instance/<instance>/`（gitignored，按 worktree 天然隔离），默认 `--port 0` 由系统分配空闲 loopback 端口并通过 `ADLO_SERVER_URL` 注入桌面，不继承外部 `ADLO_SERVER_URL/PORT/DATA_DIR/LOG_DIR`，避免多分支并行冲突；支持 `--instance`、`--port`、`--data-dir`、`--log-dir`、`--theme`、`--lang`、`--size`、`--scale`、`--env KEY=VALUE`、`--fresh`、`--no-build`、`-- <app args>`、`--help`、`status [--json]`、`stop [--all]`（`--help` 为唯一参数清单）。
- `retro-export.mjs` + `retro-summary.mjs` + `dsh-retro.mjs`：会话脱敏导出与摘要（`pnpm --dir adlo run retro:export` / `retro:summary`；见 `adlo/docs/agents/session-evidence.md`）。
- `lib/process.mjs`：异步子进程封装与并发 promise 池（默认 4 路以内），供 golden/smoke 并行执行。
- `lib/png.mjs`：零依赖的 8 位 PNG 编解码/像素差分，供视觉脚本与脚本测试共用。
- `live.mjs` + `lib/evidence.mjs` + `live/*.json`：可复用真实服务 live 证据 runner（隔离 data/workspace、临时端口服务、真实 PowerShell/CEF 会话、截图/树/ui-state/sessions 归档、marks 与断言），支持旧 `r*-live-*.json` 脚本模式和声明式 spec；`--list`、`--spec NAME[,NAME]`、`--only`、`--jobs N`、`--out DIR`、`--keep`、`--timeout N`、`--no-build`。声明式 spec 支持 `httpFixture`（本地静态 HTTP fixture，支持 `stream: {chunk, chunkSize, count, delayMs}` 慢速流用于真实 CEF 下载控制，用于真实 CEF 页面输入/剪贴板/下载）与 `clipboardCheck`（读取宿主机剪贴板并写入 `.clipboard.txt` 后断言）；Round 28 新增 `browser-r5c-input`、`browser-r5c-clipboard`、`browser-r5e-download`、`dsh-real-open`；Round 29 新增 `browser-r5e-pause`、`browser-r5e-cancel`、`browser-r5e-redownload`。`live.test.mjs`/`scripts.test.mjs` 覆盖纯函数、spec 校验与场景清单。
- `harness-real-live.mjs`：真实系统 DSH/OpenCode live 证据脚本（调用本机 `dsh` 验证 port-conflict、open tokenized auth URL、running 与 restart；创建真实 PTY 验证 `OPENCODE_DB`、用户 DB 优先与 Windows `opencode.cmd` shim PATH），输出 `docs/parity/evidence/r6-harness-real-api.json`。
- `plugin-real-live.mjs`：真实确定性样例插件 live 证据脚本（通过真实 server 导入样例插件、启用/授权、校验 panel-host/资产、storage 往返、内容脚本匹配/不匹配与无活动标签注入的真实跳过），输出 `docs/parity/evidence/r7-plugin-real-api.json`。
- `favicon-real-live.mjs`：真实 CEF favicon 元数据 live 证据脚本（本地 HTTP fixture 提供真实 PNG 图标页、同源缓存页与独立源坏图标页；经真实 server + CEF OSR 打开标签并校验 adapter 返回 `data:image/png;base64,...`、同源缓存复用与坏图标保持 fallback 而不伪造），输出 `docs/parity/evidence/r5c-browser-favicon-real-api.json`。
- `worktree-gc.mjs`：并行 worktree 磁盘回收。默认 dry-run 列出 `slot-1-*` 中分支已合并进 `slot-1` 且工作树干净的临时 worktree 及其 `adlo/target` 占用；`--apply` 删除 worktree（含 target）与已合并分支，`--keep=name1,name2` 保留，`--force` 丢弃未提交改动；`--max-workers N`（默认 2）超出时在 stderr 警告。策略：最多保留 2 个可复用 worker worktree（复用其 `adlo/target` 避免全量重编译），不再使用的切片 worktree 合并后立即清理。
- 护栏：`.github/workflows/check.yml` 在 push（`slot-1`）/PR 运行 `node adlo/scripts/check.mjs --skip-golden`（无匹配 GPU 的 hosted runner 跳过截图 golden；测试/wasm/构建/场景 smoke 照跑），带 30 分钟超时、Rust target 缓存与同分支并发取消；截图 golden 仍由本地全量门禁执行。`.githooks/pre-commit` 运行 `check --fast` + 脚本测试，执行 `git config core.hooksPath .githooks` 启用。并行/多代理/输出与文档编辑约定见 `adlo/docs/agents/parallel-worktrees.md`。

常用命令：

```powershell
cd adlo
node scripts/golden.mjs
node scripts/golden.mjs --domain terminal --jobs 1
node scripts/scene-smoke.mjs --only files,leftbar
node scripts/visual-parity.mjs --scene base --theme light,dark --manual-old .screenshots/oracle-old
node scripts/check.mjs
node scripts/check.mjs --fast
node scripts/check-file-size.mjs --list
node scripts/run-logged.mjs --name check -- node scripts/check.mjs
node scripts/dev.mjs --help
node scripts/dev.mjs --theme dark
node scripts/dev.mjs --instance r29 --fresh --no-build -- --scene base --tree out.json
node scripts/dev.mjs status --instance r29 --json
node scripts/dev.mjs stop --all
node scripts/worktree-gc.mjs --apply
pnpm run retro:export
pnpm run retro:summary -- "$env:TEMP\opencode\retro-session-$env:OPENCODE_SESSION_ID.json"
```
