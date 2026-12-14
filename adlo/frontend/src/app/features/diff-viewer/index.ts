export { DiffViewer, type DiffViewerProps } from './DiffViewer';
export { HeavyDiffPanes, type HeavyDiffPanesProps } from './HeavyDiffPanes';
export {
  classifyDiffTier,
  getHeavyPreviewPanes,
  heavyChangePreviewLength,
  profileDiffCost,
  shouldSkipChangeOutline,
  TEXT_HEAVY_PREVIEW_CHARS,
  type DiffCostProfile,
  type DiffCostTier,
  type HeavyPreviewPane,
} from './diffCostTier';
export { buildCollapsedUnchangedRanges } from './diffViewerUtils';
export { createScrollSync, type ScrollBox } from './scrollSync';

export type {
  PreviewDiffRange,
  PreviewDiffVisualTone,
  PreviewDiffVisualRange,
  PreviewDiffCollapsedRange,
} from './changePreviewDiffRanges';

export {
  computePreviewDiffRanges,
  computePreviewDiffVisualRanges,
} from './changePreviewDiffRanges';
export {
  computeHeavyLineChanges,
  computeCollapsedUnchangedRangePairs,
  type HeavyLineChanges,
  type UnchangedLineRun,
  type CollapsedLineRange,
  type CollapsedLineRangePair,
} from './heavyLineDiff';
