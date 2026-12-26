# 文件树全量展示、符号链接预算与检索忽略分层

日期：2026-12-20 · 领域：multi-workspace（文件树 / 检索忽略）· 决策见 [ADR-0056](../../adr/0056-full-file-tree-and-layered-search-ignore.md)（2026-12-27 修订：按目录懒加载、移除全局节点预算）

## 现象

右侧文件面板「文件树」模式下，MediaWorkspace 的 `projects/adlo/posters/out`、`video-leftsidebar/out`、`video-rightpanel-browser/out` 等目录在 Windows 资源管理器中可见，在 Adlo 中却看不到；用户也不确定是否还有其它文件被隐藏。

## 根因

1. `crates/workspace/src/tree.rs` 的 `ignored_dirs()` 含 `out` / `target` / `node_modules` / `dist` / `build` / `.git` 等；`list_tree` 命中 `should_ignore` 即跳过，文件树与检索共用该硬编码忽略，导致即使关闭 `.gitignore`、未手动忽略，也无法看到/搜到这些目录。预览侧 `files.ts` 的 `IGNORED_DIRS` 同样如此。
2. 检索设置虽已有按工作区持久化的 `searchIgnoredPaths` / `searchUseGitignore`，但后端与预览仍叠加通用目录硬编码忽略；同时预览 `loadGitignoreChain` 把 `Dirent` 映射成 `{name,isDirectory:boolean}` 后仍调用 `entry.isDirectory()`，遇到 `.gitignore` 即抛 `TypeError`。
3. 一次性去掉忽略后，MediaWorkspace 真实节点约 15.8 万（JSON ≈29MB），若继续逐个展开 `node_modules` 内 pnpm 目录链接会膨胀到 47.4 万节点 / 约 37 秒，并超过 20 万节点上限；旧 8MB 树缓存单行上限也会静默拒写，导致每次启动都重全量扫。

## 解法要点

- 文件树 `list_tree` / preview `listTree` 全量展示真实目录；符号链接 / junction 按目标类型展示，用祖先链 canonical 路径集合做循环防护；普通目录规范化路径由父级拼接得到，避免每目录一次 canonicalize/realpath。
- `node_modules` 内的符号链接目录只展示节点、不展开副本内容（真实 `.pnpm` 目录照常展开），既保留条目可见又规避 pnpm 链接农场膨胀。
- 检索过滤在遍历期剪枝：内置保护（仅 `.git` 与 Adl 自产日志/缓存目录、debug-logs 文件）→ 手动忽略名单 → 按工作区 `.gitignore` 开关/链；`search_in_files` 与文件名范围使用同一语义；预览服务镜像实现。
- 根 watcher 仅忽略内置保护与临时后缀，普通项目目录变更正常上报；文件名范围 `.gitignore` 规则集按 `baseDir` 路径长度排序（祖先路径更短，深层覆盖浅层）并与 Rust/preview 一致。
- 树缓存单行上限提升到 64MB，容纳完整大树。（2026-12-27 更新：全局节点预算与 `MAX_TREE_NODES` 已删除，文件面板主路径改为按目录懒加载——展开时只列该目录全部直接子项；兼容全量树接口返回完整树不按节点数截断；64MB 上限只决定是否落盘缓存，超限不影响返回树。）

> 2026-12-27 复盘补充：仅提高静态节点上限仍会在超大工作区截断同辈条目；彻底消除「根目录文件/目录整段消失」需要按目录按需加载，并把文件名检索迁到后端完整遍历，避免依赖已加载树范围。

## 复盘

- 「文件树」与「检索」共享一份硬编码忽略清单，会让一个设置决定两处语义；用户想要的两件事（真实目录结构 vs 可配置检索范围）必须分层，不能继续复用同一 helper。
- 引入符号链接/全量目录展示前要先量化真实工作区规模与链接农场形态；循环防护只解决无限递归，不解决重复展开造成的节点爆炸与缓存拒写。
- 注释与测试要锁住真实接线（调用形态/行为），不要只断言标识符存在；Windows junction 需要 `#[cfg(windows)]` 自动用例，Unix-only 测试不能覆盖主平台。
