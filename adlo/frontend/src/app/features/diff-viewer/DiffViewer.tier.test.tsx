import { cleanup, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { HEAVY_LINE_SAMPLE, SMALL_DIFF_SAMPLE } from './DiffViewer.tier.testFixtures';

const sideBySideRendered = vi.fn();
const inlineRendered = vi.fn();
const heavyPanesRendered = vi.fn();

vi.mock('./SideBySideDiffViewer', () => ({
  SideBySideDiffViewer: () => {
    sideBySideRendered();
    return <div data-testid="side-by-side" />;
  },
}));
vi.mock('./InlineDiffViewer', () => ({
  InlineDiffViewer: () => {
    inlineRendered();
    return <div data-testid="inline" />;
  },
}));
vi.mock('./HeavyDiffPanes', () => ({
  HeavyDiffPanes: () => {
    heavyPanesRendered();
    return <div data-testid="heavy-panes" />;
  },
}));
vi.mock('@components/HeavyPreviewGate', () => ({
  HeavyPreviewGate: ({ onConfirm }: { onConfirm: () => void }) => (
    <button data-testid="heavy-gate" type="button" onClick={onConfirm}>
      gate
    </button>
  ),
}));

import { DiffViewer } from './DiffViewer';

afterEach(() => {
  cleanup();
  sideBySideRendered.mockClear();
  inlineRendered.mockClear();
  heavyPanesRendered.mockClear();
});

describe('DiffViewer 自行判档（06）', () => {
  it('light 内容走 MergeView：默认 inline，sideBySide 走双栏', () => {
    const { rerender } = render(<DiffViewer original="a" modified="b" fileKey="a.ts" />);
    expect(screen.getByTestId('inline')).toBeTruthy();

    rerender(<DiffViewer original="a" modified="b" sideBySide fileKey="a.ts" />);
    expect(screen.getByTestId('side-by-side')).toBeTruthy();
  });

  it('heavy 内容未确认时出确认门，不挂任何 MergeView', () => {
    render(
      <DiffViewer
        original={HEAVY_LINE_SAMPLE.base}
        modified={HEAVY_LINE_SAMPLE.current}
        fileKey="heavy-delete.ts"
        workspaceId="ws-1"
      />,
    );
    expect(screen.getByTestId('heavy-gate')).toBeTruthy();
    expect(inlineRendered).not.toHaveBeenCalled();
    expect(sideBySideRendered).not.toHaveBeenCalled();
  });

  it('确认后落到 plain 双栏；同一文件不再重复出确认门', () => {
    const { rerender } = render(
      <DiffViewer
        original={HEAVY_LINE_SAMPLE.base}
        modified={HEAVY_LINE_SAMPLE.current}
        fileKey="heavy-delete.ts"
        workspaceId="ws-1"
      />,
    );
    fireEvent.click(screen.getByTestId('heavy-gate'));
    expect(screen.getByTestId('heavy-panes')).toBeTruthy();

    rerender(
      <DiffViewer
        original={HEAVY_LINE_SAMPLE.base}
        modified={HEAVY_LINE_SAMPLE.current}
        fileKey="heavy-delete.ts"
        workspaceId="ws-1"
      />,
    );
    expect(screen.getByTestId('heavy-panes')).toBeTruthy();
    expect(screen.queryByTestId('heavy-gate')).toBeNull();
  });

  it('确认记忆按工作区隔离：同名路径在别的工区仍要重新确认', () => {
    render(
      <DiffViewer
        original={HEAVY_LINE_SAMPLE.base}
        modified={HEAVY_LINE_SAMPLE.current}
        fileKey="heavy-delete.ts"
        workspaceId="ws-2"
      />,
    );
    expect(screen.getByTestId('heavy-gate')).toBeTruthy();
  });

  it('小补丁在另一个文件键下仍是 light，不受重型确认记忆影响', () => {
    render(
      <DiffViewer
        original={SMALL_DIFF_SAMPLE.base}
        modified={SMALL_DIFF_SAMPLE.current}
        fileKey="small.ts"
        workspaceId="ws-1"
      />,
    );
    expect(screen.getByTestId('inline')).toBeTruthy();
  });
});
