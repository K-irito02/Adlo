import { EditorState } from '@codemirror/state';
import { EditorView, lineNumbers } from '@codemirror/view';
import { codeFolding, foldEffect, unfoldEffect } from '@codemirror/language';
import { describe, expect, it } from 'vitest';

function createView() {
  return new EditorView({
    state: EditorState.create({
      doc: 'a\nb\nc\nd\ne\nf',
      extensions: [lineNumbers(), codeFolding()],
    }),
    parent: document.body,
  });
}

describe('collapsed unchanged line ranges', () => {
  it('folds and unfolds an arbitrary line range', () => {
    const view = createView();
    const range = {
      from: view.state.doc.line(2).from,
      to: view.state.doc.line(4).to,
    };
    view.dispatch({ effects: foldEffect.of(range) });
    expect(view.dom.querySelector('.cm-foldPlaceholder')).not.toBeNull();
    expect(view.dom.textContent).toContain('…');
    view.dispatch({ effects: unfoldEffect.of(range) });
    expect(view.dom.querySelector('.cm-foldPlaceholder')).toBeNull();
    view.destroy();
  });
});
