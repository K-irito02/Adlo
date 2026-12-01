import { EditorState } from '@codemirror/state';
import type { Extension } from '@codemirror/state';
import { EditorView, lineNumbers } from '@codemirror/view';
import { unifiedMergeView } from '@codemirror/merge';
import { describe, expect, it } from 'vitest';

/**
 * `gutter: false` 的真实渲染结果：CodeMirror 不创建 `.cm-gutters`，
 * 关闭「行号」后既没有行号 / 折叠槽，也没有 merge 变更条。
 */
function createView(extensions: Extension[]) {
  return new EditorView({
    state: EditorState.create({ doc: 'a\nb\nc', extensions }),
    parent: document.body,
  });
}

describe('merge view gutter rendering', () => {
  it('gutter: true 渲染 .cm-gutters，gutter: false 完全不渲染', () => {
    const withGutter = createView([
      lineNumbers(),
      unifiedMergeView({ original: 'a\nb', gutter: true }),
    ]);
    expect(withGutter.dom.querySelector('.cm-gutters')).not.toBeNull();
    withGutter.destroy();

    const withoutGutter = createView([unifiedMergeView({ original: 'a\nb', gutter: false })]);
    expect(withoutGutter.dom.querySelector('.cm-gutters')).toBeNull();
    withoutGutter.destroy();
  });
});
