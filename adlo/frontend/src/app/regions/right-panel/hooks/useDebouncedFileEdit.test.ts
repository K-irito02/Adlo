import { describe, expect, it, vi, beforeEach, afterEach } from 'vitest';
import { act, renderHook } from '@testing-library/react';

const mocks = vi.hoisted(() => ({
  noteEditorText: vi.fn(),
  notifyEditorBufferDirty: vi.fn(),
  saveFile: vi.fn(async () => true),
  peekPendingEditorText: vi.fn(),
}));

vi.mock('@hooks/useAppActions', () => ({
  useAppActions: () => ({
    noteEditorText: mocks.noteEditorText,
    notifyEditorBufferDirty: mocks.notifyEditorBufferDirty,
    saveFile: mocks.saveFile,
  }),
}));

vi.mock('@stores/actions/editorActions', () => ({
  peekPendingEditorText: mocks.peekPendingEditorText,
}));

import { useDebouncedFileEdit } from './useDebouncedFileEdit';

function setup(overrides: Partial<Parameters<typeof useDebouncedFileEdit>[0]> = {}) {
  const options = {
    relativePath: 'src/a.ts',
    workspaceId: 'ws-1',
    resolveWorkspacePath: () => '/repo',
    getBaselineContent: () => 'saved',
    isStillActive: () => true,
    onAfterEdit: vi.fn(),
    ...overrides,
  };
  const rendered = renderHook(() => useDebouncedFileEdit(options));
  return { ...rendered, options };
}

describe('useDebouncedFileEdit', () => {
  beforeEach(() => {
    vi.useFakeTimers();
    vi.clearAllMocks();
  });

  afterEach(() => {
    vi.useRealTimers();
  });

  it('暂存文本后 300ms 更新脏点、1s 自动保存并传递击键时刻的工作区路径', async () => {
    mocks.peekPendingEditorText.mockReturnValue('draft-1');
    const resolveWorkspacePath = vi
      .fn<() => string | undefined>()
      .mockReturnValueOnce('/repo')
      .mockReturnValue('/changed-later');
    const { result, options } = setup({ resolveWorkspacePath });

    act(() => {
      result.current.handleEditorChange('draft-1');
    });
    expect(mocks.noteEditorText).toHaveBeenCalledWith('src/a.ts', 'draft-1', 'ws-1');
    expect(options.onAfterEdit).toHaveBeenCalledWith('src/a.ts', 'ws-1', 'draft-1');
    expect(mocks.notifyEditorBufferDirty).not.toHaveBeenCalled();
    expect(mocks.saveFile).not.toHaveBeenCalled();

    await act(async () => {
      vi.advanceTimersByTime(300);
    });
    expect(mocks.notifyEditorBufferDirty).toHaveBeenCalledWith('src/a.ts', true, 'ws-1');

    await act(async () => {
      vi.advanceTimersByTime(700);
    });
    expect(mocks.saveFile).toHaveBeenCalledWith('src/a.ts', '/repo', { workspaceId: 'ws-1' });
  });

  it('根路径缺失或目标已切换时不写入错误位置', async () => {
    mocks.peekPendingEditorText.mockReturnValue('draft');
    const missingRoot = setup({ resolveWorkspacePath: () => undefined });
    act(() => {
      missingRoot.result.current.handleEditorChange('draft');
    });
    await act(async () => {
      vi.advanceTimersByTime(1000);
    });
    expect(mocks.saveFile).not.toHaveBeenCalled();

    const inactive = setup({ isStillActive: () => false });
    act(() => {
      inactive.result.current.handleEditorChange('draft');
    });
    await act(async () => {
      vi.advanceTimersByTime(1000);
    });
    expect(mocks.saveFile).not.toHaveBeenCalled();

    // 击键后目标文件/工作区切换：effect cleanup 清掉旧定时器，不把旧草稿写到新目标。
    mocks.saveFile.mockClear();
    const baseOptions = {
      relativePath: 'src/a.ts',
      workspaceId: 'ws-1',
      resolveWorkspacePath: () => '/repo',
      getBaselineContent: () => 'saved',
      isStillActive: () => true,
      onAfterEdit: vi.fn(),
    };
    const { result, rerender } = renderHook(
      (props: typeof baseOptions) => useDebouncedFileEdit(props),
      { initialProps: baseOptions },
    );
    act(() => {
      result.current.handleEditorChange('draft-a');
    });
    rerender({ ...baseOptions, relativePath: 'src/b.ts' });
    await act(async () => {
      vi.advanceTimersByTime(1000);
    });
    expect(mocks.saveFile).not.toHaveBeenCalled();
  });
});
