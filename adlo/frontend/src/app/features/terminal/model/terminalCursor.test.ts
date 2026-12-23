import { describe, expect, it } from 'vitest';
import type { TerminalCursor } from '@shared/ipc/terminal-protocol';
import { resolveTerminalCursor } from './terminalCursor';

const baseCursor: TerminalCursor = {
  viewportX: 3,
  viewportY: 1,
  viewportHasValue: true,
  wideTail: false,
  visible: true,
  blinking: true,
  passwordInput: false,
  style: 'block',
};

describe('resolveTerminalCursor', () => {
  it('unfocused terminal shows static hollow block regardless of blink phase', () => {
    expect(resolveTerminalCursor(baseCursor, { focused: false, blinkVisible: true })).toMatchObject(
      { visible: true, style: 'block-hollow' },
    );
    expect(
      resolveTerminalCursor(baseCursor, { focused: false, blinkVisible: false }),
    ).toMatchObject({ visible: true, style: 'block-hollow' });
    // 失焦时即便终端请求的是 bar 也显示空心块（Ghostty 行为）
    expect(
      resolveTerminalCursor(
        { ...baseCursor, style: 'bar' },
        { focused: false, blinkVisible: false },
      ),
    ).toMatchObject({ visible: true, style: 'block-hollow' });
  });

  it('focused blinking cursor hides on blink-off phase and keeps style on blink-on', () => {
    expect(resolveTerminalCursor(baseCursor, { focused: true, blinkVisible: false })).toMatchObject(
      { visible: false, style: 'block' },
    );
    expect(resolveTerminalCursor(baseCursor, { focused: true, blinkVisible: true })).toMatchObject({
      visible: true,
      style: 'block',
    });
    expect(
      resolveTerminalCursor(
        { ...baseCursor, style: 'underline' },
        { focused: true, blinkVisible: true },
      ),
    ).toMatchObject({ visible: true, style: 'underline' });
  });

  it('focused steady cursor never blinks off', () => {
    expect(
      resolveTerminalCursor(
        { ...baseCursor, blinking: false },
        { focused: true, blinkVisible: false },
      ),
    ).toMatchObject({ visible: true, style: 'block' });
  });

  it('respects explicit cursor hidden and missing viewport position', () => {
    const hidden = { ...baseCursor, visible: false };
    expect(resolveTerminalCursor(hidden, { focused: false, blinkVisible: true }).visible).toBe(
      false,
    );
    const offscreen = { ...baseCursor, viewportHasValue: false };
    expect(resolveTerminalCursor(offscreen, { focused: false, blinkVisible: true })).toBe(
      offscreen,
    );
  });

  it('hides the canvas cursor during preedit so the preedit caret can sit at composition end', () => {
    expect(
      resolveTerminalCursor(
        { ...baseCursor, visible: false, style: 'bar' },
        { focused: false, blinkVisible: false, preedit: true },
      ),
    ).toMatchObject({ visible: false, style: 'bar' });
    expect(
      resolveTerminalCursor(baseCursor, { focused: true, blinkVisible: true, preedit: true }),
    ).toMatchObject({ visible: false });
  });
});
