import { describe, expect, it } from 'vitest';
import { resolveTerminalSplitShortcut } from '../useTerminalSplitShortcuts';

function keydown(init: KeyboardEventInit): KeyboardEvent {
  return new KeyboardEvent('keydown', init);
}

function keydownOn(target: Element, init: KeyboardEventInit): KeyboardEvent {
  const event = keydown(init);
  Object.defineProperty(event, 'target', { value: target });
  return event;
}

describe('resolveTerminalSplitShortcut', () => {
  it('resolves the four default Alt+Shift+Arrow bindings', () => {
    expect(
      resolveTerminalSplitShortcut(keydown({ key: 'ArrowUp', altKey: true, shiftKey: true }), {}),
    ).toBe('up');
    expect(
      resolveTerminalSplitShortcut(keydown({ key: 'ArrowDown', altKey: true, shiftKey: true }), {}),
    ).toBe('down');
    expect(
      resolveTerminalSplitShortcut(keydown({ key: 'ArrowLeft', altKey: true, shiftKey: true }), {}),
    ).toBe('left');
    expect(
      resolveTerminalSplitShortcut(
        keydown({ key: 'ArrowRight', altKey: true, shiftKey: true }),
        {},
      ),
    ).toBe('right');
  });

  it('returns null for other combinations and ignores composing / AltGraph events', () => {
    expect(resolveTerminalSplitShortcut(keydown({ key: 'ArrowUp', altKey: true }), {})).toBeNull();
    expect(
      resolveTerminalSplitShortcut(keydown({ key: 'ArrowUp', ctrlKey: true, shiftKey: true }), {}),
    ).toBeNull();
    expect(
      resolveTerminalSplitShortcut(
        keydown({ key: 'ArrowUp', altKey: true, shiftKey: true, isComposing: true }),
        {},
      ),
    ).toBeNull();
    const altGraph = keydown({ key: 'ArrowUp', altKey: true, shiftKey: true });
    Object.defineProperty(altGraph, 'getModifierState', {
      value: (key: string) => key === 'AltGraph',
    });
    expect(resolveTerminalSplitShortcut(altGraph, {})).toBeNull();
  });

  it('respects user overrides and cleared (none) bindings', () => {
    expect(
      resolveTerminalSplitShortcut(keydown({ key: 'ArrowUp', altKey: true, shiftKey: true }), {
        'terminal.split-up': 'none',
      }),
    ).toBeNull();
    expect(
      resolveTerminalSplitShortcut(keydown({ key: 'u', altKey: true, shiftKey: true }), {
        'terminal.split-up': 'alt+shift+u',
      }),
    ).toBe('up');
  });

  it('does not intercept editable targets inside the panel, but allows the terminal hidden input', () => {
    const init: KeyboardEventInit = { key: 'ArrowUp', altKey: true, shiftKey: true };
    const input = document.createElement('input');
    input.className = 'adl-layout-card__label-input';
    expect(resolveTerminalSplitShortcut(keydownOn(input, init), {})).toBeNull();

    const textarea = document.createElement('textarea');
    expect(resolveTerminalSplitShortcut(keydownOn(textarea, init), {})).toBeNull();

    const select = document.createElement('select');
    expect(resolveTerminalSplitShortcut(keydownOn(select, init), {})).toBeNull();

    const editable = document.createElement('div');
    editable.setAttribute('contenteditable', 'true');
    const nested = document.createElement('span');
    editable.appendChild(nested);
    expect(resolveTerminalSplitShortcut(keydownOn(nested, init), {})).toBeNull();

    const editor = document.createElement('div');
    editor.className = 'cm-editor';
    const editorChild = document.createElement('div');
    editor.appendChild(editorChild);
    expect(resolveTerminalSplitShortcut(keydownOn(editorChild, init), {})).toBeNull();

    const terminalInput = document.createElement('textarea');
    terminalInput.dataset.terminalInput = 'true';
    expect(resolveTerminalSplitShortcut(keydownOn(terminalInput, init), {})).toBe('up');
  });
});
