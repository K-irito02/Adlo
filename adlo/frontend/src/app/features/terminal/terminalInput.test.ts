import { describe, expect, it } from 'vitest';
import { keyboardEventToPtyKey } from './terminalInput';

type KeyEventInitLike = Partial<KeyboardEvent> & {
  key: string;
  code?: string;
  keyCode?: number;
};

function keyEvent(init: KeyEventInitLike): KeyboardEvent {
  return {
    key: init.key,
    code: init.code ?? '',
    keyCode: init.keyCode ?? 0,
    ctrlKey: init.ctrlKey ?? false,
    shiftKey: init.shiftKey ?? false,
    altKey: init.altKey ?? false,
    metaKey: init.metaKey ?? false,
    repeat: init.repeat ?? false,
    isComposing: init.isComposing ?? false,
  } as KeyboardEvent;
}

describe('keyboardEventToPtyKey', () => {
  it('attaches Windows virtual-key metadata for win32-input-mode applications', () => {
    const input = keyboardEventToPtyKey(
      keyEvent({ key: 'ArrowLeft', code: 'ArrowLeft', keyCode: 37 }),
    );
    expect(input).toEqual({
      key: 'arrowleft',
      action: 'press',
      mods: [],
      win32: {
        virtualKey: 37,
        scanCode: 0,
        extended: true,
        hasUnicodeChar: false,
        unicodeChar: 0,
      },
    });
  });

  it('reports printable unicode characters and modifiers in win32 metadata', () => {
    const input = keyboardEventToPtyKey(keyEvent({ key: 'a', code: 'KeyA', keyCode: 65 }));
    expect(input).toMatchObject({
      key: 'a',
      action: 'press',
      text: 'a',
      unshiftedCodepoint: 97,
      win32: {
        virtualKey: 65,
        hasUnicodeChar: true,
        unicodeChar: 97,
      },
    });
    const ctrlV = keyboardEventToPtyKey(
      keyEvent({ key: 'v', code: 'KeyV', keyCode: 86, ctrlKey: true }),
    );
    expect(ctrlV).toMatchObject({
      key: 'v',
      mods: ['ctrl'],
      unshiftedCodepoint: 118,
      win32: { virtualKey: 86, hasUnicodeChar: false, unicodeChar: 0 },
    });
    expect(ctrlV?.text).toBeUndefined();
  });

  it('maps DOM repeat and keyup to repeat/release actions', () => {
    const repeated = keyboardEventToPtyKey(
      keyEvent({ key: 'ArrowUp', code: 'ArrowUp', keyCode: 38, repeat: true }),
    );
    expect(repeated?.action).toBe('repeat');
    const released = keyboardEventToPtyKey(
      keyEvent({ key: 'a', code: 'KeyA', keyCode: 65 }),
      'release',
    );
    expect(released?.action).toBe('release');
    expect(released?.win32).toMatchObject({
      virtualKey: 65,
      hasUnicodeChar: true,
      unicodeChar: 97,
    });
  });

  it('attaches win32 metadata only when the event has a virtual key code', () => {
    const withKeyCode = keyboardEventToPtyKey(keyEvent({ key: 'a', code: 'KeyA', keyCode: 65 }));
    expect(withKeyCode?.win32).toMatchObject({ virtualKey: 65 });
    const input = keyboardEventToPtyKey(keyEvent({ key: 'a', code: 'KeyA' }));
    expect(input?.win32).toBeUndefined();
  });
});
