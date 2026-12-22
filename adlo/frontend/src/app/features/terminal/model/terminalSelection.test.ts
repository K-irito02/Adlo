import { describe, it, expect } from 'vitest';
import { TerminalScreen } from './terminalScreen';
import {
  cellFromClientPoint,
  clampSelectionPoint,
  lineSelectionAt,
  linkAtCell,
  normalizeSelection,
  selectionRowRange,
  selectionText,
  wordSelectionAt,
} from './terminalSelection';
import type { TerminalRenderFrame } from '@shared/ipc/terminal-protocol';

function makeScreen(lines: string[], cols = 20, rows = 3): TerminalScreen {
  const frame: TerminalRenderFrame = {
    sessionId: 's1',
    full: true,
    cols,
    rows,
    dirty: 2,
    cursor: {
      viewportX: 0,
      viewportY: 0,
      viewportHasValue: true,
      wideTail: false,
      visible: true,
      blinking: false,
      passwordInput: false,
      style: 'block',
    },
    colors: {
      background: { r: 0, g: 0, b: 0 },
      foreground: { r: 255, g: 255, b: 255 },
      cursor: { r: 255, g: 255, b: 0 },
      cursorHasValue: true,
    },
    rowsData: lines.map((line, y) => ({
      y,
      dirty: true,
      cells: Array.from({ length: cols }, (_, x) => ({
        text: line[x] ?? '',
        flags: 0,
        fg: { r: 255, g: 255, b: 255 },
        bg: { r: 0, g: 0, b: 0 },
        selected: false,
      })),
    })),
    images: [],
    imagePlacementsGeneration: 0,
  };
  const screen = new TerminalScreen(cols, rows);
  screen.applyFrame(frame);
  return screen;
}

describe('terminalSelection', () => {
  it('normalizes reversed selections and clamps points', () => {
    expect(
      normalizeSelection({
        start: { row: 2, col: 5 },
        end: { row: 1, col: 3 },
      }),
    ).toEqual({ start: { row: 1, col: 3 }, end: { row: 2, col: 5 } });
    expect(clampSelectionPoint({ row: -2, col: 99 }, 20, 3)).toEqual({ row: 0, col: 19 });
  });

  it('computes per-row selection ranges including multi-line spans', () => {
    const selection = {
      start: { row: 0, col: 4 },
      end: { row: 2, col: 3 },
    };
    expect(selectionRowRange(selection, 0, 20)).toEqual({ start: 4, end: 19 });
    expect(selectionRowRange(selection, 1, 20)).toEqual({ start: 0, end: 19 });
    expect(selectionRowRange(selection, 2, 20)).toEqual({ start: 0, end: 3 });
    expect(selectionRowRange(selection, 3, 20)).toBeNull();
  });

  it('selects words and full lines', () => {
    const screen = makeScreen(['hello world foo', 'second line', 'third'], 20, 3);
    expect(wordSelectionAt(screen, 0, 7)).toEqual({
      start: { row: 0, col: 6 },
      end: { row: 0, col: 10 },
    });
    expect(lineSelectionAt(screen, 1, 19)).toEqual({
      start: { row: 1, col: 0 },
      end: { row: 1, col: 19 },
    });
  });

  it('extracts selection text with trimmed line endings', () => {
    const screen = makeScreen(['hello world', 'second line', 'third'], 20, 3);
    expect(
      selectionText(screen, {
        start: { row: 0, col: 6 },
        end: { row: 1, col: 5 },
      }),
    ).toBe('world\nsecond');
  });

  it('detects clickable URLs within a row', () => {
    const screen = makeScreen(['see https://example.com/a now', '', ''], 40, 3);
    expect(linkAtCell(screen, 0, 6)?.url).toBe('https://example.com/a');
    expect(linkAtCell(screen, 0, 2)).toBeNull();
    expect(linkAtCell(screen, 1, 0)).toBeNull();
  });

  it('detects clickable URLs ending at the last column of a row', () => {
    const url = 'https://example.com';
    const screen = makeScreen([url, '', ''], url.length, 3);
    expect(linkAtCell(screen, 0, url.length - 1)?.url).toBe(url);
  });

  it('maps client coordinates to clamped cells', () => {
    const point = cellFromClientPoint(53, 35, { left: 8, top: 8, width: 800, height: 400 }, 8, 16);
    expect(point).toEqual({ col: 5, row: 1 });
  });
});
