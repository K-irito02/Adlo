import { describe, expect, it, vi } from 'vitest';
import { act, render, waitFor } from '@testing-library/react';
import type { EditorView } from '@codemirror/view';
import { TCopyProvider } from '@i18n/TCopyContext';
import { zhCN } from '@i18n/zh-CN';
import { InlineDiffViewer } from './InlineDiffViewer';
import { SideBySideDiffViewer } from './SideBySideDiffViewer';
import type { DiffEditorRef, EditorRef } from '@stores/types';

function wrap(children: React.ReactNode) {
  return (
    <TCopyProvider t={zhCN} locale="zh-CN">
      {children}
    </TCopyProvider>
  );
}

const baseProps = {
  original: 'base\nline\n',
  language: 'plaintext',
  theme: 'light' as const,
  locale: 'zh-CN',
  readOnly: false,
  lineNumbersEnabled: false,
  wordWrap: false,
  fileKey: 'note.txt',
  collapseUnchanged: false,
  extraExtensions: [],
};

describe('diff viewer external sync behavior', () => {
  it('InlineDiffViewer ignores a CRLF-only modified echo without dispatching', async () => {
    let editorRef: DiffEditorRef | EditorRef | undefined;
    const onMount = (editor: DiffEditorRef | EditorRef) => {
      editorRef = editor;
    };
    const { container, rerender } = render(
      wrap(
        <InlineDiffViewer
          {...baseProps}
          modified={'base\nedited\n'}
          onMount={onMount}
          onChange={() => {}}
        />,
      ),
    );
    await waitFor(() => expect(container.querySelector('.cm-editor')).not.toBeNull());
    const view = (editorRef as { getView?: () => EditorView } | undefined)?.getView?.();
    expect(view).toBeTruthy();
    const dispatchSpy = vi.spyOn(view!, 'dispatch');

    rerender(
      wrap(
        <InlineDiffViewer
          {...baseProps}
          modified={'base\r\nedited\r\n'}
          onMount={onMount}
          onChange={() => {}}
        />,
      ),
    );
    expect(dispatchSpy).not.toHaveBeenCalled();
    expect(view!.state.doc.toString()).toBe('base\nedited\n');
  });

  it('SideBySideDiffViewer ignores a CRLF-only modified echo without dispatching', async () => {
    let editorRef: DiffEditorRef | EditorRef | undefined;
    const onMount = (editor: DiffEditorRef | EditorRef) => {
      editorRef = editor;
    };
    const { container, rerender } = render(
      wrap(
        <SideBySideDiffViewer
          {...baseProps}
          modified={'base\nedited\n'}
          onMount={onMount}
          onChange={() => {}}
        />,
      ),
    );
    await waitFor(() => expect(container.querySelector('.cm-mergeView')).not.toBeNull());
    const modifiedEditor = (editorRef as DiffEditorRef | undefined)?.getModifiedEditor?.();
    const view = (modifiedEditor as { getView?: () => EditorView } | undefined)?.getView?.();
    expect(view).toBeTruthy();
    const dispatchSpy = vi.spyOn(view!, 'dispatch');

    await act(async () => {
      rerender(
        wrap(
          <SideBySideDiffViewer
            {...baseProps}
            modified={'base\r\nedited\r\n'}
            onMount={onMount}
            onChange={() => {}}
          />,
        ),
      );
    });
    const docReplacingCalls = dispatchSpy.mock.calls.filter(
      ([spec]) => !!spec && typeof spec === 'object' && 'changes' in spec,
    );
    expect(docReplacingCalls).toEqual([]);
    expect(view!.state.doc.toString()).toBe('base\nedited\n');
  });
});
