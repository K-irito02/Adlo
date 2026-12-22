// @vitest-environment node
// 文件面板折叠控件的原生 title 守卫：与变更面板一致，行号区折叠箭头与内容区
// `…` 占位符走浏览器原生 title，不再由项目自定义浮层接管。
import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';

const source = readFileSync(new URL('./CodeEditor.tsx', import.meta.url), 'utf8');

describe('file editor fold controls use native title', () => {
  it('threads i18n fold titles into the fold gutter (initial + reconfigure) and auto-hide', () => {
    expect(source).toContain("formatT(t, 'changesCollapseToLine'");
    expect(source).toContain("formatT(t, 'changesExpandToLine'");
    expect(source.match(/createFoldGutterExtension\(foldTitles\)/g)).toHaveLength(2);
    expect(source).toContain('useFoldMarkerAutoHide(');
    expect(source).toContain('    !languageSupportsFolding(language),\n    foldTitles,\n  );');
  });

  it('requests native titles from the tooltip overlay', () => {
    expect(source).toContain('nativeTitles');
  });
});
