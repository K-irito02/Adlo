import { Compartment, EditorState, type Extension } from '@codemirror/state';
import { EditorView, lineNumbers } from '@codemirror/view';
import { describe, expect, it } from 'vitest';
import {
  buildLineNumberHighlightsExtension,
  type LineNumberHighlight,
} from './cmLineNumberHighlights';

function createView(highlights: LineNumberHighlight[]) {
  const doc = EditorState.create({ doc: 'a\nb\nc' }).doc;
  const extensions: Extension[] = [
    lineNumbers(),
    buildLineNumberHighlightsExtension(doc, highlights),
  ];
  return new EditorView({
    state: EditorState.create({ doc: 'a\nb\nc', extensions }),
    parent: document.body,
  });
}

describe('cmLineNumberHighlights', () => {
  it('renders only the requested line number classes', () => {
    const view = createView([{ lines: new Set([2]), className: 'adl-cm-line-number--removed' }]);
    expect(view.dom.querySelectorAll('.cm-lineNumbers .adl-cm-line-number--removed')).toHaveLength(
      1,
    );
    expect(view.dom.querySelectorAll('.cm-lineNumbers .adl-cm-line-number--added')).toHaveLength(0);
    expect(view.dom.textContent).toContain('2');
    view.destroy();
  });

  it('renders no marker classes for out-of-range lines', () => {
    const view = createView([{ lines: new Set([99]), className: 'adl-cm-line-number--added' }]);
    expect(view.dom.querySelectorAll('.adl-cm-line-number--added')).toHaveLength(0);
    view.destroy();
  });

  it('applies markers through a compartment after the view is mounted', () => {
    const compartment = new Compartment();
    const view = new EditorView({
      state: EditorState.create({
        doc: 'a\nb\nc',
        extensions: [lineNumbers(), compartment.of([])],
      }),
      parent: document.body,
    });
    view.dispatch({
      effects: compartment.reconfigure(
        buildLineNumberHighlightsExtension(view.state.doc, [
          { lines: new Set([2]), className: 'adl-cm-line-number--removed' },
        ]),
      ),
    });
    expect(view.dom.querySelectorAll('.cm-lineNumbers .adl-cm-line-number--removed')).toHaveLength(
      1,
    );
    view.destroy();
  });
});
