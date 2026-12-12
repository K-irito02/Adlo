'use client';

import { memo, useEffect, useMemo, useState } from 'react';
import { createPortal } from 'react-dom';
import { cn } from '@/lib/utils';
import { useHeatmap } from './heatmap-context';
import {
  formatHeatmapYAxisLabel,
  getHeatmapDayLabels,
  type HeatmapYAxisLabelFormat,
  type HeatmapYAxisTickFilter,
  resolveHeatmapRowOpacity,
  shouldShowHeatmapYAxisTick,
} from './heatmap-utils';

export interface HeatmapYAxisProps {
  /** Additional class name for labels */
  className?: string;
  /** Which row ticks to display. Default: `"odd"` (Mon / Wed / Fri). */
  tickFilter?: HeatmapYAxisTickFilter;
  /** Label format — `"initial"` shows the first letter only (Mon → M). Default: `"full"`. */
  labelFormat?: HeatmapYAxisLabelFormat;
  /** Per-row label opacity — mirrors {@link HeatmapCells} `rowOpacity`. */
  rowOpacity?: number | readonly number[];
}

export const HeatmapYAxis = memo(function HeatmapYAxis({
  className,
  tickFilter = 'odd',
  labelFormat = 'full',
  rowOpacity,
}: HeatmapYAxisProps) {
  const { containerRef, margin, binHeight, gap, yScale, rowLabels, weekStartDay, height } =
    useHeatmap();
  const [mounted, setMounted] = useState(false);

  useEffect(() => {
    setMounted(true);
  }, []);

  /**
   * 标签行盒半高（`text-xs` 行高 16px，容器用 `translateY(-50%)` 垂直居中）。
   * 最后一行标签的中心若贴近 SVG 底边，标签下沿会超出图面 → 滚动容器出现
   * 纵向滚动条 → 内容宽被滚动条压缩 → 单元格尺寸重算（Git 可视化日历在
   * minBinSize 夹取边界上会来回抖动，2026-12-12 用户反馈）。把中心钳在
   * `height - 半高` 之内即可，视觉位移 1–2px，且不依赖 `overflow: hidden` 裁字。
   */
  const Y_AXIS_LABEL_HALF_PX = 8;

  const labels = useMemo(() => {
    const maxLabelCenter = Math.max(height - Y_AXIS_LABEL_HALF_PX, 0);
    const place = (row: number): number =>
      Math.min(margin.top + yScale(row) + (binHeight - gap) / 2, maxLabelCenter);

    if (rowLabels) {
      return rowLabels
        .map((label, row) => ({ row, label, y: place(row) }))
        .filter((tick) => shouldShowHeatmapYAxisTick(tick.row, tickFilter));
    }

    return getHeatmapDayLabels(weekStartDay)
      .map((label, row) => ({
        row,
        label: formatHeatmapYAxisLabel(label, labelFormat),
        y: place(row),
      }))
      .filter((tick) => shouldShowHeatmapYAxisTick(tick.row, tickFilter));
  }, [
    binHeight,
    gap,
    height,
    labelFormat,
    margin.top,
    rowLabels,
    tickFilter,
    weekStartDay,
    yScale,
  ]);

  const container = containerRef.current;
  if (!(mounted && container)) {
    return null;
  }

  return createPortal(
    labels.map((tick) => (
      <div
        className="pointer-events-none absolute"
        key={tick.row}
        data-testid="heatmap-y-axis-label"
        style={{
          top: tick.y,
          left: 4,
          width: Math.max(margin.left - 12, 0),
          display: 'flex',
          alignItems: 'center',
          justifyContent: 'flex-end',
          transform: 'translateY(-50%)',
          overflow: 'hidden',
        }}
      >
        <span
          className={cn('truncate text-chart-label text-xs', className)}
          style={{ opacity: resolveHeatmapRowOpacity(tick.row, rowOpacity) }}
          title={tick.label}
        >
          {tick.label}
        </span>
      </div>
    )),
    container,
  );
});

HeatmapYAxis.displayName = 'HeatmapYAxis';

export default HeatmapYAxis;
