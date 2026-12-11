import { beforeEach, describe, expect, it } from 'vitest';
import { act, renderHook } from '@testing-library/react';
import { expectPersistsAcrossRestart, stubStorage } from '@stores/persisted/__tests__/helpers';
import { useAppStore } from '@stores/slicedStore';
import { hydrateAll } from '@stores/persisted/hydrate';
import { useChangesEditorOptions, useEditorOptions } from '../useEditorOptions';

describe('files panel editor options persistence', () => {
  beforeEach(() => {
    stubStorage();
  });

  it('word-wrap-toggle-persists-across-restart', () => {
    expectPersistsAcrossRestart(
      'adl:files.wordWrap',
      (value) => useAppStore.getState().setFilesWordWrap(value),
      () => hydrateAll().patch.filesWordWrap,
      true,
    );
  });

  it('line-numbers-toggle-persists-across-restart', () => {
    expectPersistsAcrossRestart(
      'adl:files.lineNumbers',
      (value) => useAppStore.getState().setFilesLineNumbers(value),
      () => hydrateAll().patch.filesLineNumbers,
      false,
    );
  });

  it('hook-reads-restored-values', () => {
    useAppStore.setState({ filesWordWrap: true, filesLineNumbers: false });
    const { result } = renderHook(() => useEditorOptions());
    expect(result.current.wordWrapEnabled).toBe(true);
    expect(result.current.lineNumbersEnabled).toBe(false);
  });

  it('changes-hook-uses-changes-keys', () => {
    // 变更面板（PatchReviewSection）必须继续读 adl:changes.*，不能被文件面板的键带动。
    useAppStore.setState({
      filesWordWrap: true,
      filesLineNumbers: false,
      changesWordWrap: false,
      changesLineNumbers: true,
    });
    const files = renderHook(() => useEditorOptions()).result;
    const changes = renderHook(() => useChangesEditorOptions()).result;
    expect(files.current.wordWrapEnabled).toBe(true);
    expect(files.current.lineNumbersEnabled).toBe(false);
    expect(changes.current.wordWrapEnabled).toBe(false);
    expect(changes.current.lineNumbersEnabled).toBe(true);
    act(() => changes.current.setWordWrapEnabled(true));
    expect(useAppStore.getState().changesWordWrap).toBe(true);
    expect(useAppStore.getState().filesWordWrap).toBe(true);
  });

  it('hook-toggles-via-persisted-store', () => {
    // 不依赖上一条用例留下的 store 值：把字段显式复位到默认，再验证 toggle 只经 store 生效。
    useAppStore.setState({ filesWordWrap: false, filesLineNumbers: true });
    const { result } = renderHook(() => useEditorOptions());
    act(() => result.current.setWordWrapEnabled(true));
    act(() => result.current.setLineNumbersEnabled(false));
    expect(useAppStore.getState().filesWordWrap).toBe(true);
    expect(useAppStore.getState().filesLineNumbers).toBe(false);
  });
});
