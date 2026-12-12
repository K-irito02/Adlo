import { describe, it, expect, vi } from 'vitest';
import { render } from '@testing-library/react';
import React from 'react';
import { HeatmapChart } from './heatmap-chart';
import { HeatmapYAxis } from './heatmap-y-axis';
import type { HeatmapColumn } from './heatmap-context';

vi.mock('motion/react', () => ({
  motion: new Proxy(
    {},
    {
      get: (_t: never, tag: string) =>
        function MotionTag({ children, ...rest }: Record<string, unknown>) {
          return React.createElement(
            tag === 'default' ? 'div' : tag,
            { className: rest.className as string, key: rest.key as string },
            children as React.ReactNode,
          );
        },
    },
  ),
  animate: () => ({ stop: () => {}, then: () => Promise.resolve(), cancel: () => {} }),
  useMotionValue: <T,>(v: T) => ({
    get: () => v,
    set: () => {},
    stop: () => {},
    on: () => () => {},
  }),
  useTransform: () => ({ get: () => 0, set: () => {}, stop: () => {} }),
  useSpring: (v: unknown) => ({
    get: () => (typeof v === 'number' ? v : 0),
    set: () => {},
    stop: () => {},
  }),
  useReducedMotion: () => true,
}));

vi.mock('@i18n/useTCopy', () => ({
  useTCopy: () => ({ t: {} as Record<string, string>, locale: 'en-US', formatT: vi.fn() }),
}));

vi.mock('@visx/responsive', () => ({
  ParentSize: ({
    children,
  }: {
    children: (args: { width: number; height: number }) => React.ReactNode;
  }) => children({ width: 600, height: 200 }),
}));

function createMockData(columns: number, rows: number): HeatmapColumn[] {
  const data: HeatmapColumn[] = [];
  for (let c = 0; c < columns; c += 1) {
    const bins = [];
    for (let r = 0; r < rows; r += 1) {
      bins.push({ count: (c + r) % 10, bin: r });
    }
    data.push({ bin: c, bins });
  }
  return data;
}

describe('HeatmapYAxis label overflow', () => {
  /**
   * 回归（用户反馈 2026-12-12）：提交日历热力图的最后一行（周六）标签中心落在
   * SVG 底边附近时，`translateY(-50%)` 让标签下沿超出图面 2px；滚动容器因此出现
   * 纵向滚动条，内容宽被压缩 10px，单元格尺寸在 minBinSize 夹取边界上来回翻转，
   * 表现为热力图持续跳动。标签中心必须钳在 `height - 半高` 之内。
   */
  it('keeps the last day label inside the chart box (no scrollable overflow)', () => {
    const margin = { top: 24, right: 16, bottom: 0, left: 40 };
    const { container } = render(
      <HeatmapChart data={createMockData(53, 7)} animationDuration={0} binSize={10} margin={margin}>
        <HeatmapYAxis tickFilter="even" labelFormat="full" />
      </HeatmapChart>,
    );

    // 图高 = margin.top + 7 × 10 + margin.bottom = 94。
    const chartHeight = margin.top + 7 * 10 + margin.bottom;
    const labels = Array.from(
      container.querySelectorAll('[data-testid="heatmap-y-axis-label"]'),
    ) as HTMLElement[];
    expect(labels.length).toBe(4);

    const numericTop = (label: HTMLElement) => Number.parseFloat(label.style.top);
    const last = labels[labels.length - 1]!;
    // 半高 8px：中心钳到 86 → 标签下沿正好 94，不再溢出。
    expect(numericTop(last)).toBeLessThanOrEqual(chartHeight - 8);
    for (const label of labels) {
      expect(numericTop(label) + 8).toBeLessThanOrEqual(chartHeight);
    }
    // 非末行仍保持居中对齐（不整体上移）。
    expect(numericTop(labels[0]!)).toBe(28);
  });
});
