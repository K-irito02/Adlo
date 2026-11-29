# Agent 产品与 shell 权限实况

本表是「各 Agent 产品的 shell 命令拦截是否真实生效」的唯一真源。规则文本不得假设所有产品都会拦截；新增 Agent 产品先按下方流程验证，再把实测结果写入本表。

## 产品对照

| Agent 产品 | 仓库配置 / 入口 | 工具与权限机制 | `Select-String` 实际拦截 | 验证证据 | 使用结论 |
| --- | --- | --- | --- | --- | --- |
| Trae（当前会话：TraeCode） | `.trae/rules`、`.trae/skills`；PowerShell 7 shell | 规则文本约束；无命令级 deny 配置 | 否 | 2026-11-29 本会话实际执行 `Select-String -Path .review-diffs/... -Pattern '需修复项'` 并返回匹配行 | 不能依赖拦截；检索一律用 `grep` 工具，命令文本遵守 shell-encoding 规则 |
| OpenCode | `.opencode/opencode.json` 的 `permissions` | 声明 `*Select-String*`、`*git grep*`、`*rg -n*` 等 deny | 配置层为拒绝，尚未在本产品实跑复核 | 配置文件第 5–14 行 | 在本产品内实跑验证前，不要把「已配置」当成「已验证」 |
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

## 编码陷阱（与产品无关）

- `Get-Content` / `cat` 在 GBK 控制台会把 UTF-8 中文打成乱码，不要用它们读文本；一律用 `read` 工具。
- `Select-String` / `Get-ChildItem -Recurse` 不要依赖命令级拦截（各产品实况见上表），检索用 `grep` 工具，文件名用 `glob` / `git ls-files`，列目录用单层 `Get-ChildItem <dir>`。

## 与规则的关系

- [shell-encoding.md](../../.agents/rules/shell-encoding.md)：正文检索/文件读取的约束；本表决定「拦截是否可依赖」。
- [AGENTS.md](../../AGENTS.md#工具选择agent)：工具选择的 always-loaded 入口。
- 规则镜像：`.agents/rules/` 为真源，`.opencode/rules/`、`.trae/rules/` 由 `pnpm run agents:mirror` 同步。
