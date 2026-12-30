---
name: codegraph-knowledge-graph
description: 查询本地 CodeGraph 代码知识图谱以追踪符号、调用链和变更影响范围。需要理解代码结构、追踪调用关系或评估变更影响时优先使用，替代 grep/read 逐文件爬取。
---

# CodeGraph 代码知识图谱

## 概述

`adlo/` 下有 1 份预索引的本地 CodeGraph 图谱（`.codegraph/codegraph.db`，SQLite，100% 本地，原生文件监听自动增量同步），覆盖 Rust + Rune 壳（桌面/wasm32 同源），自动排除 `target/`、`node_modules/` 与 `.gitignore` 命中项。

| 项目根 | 内容 |
|--------|------|
| `adlo/` | Rust + Rune 主项目（crates / rune-app / browser-engine / scripts） |

## 何时使用

- 回答 "X 是怎么工作的"、"X 如何到达 Y" 等架构问题
- 追踪符号的调用方/被调用方，评估变更影响范围
- 编辑前定位符号的定义和所有使用位置
- 任何原本需要多轮 grep/glob/read 爬取的任务

**优先查询图谱**，仅在图谱指向的具体文件上回退到文件读取。

## 查询方式

### 方式一：直接工具 `codegraph_explore`（推荐）

OpenCode 通过本地 V2 插件 `.opencode/plugins/codegraph-explore/index.ts` 注册**顶层直接工具** `codegraph_explore`（`ctx.tool.transform`，不再经过 MCP / `execute` 间接层）：

| 项 | 说明 |
|----|------|
| 装在模型工具列表 | `options: { codemode: false }`，模型直接调用 `codegraph_explore({ query, maxFiles?, projectPath? })`，不是隐藏的 MCP 工具 |
| 底层执行 | 插件在会话工作树内解析 `.codegraph` 所在项目根（支持仓库根 `adlo/` 与在 `adlo/` 内启动），用 `cmd /c codegraph explore`（Windows）执行，其它平台直接 `codegraph explore` |
| 索引缺失 | 返回明确错误并提示 `pnpm --dir adlo run setup:worktree`；不会静默退回全仓 grep |
| 为什么不用 MCP | OpenCode Code Mode 下 MCP 工具只能在 `execute` 里间接调用：模型工具列表里看不到、`retro` 导出也无法按名字统计调用，导致「有索引也没人用」且 retro 反复报无法归因。改为直接工具后调用既可发现也可计数 |

调用签名：`codegraph_explore({ query, maxFiles?, projectPath? })`。默认绑定当前会话工作树的 `adlo/.codegraph/`；查询其它项目时传绝对路径 `projectPath`。`maxFiles` 范围 1–20，聚焦查询传 3。

**控制返回体积**：问"某个符号怎么实现/谁调用它"时，把查询写成精确符号名并传 `maxFiles: 3`；宽泛的自然语言查询（如"设置面板版本来源与代理…"）会一次带出多个大组件，单次可达数万字符、挤占上下文。先窄后宽，不够再追加一次精确查询。

**中文 UI 描述会按词法命中无关文件**：例如查"右侧面板导航栏…"会带出图表组件与 Rust handler，而真正的 `ToolSwitcher.tsx` / `RightPanel.tsx` 一个都不在结果里。先用英文符号名/文件名查询（`ToolSwitcher`、`RightPanel`、`right-panel`），中文描述只作补充；`maxFiles` 保持 3–6。

验证：

```powershell
node --test adlo/scripts/codegraph-explore.test.mjs   # 插件注册/参数/根目录解析
pnpm --dir adlo run codegraph:status                   # 索引健康状态
```

改插件/配置后需要重开会话（或让 OpenCode 重载插件）才会出现新的工具定义。

### 方式二：CLI 命令

在项目根（`adlo/`）下运行：

```bash
codegraph explore "<自然语言问题>"       # 首选，与 codegraph_explore 同输出
codegraph context "<任务描述>"           # 任务上下文：相关符号 + 关系 + 代码块
codegraph query <关键词> --kind <kind> --limit 10
codegraph node <symbol>                  # 单符号源码 + 调用方/被调用方
codegraph callers <symbol>
codegraph callees <symbol>
codegraph impact <symbol> --depth 3
codegraph affected <files...>            # 受影响测试文件
codegraph files                          # 已索引文件结构
codegraph status                         # 健康状态 / 引擎版本 / 待同步
```

多数命令支持 `--json` 输出机器可读结果，`-p/--path` 指定项目路径。

## 典型工作流

1. **理解架构**：`codegraph_explore "Rune 客户端如何调用 adl-server 端点"` → 一次拿到相关源码与调用链
2. **安全重构**：`codegraph_explore` 看 blast radius，必要时 `codegraph impact <符号> --depth 3`
3. **追踪调用链**：`codegraph_explore` 命名链路两端的符号（如 `submitAddress navigateTab`）
4. **定位符号**：`codegraph query <符号名>` → `codegraph node <符号>` 读上下文

## 常见错误

- 在仓库根运行 CLI → `[ERR] CodeGraph not initialized`。需先 `cd` 到含 `.codegraph/` 的项目根。
- 在 OpenCode 里仍调用 `tools.codegraph.codegraph_explore`（旧 MCP / Code Mode 路径）→ 该 MCP 已移除；直接调用顶层 `codegraph_explore` 工具。
- 在 `.opencode/opencode.json` 重新加回 `mcp.servers.codegraph` → 只会得到 `execute` 里的隐藏工具，模型看不到且 retro 无法统计；保持直接插件工具。
- 插件提示找不到 `.codegraph` → 当前工作树未建索引，跑 `pnpm --dir adlo run setup:worktree`。
- 能用一次 `codegraph_explore` 解决却用多轮 grep/read 爬取。
- 修改代码前未查影响范围（`codegraph_explore` 的 blast radius 或 `codegraph impact`）。

## 维护

- 自动增量同步（原生文件监听），无需手动操作；索引滞后写入约 1 秒。
- 大规模重构后 `codegraph index` 全量重建（1.6.x 实测约 1.6k 文件 / 7 秒）。
- **升级版本**：`codegraph upgrade` → `codegraph index` 重建（否则 `status` 一直提示 "Index was built by vX; re-index"）→ 让 MCP 重连。
- 升级后 `codegraph --version` 仍显示旧版 → `where codegraph` 查 PATH 上是否有旧 npm 前缀的残留安装，删掉旧的那份（两份并存会让旧版一直遮蔽新版）。
- 索引不入库（`.codegraph/` 已 gitignore），每个工作树各建一份：`pnpm --dir adlo run setup:worktree`。
- 需要恢复被收敛的 MCP 工具时，可在 MCP 配置里加 `"environment": { "CODEGRAPH_MCP_TOOLS": "explore,node,search,callers,callees,impact,files,status" }`；默认不建议。
