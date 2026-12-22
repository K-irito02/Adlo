// @vitest-environment node
import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';

/**
 * 「行号」开关关闭后装订线残留（行号 / 折叠 / merge 变更条）的接线守卫。
 *
 * 旧 CSS `.adl-cm-no-gutters > .cm-gutters` 用直接子选择器，但真实 DOM 是
 * `wrapper > .cm-editor > .cm-scroller > .cm-gutters`，规则从未命中；
 * 当前实现中 merge 变更条由 `gutter` 选项控制（切换行号时原位 reconfigure），本守卫要求它随行号一起关闭。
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

describe('diff viewer gutter visibility (行号开关)', () => {
  it('CSS 用后代 + 层级限定选择器隐藏装订线（不再用永远不命中的直接子选择器）', () => {
    expect(cmOverridesCss).toContain('.adl-cm-no-gutters .cm-scroller > .cm-gutters');
    expect(cmOverridesCss).not.toContain('.adl-cm-no-gutters > .cm-gutters');
  });

  it('inline / side-by-side 都把行号开关并入 merge gutter 选项', () => {
    expect(inlineSource).toContain('gutter: !isHeavy && lineNumbersEnabled');
    expect(sideBySideSource).toContain('gutter: !isHeavy && lineNumbersEnabled');
  });

  it('side-by-side 通过原位 reconfigure 重配行号 gutter（切回行号时 gutter 能回来）', () => {
    const anchor = sideBySideSource.indexOf('mv.reconfigure({');
    expect(anchor).toBeGreaterThanOrEqual(0);
    const block = sideBySideSource.slice(anchor, sideBySideSource.indexOf('});', anchor));
    expect(block).toContain('gutter: !isHeavy && lineNumbersEnabled');
    expect(block).toContain('highlightChanges: !isHeavy && !isDegraded');
  });

  it('普通编辑器与 diff 视图共用同一个 no-gutters 标记', () => {
    expect(codeEditorSource).toContain("'adl-cm-no-gutters'");
    expect(inlineSource).toContain("'adl-cm-no-gutters'");
    expect(sideBySideSource).toContain("'adl-cm-no-gutters'");
  });
});
