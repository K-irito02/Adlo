import { describe, expect, it } from 'vitest';
import { render, waitFor } from '@testing-library/react';
import type { EditorView } from '@codemirror/view';
import { insertBracket } from '@codemirror/autocomplete';
import { TCopyProvider } from '@i18n/TCopyContext';
import { zhCN } from '@i18n/zh-CN';
import type { DiffEditorRef, EditorRef } from '@stores/types';
import { CodeEditor } from './CodeEditor';
import { InlineDiffViewer } from '../diff-viewer/InlineDiffViewer';
import { SideBySideDiffViewer } from '../diff-viewer/SideBySideDiffViewer';

function wrap(children: React.ReactNode) {
  return (
    <TCopyProvider t={zhCN} locale="zh-CN">
      {children}
    </TCopyProvider>
  );
}

/** 复刻 CodeMirror inputHandler：能配对就走 insertBracket，否则按普通文本插入。 */
function typeChar(view: EditorView, ch: string): void {
  const transaction = insertBracket(view.state, ch);
  if (transaction) {
    view.dispatch(transaction);
    return;
  }
  const { from, to } = view.state.selection.main;
  view.dispatch({
    changes: { from, to, insert: ch },
    selection: { anchor: from + ch.length },
    userEvent: 'input.type',
  });
}

function resetDoc(view: EditorView, doc: string, cursor: number): void {
  view.dispatch({
    changes: { from: 0, to: view.state.doc.length, insert: doc },
    selection: { anchor: cursor },
  });
}

function expectOneQuotePerPress(view: EditorView): void {
  resetDoc(view, 'abc', 3);
  typeChar(view, '"');
  typeChar(view, '"');
  expect(view.state.doc.toString()).toBe('abc""');

  resetDoc(view, '', 0);
  typeChar(view, '"');
  expect(view.state.doc.toString()).toBe('"');

  resetDoc(view, 'abc', 1);
  typeChar(view, '"');
  expect(view.state.doc.toString()).toBe('a"bc');

  resetDoc(view, 'abc', 3);
  typeChar(view, "'");
  typeChar(view, "'");
  expect(view.state.doc.toString()).toBe("abc''");
}

function expectBracketPairingStillWorks(view: EditorView): void {
  resetDoc(view, '', 0);
  typeChar(view, '(');
  expect(view.state.doc.toString()).toBe('()');
  expect(view.state.selection.main.head).toBe(1);
}

describe('editor quote auto-pairing behavior', () => {
  it('CodeEditor inserts one quote per key press and keeps bracket pairing', async () => {
    let editorRef: EditorRef | undefined;
    const { container } = render(
      wrap(
        <CodeEditor
          value="abc"
          language="plaintext"
          onMount={(editor) => {
            editorRef = editor;
          }}
        />,
      ),
    );
    await waitFor(() => expect(container.querySelector('.cm-editor')).not.toBeNull());
    const view = (editorRef as { getView?: () => EditorView } | undefined)?.getView?.();
    expect(view).toBeTruthy();

    expectOneQuotePerPress(view!);
    expectBracketPairingStillWorks(view!);
  });

  it('inline diff editor inserts one quote per key press in the editable modified side', async () => {
    let editorRef: DiffEditorRef | EditorRef | undefined;
    const { container } = render(
      wrap(
        <InlineDiffViewer
          original="base"
          modified="abc"
          language="plaintext"
          theme="light"
          locale="zh-CN"
          readOnly={false}
          lineNumbersEnabled={false}
          wordWrap={false}
          fileKey="note.txt"
          collapseUnchanged={false}
          extraExtensions={[]}
          onMount={(editor) => {
            editorRef = editor;
          }}
          onChange={() => {}}
        />,
      ),
    );
    await waitFor(() => expect(container.querySelector('.cm-editor')).not.toBeNull());
    const view = (editorRef as { getView?: () => EditorView } | undefined)?.getView?.();
    expect(view).toBeTruthy();

    expectOneQuotePerPress(view!);
    expectBracketPairingStillWorks(view!);
  });

  it('side-by-side diff editor inserts one quote per key press in the editable modified side', async () => {
    let editorRef: DiffEditorRef | EditorRef | undefined;
    const { container } = render(
      wrap(
        <SideBySideDiffViewer
          original="base"
          modified="abc"
          language="plaintext"
          theme="light"
          locale="zh-CN"
          readOnly={false}
          lineNumbersEnabled={false}
          wordWrap={false}
          fileKey="note.txt"
          collapseUnchanged={false}
          extraExtensions={[]}
          onMount={(editor) => {
            editorRef = editor;
          }}
          onChange={() => {}}
        />,
      ),
    );
    await waitFor(() => expect(container.querySelector('.cm-mergeView')).not.toBeNull());
    const modifiedEditor = (editorRef as DiffEditorRef | undefined)?.getModifiedEditor?.();
    const view = (modifiedEditor as { getView?: () => EditorView } | undefined)?.getView?.();
    expect(view).toBeTruthy();

    expectOneQuotePerPress(view!);
    expectBracketPairingStillWorks(view!);
  });
});
