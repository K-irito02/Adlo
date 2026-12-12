export { DiffViewer, type DiffViewerProps } from './DiffViewer';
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
export { computeHeavyLineChanges, type HeavyLineChanges } from './heavyLineDiff';
export { computeCollapsedUnchangedRanges, type CollapsedLineRange } from './heavyLineDiff';
