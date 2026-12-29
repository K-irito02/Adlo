# Agent 产品与 shell 权限实况

本表是「各 Agent 产品的 shell 命令拦截是否真实生效」的唯一真源。规则文本不得假设所有产品都会拦截；新增 Agent 产品先按下方流程验证，再把实测结果写入本表。

## 产品对照

| Agent 产品 | 仓库配置 / 入口 | 工具与权限机制 | `Select-String` 实际拦截 | 验证证据 | 使用结论 |
| --- | --- | --- | --- | --- | --- |
| Trae（当前会话：TraeCode） | `.trae/rules`、`.trae/skills`；PowerShell 7 shell | 规则文本约束；无命令级 deny 配置 | 否 | 2026-11-29 本会话实际执行 `Select-String -Path .review-diffs/... -Pattern '需修复项'` 并返回匹配行 | 不能依赖拦截；检索一律用 `grep` 工具，命令文本遵守 shell-encoding 规则 |
| OpenCode | `.opencode/opencode.json` 的 `permissions`；本地插件 `.opencode/plugins/shell-deny-hint/`、`.opencode/plugins/shell-utf8/` | 声明 `*Select-String*`、`*node -e*`、`*git grep*`、`*rg -n*`、`*Get-ChildItem*-Recurse*`、`*gci*-Recurse*`、`*Get-Content*` 等 deny；`shell-deny-hint` 在 `tool.execute.before` 前置提示，并把仓库根的简单 `cargo ...` 自动改写为 `cargo --manifest-path adlo/Cargo.toml ...`；拒绝错误附按命令参数生成的具体替代调用；`shell-utf8` 在每次 shell 调用前设置 UTF-8 输出编码 | 是 | 2026-12-13 发 v0.1.5 会话三次 `permission.rejected`；2026-12-15 本会话再次 5 次（`Get-Content` / `Select-String`）；2026-12-25 新增 `shell-utf8`，修正会话级 `chcp` 在 `pwsh -NoProfile` 每次新进程下无效的问题；2026-12-25 新增 `node -e` deny（harness portable shell scanner 对 `node -e` 判 `invalid-structure`，项目层改为确定性提示） | 拦截生效；`shell-deny-hint` 插件会把拒绝替换为带匹配规则与替代工具的错误（2026-12-15 实测返回 `[shell-deny-hint] ... 请改用 read tool`）；2026-12-17 本会话再次 7 次（`Out-File` / `Get-Content` / `Select-String` / `Get-ChildItem -Recurse` / `git grep`）；检索仍按下方用 `grep` / `read` / `glob` / `git ls-files`；2026-12-28 提示补充具体工具调用参数示例（`grep({ pattern, path })` / `read({ filePath })` / `glob({ pattern, path })`）与 `cargo` workdir 示例；2026-12-29 retro 后增加参数提取的 `read({ filePath })` / `grep({ pattern, path })` / `glob(...)` 具体建议与根 `cargo` 自动改写 |
| 其他（Claude Code / Codex / Cursor 等） | 仓库未发现 `.claude` / `.codex` / `.cursor` 配置 | 未验证 | 未验证 | 2026-11-30 目录扫描无对应配置 | 当前未使用；引入时按下方流程验证后追加一行 |

## 新 Agent 产品验证流程

1. **找配置**：先确认仓库内是否有该产品的配置目录（如 `.claude`、`.codex`、`.cursor`）及权限/命令白名单文件。
2. **无害探针**：在该产品的 shell 中执行一次只读探针，例如
   `Select-String -Path README.md -Pattern '__adl_probe__'`。
   - 被拒绝 → 记录「拦截生效」与拒绝文案；
   - 正常返回 → 记录「未拦截」。
3. **记录实测**：把产品名、配置入口、拦截结果、探针命令与日期写入本表；只写实测，不写推测。
4. **补规则**：若该产品无拦截，不要依赖规则声称的 guardrail；把「检索用 `grep` 工具」作为正向指令保留在 always-loaded 规则里。
5. **复核时机**：产品大版本升级、权限配置变更、或连续两次出现命令级误用时重跑探针并更新本表。

## 删除类拦截（文件级，与命令白名单无关）

部分宿主在文件系统层拦截**批量删除**，与「哪个 shell 命令被拒」是两套机制：一次删除的目标数量超过阈值就整条失败，报文形如

```
[ERROR] [safe-delete][SAFE_DELETE_BULK_CONFIRM_REQUIRED] {"count":83,"threshold":50,"scope":"turn","targets":["...\\dist\\assets"]}
```

已实测的后果（2026-12-02 发版）：`check:all` 在子步骤退出时被拦、`cargo tauri build` 因 Vite 的 `emptyOutDir` 清 `frontend/dist` 直接失败。关掉 shell 沙箱不影响该拦截，说明它在宿主运行时层。

处置约定：

- **改名代替删除**：同卷 `Move-Item` / `rename()` 不计入删除配额。`release:build` 已在构建前把 `frontend/dist` 移进 `.release/dist-prev/<时间戳>/`（gitignore，不影响发布干净树校验）。
- 门禁被拦时**按段续跑**：`node scripts/check-all.mjs --from <step>`，不要整条重跑。
- 目录里出现 0 字节 `_tmp_<pid>_<uuid>` 是宿主的命令标记文件（`adlo/.gitignore` 已忽略），不是项目产物，成批清理同样会撞配额。

## OpenCode shell 后台进程

OpenCode 的 shell 工具在前台命令退出后会回收该调用派生的子进程：用 `Start-Process pnpm.cmd run dev:...` 启动的长驻 dev server 会在命令返回后消失（2026-12-17 实测日志已打印 `frontend ready`，紧接着 `dev:status` 无监听）。长驻服务（`dev:preview` / `dev:tauri`）请用 shell 工具的后台模式启动，收尾用 `dev:stop`；其它 harness 若使用 `Start-Process`，启动后先用 `dev:status` 确认进程仍存活。

## 单行生成物

`thirdPartyNotices.generated.ts` 这类生成物是单行 JSON：`git diff` / `git show` 会输出 MB 级内容。
查差异用 `pnpm --dir adlo run notices:inspect -- --stats`（或 `-- --package <name>`），或写小型比较脚本；
只确认锁文件漂移时直接跑 `notices:check`。

## GitHub issue / PR 调研

- 本仓 issue 用 `gh` CLI 管理（`K-irito02/Adlo`）；调研本仓或外部项目的 GitHub issue/PR，优先用 `gh issue view` / `gh pr view` / `gh api`（外部仓库加 `-R <owner/repo>`），不要用 `webfetch` 抓 issue 页面（无认证/动态页面常返回 transport error；2026-12-17 实测 4 次 GitHub issue 抓取失败）。
- 官方站点的文档页若 `webfetch` 失败，先换可访问的一手入口（如源码仓库、API、CLI）；仍不可得时在结论中明确标注未取到。

## 编码陷阱（与产品无关）

- `Get-Content` / `cat` 在 GBK 控制台会把 UTF-8 中文打成乱码，不要用它们读文本；一律用 `read` 工具。
- `Select-String` / `Get-ChildItem` 带 `-Recurse` 不要依赖命令级拦截（各产品实况见上表），检索用 `grep` 工具，文件名用 `glob` / `git ls-files`，列目录用单层 `Get-ChildItem <dir>`。被 deny 时 `shell-deny-hint` 提示会直接给出替代工具与参数示例：`grep({ pattern, path })`、`read({ filePath })`、`glob({ pattern, path })` / `git ls-files`、临时脚本 `write` 到 `$env:TEMP` 后 `node <file>`。

## OpenCode 禁止命令提示插件

`.opencode/plugins/shell-deny-hint/` 是本地 V2 插件（default `{ id, setup }`，用 `ctx.tool.hook("execute.before")`）：读取 `.opencode/opencode.json` 的 shell deny 通配规则，在命令执行前抛错并附上匹配规则与替代工具（`grep` / `read` / `glob` / `write` 等）；`suggestReplacement` 从 `Get-Content` / `Select-String` / `Get-ChildItem` 命令参数提取具体替代调用；`rewriteRootCargo` 把仓库根的简单 `cargo ...` 就地改成 `cargo --manifest-path adlo/Cargo.toml ...`（链式命令仍提示 workdir），重定向到 `.git/`（worktree 下是文件）提示改用 `$env:TEMP\opencode\` 或 `adlo/.adl-instance/`。单元测试见 `adlo/scripts/shell-deny-hint.test.mjs`。修改 deny 列表后插件自动读取，无需同步；新增非 shell 规则或新 hint 映射时补测试。

## OpenCode CodeGraph 直接工具插件

`.opencode/plugins/codegraph-explore/` 是本地 V2 插件（`ctx.tool.transform` 注册顶层 `codegraph_explore`，`options.codemode: false`）：直接调用 `codegraph explore` CLI，按会话工作树解析 `.codegraph` 所在根目录。历史 `.mcp.json` / `.opencode/opencode.json` 的 MCP 配置已移除——Code Mode 下 MCP 工具只能经 `execute` 隐藏调用，既不在模型工具列表里、也无法按名统计，导致多轮 retro 反复报「codegraph 未触发」。单元测试见 `adlo/scripts/codegraph-explore.test.mjs`。

## 命令扫描器（harness 层）

除产品级 `permissions` 外，harness 的 portable shell scanner 还会在**命令文本层**拒绝动态执行与部分写入 cmdlet（行为随产品版本变化）：

- **`node -e` 不再可靠**：2026-12-15 曾可执行简单 one-liner，2026-12-25 会话中只读 `node -e "const fs=require('fs'); ..."` 被判 `Portable shell scanner cannot analyze command: invalid-structure ... rewrite it without eval or other dynamic execution` 拒绝，报错未给出替代工具。项目 `.opencode/opencode.json` 已对 `*node -e*` 加 deny，由 `shell-deny-hint` 提示替代：读文件/取字段用 `read` / `grep`，需要脚本时用 `write` 写到 `$env:TEMP` 再 `node <file>`。
- `Out-File` / `Set-Content` / `Add-Content` 等写文件 cmdlet 被拒；需要落盘时用 `>` 重定向到 `$env:TEMP`，再用 `read` 工具读取。
- 一次要在多文件/多命令里批量改文本时不要用 PowerShell 管道；用 `edit` / `write`。

## 与规则的关系

- [shell-encoding.md](../../.agents/rules/shell-encoding.md)：正文检索/文件读取的约束；本表决定「拦截是否可依赖」。
- [AGENTS.md](../../AGENTS.md#工具选择agent)：工具选择的 always-loaded 入口。
- 规则镜像：`.agents/rules/` 为真源，`.opencode/rules/`、`.trae/rules/` 由 `pnpm run agents:mirror` 同步。
