import { describe, expect, it } from 'vitest';
import { TerminalScreen } from './terminalScreen';
import type { TerminalRenderFrame } from '@shared/ipc/terminal-protocol';

function frame(overrides: Partial<TerminalRenderFrame> = {}): TerminalRenderFrame {
  return {
    sessionId: 's1',
    full: true,
    cols: 4,
    rows: 2,
    dirty: 2,
    cursor: {
      viewportX: 1,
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
      palette: Array.from({ length: 256 }, (_, i) => ({ r: i, g: i, b: i })),
    },
    rowsData: [
      {
        y: 0,
        dirty: true,
        cells: [
          {
            text: '中',
            flags: 0,
            fg: { r: 255, g: 255, b: 255 },
            bg: { r: 0, g: 0, b: 0 },
            selected: false,
          },
          {
            text: '',
            flags: 0,
            fg: { r: 255, g: 255, b: 255 },
            bg: { r: 0, g: 0, b: 0 },
            selected: false,
          },
          {
            text: 'a',
            flags: 1,
            fg: { r: 1, g: 2, b: 3 },
            bg: { r: 0, g: 0, b: 0 },
            selected: true,
          },
        ],
      },
    ],
    images: [],
    imagePlacementsGeneration: 0,
    ...overrides,
  };
}

describe('TerminalScreen', () => {
  it('applies full frame and exposes row text/cursor/palette', () => {
    const screen = new TerminalScreen();
    screen.applyFrame(frame());
    expect(screen.cols).toBe(4);
    expect(screen.rows).toBe(2);
    expect(screen.rowText(0)).toBe('中 a');
    expect(screen.rowText(1)).toBe('');
    expect(screen.cursor.viewportX).toBe(1);
    expect(screen.colors.palette).toHaveLength(256);
    expect(screen.rowsData[0].cells).toHaveLength(4);
    expect(screen.revision).toBe(1);
  });

  it('applies partial dirty-row frame without clearing other rows', () => {
    const screen = new TerminalScreen();
    screen.applyFrame(frame());
    const partial = frame({
      full: false,
      dirty: 1,
      rowsData: [
        {
          y: 1,
          dirty: true,
          cells: [
            {
              text: 'X',
              flags: 0,
              fg: { r: 255, g: 255, b: 255 },
              bg: { r: 0, g: 0, b: 0 },
              selected: false,
            },
          ],
        },
      ],
      colors: {
        background: { r: 0, g: 0, b: 0 },
        foreground: { r: 255, g: 255, b: 255 },
        cursor: { r: 255, g: 255, b: 0 },
        cursorHasValue: true,
      },
    });
    screen.applyFrame(partial);
    expect(screen.rowText(0)).toBe('中 a');
    expect(screen.rowText(1)).toBe('X');
    expect(screen.colors.palette).toHaveLength(256);
    expect(screen.dirtyRows).toEqual([1]);
    expect(screen.revision).toBe(2);
  });

  it('resets grid when dimensions change', () => {
    const screen = new TerminalScreen();
    screen.applyFrame(frame());
    screen.applyFrame(frame({ cols: 3, rows: 1, rowsData: [] }));
    expect(screen.cols).toBe(3);
    expect(screen.rows).toBe(1);
    expect(screen.rowsData).toHaveLength(1);
    expect(screen.rowText(0)).toBe('');
  });
});
