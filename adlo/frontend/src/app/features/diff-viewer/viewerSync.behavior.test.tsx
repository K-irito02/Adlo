import { describe, expect, it, vi } from 'vitest';
import { act, render, waitFor } from '@testing-library/react';
import type { EditorView } from '@codemirror/view';
import { getChunks, getOriginalDoc } from '@codemirror/merge';
import { TCopyProvider } from '@i18n/TCopyContext';
import { zhCN } from '@i18n/zh-CN';
import { InlineDiffViewer } from './InlineDiffViewer';
import { SideBySideDiffViewer } from './SideBySideDiffViewer';
import { DiffViewer } from './DiffViewer';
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
  it('InlineDiffViewer ignores a CRLF-only modified echo without a doc-changing dispatch', async () => {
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

    await act(async () => {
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
    });
    const docChangingCalls = dispatchSpy.mock.calls.filter(
      ([spec]) => !!spec && typeof spec === 'object' && 'changes' in spec,
    );
    expect(docChangingCalls).toEqual([]);
    expect(view!.state.doc.toString()).toBe('base\nedited\n');
  });

  it('InlineDiffViewer reuses the same editor and updates both sides when switching files', async () => {
    const onMount = vi.fn((_editor: DiffEditorRef | EditorRef) => {});
    const ui = (fileKey: string, original: string, modified: string, language = 'plaintext') =>
      wrap(
        <InlineDiffViewer
          {...baseProps}
          language={language}
          fileKey={fileKey}
          original={original}
          modified={modified}
          onMount={onMount}
          onChange={() => {}}
        />,
      );
    const { container, rerender } = render(ui('a.ts', 'base\none\n', 'base\none changed\n'));
    await waitFor(() => expect(container.querySelector('.cm-editor')).not.toBeNull());
    const dom = container.querySelector('.cm-editor');
    const beforeEditor = onMount.mock.calls[0][0];
    const view = (beforeEditor as { getView?: () => EditorView }).getView?.();
    expect(view).toBeTruthy();
    expect(onMount).toHaveBeenCalledTimes(1);

    rerender(ui('b.ts', 'base\ntwo\n', 'base\ntwo changed\n'));

    await waitFor(() => expect(view?.state.doc.toString()).toBe('base\ntwo changed\n'));
    expect(getOriginalDoc(view!.state).toString()).toBe('base\ntwo\n');
    expect(container.querySelector('.cm-editor')).toBe(dom);
    expect(container.querySelectorAll('.cm-editor')).toHaveLength(1);
    expect(onMount).toHaveBeenCalledTimes(1);

    // 跨语言切换仍复用同一实例（语法扩展异步加载），不销毁编辑器。
    rerender(ui('c.md', '# title\n', '# title changed\n', 'markdown'));

    await waitFor(() => expect(view?.state.doc.toString()).toBe('# title changed\n'));
    expect(getOriginalDoc(view!.state).toString()).toBe('# title\n');
    expect(container.querySelector('.cm-editor')).toBe(dom);
    expect(onMount).toHaveBeenCalledTimes(1);
  });

  it('SideBySideDiffViewer reuses the same merge view and updates both panes when switching files', async () => {
    const onMount = vi.fn((_editor: DiffEditorRef | EditorRef) => {});
    const ui = (fileKey: string, original: string, modified: string, language = 'plaintext') =>
      wrap(
        <SideBySideDiffViewer
          {...baseProps}
          language={language}
          fileKey={fileKey}
          original={original}
          modified={modified}
          onMount={onMount}
          onChange={() => {}}
        />,
      );
    const { container, rerender } = render(ui('a.ts', 'base\none\n', 'base\none changed\n'));
    await waitFor(() => expect(container.querySelector('.cm-mergeView')).not.toBeNull());
    const dom = container.querySelector('.cm-mergeView');
    const editorRef = onMount.mock.calls[0][0] as DiffEditorRef;
    const aView = (editorRef.getOriginalEditor() as { getView?: () => EditorView }).getView?.();
    const bView = (editorRef.getModifiedEditor() as { getView?: () => EditorView }).getView?.();
    expect(aView).toBeTruthy();
    expect(bView).toBeTruthy();
    expect(onMount).toHaveBeenCalledTimes(1);

    rerender(ui('b.ts', 'base\ntwo\n', 'base\ntwo changed\n'));

    await waitFor(() => expect(bView?.state.doc.toString()).toBe('base\ntwo changed\n'));
    expect(aView!.state.doc.toString()).toBe('base\ntwo\n');
    expect(container.querySelector('.cm-mergeView')).toBe(dom);
    expect(container.querySelectorAll('.cm-mergeView')).toHaveLength(1);
    expect(onMount).toHaveBeenCalledTimes(1);

    // 跨语言切换仍复用同一 MergeView（语言扩展异步加载），不销毁实例。
    rerender(ui('c.md', '# title\n', '# title changed\n', 'markdown'));

    await waitFor(() => expect(bView?.state.doc.toString()).toBe('# title changed\n'));
    expect(aView!.state.doc.toString()).toBe('# title\n');
    expect(container.querySelector('.cm-mergeView')).toBe(dom);
    expect(onMount).toHaveBeenCalledTimes(1);
  });

  it('InlineDiffViewer reconfigures light/degraded tier in place without recreating the editor', async () => {
    const onMount = vi.fn((_editor: DiffEditorRef | EditorRef) => {});
    const baseLines = Array.from({ length: 3001 }, (_, i) => `line ${i}`).join('\n');
    const degradedModified = `line 0 changed\n${baseLines.split('\n').slice(1).join('\n')}\nadded`;
    const ui = (fileKey: string, original: string, modified: string) =>
      wrap(
        <InlineDiffViewer
          {...baseProps}
          fileKey={fileKey}
          original={original}
          modified={modified}
          onMount={onMount}
          onChange={() => {}}
        />,
      );
    const { container, rerender } = render(ui('small.ts', 'line 0\n', 'line 0 changed\n'));
    await waitFor(() => expect(container.querySelector('.cm-editor')).not.toBeNull());
    await waitFor(() =>
      expect(container.querySelectorAll('.cm-changedText').length).toBeGreaterThan(0),
    );
    const dom = container.querySelector('.cm-editor');
    const view = (onMount.mock.calls[0][0] as { getView?: () => EditorView }).getView?.();
    expect(view).toBeTruthy();
    expect(view!.state.doc.toString()).toBe('line 0 changed\n');

    rerender(ui('big.ts', baseLines, degradedModified));
    await waitFor(() => expect(view!.state.doc.toString()).toBe(degradedModified));
    await waitFor(() => expect(container.querySelectorAll('.cm-changedText')).toHaveLength(0));
    expect(getOriginalDoc(view!.state).toString()).toBe(baseLines);
    expect(getChunks(view!.state)?.chunks.length).toBeGreaterThan(0);
    expect(container.querySelector('.cm-editor')).toBe(dom);
    expect(onMount).toHaveBeenCalledTimes(1);

    rerender(ui('small-again.ts', 'x\n', 'x changed\n'));
    await waitFor(() => expect(view!.state.doc.toString()).toBe('x changed\n'));
    await waitFor(() =>
      expect(container.querySelectorAll('.cm-changedText').length).toBeGreaterThan(0),
    );
    expect(getOriginalDoc(view!.state).toString()).toBe('x\n');
    expect(getChunks(view!.state)?.chunks.length).toBeGreaterThan(0);
    expect(container.querySelector('.cm-editor')).toBe(dom);
    expect(onMount).toHaveBeenCalledTimes(1);
  });

  it('SideBySideDiffViewer reconfigures light/degraded tier in place without recreating the merge view', async () => {
    const onMount = vi.fn((_editor: DiffEditorRef | EditorRef) => {});
    const baseLines = Array.from({ length: 3001 }, (_, i) => `line ${i}`).join('\n');
    const degradedModified = `line 0 changed\n${baseLines.split('\n').slice(1).join('\n')}\nadded`;
    const ui = (fileKey: string, original: string, modified: string) =>
      wrap(
        <SideBySideDiffViewer
          {...baseProps}
          fileKey={fileKey}
          original={original}
          modified={modified}
          onMount={onMount}
          onChange={() => {}}
        />,
      );
    const { container, rerender } = render(ui('small.ts', 'line 0\n', 'line 0 changed\n'));
    await waitFor(() => expect(container.querySelector('.cm-mergeView')).not.toBeNull());
    await waitFor(() =>
      expect(container.querySelectorAll('.cm-changedText').length).toBeGreaterThan(0),
    );
    const dom = container.querySelector('.cm-mergeView');
    const editorRef = onMount.mock.calls[0][0] as DiffEditorRef;
    const aView = (editorRef.getOriginalEditor() as { getView?: () => EditorView }).getView?.();
    const bView = (editorRef.getModifiedEditor() as { getView?: () => EditorView }).getView?.();
    expect(aView).toBeTruthy();
    expect(bView).toBeTruthy();

    rerender(ui('big.ts', baseLines, degradedModified));
    await waitFor(() => expect(bView!.state.doc.toString()).toBe(degradedModified));
    await waitFor(() => expect(container.querySelectorAll('.cm-changedText')).toHaveLength(0));
    expect(aView!.state.doc.toString()).toBe(baseLines);
    expect(container.querySelector('.cm-mergeView')).toBe(dom);
    expect(onMount).toHaveBeenCalledTimes(1);

    rerender(ui('small-again.ts', 'x\n', 'x changed\n'));
    await waitFor(() => expect(bView!.state.doc.toString()).toBe('x changed\n'));
    await waitFor(() =>
      expect(container.querySelectorAll('.cm-changedText').length).toBeGreaterThan(0),
    );
    expect(aView!.state.doc.toString()).toBe('x\n');
    expect(container.querySelector('.cm-mergeView')).toBe(dom);
    expect(onMount).toHaveBeenCalledTimes(1);
  });

  it('InlineDiffViewer collapses unchanged lines, rebuilds on file switch, and toggles without recreating the editor', async () => {
    const makeFile = (changedLine: number) => {
      const base = Array.from({ length: 30 }, (_, i) => `line ${i + 1}`).join('\n');
      const current = base
        .split('\n')
        .map((line, i) => (i + 1 === changedLine ? `${line} changed` : line))
        .join('\n');
      return { base, current };
    };
    const first = makeFile(20);
    const second = makeFile(6);
    const onCollapsed = vi.fn();
    const ui = (fileKey: string, original: string, modified: string, collapse: boolean) =>
      wrap(
        <InlineDiffViewer
          {...baseProps}
          fileKey={fileKey}
          original={original}
          modified={modified}
          collapseUnchanged={collapse}
          onCollapsedUnchangedRangesChange={onCollapsed}
        />,
      );
    const lastRangeCount = () => onCollapsed.mock.calls.at(-1)?.[0]?.length ?? -1;
    const { container, rerender } = render(ui('first.ts', first.base, first.current, true));
    await waitFor(() => expect(container.querySelector('.cm-editor')).not.toBeNull());
    await waitFor(() =>
      expect(container.querySelectorAll('.cm-collapsedLines').length).toBeGreaterThan(0),
    );
    const dom = container.querySelector('.cm-editor');
    expect(container.textContent).toContain('行无变化');
    const initialRangeCount = lastRangeCount();
    expect(initialRangeCount).toBeGreaterThan(0);

    // 本用例覆盖：展开一个折叠块后切换同内容文件键/折叠开关，折叠区间与回调重新一致。
    const initialWidgets = container.querySelectorAll('.cm-collapsedLines').length;
    expect(initialWidgets).toBeGreaterThan(0);
    (container.querySelector('.cm-collapsedLines') as HTMLElement).click();
    await waitFor(() => expect(lastRangeCount()).toBeLessThan(initialRangeCount));
    rerender(ui('same-content-copy.ts', first.base, first.current, true));
    await waitFor(() => expect(lastRangeCount()).toBe(initialRangeCount));
    expect(container.querySelector('.cm-editor')).toBe(dom);
    expect(container.querySelectorAll('.cm-collapsedLines').length).toBeGreaterThan(0);

    // 保持开启时直接切文件，新文件仍应自动折叠（不依赖先关闭再开启）。
    rerender(ui('second.ts', second.base, second.current, true));
    await waitFor(() =>
      expect(container.querySelectorAll('.cm-collapsedLines').length).toBeGreaterThan(0),
    );
    expect(container.querySelector('.cm-editor')).toBe(dom);

    rerender(ui('second.ts', second.base, second.current, false));
    await waitFor(() => expect(container.querySelectorAll('.cm-collapsedLines')).toHaveLength(0));
    expect(container.querySelector('.cm-editor')).toBe(dom);
    expect(container.textContent).not.toContain('行无变化');

    rerender(ui('second.ts', second.base, second.current, true));
    await waitFor(() =>
      expect(container.querySelectorAll('.cm-collapsedLines').length).toBeGreaterThan(0),
    );
    expect(lastRangeCount()).toBeGreaterThan(0);
    expect(container.querySelector('.cm-editor')).toBe(dom);
  });

  it('SideBySideDiffViewer collapses unchanged lines, rebuilds on file switch, and toggles without recreating the merge view', async () => {
    const makeFile = (changedLine: number) => {
      const base = Array.from({ length: 30 }, (_, i) => `line ${i + 1}`).join('\n');
      const current = base
        .split('\n')
        .map((line, i) => (i + 1 === changedLine ? `${line} changed` : line))
        .join('\n');
      return { base, current };
    };
    const first = makeFile(20);
    const second = makeFile(6);
    const onCollapsed = vi.fn();
    const ui = (fileKey: string, original: string, modified: string, collapse: boolean) =>
      wrap(
        <SideBySideDiffViewer
          {...baseProps}
          fileKey={fileKey}
          original={original}
          modified={modified}
          collapseUnchanged={collapse}
          onCollapsedUnchangedRangesChange={onCollapsed}
        />,
      );
    const lastRangeCount = () => onCollapsed.mock.calls.at(-1)?.[0]?.length ?? -1;
    const { container, rerender } = render(ui('first.ts', first.base, first.current, true));
    await waitFor(() => expect(container.querySelector('.cm-mergeView')).not.toBeNull());
    await waitFor(() =>
      expect(container.querySelectorAll('.cm-collapsedLines').length).toBeGreaterThan(0),
    );
    const dom = container.querySelector('.cm-mergeView');
    expect(container.textContent).toContain('行无变化');
    const initialRangeCount = lastRangeCount();
    expect(initialRangeCount).toBeGreaterThan(0);

    // 本用例覆盖：展开一个折叠块后切换同内容文件键/折叠开关，折叠区间与回调重新一致。
    const initialWidgets = container.querySelectorAll('.cm-collapsedLines').length;
    expect(initialWidgets).toBeGreaterThan(0);
    (container.querySelector('.cm-collapsedLines') as HTMLElement).click();
    await waitFor(() => expect(lastRangeCount()).toBeLessThan(initialRangeCount));
    rerender(ui('same-content-copy.ts', first.base, first.current, true));
    await waitFor(() => expect(lastRangeCount()).toBe(initialRangeCount));
    expect(container.querySelector('.cm-mergeView')).toBe(dom);
    expect(container.querySelectorAll('.cm-collapsedLines').length).toBeGreaterThan(0);

    // 保持开启时直接切文件，新文件仍应自动折叠（不依赖先关闭再开启）。
    rerender(ui('second.ts', second.base, second.current, true));
    await waitFor(() =>
      expect(container.querySelectorAll('.cm-collapsedLines').length).toBeGreaterThan(0),
    );
    expect(container.querySelector('.cm-mergeView')).toBe(dom);

    rerender(ui('second.ts', second.base, second.current, false));
    await waitFor(() => expect(container.querySelectorAll('.cm-collapsedLines')).toHaveLength(0));
    expect(container.querySelector('.cm-mergeView')).toBe(dom);
    expect(container.textContent).not.toContain('行无变化');

    rerender(ui('second.ts', second.base, second.current, true));
    await waitFor(() =>
      expect(container.querySelectorAll('.cm-collapsedLines').length).toBeGreaterThan(0),
    );
    expect(lastRangeCount()).toBeGreaterThan(0);
    expect(container.querySelector('.cm-mergeView')).toBe(dom);
  });

  it('reuses viewers when optional extensions are omitted or callback props change identity', async () => {
    const firstRender = render(
      wrap(<DiffViewer original={'base\nold\n'} modified={'base\nnew\n'} fileKey="a.ts" />),
    );
    await waitFor(() => expect(firstRender.container.querySelector('.cm-editor')).not.toBeNull());
    const diffDom = firstRender.container.querySelector('.cm-editor');
    firstRender.rerender(
      wrap(<DiffViewer original={'base\nold\n'} modified={'base\nnew\n'} fileKey="b.ts" />),
    );
    await waitFor(() => expect(firstRender.container.querySelector('.cm-editor')).toBe(diffDom));
    firstRender.unmount();

    const secondRender = render(
      wrap(
        <InlineDiffViewer
          {...baseProps}
          modified={'base\nedited\n'}
          fileKey="cb.ts"
          onCollapsedUnchangedRangesChange={() => {}}
        />,
      ),
    );
    await waitFor(() => expect(secondRender.container.querySelector('.cm-editor')).not.toBeNull());
    const callbackDom = secondRender.container.querySelector('.cm-editor');
    secondRender.rerender(
      wrap(
        <InlineDiffViewer
          {...baseProps}
          modified={'base\nedited\n'}
          fileKey="cb.ts"
          onCollapsedUnchangedRangesChange={() => {}}
        />,
      ),
    );
    expect(secondRender.container.querySelector('.cm-editor')).toBe(callbackDom);
  });

  it('SideBySideDiffViewer ignores a CRLF-only modified echo without a doc-changing dispatch', async () => {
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
