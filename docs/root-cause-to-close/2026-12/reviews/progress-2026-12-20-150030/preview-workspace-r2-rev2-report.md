## 范围

- scope：preview-workspace
- phase：r2
- rev：2
- 核对方式：读取 r2 rev2 快照与最终源码（files.ts / search.ts / workspaceWatcher.ts 及三个测试文件），对照共享 `searchIgnore.ts`、r2 rev1 报告与全仓引用检索做清理面复审；未运行测试套件。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- F1（low，过滤链重复/失效守卫）：已关闭。`files.ts:619` `collectTextFiles` 的 `allow` 已改为必选、删除函数内重复的 `isBuiltinSearchIgnoredPath` 判定及对应 import；`search.ts:197-201` 在收集期传入 `makeFileAllowed`，收集后循环不再复检 `allowed`；`makeFileAllowed` 删除恒真 `useGitignore` 局部变量，只保留 `isBuiltinSearchIgnoredPath` 唯一内置入口并下传 `isDir`；全仓 `collectTextFiles` 仅 `search.ts:201` 一个调用点且必传 `allow`。
- F2（low，preview watcher 重复内置清单）：已关闭。`workspaceWatcher.ts:12-13,115-121` 改用共享 `isBuiltinSearchIgnoredPath(relativePath)` 承接内置目录与 debug-logs 文件名，仅本地保留 `.tmp`/`.ds_store` 后缀清单；`IGNORED_DIRS`/`IGNORED_EXACT_FILENAMES` 已删除，行为与共享函数等价（同一组目录段名 + 末段 debug-logs 文件名）。
- F3（low，零调用成员/死分支/恒真守卫/丢弃读取与失效注释）：已关闭。`workspaceWatcher.ts` 已删除 `removePath`、`disposeAll` 及引用 `removePath` 的两处注释（全仓已无调用/引用，`dispose` 仍由测试使用）；`files.ts:464` `deleteFileEntry` 的 `args` 合并为单一字符串并保留 `method` 选择；`files.ts:108-126` `inferWorkspaceType` 删除恒真 `if`（`markers` 7 项原全覆盖，行为不变）；`files.ts:742-750` `collectInner` 删除丢弃结果的 4KB 读取/转码，catch 注释同步为「不可读文件跳过，不阻塞检索快照构建」。

## 新增发现

- 无。逐项核对 rev2 改动未引入新行为问题：`collectTextFiles` 删除内置复判后内置保护仍由唯一调用方 `makeFileAllowed` 覆盖（`search.test.ts` 锁定 `.git`/`.adl-logs`/`.adl-cache`/`logs`/`test-artifacts` 不命中、项目目录随开关可控）；`loadGitignoreChain` 保留 `Dirent` 并改为 `else if name === '.gitignore'` 正确；`workspaceWatcher` 改用的共享函数为已导出且同语义函数，路径已统一 `/` 归一化。

## 记录不修

- （可选风格，不改行为）`search.ts:80` `makeFileAllowed` 返回函数的 `isDir` 仍带可选默认 `false`，当前两处调用方（`collectTextFiles` 与 `searchInFiles`）都显式传参；可收紧为必选，无行为差异。
- （预存，无行为问题）`workspaceWatcher.ts:380` `workspaceWatchers.dispose` 注释写明「当前 dev 路由尚未接线，保留作生命周期出口」，与现状一致且测试有调用，保留。

## 结论

- 需修复项：0
- critical/high/medium/low：各 0。
