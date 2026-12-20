# 文件树全量展示与检索忽略分层

**Status**: accepted（修订 [ADR-0018](./0018-multi-root-workspace-watchers.md) 的监听忽略目录范围）

文件树必须像 Windows 资源管理器一样展示工作区真实目录结构：不再按硬编码忽略清单隐藏 `out` / `target` / `node_modules` / `dist` / `build` / `.git` 等目录；符号链接 / junction 目录按目标类型展示并带祖先循环防护。检索忽略不再是全局硬编码目录清单，而是按工作区分层：`手动忽略名单` ∪ `按工作区 .gitignore 开关/链`，并保留仅针对版本库元数据与 Adl 自产日志/缓存目录的内置保护（文件树仍展示这些位置）。根 watcher 与检索/文件树共享内置保护语义，不再丢弃普通项目目录的变更。

## Considered Options

- **继续沿用共享 `ignored_dirs` 硬编码忽略**：文件树会隐藏用户真实存在的 `out` 等目录，也无法让不同工作区分别关闭 `.gitignore`；与用户期望不符。
- **全量展示并逐个展开所有符号链接目录**：pnpm 链接农场（MediaWorkspace 约 4,700 个目录链接）会把树从约 15.8 万节点膨胀到约 47.4 万节点（扫描约 37 秒），同时超过 20 万节点上限与旧 8MB 树缓存单行上限。
- **本次采用**：文件树全量展示 + 符号链接祖先循环防护；`node_modules` 内符号链接目录只列节点、不展开副本内容（真实 `.pnpm` 目录照常展开）；检索按工作区过滤分层 + 仅保留内置保护；树缓存单行上限提升到 64MB 以容纳完整大树。

## Consequences

- 文件树展示真实目录结构（含 `.git` / `node_modules` / `out` 等）；`node_modules` 内符号链接目录不以副本形式展开内容。
- 不同工作区独立持久化 `.gitignore` 开关与手动忽略名单；关闭 `.gitignore` 后，`out` / `node_modules` / `target` 等目录可被检索，除非用户手动忽略。
- `.git` 与 Adl 自产日志/缓存目录（及 `debug-logs*.txt`）在检索与 watcher 中始终受内置保护；文件树仍展示它们。
- 根 watcher 上报普通项目目录变动；树缓存单行上限为 64MB（仍受 `MAX_TREE_NODES` 节点预算约束）。
- 双端（Rust 后端与浏览器 preview 服务）镜像同一目录展示、循环防护、过滤分层与内置保护语义。
