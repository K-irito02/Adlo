# Analysis

> **定位**：实现快照与源码索引（记录"是什么"，只读性质，可能滞后于源码）。规范性约束以 `.agents/rules/` 为准，设计决策见 `../architecture/`。

Source code analysis and architecture maps for reference and comparison.

## Subdirectories

- [adlo](./adlo/) — ADL project source map

## Code Knowledge Graphs

`adlo/` has a local [CodeGraph](https://github.com/colbymchenry/codegraph) knowledge graph (`.codegraph/`, SQLite, auto-synced). OpenCode exposes it as a top-level direct tool `codegraph_explore` via the local plugin [`.opencode/plugins/codegraph-explore/`](../../.opencode/plugins/codegraph-explore/index.ts) (no MCP/execute indirection); finer-grained lookups (symbols, callers, impact) use the `codegraph` CLI. See skill [`codegraph-knowledge-graph`](../../.agents/skills/codegraph-knowledge-graph/SKILL.md).
