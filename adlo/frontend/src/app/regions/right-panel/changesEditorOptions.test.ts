// @vitest-environment node
import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';

const changesPanelStateSource = readFileSync(
  new URL(
    '../../../../src/app/regions/right-panel/panels/ChangesPanel/useChangesPanelState.tsx',
    import.meta.url,
  ),
  'utf8',
);
const diffEditorSectionSource = readFileSync(
  new URL('../../../../src/app/regions/right-panel/panels/DiffEditorSection.tsx', import.meta.url),
  'utf8',
);

describe('changes preview editor options', () => {
  it('uses DiffViewer component instead of Monaco DiffEditor', () => {
    expect(diffEditorSectionSource).toContain('DiffViewer');
    expect(diffEditorSectionSource).toContain("diff-viewer/DiffViewer').then");
    expect(diffEditorSectionSource).not.toContain('@monaco-editor/react');
  });

  it('uses the shared custom CodeMirror fold gutter marker and tooltip overlay', () => {
    const sideBySideSource = readFileSync(
      new URL('../../features/diff-viewer/SideBySideDiffViewer.tsx', import.meta.url),
      'utf8',
    );

    expect(sideBySideSource).toContain('createFoldGutterExtension');
    expect(sideBySideSource).toContain('FoldTooltipOverlay');
    expect(sideBySideSource).not.toContain('foldGutter()');
  });

  it('uses simple dark/light theme string instead of Monaco theme constants', () => {
    expect(diffEditorSectionSource).toContain('changePreviewTheme');
    expect(diffEditorSectionSource).not.toContain('MONACO_THEME_DARK');
    expect(diffEditorSectionSource).not.toContain('MONACO_THEME_LIGHT');
  });

  it('uses EditorRef and DiffEditorRef types from shared types', () => {
    expect(changesPanelStateSource).toContain('EditorRef');
    expect(changesPanelStateSource).toContain('DiffEditorRef');
    expect(changesPanelStateSource).toContain("from '@stores/types'");
  });

  it('uses sticky context helpers from CodeMirror stickyContext module', () => {
    const useStickyContextSource = readFileSync(
      new URL('./hooks/useStickyContext.ts', import.meta.url),
      'utf8',
    );

    expect(useStickyContextSource).toContain('getVisibleStartLine');
    expect(useStickyContextSource).toContain('navigateToLine');
    expect(useStickyContextSource).toContain("from '../editor-support/stickyContext'");
  });

  it('编辑模式 DiffViewer 可编辑并回写变更，删除态与预览模式只读', () => {
    expect(diffEditorSectionSource).toContain('readOnly={deletedChange}');
    expect(diffEditorSectionSource).toContain('onChange={handleDiffChange}');
    expect(diffEditorSectionSource).toContain('readOnly={true}');
    expect(diffEditorSectionSource).toContain('lineNumbers={lineNumbersEnabled}');
    expect(diffEditorSectionSource).toContain('wordWrap={wordWrapEnabled}');
    expect(diffEditorSectionSource).toContain('sideBySide={diffSideBySide}');
  });

  it('collapses unchanged lines using the persisted autofold prop instead of a hardcoded true', () => {
    expect(diffEditorSectionSource).toContain('collapseUnchanged={collapseUnchanged}');
    expect(diffEditorSectionSource).not.toContain('collapseUnchanged={true}');
    const changesPanelSource = readFileSync(
      new URL('../../../../src/app/regions/right-panel/panels/ChangesPanel.tsx', import.meta.url),
      'utf8',
    );
    expect(changesPanelSource).toContain('collapseUnchanged={autoCollapseEnabled}');
    const patchReviewSource = readFileSync(
      new URL(
        '../../../../src/app/regions/right-panel/panels/PatchReviewSection.tsx',
        import.meta.url,
      ),
      'utf8',
    );
    expect(patchReviewSource).toContain('useAppStore((s) => s.changesAutoCollapse)');
    expect(patchReviewSource).toContain('collapseUnchanged={collapseUnchanged}');
    expect(patchReviewSource).not.toContain('collapseUnchanged={true}');
    const changesPanelStateUtilsSource = readFileSync(
      new URL(
        '../../../../src/app/regions/right-panel/panels/ChangesPanel/useChangesPanelStateUtils.ts',
        import.meta.url,
      ),
      'utf8',
    );
    // Task 10 起直接 reveal 替换为越界守卫 helper（内部仍调用 revealLineInCenter）：先展开折叠区再揭示的顺序不变
    expect(changesPanelStateUtilsSource).toContain('revealEditorLineSafely');
    expect(changesPanelStateUtilsSource).toContain('uncollapseUnchanged');
  });
});
