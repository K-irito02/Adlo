// @vitest-environment node
import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';

/**
 * 差异降级与重型路径的接线守卫。
 *
 * 分档与「重型怎么画」已收进 DiffViewer / HeavyDiffPanes（06）：
 * 调用方只给内容与身份，不再各自判档、拼 plain 双栏或出确认门。
 * 这里锁的是接线与降级选项，行为选择由 DiffViewer.tier.test.tsx 覆盖。
 */
const inlineSource = readFileSync(new URL('./InlineDiffViewer.tsx', import.meta.url), 'utf8');
const sideBySideSource = readFileSync(
  new URL('./SideBySideDiffViewer.tsx', import.meta.url),
  'utf8',
);
const diffViewerSource = readFileSync(new URL('./DiffViewer.tsx', import.meta.url), 'utf8');
const heavyPanesSource = readFileSync(new URL('./HeavyDiffPanes.tsx', import.meta.url), 'utf8');
const foldHookSource = readFileSync(
  new URL('../editor/useFoldMarkerAutoHide.ts', import.meta.url),
  'utf8',
);
const diffSectionSource = readFileSync(
  new URL('../../regions/right-panel/panels/DiffEditorSection.tsx', import.meta.url),
  'utf8',
);
const patchReviewSource = readFileSync(
  new URL('../../regions/right-panel/panels/PatchReviewSection.tsx', import.meta.url),
  'utf8',
);
const editorSurfaceSource = readFileSync(
  new URL('../../regions/right-panel/EditorSurfaceShell.tsx', import.meta.url),
  'utf8',
);

describe('heavy diff degradation wiring', () => {
  it('inline：重型关字符标记 / gutter / 删除块着色，只读下关合并按钮', () => {
    expect(inlineSource).toContain('highlightChanges: !isHeavy && !isDegraded');
    // 行号关闭时 merge gutter 也必须关闭（整条装订线隐藏）。
    expect(inlineSource).toContain('gutter: !isHeavy && lineNumbersEnabled');
    expect(inlineSource).toContain('syntaxHighlightDeletions: !isHeavy');
    expect(inlineSource).toContain('classifyDiffTier');
  });

  it('inline：重型跳过语言包加载（不解析巨型文档）', () => {
    expect(inlineSource).toMatch(/if \(isHeavy\) \{\s*setEditorReady\(true\);\s*return;\s*\}/);
    expect(inlineSource).toContain('getLanguageExtensionSync');
  });

  it('side-by-side：重型同样降级（双 pane 双倍成本）', () => {
    expect(sideBySideSource).toContain('highlightChanges: !isHeavy && !isDegraded');
    expect(sideBySideSource).toContain('gutter: !isHeavy && lineNumbersEnabled');
    expect(sideBySideSource).toContain('classifyDiffTier');
  });

  it('side-by-side：重型跳过整篇 forceParsing（2000ms 主线程块）', () => {
    expect(sideBySideSource).toMatch(/if \(!editorViewB \|\| isHeavy \|\| isDegraded\)/);
  });

  it('side-by-side：右侧 pane 的 forceParsing effect 依赖文件键（切文件后重新解析）', () => {
    const anchor = sideBySideSource.indexOf('forceParsing(editorViewB');
    expect(anchor).toBeGreaterThanOrEqual(0);
    expect(sideBySideSource.slice(anchor, anchor + 900)).toMatch(/\},\s*\[[\s\S]*?\bfileKey\b/);
  });

  it('两处 viewer：容器 ResizeObserver 驱动重测量（修最大化/还原陈旧尺寸）', () => {
    expect(inlineSource).toContain('new ResizeObserver');
    expect(inlineSource).toContain('requestMeasure');
    expect(sideBySideSource).toContain('new ResizeObserver');
    expect(sideBySideSource).toContain('requestMeasure');
  });

  it('DiffViewer 是分档唯一入口：确认门与 plain 双栏都由它拥有', () => {
    expect(diffViewerSource).toContain('classifyDiffTier(profileDiffCost');
    expect(diffViewerSource).toContain('HeavyPreviewGate');
    expect(diffViewerSource).toContain('HeavyDiffPanes');
    expect(diffViewerSource).toContain('hintKey="heavyPreviewHintDiff"');
  });

  it('三个调用点不再各自为差异出确认门（文件预览自己的文本门不受此约束）', () => {
    expect(patchReviewSource).not.toContain('HeavyPreviewGate');
    expect(diffSectionSource).not.toContain('HeavyPreviewGate');
    expect(patchReviewSource).not.toContain('classifyDiffTier');
    expect(editorSurfaceSource).not.toMatch(/classifyDiffTier\(/);
  });

  it('DiffEditorSection：heavy 档只保留大纲 / 行范围跳过，不再拼重型渲染', () => {
    expect(diffSectionSource).toContain('shouldSkipChangeOutline');
    expect(diffSectionSource).not.toContain('costTier');
    expect(diffSectionSource).not.toContain('classifyDiffTier');
    expect(diffSectionSource).not.toContain('getHeavyPreviewPanes');
    expect(diffSectionSource).not.toContain('createScrollSync');
    expect(diffSectionSource).toContain('fileKey={changePreview.path}');
    expect(diffSectionSource).toContain('workspaceId={selectedChangePreviewWorkspaceId}');
  });

  it('两处 viewer：关闭 fold 标记轮询（100ms×12 forceParsing+重配风暴）', () => {
    expect(foldHookSource).toContain('disabled');
    expect(inlineSource).toMatch(/useFoldMarkerAutoHide\([\s\S]*?isHeavy[\s\S]*?\)/);
    expect(sideBySideSource).toMatch(/useFoldMarkerAutoHide\([\s\S]*?isHeavy[\s\S]*?\)/);
    // 事项1 根因：无语法加载器的语言（plaintext 等）不产生折叠标记，必须禁用轮询。
    expect(inlineSource).toMatch(/isHeavy \|\| isDegraded \|\| !languageSupportsFolding/);
    expect(sideBySideSource).toMatch(/isHeavy \|\| isDegraded \|\| !languageSupportsFolding/);
  });

  it('两处 viewer：ResizeObserver 回节流（拖拽缩放不风暴重测量）', () => {
    expect(inlineSource).toContain('cancelAnimationFrame');
    expect(sideBySideSource).toContain('cancelAnimationFrame');
  });

  it('CodeEditor：无语法加载器的语言自动禁用 fold 轮询（复审 H1）', () => {
    const codeEditorSource = readFileSync(
      new URL('../editor/CodeEditor.tsx', import.meta.url),
      'utf8',
    );
    expect(codeEditorSource).toMatch(/useFoldMarkerAutoHide\([\s\S]*?!languageSupportsFolding/);
  });

  it('CodeEditor：重型折叠区间通过虚线分隔 widget 应用', () => {
    const codeEditorSource = readFileSync(
      new URL('../editor/CodeEditor.tsx', import.meta.url),
      'utf8',
    );
    expect(codeEditorSource).toContain('buildCollapsedLinesExtension(');
    expect(codeEditorSource).toContain('collapsedLinesCompartment.reconfigure(');
    expect(codeEditorSource).toContain('collapsedLineRanges ?? []');
  });

  it('HeavyDiffPanes：滚动同步、行号标记与折叠都在同一个 module 内', () => {
    expect(heavyPanesSource).toContain('createScrollSync(');
    expect(heavyPanesSource).toContain('controller.attach()');
    expect(heavyPanesSource).toContain('computeHeavyLineChanges(');
    expect(heavyPanesSource).toContain('lineNumberHighlights=');
    expect(heavyPanesSource).toContain('collapsedLineRanges=');
    expect(heavyPanesSource).toContain('adl-cm-line-number--removed');
    expect(heavyPanesSource).toContain('adl-cm-line-number--added');
    expect(heavyPanesSource).toContain('setTimeout');
  });

  it('SearchSettingsDialog：陈旧选中 id 走可见性派生回退（复审 M2）', () => {
    const dialogSource = readFileSync(
      new URL('../../regions/right-panel/SearchSettingsDialog.tsx', import.meta.url),
      'utf8',
    );
    expect(dialogSource).toContain('validActiveWorkspaceId');
    expect(dialogSource).toMatch(/visibleWorkspaces\.some\(\(w\) => w\.id === activeWorkspaceId\)/);
  });

  it('gitSnapshotActions：pending 预览在途时让路（复审 H2）', () => {
    const gitSnapshotSource = readFileSync(
      new URL('../../stores/actions/gitSnapshotActions.ts', import.meta.url),
      'utf8',
    );
    expect(gitSnapshotSource).toContain('pendingChangePreviewPath');
  });
});
