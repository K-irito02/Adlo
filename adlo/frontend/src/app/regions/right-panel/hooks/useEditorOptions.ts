import { useCallback, useMemo } from 'react';
import { useAppStore } from '@stores/slicedStore';

interface EditorOptionsConfig {
  readOnly: boolean;
  lineNumbersEnabled: boolean;
  wordWrapEnabled: boolean;
}

function buildEditorOptions(options: EditorOptionsConfig) {
  return {
    readOnly: options.readOnly,
    lineNumbers: options.lineNumbersEnabled,
    wordWrap: options.wordWrapEnabled,
  };
}

interface UseEditorOptionsResult {
  wordWrapEnabled: boolean;
  setWordWrapEnabled: (value: boolean | ((prev: boolean) => boolean)) => void;
  lineNumbersEnabled: boolean;
  setLineNumbersEnabled: (value: boolean | ((prev: boolean) => boolean)) => void;
  standardOptions: ReturnType<typeof buildEditorOptions>;
  diffOptions: ReturnType<typeof buildEditorOptions>;
}

/**
 * 两个面板共用同一套编辑器选项形状，但持久化键必须彼此独立：文件面板用
 * `adl:files.*`，变更面板用 `adl:changes.*`。这里只组装形状，不决定读哪份 store。
 */
function useBuildEditorOptionsResult(
  wordWrapEnabled: boolean,
  lineNumbersEnabled: boolean,
  setWordWrap: (enabled: boolean) => void,
  setLineNumbers: (enabled: boolean) => void,
): UseEditorOptionsResult {
  const setWordWrapEnabled = useCallback(
    (value: boolean | ((prev: boolean) => boolean)) => {
      const next = typeof value === 'function' ? value(wordWrapEnabled) : value;
      setWordWrap(next);
    },
    [wordWrapEnabled, setWordWrap],
  );
  const setLineNumbersEnabled = useCallback(
    (value: boolean | ((prev: boolean) => boolean)) => {
      const next = typeof value === 'function' ? value(lineNumbersEnabled) : value;
      setLineNumbers(next);
    },
    [lineNumbersEnabled, setLineNumbers],
  );

  const standardOptions = useMemo(
    () =>
      buildEditorOptions({
        readOnly: false,
        lineNumbersEnabled,
        wordWrapEnabled,
      }),
    [lineNumbersEnabled, wordWrapEnabled],
  );

  const diffOptions = useMemo(
    () =>
      buildEditorOptions({
        readOnly: true,
        lineNumbersEnabled,
        wordWrapEnabled,
      }),
    [lineNumbersEnabled, wordWrapEnabled],
  );

  return useMemo(
    () => ({
      wordWrapEnabled,
      setWordWrapEnabled,
      lineNumbersEnabled,
      setLineNumbersEnabled,
      standardOptions,
      diffOptions,
    }),
    [
      wordWrapEnabled,
      lineNumbersEnabled,
      setWordWrapEnabled,
      setLineNumbersEnabled,
      standardOptions,
      diffOptions,
    ],
  );
}

/** 文件面板「更多操作」的行号 / 自动换行：重启后保留用户选择。 */
function useEditorOptions(): UseEditorOptionsResult {
  const wordWrapEnabled = useAppStore((s) => s.filesWordWrap);
  const lineNumbersEnabled = useAppStore((s) => s.filesLineNumbers);
  const setWordWrap = useAppStore((s) => s.setFilesWordWrap);
  const setLineNumbers = useAppStore((s) => s.setFilesLineNumbers);
  return useBuildEditorOptionsResult(
    wordWrapEnabled,
    lineNumbersEnabled,
    setWordWrap,
    setLineNumbers,
  );
}

/** 变更面板的 diff 开关：继续走 `adl:changes.*`，与文件面板互不影响。 */
function useChangesEditorOptions(): UseEditorOptionsResult {
  const wordWrapEnabled = useAppStore((s) => s.changesWordWrap);
  const lineNumbersEnabled = useAppStore((s) => s.changesLineNumbers);
  const setWordWrap = useAppStore((s) => s.setChangesWordWrap);
  const setLineNumbers = useAppStore((s) => s.setChangesLineNumbers);
  return useBuildEditorOptionsResult(
    wordWrapEnabled,
    lineNumbersEnabled,
    setWordWrap,
    setLineNumbers,
  );
}

export type { UseEditorOptionsResult };
export { useEditorOptions, useChangesEditorOptions };
