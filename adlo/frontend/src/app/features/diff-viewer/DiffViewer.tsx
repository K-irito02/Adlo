import { memo, useCallback, useMemo, useState } from 'react';
import type { Extension } from '@codemirror/state';
import type { DiffEditorRef, EditorRef } from '@stores/types';
import { HeavyPreviewGate } from '@components/HeavyPreviewGate';
import { formatBytes } from '@root/design-system/html';
import {
  confirmHeavyPreview,
  heavyConfirmKey,
  isHeavyPreviewConfirmed,
} from '@shared/heavyPreviewConfirm';
import type { PreviewDiffCollapsedRange } from './changePreviewDiffRanges';
import { SideBySideDiffViewer } from './SideBySideDiffViewer';
import { InlineDiffViewer } from './InlineDiffViewer';
import { HeavyDiffPanes } from './HeavyDiffPanes';
import { classifyDiffTier, heavyChangePreviewLength, profileDiffCost } from './diffCostTier';

export interface DiffViewerProps {
  original: string;
  modified: string;
  language?: string;
  theme?: 'light' | 'dark';
  locale?: string;
  sideBySide?: boolean;
  collapseUnchanged?: boolean;
  readOnly?: boolean;
  lineNumbers?: boolean;
  wordWrap?: boolean;
  fileKey?: string;
  /** 文件所属工作区；与 fileKey 一起构成重型确认记忆的键（缺省按空工作区）。 */
  workspaceId?: string;
  onMount?: (editor: DiffEditorRef | EditorRef) => void;
  /** readOnly=false 时修改侧（当前内容）的正文变化回调。 */
  onChange?: (value: string) => void;
  extensions?: Extension[];
  onCollapsedUnchangedRangesChange?: (ranges: PreviewDiffCollapsedRange[]) => void;
}

// 稳定空数组：默认参数写 `[]` 会每次渲染生成新引用，触发差异查看器重建。
const EMPTY_EXTENSIONS: Extension[] = [];

/**
 * 差异查看的入口：自己判档，自己决定画什么。
 *
 * - light / degraded：MergeView（两个 viewer 内部按档降级选项）；
 * - heavy 未确认：确认门（与文件预览共用组件，文案说明会走简化渲染）；
 * - heavy 已确认：plain 双栏 + 行号着色 + 未变更行折叠 + 双栏滚动同步。
 *
 * 调用方只给内容与身份（fileKey / workspaceId），不再各自判档或拼 plain 双栏；
 * 此前补丁评审与编辑器表面就是因为跳过了调用方判档，把上万行补丁直接送进 MergeView。
 */
export const DiffViewer = memo(function DiffViewer({
  original,
  modified,
  language = 'plaintext',
  theme = 'dark',
  locale = 'en-US',
  sideBySide = false,
  collapseUnchanged = true,
  readOnly = true,
  lineNumbers: lineNumbersEnabled = true,
  wordWrap = false,
  fileKey,
  workspaceId,
  onMount,
  onChange,
  extensions: extraExtensions = EMPTY_EXTENSIONS,
  onCollapsedUnchangedRangesChange,
}: DiffViewerProps) {
  const resolvedLocale = locale || 'en-US';
  const tier = useMemo(
    () => classifyDiffTier(profileDiffCost(original, modified)),
    [original, modified],
  );
  const heavy = tier === 'heavy';
  const [confirmTick, setConfirmTick] = useState<string | null>(null);
  // 确认记忆在模块级 Set 里：自己的确认用 state 触发重渲染，别处的确认按同一把键回读。
  const confirmed =
    fileKey !== undefined &&
    (confirmTick === heavyConfirmKey(workspaceId, fileKey) ||
      isHeavyPreviewConfirmed(workspaceId, fileKey));
  const handleConfirm = useCallback(() => {
    if (fileKey) {
      confirmHeavyPreview(workspaceId, fileKey);
      setConfirmTick(heavyConfirmKey(workspaceId, fileKey));
    }
  }, [workspaceId, fileKey]);

  if (heavy && !confirmed) {
    return (
      <HeavyPreviewGate
        name={fileKey ?? ''}
        sizeText={formatBytes(heavyChangePreviewLength(original, modified))}
        hintKey="heavyPreviewHintDiff"
        titleKey="heavyPreviewTitleDiff"
        onConfirm={handleConfirm}
      />
    );
  }

  if (heavy) {
    return (
      <HeavyDiffPanes
        original={original}
        modified={modified}
        theme={theme}
        lineNumbers={lineNumbersEnabled}
        wordWrap={wordWrap}
        fileKey={fileKey}
        onMount={onMount}
      />
    );
  }

  return sideBySide ? (
    <SideBySideDiffViewer
      original={original}
      modified={modified}
      language={language}
      theme={theme}
      locale={resolvedLocale}
      readOnly={readOnly}
      lineNumbersEnabled={lineNumbersEnabled}
      wordWrap={wordWrap}
      fileKey={fileKey}
      collapseUnchanged={collapseUnchanged}
      onMount={onMount}
      onChange={onChange}
      extraExtensions={extraExtensions}
      onCollapsedUnchangedRangesChange={onCollapsedUnchangedRangesChange}
    />
  ) : (
    <InlineDiffViewer
      original={original}
      modified={modified}
      language={language}
      theme={theme}
      locale={resolvedLocale}
      readOnly={readOnly}
      lineNumbersEnabled={lineNumbersEnabled}
      wordWrap={wordWrap}
      fileKey={fileKey}
      collapseUnchanged={collapseUnchanged}
      onMount={onMount}
      onChange={onChange}
      extraExtensions={extraExtensions}
      onCollapsedUnchangedRangesChange={onCollapsedUnchangedRangesChange}
    />
  );
});
