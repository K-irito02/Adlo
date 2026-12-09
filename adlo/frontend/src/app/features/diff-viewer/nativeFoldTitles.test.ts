// @vitest-environment node
// 变更面板折叠控件的原生 title 守卫：折叠箭头（gutter marker）与折叠占位符（`…`）
// 在变更面板必须走浏览器原生 title，而不是项目自定义 tooltip；代码编辑器保持原样。
import { describe, it, expect } from 'vitest';
import { readFileSync } from 'node:fs';

const read = (relative: string) => readFileSync(new URL(relative, import.meta.url), 'utf8');

describe('changes panel fold controls use native title', () => {
  it('writes the native title onto the gutter marker', () => {
    expect(read('../editor/cmFoldGutter.ts')).toContain('marker.title = this.title');
  });

  it('threads fold titles into shared extensions and the auto-hide reconfigure', () => {
    expect(read('./sharedExtensions.ts')).toContain('createFoldGutterExtension(foldTitles)');
    expect(read('../editor/useFoldMarkerAutoHide.ts')).toContain(
      'createFoldGutterExtension(foldTitles)',
    );
  });

  it('both diff viewers request native titles and pass i18n fold titles', () => {
    for (const file of ['InlineDiffViewer.tsx', 'SideBySideDiffViewer.tsx']) {
      const source = read(`./${file}`);
      expect(source).toContain('nativeTitles');
      expect(source).toContain('foldTitles');
      expect(source).toContain("formatT(t, 'changesCollapseToLine'");
      expect(source).toContain("formatT(t, 'changesExpandToLine'");
    }
  });

  it('native mode keeps the placeholder title instead of removing it', () => {
    const source = read('../editor/useFoldTooltipState.ts');
    expect(source).toContain('if (!nativeTitles)');
    expect(source).toContain('new MutationObserver');
  });

  it('maps the CodeMirror unfold phrase so the placeholder title is localized', () => {
    expect(read('../editor/cmTheme.ts')).toContain('unfold: phrases.unfold');
  });
});
