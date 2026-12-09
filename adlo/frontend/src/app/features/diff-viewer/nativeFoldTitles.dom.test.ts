import { EditorState } from '@codemirror/state';
import { EditorView } from '@codemirror/view';
import { codeFolding, foldEffect, foldService, foldable } from '@codemirror/language';
import { afterEach, describe, expect, it } from 'vitest';
import { createFoldGutterExtension } from '../editor/cmFoldGutter';

let view: EditorView | null = null;

afterEach(() => {
  view?.destroy();
  view = null;
  document.body.innerHTML = '';
});

function createView(titles?: { fold: (line: number) => string; unfold: (line: number) => string }) {
  view = new EditorView({
    state: EditorState.create({
      doc: 'one\ntwo\nthree\nfour',
      extensions: [
        EditorState.phrases.of({ unfold: '展开' }),
        codeFolding(),
        foldService.of((state, lineStart) => {
          const line = state.doc.lineAt(lineStart);
          return line.number === 1 ? { from: line.from, to: state.doc.line(3).to } : null;
        }),
        createFoldGutterExtension(titles),
      ],
    }),
    parent: document.body,
  });
  return view;
}

function markerTitles(editor: EditorView): (string | null)[] {
  return [...editor.dom.querySelectorAll('.adl-cm-fold-marker')].map((el) =>
    el.getAttribute('title'),
  );
}

describe('native fold titles in the diff viewer gutter', () => {
  it('writes the i18n title onto the foldable gutter marker', () => {
    const editor = createView({
      fold: (line) => `fold-to-${line}`,
      unfold: (line) => `unfold-to-${line}`,
    });
    // jsdom 不跑布局，折叠后的 gutter 重绘取不到；这里钉住打开态 marker 的
    // 原生 title（关闭态由同一 `FoldMarker` 构造路径产生）。
    expect(markerTitles(editor)).toContain('fold-to-3');
  });

  it('keeps the localized CodeMirror phrase as the placeholder title', () => {
    const editor = createView();
    const range = foldable(
      editor.state,
      editor.state.doc.line(1).from,
      editor.state.doc.line(1).to,
    );
    editor.dispatch({ effects: foldEffect.of(range!) });

    const placeholder = editor.dom.querySelector('.cm-foldPlaceholder');
    expect(placeholder?.getAttribute('title')).toBe('展开');
  });
});
