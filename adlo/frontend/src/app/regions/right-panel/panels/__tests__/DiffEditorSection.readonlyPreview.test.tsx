import { beforeEach, describe, expect, it, vi } from 'vitest';
import { act, render, screen, waitFor } from '@testing-library/react';
import { TCopyProvider } from '@i18n/TCopyContext';
import { zhCN } from '@i18n/zh-CN';
import type * as EditorActionsModule from '@stores/actions/editorActions';

const state = vi.hoisted(() => ({
  pendingByWorkspace: {} as Record<string, string | undefined>,
  onChange: undefined as ((value: string) => void) | undefined,
  renders: [] as { fileKey?: string; modified: string }[],
}));

vi.mock('@stores/actions/editorActions', async (importOriginal) => {
  const actual = await importOriginal<typeof EditorActionsModule>();
  return {
    ...actual,
    peekPendingEditorText: (_path: string, workspaceId?: string) =>
      state.pendingByWorkspace[workspaceId ?? 'global'],
  };
});

vi.mock('@regions/right-panel/hooks/useDebouncedFileEdit', () => ({
  useDebouncedFileEdit: () => ({ handleEditorChange: () => {} }),
}));

vi.mock('@features/preview', () => ({
  LazyMarkdownPreviewWrapper: ({ content }: { content: string }) => (
    <div data-testid="markdown-preview">{content}</div>
  ),
}));

vi.mock('@features/diff-viewer/DiffViewer', async () => {
  const React = await import('react');
  return {
    DiffViewer: (props: {
      modified: string;
      onChange?: (value: string) => void;
      fileKey?: string;
    }) => {
      state.renders.push({ fileKey: props.fileKey, modified: props.modified });
      const [doc, setDoc] = React.useState(props.modified);
      const prevModified = React.useRef(props.modified);
      React.useEffect(() => {
        if (props.modified !== prevModified.current) {
          prevModified.current = props.modified;
          setDoc(props.modified);
        }
      }, [props.modified]);
      state.onChange = (value: string) => {
        setDoc(value);
        props.onChange?.(value);
      };
      return React.createElement('div', { 'data-testid': 'diff-modified' }, doc);
    },
  };
});

import { DiffEditorSection } from '../DiffEditorSection';

function makePreview(currentContent: string, path = 'note.md') {
  return {
    path,
    baseContent: 'base\n',
    currentContent,
    changeKind: 'modified',
    currentExists: true,
    status: 'modified',
  } as never;
}

function renderSection(
  previewEnabled: boolean,
  currentContent: string,
  workspaceId = 'ws-1',
  path = 'note.md',
) {
  const ui = (enabled: boolean, content: string, wsId: string, filePath: string) => (
    <TCopyProvider t={zhCN} locale="zh-CN">
      <DiffEditorSection
        changePreview={makePreview(content, filePath)}
        changePreviewLoading={false}
        changePreviewMedia={null}
        changePreviewMediaLoading={false}
        changePreviewMediaError={null}
        diffSideBySide={false}
        latestPatchApplication={undefined}
        appInfo={undefined}
        onDiffMount={() => {}}
        onOpenChangePreview={() => {}}
        selectedChangePreviewPath={filePath}
        selectedChangePreviewWorkspaceId={wsId}
        previewEnabled={enabled}
        lineNumbersEnabled={false}
        wordWrapEnabled={false}
        collapseUnchanged={true}
      />
    </TCopyProvider>
  );
  const rendered = render(ui(previewEnabled, currentContent, workspaceId, path));
  return {
    ...rendered,
    rerenderSection: (enabled: boolean, content: string, wsId = workspaceId, filePath = path) =>
      rendered.rerender(ui(enabled, content, wsId, filePath)),
  };
}

describe('DiffEditorSection preview/edit sync behavior', () => {
  beforeEach(() => {
    state.pendingByWorkspace = {};
    state.onChange = undefined;
    state.renders = [];
  });

  it('shows the latest in-memory edit on the preview surface before autosave', async () => {
    const { rerenderSection } = renderSection(false, 'base\nline\n');
    await waitFor(() => expect(screen.getByTestId('diff-modified')).toBeTruthy());
    expect(screen.getByTestId('diff-modified').textContent).toBe('base\nline\n');

    act(() => {
      state.onChange?.('base\nnew draft\n');
    });
    state.pendingByWorkspace['ws-1'] = 'base\nnew draft\n';
    rerenderSection(true, 'base\nline\n');

    await waitFor(() => expect(screen.getByTestId('markdown-preview')).toBeTruthy());
    expect(screen.getByTestId('markdown-preview').textContent).toBe('base\nnew draft\n');
  });

  it('falls back to the refreshed disk baseline after the draft is saved', async () => {
    const { rerenderSection } = renderSection(false, 'base\nold\n');
    await waitFor(() => expect(screen.getByTestId('diff-modified')).toBeTruthy());
    act(() => {
      state.onChange?.('base\nnew draft\n');
    });
    state.pendingByWorkspace['ws-1'] = 'base\nnew draft\n';
    rerenderSection(true, 'base\nold\n');
    expect(screen.getByTestId('markdown-preview').textContent).toBe('base\nnew draft\n');

    // 保存完成：暂存草稿已清空，预览刷新为新的磁盘基线。
    state.pendingByWorkspace['ws-1'] = undefined;
    rerenderSection(true, 'base\nsaved-from-disk\n');
    expect(screen.getByTestId('markdown-preview').textContent).toBe('base\nsaved-from-disk\n');
  });

  it('does not reuse the latest edit when the same relative path switches workspace', async () => {
    const { rerenderSection } = renderSection(false, 'base\nws1\n', 'ws-1');
    await waitFor(() => expect(screen.getByTestId('diff-modified')).toBeTruthy());
    act(() => {
      state.onChange?.('base\nws1 draft\n');
    });
    state.pendingByWorkspace['ws-1'] = 'base\nws1 draft\n';
    state.pendingByWorkspace['ws-2'] = 'base\nws2 pending\n';
    rerenderSection(true, 'base\nws1\n', 'ws-1');
    expect(screen.getByTestId('markdown-preview').textContent).toBe('base\nws1 draft\n');

    rerenderSection(true, 'base\nws2 disk\n', 'ws-2');
    expect(screen.getByTestId('markdown-preview').textContent).toBe('base\nws2 pending\n');
    state.pendingByWorkspace['ws-2'] = undefined;
    rerenderSection(true, 'base\nws2 disk\n', 'ws-2');
    expect(screen.getByTestId('markdown-preview').textContent).toBe('base\nws2 disk\n');
  });

  it('ignores a stale preview echo while a newer draft is pending', async () => {
    const { rerenderSection } = renderSection(false, 'base\nold\n');
    await waitFor(() => expect(screen.getByTestId('diff-modified')).toBeTruthy());

    act(() => {
      state.onChange?.('base\nnew draft\n');
    });
    state.pendingByWorkspace['ws-1'] = 'base\nnew draft\n';
    rerenderSection(false, 'base\nstale\n');

    expect(screen.getByTestId('diff-modified').textContent).toBe('base\nnew draft\n');
  });

  it('edit mode switches to the new file content on the first render without flashing the old file', async () => {
    const { rerenderSection } = renderSection(false, 'base\nold file\n', 'ws-1', 'a.ts');
    await waitFor(() => expect(screen.getByTestId('diff-modified')).toBeTruthy());
    expect(screen.getByTestId('diff-modified').textContent).toBe('base\nold file\n');

    state.renders = [];
    rerenderSection(false, 'base\nnew file\n', 'ws-1', 'b.ts');

    expect(state.renders.length).toBeGreaterThan(0);
    expect(state.renders[0]).toEqual({ fileKey: 'b.ts', modified: 'base\nnew file\n' });
    expect(screen.getByTestId('diff-modified').textContent).toBe('base\nnew file\n');
  });
});
