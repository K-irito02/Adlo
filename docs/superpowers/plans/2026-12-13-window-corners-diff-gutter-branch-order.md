# 窗口偏直角、重型变更行号着色、分支标签状态持久化 Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** 未最大化窗口改为 DWM 4px 小圆角；重型差异 plain 双栏只给变更行行号染红/绿且保持流畅；Git 分支标签颜色与顺序改存 adl-server SQLite。

**Architecture:** 窗口四角走桌面壳 Win32/DWM，不进前端；行号着色由纯函数计算后置行集合 + CodeMirror `lineNumberMarkers` 只染 gutter；分支标签状态走 adl-server `app_state` 的 Git 专用窄路由，桌面与浏览器共用 `httpBridge`，预览服务写 `.adl-cache` 同形 JSON。

**Tech Stack:** Rust + Tauri 2.x + windows crate 0.61；React 19 + TypeScript + CodeMirror 6；axum + rusqlite（`app_state` 表）；Vitest。

**Spec:** `docs/superpowers/specs/2026-12-13-window-corners-diff-gutter-branch-order-design.md`

## Global Constraints

- 所有 `pnpm` / `cargo` 命令默认在 `adlo/` 下执行；仓库根命令会写明 `pnpm --dir adlo`。
- 窗口圆角：非最大化 `DWMWCP_ROUNDSMALL`（4px），最大化 `DWMWCP_DONOTROUND`；不引入 `SetWindowRgn` 或 DWM 内存补丁。
- 事项 2 保持 plain 双栏、只读、`language="plaintext"`、无 MergeView / 语法高亮 / 逐字标红 / 合并按钮；只染行号 gutter。
- 行号计算：正常文件逐行精确；无法可靠对齐（未解析行 > 最大行数 10%）、超 40 ms 预算、或 > 50,000 行时返回 `null`，该文件不着色；禁止按大块区间乱标。
- 事项 3 不再使用 `localStorage`（颜色和顺序都不再读写 `adl-git-vis:*`）；不迁移旧 localStorage 数据。
- 分支状态存 `app_state` key `git_vis_branch_label_state`；路由 `/workspace/git-vis/branch-label-state`；按 `workspaceId` 分桶，颜色与顺序都归属工作区，不设数量上限。
- 工作区删除 / 从侧栏移除时立即删除其分支状态；每次 GET/POST 再按 `workspaces` 表剪枝；`workspaces` 表为空时跳过剪枝。
- 该清理模式写入 `.agents/rules/workspace-scoped-state.md`，作为后续按 workspaceId 持久化状态的标准。
- 不新增 i18n 文案；CSS 只用既有 token（`var(--danger)` / `var(--success)`）。
- 分支 `slot-2`；提交格式 `type(scope): summary`；不 push。

## Review Focus

1. **重型文件首帧/滚动**：11k 行 plain 双栏打开后，行号计算必须在首帧后调度，不得阻塞打开或滚动；预算耗尽必须放弃着色而不是继续算。
2. **行号与文档行一致**：CRLF / 空文件 / 单侧为空时行号集合必须落在 CodeMirror doc 的真实行号上，越界 line 不能抛错或错位。
3. **水合前不写库**：分支状态 GET 未完成时不得把空颜色/空顺序写回 SQLite，否则每次启动都会清空用户状态。
4. **四端桥接一致**：`WorkspaceBridge` 新方法必须同时存在于 `httpBridge`、`preview-bridge`、`mock`；缺一处应被 TypeScript `satisfies` 或契约测试拦住。
5. **窗口状态切换**：最大化/还原后必须重新应用圆角偏好；`hwnd()` 不可用时只能 `tracing::warn`，不能影响启动。

---

## File Structure

**新增**

| 文件 | 职责 |
| --- | --- |
| `src-tauri/src/window_shape.rs` | DWM 圆角偏好的纯函数与窗口应用 |
| `frontend/src/app/features/diff-viewer/heavyLineDiff.ts` | 重型双栏的有界行级差异（返回红/绿行号集合或 `null`） |
| `frontend/src/app/features/diff-viewer/heavyLineDiff.test.ts` | 行级差异纯函数测试 |
| `frontend/src/app/features/editor/cmLineNumberHighlights.ts` | 行号 gutter marker 扩展构造器 |
| `frontend/src/app/features/editor/cmLineNumberHighlights.test.ts` | 真实 CodeMirror gutter DOM 测试 |
| `frontend/src/app/features/git-visualization/utils/branchLabelState.ts` | 状态清洗、顺序合并、比较 |
| `frontend/src/app/features/git-visualization/utils/branchLabelState.test.ts` | 状态纯函数测试 |
| `frontend/dev/previewWorkspaceService/gitVisBranchLabelState.ts` | 预览服务 JSON 文件读写 |
| `frontend/dev/previewWorkspaceService/gitVisBranchLabelState.test.ts` | 预览服务读写测试（临时目录） |
| `crates/server/src/git_vis_branch_label_state.rs` | SQLite 读取、保存、按工作区删除、按 workspaces 表剪枝 |
| `crates/server/tests/git_vis_branch_label_state.rs` | SQLite 路由往返 / 剪枝 / 即时删除测试 |
| `.agents/rules/workspace-scoped-state.md` | 项目标准：按 workspaceId 持久化状态的清理规范 |

**修改**

| 文件 | 改动 |
| --- | --- |
| `src-tauri/Cargo.toml` | 增加 `Win32_Graphics_Dwm` feature |
| `src-tauri/src/main.rs` | `mod window_shape`；显示后与 Resized 时应用圆角 |
| `frontend/src/app/features/editor/CodeEditor.tsx` | 新增 `lineNumberHighlights` prop + Compartment 重配 |
| `frontend/src/styles/regions/rightpanel/cm-overrides.css` | 行号红/绿类 |
| `frontend/src/app/regions/right-panel/panels/DiffEditorSection.tsx` | 重型确认后异步计算并下发 marker |
| `frontend/src/app/features/diff-viewer/heavyDegradation.test.ts` | 新增接线守卫 |
| `crates/types/src/types/git_visualization.rs` | `GitVisBranchLabelState` / 工作区子状态类型 |
| `frontend/src/kernel/types.ts` | 同构 TS 类型 |
| `crates/server/src/git_vis_branch_label_state.rs` | 状态 load/save/remove/prune 模块 |
| `crates/server/src/handlers/workspace_git_vis.rs` | GET/POST 两个 handler |
| `crates/server/src/handlers/workspace_sidebar.rs` | 删除工作区时即时清该工作区状态 |
| `crates/server/src/router.rs` | 注册 `branch-label-state` |
| `frontend/src/shared/ipc/workspace.ts` | `WorkspaceBridge` 两个方法 |
| `frontend/src/httpBridge.ts` | HTTP 实现 |
| `frontend/src/preview-bridge/preview-git.ts` | 预览实现 |
| `frontend/src/mock/mock-workspace.ts` | mock 内存实现 |
| `frontend/dev/previewWorkspaceService/index.ts` | 预览服务路由 |
| `frontend/src/app/features/git-visualization/charts/BranchGraph.tsx` | 状态改 SQLite；颜色与顺序统一水合/持久化 |
| `frontend/src/app/features/git-visualization/GitVisualizationView.tsx` | 传 `workspaceId={activeWorkspaceTab}` |
| `frontend/src/app/features/git-visualization/charts/BranchGraph.test.tsx` | 水合、拖拽持久化测试 |

---

### Task 1: 桌面窗口 4px 小圆角

**Files:**
- Create: `adlo/src-tauri/src/window_shape.rs`
- Modify: `adlo/src-tauri/src/main.rs`
- Modify: `adlo/src-tauri/Cargo.toml`

**Interfaces:**
- Produces: `pub fn apply(window: &tauri::Window)`（非 Windows no-op）
- Produces (test): `fn corner_preference_for(maximized: bool) -> windows::Win32::Graphics::Dwm::DWM_WINDOW_CORNER_PREFERENCE`

- [ ] **Step 1: 写失败测试**

```rust
#[cfg(windows)]
#[test]
fn corner_preference_is_small_when_restored_and_square_when_maximized() {
    assert_eq!(corner_preference_for(false).0, 3); // DWMWCP_ROUNDSMALL
    assert_eq!(corner_preference_for(true).0, 1); // DWMWCP_DONOTROUND
}
```

- [ ] **Step 2: 跑测试确认失败**

Run: `pnpm run stage:sidecar && cargo test -p adlo window_shape`
Expected: FAIL（module/function 不存在）

- [ ] **Step 3: 实现模块与 Cargo feature**

`window_shape.rs`：
- `corner_preference_for(maximized)` 返回 `DWMWCP_DONOTROUND` / `DWMWCP_ROUNDSMALL`。
- `apply(window)`：`window.hwnd()` 失败 → `tracing::warn` 后返回；`window.is_maximized()` 失败按 `false`；调用 `DwmSetWindowAttribute(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, &preference as *const _ as *const c_void, size_of::<DWM_WINDOW_CORNER_PREFERENCE>() as u32)`，失败 `tracing::warn`。
- 非 Windows `apply` 为空函数。
- `src-tauri/Cargo.toml` 的 windows features 增加 `"Win32_Graphics_Dwm"`。

- [ ] **Step 4: 跑测试确认通过**

Run: `cargo test -p adlo window_shape`
Expected: 1 passed

- [ ] **Step 5: 接线 main.rs**

- `mod window_shape;`
- `on_page_load` 中 `window.show()` 之后调用 `window_shape::apply(&window)`。
- `run(...)` 内新增 `RunEvent::WindowEvent { label, event: tauri::WindowEvent::Resized(_), .. }` 分支：`label == "main"` 时 `app_handle.get_window(label)` 并 `window_shape::apply(&window)`。

- [ ] **Step 6: 门禁 + 提交**

Run: `cargo clippy -p adlo --all-targets -- -D warnings && cargo fmt --check`
Expected: 无输出 / 成功

```bash
git add adlo/src-tauri/src/window_shape.rs adlo/src-tauri/src/main.rs adlo/src-tauri/Cargo.toml
git commit -m "fix(rust): use small DWM corner radius when window is restored"
```

---

### Task 2: 重型行级差异纯函数

**Files:**
- Create: `adlo/frontend/src/app/features/diff-viewer/heavyLineDiff.ts`
- Test: `adlo/frontend/src/app/features/diff-viewer/heavyLineDiff.test.ts`
- Modify: `adlo/frontend/src/app/features/diff-viewer/index.ts`

**Interfaces:**
- Produces: `export interface HeavyLineChanges { removed: ReadonlySet<number>; added: ReadonlySet<number>; }`
- Produces: `export function computeHeavyLineChanges(baseContent: string, currentContent: string): HeavyLineChanges | null`
- 行号 1-based；`null` 表示放弃着色。

- [ ] **Step 1: 写失败测试**

```ts
import { describe, expect, it } from 'vitest';
import { computeHeavyLineChanges } from './heavyLineDiff';

describe('computeHeavyLineChanges', () => {
  it('identical content returns empty sets', () => {
    const r = computeHeavyLineChanges('a\nb', 'a\nb');
    expect(r).not.toBeNull();
    expect([...r!.removed]).toEqual([]);
    expect([...r!.added]).toEqual([]);
  });
  it('marks an inserted line green', () => {
    const r = computeHeavyLineChanges('a\nb\nc', 'a\nx\nb\nc');
    expect([...r!.added]).toEqual([2]);
    expect([...r!.removed]).toEqual([]);
  });
  it('marks a deleted line red', () => {
    const r = computeHeavyLineChanges('a\nx\nb\nc', 'a\nb\nc');
    expect([...r!.removed]).toEqual([2]);
    expect([...r!.added]).toEqual([]);
  });
  it('marks a modified line on both sides', () => {
    const r = computeHeavyLineChanges('a\nold\nc', 'a\nnew\nc');
    expect([...r!.removed]).toEqual([2]);
    expect([...r!.added]).toEqual([2]);
  });
  it('handles CRLF line endings without shifting line numbers', () => {
    const r = computeHeavyLineChanges('a\r\nold\r\nc', 'a\r\nnew\r\nc');
    expect([...r!.removed]).toEqual([2]);
    expect([...r!.added]).toEqual([2]);
  });
  it('handles insert and delete in the same block', () => {
    const r = computeHeavyLineChanges('a\nb\nc\nd', 'a\nB\nc\nD');
    expect([...r!.removed]).toEqual([2, 4]);
    expect([...r!.added]).toEqual([2, 4]);
  });
  it('marks all lines when one side is empty', () => {
    expect([...computeHeavyLineChanges('', 'a\nb')!.added]).toEqual([1, 2]);
    expect([...computeHeavyLineChanges('a\nb', '')!.removed]).toEqual([1, 2]);
  });
  it('returns null for a fully reversed file', () => {
    const base = Array.from({ length: 600 }, (_, i) => `line-${i}`).join('\n');
    const reversed = Array.from({ length: 600 }, (_, i) => `line-${599 - i}`).join('\n');
    expect(computeHeavyLineChanges(base, reversed)).toBeNull();
  });
  it('returns null above the line cap', () => {
    const huge = '\n'.repeat(50_000);
    expect(computeHeavyLineChanges(huge, huge + '\nx')).toBeNull();
  });
});
```

- [ ] **Step 2: 跑测试确认失败**

Run: `pnpm --dir frontend run test:one -- src/app/features/diff-viewer/heavyLineDiff.test.ts`
Expected: FAIL（模块不存在）

- [ ] **Step 3: 实现算法**

常量：`SEARCH_WINDOW = 256`、`CONTEXT_LINES = 3`、`TIME_BUDGET_MS = 40`、`MAX_LINES = 50_000`、`MAX_UNRESOLVED_RATIO = 0.1`。

算法：
- `splitLines` 按 `/\r\n|\r|\n/`。
- 单侧为空 → 另一侧全量。
- 任一侧行数 > `MAX_LINES` → `null`。
- 双指针逐行比较；不等时在 `SEARCH_WINDOW` 内找 `base[i+k..i+k+3]` 与 `current[j..j+3]` 或 `base[i..i+3]` 与 `current[j+k..j+k+3]` 的连续上下文匹配，`k` 小者优先。
- 找不到上下文：两侧当前行都记变更并各前进 1，`unresolved += 1`。
- 每轮检查 `performance.now()` 截止；超预算 → `null`。
- 结束若 `unresolved > Math.ceil(maxLines * MAX_UNRESOLVED_RATIO)` → `null`。
- 导出 `computeHeavyLineChanges` 并在 `diff-viewer/index.ts` 导出。

- [ ] **Step 4: 跑测试确认通过**

Run: `pnpm --dir frontend run test:one -- src/app/features/diff-viewer/heavyLineDiff.test.ts`
Expected: 9 passed

- [ ] **Step 5: 提交**

```bash
git add adlo/frontend/src/app/features/diff-viewer/heavyLineDiff.ts adlo/frontend/src/app/features/diff-viewer/heavyLineDiff.test.ts adlo/frontend/src/app/features/diff-viewer/index.ts
git commit -m "feat(frontend): add bounded heavy diff line matcher"
```

---

### Task 3: CodeMirror 行号 marker 与样式

**Files:**
- Create: `adlo/frontend/src/app/features/editor/cmLineNumberHighlights.ts`
- Test: `adlo/frontend/src/app/features/editor/cmLineNumberHighlights.test.ts`
- Modify: `adlo/frontend/src/app/features/editor/CodeEditor.tsx`
- Modify: `adlo/frontend/src/styles/regions/rightpanel/cm-overrides.css`

**Interfaces:**
- Produces: `export interface LineNumberHighlight { lines: ReadonlySet<number>; className: string; }`
- Produces: `export function buildLineNumberHighlightsExtension(doc: Text, highlights: readonly LineNumberHighlight[]): Extension`

- [ ] **Step 1: 写失败测试（真实 gutter DOM）**

```ts
import { EditorState, type Extension } from '@codemirror/state';
import { EditorView, lineNumbers } from '@codemirror/view';
import { describe, expect, it } from 'vitest';
import {
  buildLineNumberHighlightsExtension,
  type LineNumberHighlight,
} from './cmLineNumberHighlights';

function createView(highlights: LineNumberHighlight[]) {
  const state = EditorState.create({ doc: 'a\nb\nc' });
  const extensions: Extension[] = [
    lineNumbers(),
    buildLineNumberHighlightsExtension(state.doc, highlights),
  ];
  return new EditorView({ state: EditorState.create({ doc: 'a\nb\nc', extensions }), parent: document.body });
}

describe('cmLineNumberHighlights', () => {
  it('renders only the requested line number classes', () => {
    const view = createView([{ lines: new Set([2]), className: 'adl-cm-line-number--removed' }]);
    expect(view.dom.querySelectorAll('.cm-lineNumbers .adl-cm-line-number--removed')).toHaveLength(1);
    expect(view.dom.querySelectorAll('.cm-lineNumbers .adl-cm-line-number--added')).toHaveLength(0);
    expect(view.dom.textContent).toContain('2');
    view.destroy();
  });
  it('renders no marker classes for out-of-range lines', () => {
    const view = createView([{ lines: new Set([99]), className: 'adl-cm-line-number--added' }]);
    expect(view.dom.querySelectorAll('.adl-cm-line-number--added')).toHaveLength(0);
    view.destroy();
  });
});
```

- [ ] **Step 2: 跑测试确认失败**

Run: `pnpm --dir frontend run test:one -- src/app/features/editor/cmLineNumberHighlights.test.ts`
Expected: FAIL（模块不存在）

- [ ] **Step 3: 实现 marker 构造器**

- `class LineNumberHighlightMarker extends GutterMarker`：`elementClass = className`，`eq` 比较 class。
- 遍历 highlights 与 lines，`1 <= line <= doc.lines` 才 `marker.range(doc.line(line).from)`。
- 返回 `lineNumberMarkers.of(RangeSet.of(markers, true))`；不要定义 `toDOM`（行号文本仍由 `lineNumbers()` 渲染）。

- [ ] **Step 4: 跑测试确认通过**

Run: `pnpm --dir frontend run test:one -- src/app/features/editor/cmLineNumberHighlights.test.ts`
Expected: 2 passed

- [ ] **Step 5: 接线 CodeEditor + CSS**

- `CodeEditorProps` 增加 `lineNumberHighlights?: readonly LineNumberHighlight[]`。
- 新增 `const lineMarkerCompartment = new Compartment();`，`baseExtensions` 加 `lineMarkerCompartment.of([])`。
- 新增 effect：`editorView` 或 prop 变化时 `view.dispatch({ effects: lineMarkerCompartment.reconfigure(buildLineNumberHighlightsExtension(view.state.doc, lineNumberHighlights ?? [])) })`。
- `cm-overrides.css` 在 `.cm-lineNumbers .cm-gutterElement` 规则后新增：
  ```css
  .adl-cm-editor .cm-lineNumbers .cm-gutterElement.adl-cm-line-number--removed { color: var(--danger); }
  .adl-cm-editor .cm-lineNumbers .cm-gutterElement.adl-cm-line-number--added { color: var(--success); }
  ```
- 在 `features/editor/index.ts` 导出 `LineNumberHighlight` 类型。

- [ ] **Step 6: 跑测试 + 提交**

Run: `pnpm --dir frontend run test:one -- src/app/features/editor/cmLineNumberHighlights.test.ts`
Expected: 2 passed

```bash
git add adlo/frontend/src/app/features/editor/cmLineNumberHighlights.ts adlo/frontend/src/app/features/editor/cmLineNumberHighlights.test.ts adlo/frontend/src/app/features/editor/CodeEditor.tsx adlo/frontend/src/app/features/editor/index.ts adlo/frontend/src/styles/regions/rightpanel/cm-overrides.css
git commit -m "feat(frontend): tint changed line numbers in plain editor"
```

---

### Task 4: 重型变更面板下发行号 marker

**Files:**
- Modify: `adlo/frontend/src/app/regions/right-panel/panels/DiffEditorSection.tsx`
- Modify: `adlo/frontend/src/app/features/diff-viewer/heavyDegradation.test.ts`

**Interfaces:**
- Consumes: `computeHeavyLineChanges`（Task 2）、`LineNumberHighlight`（Task 3）
- Produces: 重型 `CodeEditor` 收到 `lineNumberHighlights`

- [ ] **Step 1: 写失败接线守卫**

在 `heavyDegradation.test.ts` 增加：

```ts
it('DiffEditorSection：重型确认后异步计算行号标记并下发给 plain 双栏', () => {
  expect(diffSectionSource).toContain('computeHeavyLineChanges');
  expect(diffSectionSource).toContain('lineNumberHighlights={');
  expect(diffSectionSource).toContain('adl-cm-line-number--removed');
  expect(diffSectionSource).toContain('adl-cm-line-number--added');
  expect(diffSectionSource).toContain('setTimeout');
});
```

- [ ] **Step 2: 跑测试确认失败**

Run: `pnpm --dir frontend run test:one -- src/app/features/diff-viewer/heavyDegradation.test.ts`
Expected: FAIL（新断言不满足）

- [ ] **Step 3: 实现**

- `const [heavyLineChanges, setHeavyLineChanges] = useState<HeavyLineChanges | null>(null);`
- 新增 effect：依赖 `[heavyConfirmed, changePreview?.path, changePreview?.baseContent, changePreview?.currentContent]`；不满足重型双栏时 `setHeavyLineChanges(null)`；满足时 `const timer = setTimeout(() => { const next = computeHeavyLineChanges(base, current); if (!cancelled) setHeavyLineChanges(next); }, 0);`，cleanup 清除 timer 并置 `cancelled`。
- 每个重型 pane 的 `CodeEditor`：
  - base pane：`lineNumberHighlights={heavyLineChanges ? [{ lines: heavyLineChanges.removed, className: 'adl-cm-line-number--removed' }] : undefined}`
  - current pane：`lineNumberHighlights={heavyLineChanges ? [{ lines: heavyLineChanges.added, className: 'adl-cm-line-number--added' }] : undefined}`
- 保持 `language="plaintext"`、`readOnly`、`lineNumbers={lineNumbersEnabled}`、并排 flex 不变。

- [ ] **Step 4: 跑测试确认通过**

Run: `pnpm --dir frontend run test:one -- src/app/features/diff-viewer/heavyDegradation.test.ts src/app/features/diff-viewer/heavyLineDiff.test.ts`
Expected: 全部通过

- [ ] **Step 5: 提交**

```bash
git add adlo/frontend/src/app/regions/right-panel/panels/DiffEditorSection.tsx adlo/frontend/src/app/features/diff-viewer/heavyDegradation.test.ts
git commit -m "feat(frontend): hydrate heavy diff line numbers after first paint"
```

---

### Task 5: Rust 分支标签状态（工作区分桶 + 自动清理）

**Files:**
- Modify: `adlo/crates/types/src/types/git_visualization.rs`
- Modify: `adlo/frontend/src/kernel/types.ts`
- Create: `adlo/crates/server/src/git_vis_branch_label_state.rs`
- Modify: `adlo/crates/server/src/lib.rs`（`pub mod git_vis_branch_label_state;`）
- Modify: `adlo/crates/server/src/handlers/workspace_git_vis.rs`
- Modify: `adlo/crates/server/src/handlers/workspace_sidebar.rs`
- Modify: `adlo/crates/server/src/router.rs`
- Test: `adlo/crates/server/tests/git_vis_branch_label_state.rs`

**Interfaces:**
- Produces Rust:
  ```rust
  pub struct GitVisBranchLabelWorkspaceState {
      pub color_slots: HashMap<String, u32>,
      pub label_order: Vec<String>,
  }
  pub struct GitVisBranchLabelState {
      pub workspaces: HashMap<String, GitVisBranchLabelWorkspaceState>,
  }
  ```
- Produces module functions:
  - `pub fn load(db: &Database) -> Result<GitVisBranchLabelState, AppError>`
  - `pub fn save(db: &Database, state: &GitVisBranchLabelState) -> Result<(), AppError>`
  - `pub fn remove_workspace(db: &Database, workspace_id: &str) -> Result<bool, AppError>`
  - `pub fn prune_inactive(db: &Database, state: &mut GitVisBranchLabelState) -> Result<bool, AppError>`
- Produces TS:
  ```ts
  interface GitVisBranchLabelWorkspaceState {
    colorSlots: Record<string, number>;
    labelOrder: string[];
  }
  interface GitVisBranchLabelState {
    workspaces: Record<string, GitVisBranchLabelWorkspaceState>;
  }
  ```
- Routes: `GET/POST /workspace/git-vis/branch-label-state`；`app_state` key `git_vis_branch_label_state`。

- [ ] **Step 1: 写失败集成测试**

```rust
mod common;
use axum::http::{Method, StatusCode};
use common::{open_workspace_via_api, send_post, send_request, state};
use serde_json::json;

#[tokio::test]
async fn branch_label_state_round_trips_and_prunes_ghost_workspace() {
    let st = state("git-vis-label-state").await;
    let ws = open_workspace_via_api(st.clone(), "git-vis-label-state-ws").await;
    let payload = json!({
        "workspaces": {
            ws.clone(): { "colorSlots": { "main": 5 }, "labelOrder": ["main"] },
            "ghost-ws": { "colorSlots": { "main": 7 }, "labelOrder": ["main"] }
        }
    });
    let (status, body) = send_post(st.clone(), "/workspace/git-vis/branch-label-state", Some(payload)).await;
    assert_eq!(status, StatusCode::OK, "unexpected: {body}");

    let (status, body) = send_request(st.clone(), Method::GET, "/workspace/git-vis/branch-label-state", None).await;
    assert_eq!(status, StatusCode::OK, "unexpected: {body}");
    let workspaces = body["data"]["workspaces"].as_object().unwrap();
    assert!(workspaces.contains_key(&ws));
    assert!(!workspaces.contains_key("ghost-ws"));
}

#[tokio::test]
async fn removing_workspace_from_sidebar_deletes_its_branch_label_state() {
    let st = state("git-vis-label-state-remove").await;
    let ws = open_workspace_via_api(st.clone(), "git-vis-label-state-rm").await;
    let payload = json!({ "workspaces": { ws.clone(): { "colorSlots": { "main": 5 }, "labelOrder": ["main"] } } });
    send_post(st.clone(), "/workspace/git-vis/branch-label-state", Some(payload)).await;

    let (status, _) = send_post(st.clone(), "/sidebar/remove", Some(json!({ "workspaceId": ws }))).await;
    assert_eq!(status, StatusCode::OK);

    let (_, body) = send_request(st, Method::GET, "/workspace/git-vis/branch-label-state", None).await;
    assert!(!body["data"]["workspaces"].as_object().unwrap().contains_key(&ws));
}

#[tokio::test]
async fn branch_label_state_rejects_invalid_payload_and_bad_json() {
    let st = state("git-vis-label-state-bad").await;
    let (status, body) = send_post(st.clone(), "/workspace/git-vis/branch-label-state", Some(json!({ "workspaces": [] }))).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "unexpected: {body}");
    assert_eq!(body["error"]["code"], "INVALID_INPUT");

    st.db.put_state("git_vis_branch_label_state", "{not-json").unwrap();
    let (status, body) = send_request(st, Method::GET, "/workspace/git-vis/branch-label-state", None).await;
    assert_eq!(status, StatusCode::OK, "unexpected: {body}");
    assert_eq!(body["data"], json!({ "workspaces": {} }));
}
```

- [ ] **Step 2: 跑测试确认失败**

Run: `pnpm run stage:sidecar && cargo test -p adl-server --test git_vis_branch_label_state`
Expected: FAIL（路由 404 / 类型不存在）

- [ ] **Step 3: 实现类型与 server 模块**

- Rust 两个结构加在 `git_visualization.rs`：`#[serde(rename_all = "camelCase")]`，`color_slots` 与 `label_order` 用 `#[serde(default)]`；`GitVisBranchLabelState.workspaces` 也 `#[serde(default)]`。
- TS 同构类型加在 `frontend/src/kernel/types.ts`。
- `git_vis_branch_label_state.rs` 实现上述四个函数：
  - `load`：`db.get_state`；缺失/坏 JSON → 空状态并 `tracing::warn`；随后 `prune_inactive`，有变化则 `save`。
  - `save`：先 `prune_inactive`，再 `serde_json::to_string` + `db.put_state`。
  - `remove_workspace`：`load`（不写回），`workspaces.remove(id)` 为 true 时 `save` 并返回 true。
  - `prune_inactive`：`db.list_entities::<WorkspaceMeta>(EntityTable::Workspaces)` 得到当前 id 集合；`retain` 掉不在集合内的 workspace key；返回是否有变化。空集合时**跳过**（启动/构造期安全规则：空集合不代表工作区都被删）。
- 测试要求空 `workspaces` 表时不得误删：`prune_inactive` 遇到空集合直接返回 false。

- [ ] **Step 4: 接 handler + 路由 + 即时删除**

- `workspace_git_vis.rs` GET：`git_vis_branch_label_state::load(&state.db)`；为空状态也返回 `Ok(state)`（测试期望 `{workspaces:{}}`，不要求 null）。
- POST：`ipc::json_body::<GitVisBranchLabelState>` 后 `git_vis_branch_label_state::save`。
- `router.rs`：`.route("/workspace/git-vis/branch-label-state", get(...get_branch_label_state).post(...set_branch_label_state))`
- `workspace_sidebar.rs::remove_from_sidebar`：在 `db.purge_workspace` 成功后、`save_sidebar_entries_with_db` 之前调用 `crate::git_vis_branch_label_state::remove_workspace(db, &workspace_id)`；失败只 `tracing::warn`，不影响工作区删除主流程。
- 说明注释必须写清：这是“按 workspaceId 持久化状态”的强制清理入口，后续同类状态照此接线。

- [ ] **Step 5: 跑测试确认通过**

Run: `cargo test -p adl-server --test git_vis_branch_label_state`
Expected: 3 passed

- [ ] **Step 6: 门禁 + 提交**

Run: `cargo clippy -p adl-server --all-targets -- -D warnings && cargo fmt --check`
Expected: 成功

```bash
git add adlo/crates/types/src/types/git_visualization.rs adlo/frontend/src/kernel/types.ts adlo/crates/server/src/git_vis_branch_label_state.rs adlo/crates/server/src/handlers/workspace_git_vis.rs adlo/crates/server/src/handlers/workspace_sidebar.rs adlo/crates/server/src/router.rs adlo/crates/server/tests/git_vis_branch_label_state.rs
git commit -m "feat(rust): persist and prune workspace-scoped git vis label state"
```

---

### Task 6: 四端桥接 + 预览服务持久化

**Files:**
- Modify: `adlo/frontend/src/shared/ipc/workspace.ts`
- Modify: `adlo/frontend/src/httpBridge.ts`
- Modify: `adlo/frontend/src/preview-bridge/preview-git.ts`
- Modify: `adlo/frontend/src/mock/mock-workspace.ts`
- Modify: `adlo/frontend/dev/previewWorkspaceService/index.ts`
- Create: `adlo/frontend/dev/previewWorkspaceService/gitVisBranchLabelState.ts`
- Test: `adlo/frontend/dev/previewWorkspaceService/gitVisBranchLabelState.test.ts`
- Test: `adlo/frontend/src/httpBridge/__tests__/httpBridge.test.ts`

**Interfaces:**
- Produces: `WorkspaceBridge.gitVisBranchLabelStateGet(): Promise<IpcResult<GitVisBranchLabelState | null>>`
- Produces: `WorkspaceBridge.gitVisBranchLabelStateSet(state: GitVisBranchLabelState): Promise<IpcResult<void>>`
- Preview service route paths: `/workspace/git-vis-branch-label-state` GET/POST（预览服务使用 kebab-case）。
- 预览文件：`<cwd>/.adl-cache/git-vis-branch-label-state.json`

- [ ] **Step 1: 写失败测试**

`httpBridge.test.ts` 增加：

```ts
it('maps gitVisBranchLabelStateGet to GET /workspace/git-vis/branch-label-state', async () => {
  const fetchMock = mockFetch(jsonResponse(200, { ok: true, data: { workspaces: {} } }));
  const { createHttpBridge } = await import('../../httpBridge');
  const bridge = createHttpBridge({ baseUrl: 'http://127.0.0.1:9999' });
  await bridge.workspace.gitVisBranchLabelStateGet();
  expect(fetchMock.mock.calls[0]?.[0]).toBe('http://127.0.0.1:9999/workspace/git-vis/branch-label-state');
});

it('maps gitVisBranchLabelStateSet to POST with the whole state body', async () => {
  const fetchMock = mockFetch(jsonResponse(200, { ok: true, data: null }));
  const { createHttpBridge } = await import('../../httpBridge');
  const bridge = createHttpBridge({ baseUrl: 'http://127.0.0.1:9999' });
  const state = { workspaces: { 'ws-1': { colorSlots: { main: 5 }, labelOrder: ['main'] } } };
  await bridge.workspace.gitVisBranchLabelStateSet(state);
  const init = fetchMock.mock.calls[0]?.[1];
  expect(init?.method).toBe('POST');
  const body = typeof init?.body === 'string' ? init.body : '{}';
  expect(JSON.parse(body)).toEqual(state);
});
```

`gitVisBranchLabelState.test.ts`：

```ts
it('writes and reads state under the supplied base directory', async () => {
  const dir = await fs.mkdtemp(path.join(os.tmpdir(), 'adl-git-vis-state-'));
  const state = { workspaces: { 'ws-1': { colorSlots: { main: 5 }, labelOrder: ['main'] } } };
  await writeGitVisBranchLabelState(dir, state);
  await expect(readGitVisBranchLabelState(dir)).resolves.toEqual(state);
});
it('returns null for missing or corrupt files', async () => {
  const dir = await fs.mkdtemp(path.join(os.tmpdir(), 'adl-git-vis-state-bad-'));
  await expect(readGitVisBranchLabelState(dir)).resolves.toBeNull();
  await fs.mkdir(path.join(dir, '.adl-cache'), { recursive: true });
  await fs.writeFile(path.join(dir, '.adl-cache', 'git-vis-branch-label-state.json'), '{bad', 'utf8');
  await expect(readGitVisBranchLabelState(dir)).resolves.toBeNull();
});
```

- [ ] **Step 2: 跑测试确认失败**

Run: `pnpm --dir frontend run test:one -- src/httpBridge/__tests__/httpBridge.test.ts dev/previewWorkspaceService/gitVisBranchLabelState.test.ts`
Expected: FAIL（方法/模块不存在）

- [ ] **Step 3: 实现四端**

- `shared/ipc/workspace.ts`：导入 `GitVisBranchLabelState` 并加两条方法声明。
- `httpBridge.ts`：GET 对应 `'/workspace/git-vis/branch-label-state'`，POST `POST(state)`。
- `preview-git.ts`：GET `requestPreviewApi<GitVisBranchLabelState | null>('/workspace/git-vis-branch-label-state')`；POST 同路径。
- `mock-workspace.ts`：模块变量 `let branchLabelState: GitVisBranchLabelState | null = null;`，get 返回拷贝，set 赋值。
- `previewWorkspaceService/gitVisBranchLabelState.ts`：`readGitVisBranchLabelState(baseDir)` / `writeGitVisBranchLabelState(baseDir, state)`，路径 `path.join(baseDir, '.adl-cache', 'git-vis-branch-label-state.json')`，写前 `mkdir`，原子写（写 `.tmp` 再 rename），坏 JSON 返回 `null`。
- `previewWorkspaceService/index.ts`：GET/POST 路由；GET 用 `readGitVisBranchLabelState(process.cwd())`，缺失时返回 `{ workspaces: {} }`；POST 用 `readBody` 校验后 `write...`（校验失败 `INVALID_INPUT`）。

- [ ] **Step 4: 跑测试确认通过**

Run: `pnpm --dir frontend run test:one -- src/httpBridge/__tests__/httpBridge.test.ts dev/previewWorkspaceService/gitVisBranchLabelState.test.ts`
Expected: 4 passed

- [ ] **Step 5: TypeScript 契约检查**

Run: `pnpm --dir frontend run typecheck`
Expected: 0 errors（`satisfies WorkspaceBridge` 证明四端齐全）

- [ ] **Step 6: 提交**

```bash
git add adlo/frontend/src/shared/ipc/workspace.ts adlo/frontend/src/httpBridge.ts adlo/frontend/src/preview-bridge/preview-git.ts adlo/frontend/src/mock/mock-workspace.ts adlo/frontend/dev/previewWorkspaceService/index.ts adlo/frontend/dev/previewWorkspaceService/gitVisBranchLabelState.ts adlo/frontend/dev/previewWorkspaceService/gitVisBranchLabelState.test.ts adlo/frontend/src/httpBridge/__tests__/httpBridge.test.ts
git commit -m "feat(frontend): bridge git vis branch label state"
```

---

### Task 7: BranchGraph 颜色与顺序改 SQLite

**Files:**
- Create: `adlo/frontend/src/app/features/git-visualization/utils/branchLabelState.ts`
- Test: `adlo/frontend/src/app/features/git-visualization/utils/branchLabelState.test.ts`
- Modify: `adlo/frontend/src/app/features/git-visualization/charts/BranchGraph.tsx`
- Modify: `adlo/frontend/src/app/features/git-visualization/GitVisualizationView.tsx`
- Modify: `adlo/frontend/src/app/features/git-visualization/charts/BranchGraph.test.tsx`

**Interfaces:**
- Produces: `export const EMPTY_BRANCH_LABEL_STATE: GitVisBranchLabelState`（`{ workspaces: {} }`）
- Produces: `export function sanitizeBranchLabelState(raw: unknown): GitVisBranchLabelState`
- Produces: `export function mergeBranchLabelOrder(persisted: readonly string[], fresh: readonly string[]): string[]`
- Produces: `export function branchLabelStateEqual(a: GitVisBranchLabelState, b: GitVisBranchLabelState): boolean`
- Produces: `export function workspaceLabelState(state: GitVisBranchLabelState, workspaceId: string | undefined): GitVisBranchLabelWorkspaceState`
- `BranchGraphProps` 增加 `workspaceId?: string`

- [ ] **Step 1: 写失败测试**

`branchLabelState.test.ts`：

```ts
it('merge keeps persisted order and appends new branches', () => {
  expect(mergeBranchLabelOrder(['feature-1', 'main', 'gone'], ['main', 'feature-1', 'release']))
    .toEqual(['feature-1', 'main', 'release']);
});
it('sanitize drops invalid color slots and malformed workspace entries', () => {
  const state = sanitizeBranchLabelState({
    workspaces: {
      'ws-1': { colorSlots: { main: 5, bad: 99, worse: 'x' }, labelOrder: ['main', 7, 'main'] },
      'ws-2': { colorSlots: [], labelOrder: 'nope' },
      'ws-3': null,
    },
  });
  expect(state).toEqual({ workspaces: { 'ws-1': { colorSlots: { main: 5 }, labelOrder: ['main'] } } });
});
it('empty and malformed values become the empty state', () => {
  expect(sanitizeBranchLabelState(null)).toEqual(EMPTY_BRANCH_LABEL_STATE);
  expect(sanitizeBranchLabelState([])).toEqual(EMPTY_BRANCH_LABEL_STATE);
  expect(sanitizeBranchLabelState({ workspaces: [] })).toEqual(EMPTY_BRANCH_LABEL_STATE);
});
it('equality compares workspace maps', () => {
  expect(branchLabelStateEqual(EMPTY_BRANCH_LABEL_STATE, EMPTY_BRANCH_LABEL_STATE)).toBe(true);
  expect(branchLabelStateEqual(EMPTY_BRANCH_LABEL_STATE, { workspaces: { 'ws-1': { colorSlots: { main: 1 }, labelOrder: [] } } })).toBe(false);
});
it('workspaceLabelState returns an isolated empty bucket for unknown workspace', () => {
  expect(workspaceLabelState(EMPTY_BRANCH_LABEL_STATE, 'missing')).toEqual({ colorSlots: {}, labelOrder: [] });
});
```

`BranchGraph.test.tsx` 增加两组：

```ts
it('hydrates branch colors and label order from SQLite state', async () => {
  setDigitalLife({ workspace: { gitVisBranchLabelStateGet: vi.fn().mockResolvedValue({
    ok: true,
    data: { workspaces: { 'ws-1': { colorSlots: { main: 5, 'feature-1': 7 }, labelOrder: ['feature-1', 'main'] } } },
  }) } });
  const { container } = render(<BranchGraph data={mockData} workspaceId="ws-1" />);
  await vi.waitFor(() => {
    const main = [...container.querySelectorAll('.adl-branch-graph__label')].find((el) => el.textContent === 'main');
    expect(main?.getAttribute('style')).toContain('--branch-color-06');
  });
  const ids = [...container.querySelectorAll('[data-drag-id]')].map((el) => el.getAttribute('data-drag-id'));
  expect(ids.slice(0, 2)).toEqual(['br:feature-1', 'br:main']);
});

it('persists a drag reorder through gitVisBranchLabelStateSet', async () => {
  const set = vi.fn().mockResolvedValue({ ok: true, data: null });
  setDigitalLife({ workspace: { gitVisBranchLabelStateGet: vi.fn().mockResolvedValue({ ok: true, data: null }), gitVisBranchLabelStateSet: set } });
  const { container } = render(<BranchGraph data={mockData} workspaceId="ws-1" />);
  const items = [...container.querySelectorAll('[data-drag-id]')];
  const source = items[0] as HTMLElement;
  const target = items[1] as HTMLElement;
  document.elementFromPoint = () => target;
  fireEvent.mouseDown(source);
  fireEvent.mouseMove(document, { clientX: 1, clientY: 1 });
  fireEvent.mouseUp(document);
  await vi.waitFor(() => expect(set).toHaveBeenCalled());
  const saved = set.mock.calls[0]?.[0];
  expect(saved.workspaces['ws-1'].labelOrder[0]).toBe(target.getAttribute('data-drag-id')?.slice(3));
});

it('does not persist an empty state before hydration finishes', async () => {
  let resolveGet: (value: unknown) => void = () => {};
  const get = vi.fn(() => new Promise((resolve) => { resolveGet = resolve; }));
  const set = vi.fn().mockResolvedValue({ ok: true, data: null });
  setDigitalLife({ workspace: { gitVisBranchLabelStateGet: get, gitVisBranchLabelStateSet: set } });
  render(<BranchGraph data={mockData} workspaceId="ws-1" />);
  expect(set).not.toHaveBeenCalled();
  resolveGet({ ok: true, data: { workspaces: { 'ws-1': { colorSlots: { main: 5 }, labelOrder: ['main'] } } } });
  await vi.waitFor(() => expect(get).toHaveBeenCalled());
  expect(set).not.toHaveBeenCalled();
});
```

（`setDigitalLife` helper 在测试文件内定义：为 `window.digitalLife` 合并 `workspace` 方法，`afterEach` 恢复。）

- [ ] **Step 2: 跑测试确认失败**

Run: `pnpm --dir frontend run test:one -- src/app/features/git-visualization/utils/branchLabelState.test.ts src/app/features/git-visualization/charts/BranchGraph.test.tsx`
Expected: FAIL

- [ ] **Step 3: 实现状态纯函数**

- 清洗 `colorSlots`：只保留整数 `0..11`。
- 清洗 `labelOrder`：`Record<string,string[]>`，只保留字符串、去重。
- `EMPTY_BRANCH_LABEL_STATE` 必须是新对象/空 map（测试与调用方不得共享可变对象）。
- `mergeBranchLabelOrder` 见测试。

- [ ] **Step 4: 跑纯函数测试**

Run: `pnpm --dir frontend run test:one -- src/app/features/git-visualization/utils/branchLabelState.test.ts`
Expected: 5 passed

- [ ] **Step 5: 改 BranchGraph 水合与持久化**

- 移除 `loadBranchColorSlots`、`BRANCH_COLOR_STORAGE_KEY`、`writeJson` 调用。
- `const [labelState, setLabelState] = useState<GitVisBranchLabelState>(EMPTY_BRANCH_LABEL_STATE);`
- `const [hydrated, setHydrated] = useState(false);`
- `const workspaceKey = workspaceId ?? '';`
- 挂载 effect：`window.digitalLife?.workspace?.gitVisBranchLabelStateGet?.()` 存在才调用；`ok && data` → `sanitizeBranchLabelState(data)`；失败 → `EMPTY_BRANCH_LABEL_STATE`；最后 `setHydrated(true)`。水合只做一次。
- `const wsState = workspaceLabelState(labelState, workspaceKey); const branchColorSlots = wsState.colorSlots; const tagRowOrder = wsState.labelOrder;`
- 拖拽提交：
  ```ts
  setLabelState((prev) => ({
    ...prev,
    workspaces: {
      ...prev.workspaces,
      [workspaceKey]: { ...workspaceLabelState(prev, workspaceKey), labelOrder: next },
    },
  }));
  ```
  然后 `persistLabelState(next)`（`next` 为同一份完整状态）。
- 颜色 effect（原 `assignBranchColorSlots`）：新 `colorSlots` 与该工作区旧值不同才更新嵌套并持久化。
- 合并 effect（原 `buildTagOrder`）：`if (!hydrated || !workspaceKey) return;` 计算 `mergeBranchLabelOrder(tagRowOrder, fresh)`，不同才更新嵌套并持久化。
- 持久化：`persistLabelState` 用 200ms 去抖 `gitVisBranchLabelStateSet(next)`；**水合本身不得调用**；`!hydrated || !workspaceKey` 时直接 return。
- 服务端 GET/POST 已负责剪枝，前端不自行删除工作区（删除路径在 Rust `remove_from_sidebar`）。
- `GitVisualizationView.tsx` 的 `<BranchGraph ... workspaceId={activeWorkspaceTab} />`。

- [ ] **Step 6: 跑测试确认通过**

Run: `pnpm --dir frontend run test:one -- src/app/features/git-visualization/utils/branchLabelState.test.ts src/app/features/git-visualization/charts/BranchGraph.test.tsx`
Expected: 全部通过

- [ ] **Step 7: 提交**

```bash
git add adlo/frontend/src/app/features/git-visualization/utils/branchLabelState.ts adlo/frontend/src/app/features/git-visualization/utils/branchLabelState.test.ts adlo/frontend/src/app/features/git-visualization/charts/BranchGraph.tsx adlo/frontend/src/app/features/git-visualization/charts/BranchGraph.test.tsx adlo/frontend/src/app/features/git-visualization/GitVisualizationView.tsx
git commit -m "feat(frontend): persist branch label colors and order in SQLite"
```

---

### Task 8: 重型变更演示与最终验证

**Files:**
- Temporary: `adlo/pnpm-lock.yaml`（可恢复改动）
- Output: `test-artifacts/heavy-diff-demo/*.png`、`test-artifacts/heavy-diff-demo/notes.md`

**Interfaces:**
- Consumes: Task 1–7 全部完成

- [ ] **Step 1: 备份演示文件**

```powershell
New-Item -ItemType Directory -Force test-artifacts/heavy-diff-demo | Out-Null
git -C .. diff --binary > ../test-artifacts/heavy-diff-demo/pnpm-lock-backup.patch
```

（若工作区干净，备份文件为空；还原用 `git checkout -- adlo/pnpm-lock.yaml`。）

- [ ] **Step 2: 生成重型演示差异**

用 `write` 在 `$env:TEMP` 写一个 ASCII Node 脚本并运行，对 `adlo/pnpm-lock.yaml`：
- 在 `importers:` 后插入 40 行合法 YAML 注释；
- 删除 `packages:` 块中连续 30 行；
- 修改 20 处 `version: 12.29.0` 为 `version: 12.29.9-demo`。

不要用 shell 内联 `node -e`（编码规则）。

- [ ] **Step 3: 启动 slot-2 桌面实例**

```powershell
$env:ADL_WEBVIEW_DEBUG_PORT = "9333"
pnpm run dev:tauri
```

等 `[adl-run] url=` 出现。确认实例路径是 `slot-2\adlo\target\debug\adlo.exe`（不得清理 `D:\Adlo` 或 slot-1）。

- [ ] **Step 4: 打开演示文件并截图**

- 点击右侧「变更」工具 → 选中 `adlo/pnpm-lock.yaml` → 点「仍然打开」。
- 等待行号着色出现，对左右两栏各截图到 `test-artifacts/heavy-diff-demo/`。
- 记录左侧红色行号数、右侧绿色行号数、是否出现滚动卡顿。

- [ ] **Step 5: 还原演示文件**

```powershell
git checkout -- adlo/pnpm-lock.yaml
git status --porcelain
```

Expected: 无 `pnpm-lock.yaml` 改动。

- [ ] **Step 6: 跑最终门禁**

Run:
- `pnpm --dir frontend run check:changed`
- `pnpm run check:rust:changed`

Expected: 通过；失败先修，不跳门禁。

- [ ] **Step 7: 汇报用户验收**

正文给出：截图路径、左右行号着色范围、实测耗时、运行实例路径；等待用户确认后进 P4。

- [ ] **Step 8: 提交演示说明（不提交临时改动）**

```bash
git add test-artifacts  # ignored 时不提交；若 ignored，跳过
git add adlo/frontend adlo/crates adlo/src-tauri docs/superpowers
git commit -m "chore(docs): record heavy diff gutter demo evidence"
```

---

### Task 9: 将“工作区状态自动清理”登记为项目标准

**Files:**
- Create: `.agents/rules/workspace-scoped-state.md`
- Modify: `RULES.md`
- Modify: `docs/development/project-engineering-constraints.md`
- Mirror: `.opencode/rules/workspace-scoped-state.md`、`.trae/rules/workspace-scoped-state.md`（由脚本生成，不手改）

**Interfaces:**
- Produces: 规则文件，后续任何按 workspaceId 持久化的 UI 状态必须遵循。

- [ ] **Step 1: 写规则文件**

`.agents/rules/workspace-scoped-state.md` 内容必须包含：

```markdown
# 按工作区持久化的状态（Workspace-Scoped State）

适用于任何以 workspaceId 为键、存进 `app_state` / 数据根 / 前端持久层的 UI 状态（分支标签颜色与顺序、未来的每工作区筛选、布局、偏好等）。

## 强制要求

1. **工作区分桶**：状态必须形如 `{ workspaces: Record<workspaceId, ...> }`，禁止把 workspaceId 当普通字符串混在全局 map 里。
2. **删除即清**：工作区被删除 / 从侧栏移除 / 被 purge 的同一路径必须删除该 workspaceId 的状态；删除失败只记 warn，不得回滚工作区删除。
3. **读写剪枝**：状态读取与写入都必须按当前 `workspaces` 表 id 集合剪枝；`workspaces` 表为空时必须跳过（构造期空集不代表全删）。
4. **先剪枝再写**：POST / 写盘前先剪枝，防止旧客户端或并发写入复活已删工作区。
5. **测试覆盖**：必须有用例覆盖「读取剪枝幽灵工作区」「删除工作区后条目消失」「空 workspaces 表不误删」。
6. **无主分支名不残留**：颜色等按名称映射的子表也必须归属工作区，不得留全局无主表。

参考实现：`crates/server/src/git_vis_branch_label_state.rs` 与 `workspace_sidebar::remove_from_sidebar`。
```

- [ ] **Step 2: 登记索引与工程约束**

- `RULES.md` 增一行指向 `.agents/rules/workspace-scoped-state.md`，摘要一句“按 workspaceId 持久化状态必须工作区分桶、删除即清、读写剪枝”。
- `docs/development/project-engineering-constraints.md` 增加同名小节，链接规则文件。

- [ ] **Step 3: 镜像三目录 + 校验**

Run: `pnpm --dir adlo run agents:mirror`
Expected: `.opencode/rules/`、`.trae/rules/` 出现同内容文件

Run: `pnpm --dir adlo run check:repo`
Expected: 通过（规则哈希一致、索引登记有效）

- [ ] **Step 4: 提交**

```bash
git add .agents/rules/workspace-scoped-state.md .opencode/rules/workspace-scoped-state.md .trae/rules/workspace-scoped-state.md RULES.md docs/development/project-engineering-constraints.md
git commit -m "docs(core): require cleanup for workspace-scoped state"
```

---

## 执行记录（2026-12-13）

- Task 1–7、9 按计划完成；Task 8 演示与最终验证由用户在 slot-2 桌面实例验收通过。
- 与计划的偏差：
  - 未变更行折叠最终用 `Decoration.replace({ block: true, widget })` 的虚线分隔条（`cmCollapsedLines.ts`），不是计划草稿里的 `foldEffect`；原因是自动折叠不能复用行号区手动折叠的 `…` 占位，且需要与普通变更文件同文案。
  - `HeavyLineChanges` 额外产出 `unchangedRuns`，由 `computeCollapsedUnchangedRangePairs` 生成 `{ base, current }` 成对区间；两侧展开必须成对，不能按数组下标配对（纯插入会让两侧段数不同）。
- Task 8 追加提交：
  - `673b64d8f` 重型 plain 双栏接 `createScrollSync`，折叠改虚线 widget
  - `3fda2fd39` 折叠文案复用 `cmFoldNoChanges`
  - `4f2eb6221` 折叠条悬停同时提亮文案与两侧虚线
  - `bc8e89692` 按未变更段成对折叠，修纯插入时两侧错位
- 证据：`test-artifacts/heavy-diff-demo/`（顶部红绿行号、折叠态、悬停高亮）。
