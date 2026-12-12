import { Compartment, EditorState } from '@codemirror/state';
import { EditorView, lineNumbers } from '@codemirror/view';
import { describe, expect, it, vi } from 'vitest';
import { buildCollapsedLinesExtension } from './cmCollapsedLines';

describe('cmCollapsedLines', () => {
  it('replaces an unchanged range with a clickable dashed separator', () => {
    const onExpand = vi.fn();
    const doc = EditorState.create({ doc: 'a\nb\nc\nd\ne\nf' }).doc;
    const view = new EditorView({
      state: EditorState.create({
        doc: 'a\nb\nc\nd\ne\nf',
        extensions: [
          lineNumbers(),
          buildCollapsedLinesExtension(
            doc,
            [{ fromLine: 2, toLine: 4 }],
            (count) => `${count} unchanged`,
            onExpand,
          ),
        ],
      }),
      parent: document.body,
    });

    const collapsed = view.dom.querySelector('.adl-cm-collapsed-lines') as HTMLElement;
    expect(collapsed).not.toBeNull();
    expect(collapsed.tagName).toBe('BUTTON');
    expect(collapsed.getAttribute('type')).toBe('button');
    expect(collapsed.textContent).toBe('3 unchanged');
    expect(view.dom.querySelectorAll('.cm-line')).toHaveLength(3);
    collapsed.click();
    expect(onExpand).toHaveBeenCalledWith({ fromLine: 2, toLine: 4 });
    view.destroy();
  });

  it('applies the collapsed block through a compartment after mount', () => {
    const compartment = new Compartment();
    const view = new EditorView({
      state: EditorState.create({
        doc: 'a\nb\nc\nd\ne\nf',
        extensions: [lineNumbers(), compartment.of([])],
      }),
      parent: document.body,
    });
    view.dispatch({
      effects: compartment.reconfigure(
        buildCollapsedLinesExtension(
          view.state.doc,
          [{ fromLine: 2, toLine: 4 }],
          (count) => `${count} unchanged`,
          () => {},
        ),
      ),
    });
    expect(view.dom.querySelector('.adl-cm-collapsed-lines')).not.toBeNull();
    view.destroy();
  });
});
