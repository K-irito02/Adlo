# 重型差异行号着色与成对折叠（2026-12-13）

## 现象

右侧「变更」打开超大差异文件（如 `adlo/pnpm-lock.yaml`，11k 行）后走 `heavy` 档 plain 双栏：

- 行号全为默认色，看不出增删改；
- 用户滚轮 / 拖滑块只动一侧，另一侧不动；
- 未变更长区间没有折叠，或折叠后无法与另一栏对齐；
- 折叠占位样式与普通变更文件不一致。

## 根因

1. 重型分支只渲染 plain `CodeEditor`，**没有计算行级差异**，行号自然无色。
2. `scrollSync.ts`（程序写入识别 + 滚动所有权 + 首尾对齐）早已存在，但只接在普通并排差异分支；重型 plain 双栏漏接线。
3. 折叠区间按每侧「变更行集合取反」独立生成，两侧区间**没有对应关系**；用数组下标配对时，纯插入/纯删除会让两侧未变更段数量不同，展开会作用到错误的区间。
4. 自动折叠最初用 CodeMirror `foldEffect`，占位是 `…`，与普通变更文件的虚线折叠条不一致。

## 做法

- `heavyLineDiff.ts`：有界上下文匹配（窗口 256、上下文 3 行、40 ms 预算、50k 行上限、未解析 > 10% 放弃）。在匹配循环里顺带收口 `unchangedRuns`：只有两侧行号同进同退的连续行才算一段。
- `computeCollapsedUnchangedRangePairs`：按 run 两端各留 3 行上下文、隐藏长度 ≥ 8 才折叠；产出 `{ base, current }` 成对区间，某侧不足阈值则置 `null`（该侧保持可见）。
- `DiffEditorSection`：状态即为 pair 数组，点击任一侧折叠条删除该 pair，两侧同时展开；同时把 `.cm-scroller` 交给 `createScrollSync`。
- `CodeEditor` 用 `Decoration.replace({ block: true, widget })` 注入虚线分隔条（复用 `cmFoldNoChanges` 文案、原生 `title`），行号区手动折叠仍走 CodeMirror 自身占位。

## 验证（真实 11k 行文件）

- 行号：视口内 `--removed` 47 个 / `--added` 58 个；`rgb(233, 150, 122)` / `rgb(74, 222, 128)`。
- 滚动：左 1200 → 右 1168；右 3500 → 左 3596（按两侧 `scrollHeight` 比例）。
- 折叠：两侧各 1 条「10868 行无变化」，点击任一侧后 `2 → 0`。
- 悬停：虚线 `rgba(255,255,255,0.08)` → `rgb(112,112,112)`；文字 `rgb(112,112,112)` → `rgb(216,216,216)`。

## 应用经验

- **成对区间不能用下标配对**：跨栏同步的折叠必须由同一份对齐结果产出，或在生成阶段就建立一一对应。
- **漏接线比算法错更难发现**：新分支复用既有控制器时，先搜「谁在调用它」，确认所有渲染分支都接线。
- **演示大文件时别同时跑 pnpm**：`verifyDepsBeforeRun` 会自动修复非法 lockfile，演示改动会瞬间消失；演示期间只用 node/CDP 驱动。门禁之后要恢复演示，用 `pnpm run demo:heavy:refresh`（从 HEAD 重新应用，`start`/`stop` 同族命令）；不要手工 `write` 重写 lockfile。

## 相关

- 设计说明：`docs/superpowers/specs/2026-12-13-window-corners-diff-gutter-branch-order-design.md`
- 实现：`adlo/frontend/src/app/features/diff-viewer/heavyLineDiff.ts`、`adlo/frontend/src/app/features/editor/cmCollapsedLines.ts`
- 既有滚动同步根因：`adlo/frontend/src/app/features/diff-viewer/scrollSync.ts`
