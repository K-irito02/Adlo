import React, { Suspense, useCallback, useEffect, useMemo, useRef, useState } from 'react';
import type { DiffEditorRef, EditorRef } from '@stores/types';
import { CodeEditor } from '../editor';
import { ChunkLoadingFallback } from '@components/LazyComponents';
import {
  computeCollapsedUnchangedRangePairs,
  computeHeavyLineChanges,
  type CollapsedLineRange,
  type CollapsedLineRangePair,
  type HeavyLineChanges,
} from './heavyLineDiff';
import { createScrollSync } from './scrollSync';

export interface HeavyDiffPanesProps {
  original: string;
  modified: string;
  theme: 'light' | 'dark';
  lineNumbers: boolean;
  wordWrap: boolean;
  fileKey?: string;
  /** 每个 pane 挂载后回调（变更面板用它接入大纲/粘贴上下文）。 */
  onMount?: (editor: DiffEditorRef | EditorRef) => void;
}

/**
 * 重型差异的 plain 双栏（方案A-2）。
 *
 * 为什么住在这里：行号着色、未变更行折叠与双栏滚动同步都是"重型差异怎么画"的
 * 实现细节，不是调用方的义务。三处调用点只给内容，确认门之后自动落到这里，
 * 不再各自拼一份 plain 双栏。
 */
export const HeavyDiffPanes = React.memo(function HeavyDiffPanes({
  original,
  modified,
  theme,
  lineNumbers,
  wordWrap,
  fileKey,
  onMount,
}: HeavyDiffPanesProps) {
  const panes = useMemo(() => {
    const list: ('base' | 'current')[] = [];
    if (original.length > 0) {
      list.push('base');
    }
    if (modified.length > 0) {
      list.push('current');
    }
    return list;
  }, [original, modified]);

  const [heavyLineChanges, setHeavyLineChanges] = useState<HeavyLineChanges | null>(null);
  const [heavyCollapsedRanges, setHeavyCollapsedRanges] = useState<CollapsedLineRangePair[] | null>(
    null,
  );
  const [editorMountVersion, setEditorMountVersion] = useState(0);
  const baseEditorRef = useRef<EditorRef | null>(null);
  const currentEditorRef = useRef<EditorRef | null>(null);

  // 行号着色与折叠范围首帧后计算，避免阻塞确认门撤下的那一帧。
  useEffect(() => {
    let cancelled = false;
    const timer = setTimeout(() => {
      const next = computeHeavyLineChanges(original, modified);
      if (cancelled) {
        return;
      }
      setHeavyLineChanges(next);
      setHeavyCollapsedRanges(next ? computeCollapsedUnchangedRangePairs(next) : null);
    }, 0);
    return () => {
      cancelled = true;
      clearTimeout(timer);
    };
  }, [original, modified]);

  const expandCollapsedRange = useCallback(
    (pane: 'base' | 'current', range: CollapsedLineRange) => {
      setHeavyCollapsedRanges((prev) => {
        if (!prev) {
          return prev;
        }
        const index = prev.findIndex((pair) => {
          const side = pair[pane];
          return side !== null && side.fromLine === range.fromLine && side.toLine === range.toLine;
        });
        if (index < 0) {
          return prev;
        }
        // 同一段未变更行在两侧成对折叠：展开一侧即展开另一侧。
        return prev.filter((_, pairIndex) => pairIndex !== index);
      });
    },
    [],
  );

  const expandBaseRange = useCallback(
    (range: CollapsedLineRange) => expandCollapsedRange('base', range),
    [expandCollapsedRange],
  );
  const expandCurrentRange = useCallback(
    (range: CollapsedLineRange) => expandCollapsedRange('current', range),
    [expandCollapsedRange],
  );

  // 双栏滚动同步：编辑器实例挂载后按 DOM scroller 绑定，重挂时重绑。
  useEffect(() => {
    const baseScroller = baseEditorRef.current?.getDomNode?.()?.querySelector('.cm-scroller');
    const currentScroller = currentEditorRef.current?.getDomNode?.()?.querySelector('.cm-scroller');
    if (!(baseScroller instanceof HTMLElement) || !(currentScroller instanceof HTMLElement)) {
      return;
    }
    const controller = createScrollSync(baseScroller, currentScroller);
    controller.attach();
    return () => controller.detach();
  }, [editorMountVersion]);

  const baseLineNumberHighlights = useMemo(
    () =>
      heavyLineChanges
        ? [{ lines: heavyLineChanges.removed, className: 'adl-cm-line-number--removed' }]
        : undefined,
    [heavyLineChanges],
  );
  const currentLineNumberHighlights = useMemo(
    () =>
      heavyLineChanges
        ? [{ lines: heavyLineChanges.added, className: 'adl-cm-line-number--added' }]
        : undefined,
    [heavyLineChanges],
  );

  const handleMount = useCallback(
    (pane: 'base' | 'current', editor: DiffEditorRef | EditorRef) => {
      if (pane === 'base') {
        baseEditorRef.current = editor as EditorRef;
      } else {
        currentEditorRef.current = editor as EditorRef;
      }
      setEditorMountVersion((version) => version + 1);
      onMount?.(editor);
    },
    [onMount],
  );

  return (
    <div
      style={{
        display: 'flex',
        flexDirection: panes.length > 1 ? 'row' : 'column',
        height: '100%',
        width: '100%',
      }}
      data-testid="heavy-diff-panes"
    >
      {panes.map((pane) => (
        <div
          key={pane}
          style={
            panes.length > 1 ? { flex: '1 1 0', minWidth: 0, height: '100%' } : { height: '100%' }
          }
        >
          <Suspense fallback={<ChunkLoadingFallback />}>
            <CodeEditor
              value={pane === 'base' ? original : modified}
              language="plaintext"
              theme={theme}
              readOnly={true}
              lineNumbers={lineNumbers}
              wordWrap={wordWrap}
              onMount={(editor) => handleMount(pane, editor)}
              fileKey={`${fileKey ?? 'diff'}#${pane}`}
              lineNumberHighlights={
                pane === 'base' ? baseLineNumberHighlights : currentLineNumberHighlights
              }
              collapsedLineRanges={
                pane === 'base'
                  ? heavyCollapsedRanges?.flatMap((pair) => pair.base ?? [])
                  : heavyCollapsedRanges?.flatMap((pair) => pair.current ?? [])
              }
              onExpandCollapsedRange={pane === 'base' ? expandBaseRange : expandCurrentRange}
            />
          </Suspense>
        </div>
      ))}
    </div>
  );
});
