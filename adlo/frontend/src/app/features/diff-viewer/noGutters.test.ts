// @vitest-environment node
import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';

/**
 * 「行号」开关关闭后装订线残留（行号 / 折叠 / merge 变更条）的接线守卫。
 *
 * 旧 CSS `.adl-cm-no-gutters > .cm-gutters` 用直接子选择器，但真实 DOM 是
 * `wrapper > .cm-editor > .cm-scroller > .cm-gutters`，规则从未命中；
 * 同时 merge 变更条由 `gutter` 构造期选项控制，必须随行号一起关闭。
 * 真实 DOM 渲染结果见 `mergeGutterDom.test.ts`。
 */
const cmOverridesCss = readFileSync(
  new URL('../../../styles/regions/rightpanel/cm-overrides.css', import.meta.url),
  'utf8',
);
const inlineSource = readFileSync(new URL('./InlineDiffViewer.tsx', import.meta.url), 'utf8');
const sideBySideSource = readFileSync(
  new URL('./SideBySideDiffViewer.tsx', import.meta.url),
  'utf8',
);
const codeEditorSource = readFileSync(new URL('../editor/CodeEditor.tsx', import.meta.url), 'utf8');

/** 取 `new MergeView(...)` 之后 effect 的依赖数组原文。 */
function mergeViewEffectDeps(source: string): string {
  const anchor = source.indexOf('const mv = new MergeView(');
  expect(anchor).toBeGreaterThanOrEqual(0);
  const start = source.indexOf('}, [', anchor);
  const end = source.indexOf(']);', start);
  expect(start).toBeGreaterThan(anchor);
  expect(end).toBeGreaterThan(start);
  return source.slice(start, end);
}

describe('diff viewer gutter visibility (行号开关)', () => {
  it('CSS 用后代 + 层级限定选择器隐藏装订线（不再用永远不命中的直接子选择器）', () => {
    expect(cmOverridesCss).toContain('.adl-cm-no-gutters .cm-scroller > .cm-gutters');
    expect(cmOverridesCss).not.toContain('.adl-cm-no-gutters > .cm-gutters');
  });

  it('inline / side-by-side 都把行号开关并入 merge gutter 选项', () => {
    expect(inlineSource).toContain('gutter: !isHeavy && lineNumbersEnabled');
    expect(sideBySideSource).toContain('gutter: !isHeavy && lineNumbersEnabled');
  });

  it('side-by-side 的 MergeView 重建依赖包含行号开关（切回行号时 gutter 能回来）', () => {
    expect(mergeViewEffectDeps(sideBySideSource)).toContain('lineNumbersEnabled');
  });

  it('普通编辑器与 diff 视图共用同一个 no-gutters 标记', () => {
    expect(codeEditorSource).toContain("'adl-cm-no-gutters'");
    expect(inlineSource).toContain("'adl-cm-no-gutters'");
    expect(sideBySideSource).toContain("'adl-cm-no-gutters'");
  });
});
