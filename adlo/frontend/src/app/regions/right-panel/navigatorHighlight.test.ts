// @vitest-environment node
import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { resolveNavigatorHighlightWorkspaceId } from './navigatorHighlight';

describe('导航树工作区标题高亮解析', () => {
  it('显式选中：高亮该工作区（陈旧 id 已由面板上游回退）', () => {
    expect(resolveNavigatorHighlightWorkspaceId('ws-1', 'ws-1')).toBe('ws-1');
    // 陈旧 id：上游已把 activeWorkspaceId 派生回退为可见工作区。
    expect(resolveNavigatorHighlightWorkspaceId('ws-stale', 'ws-2')).toBe('ws-2');
  });

  it('登记表水合值（null）：从未写过或上次清除后重启，回退后端当前激活工作区', () => {
    expect(resolveNavigatorHighlightWorkspaceId(null, 'ws-2')).toBe('ws-2');
  });

  it('点击空白显式清除（undefined）：不回退，保持无高亮', () => {
    expect(resolveNavigatorHighlightWorkspaceId(undefined, 'ws-2')).toBeUndefined();
  });
});

// 接线锁：两个面板的高亮必须走解析器，而不是直接传功能用 activeWorkspaceId。
// 该行为依赖完整面板（FileNavigatorShell / useChangesPanelState）的 store 与 props，
// 在 jsdom 里成本过高；这里按仓库既有的 source-wiring 断言方式锁定。
describe('导航树工作区标题高亮接线', () => {
  const fileNavigatorShellSource = readFileSync(
    new URL('./FileNavigatorShell.tsx', import.meta.url),
    'utf8',
  );
  const changesTreePanelSource = readFileSync(
    new URL('./panels/ChangesTreePanel.tsx', import.meta.url),
    'utf8',
  );

  it('文件面板用解析结果作为树的 activeWorkspaceId', () => {
    expect(fileNavigatorShellSource).toContain('resolveNavigatorHighlightWorkspaceId(');
    expect(fileNavigatorShellSource).toContain('activeWorkspaceId={navigatorHighlightWorkspaceId}');
  });

  it('变更面板用解析结果作为树的 activeWorkspaceId', () => {
    expect(changesTreePanelSource).toContain('resolveNavigatorHighlightWorkspaceId(');
    expect(changesTreePanelSource).toContain('activeWorkspaceId={highlightWorkspaceId}');
  });
});
