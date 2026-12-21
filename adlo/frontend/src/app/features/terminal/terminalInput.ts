import type { TerminalTransportKeyInput } from './terminalTransport';

const PUNCTUATION_KEY_NAMES: Record<string, string> = {
  ' ': 'space',
  '-': 'minus',
  '=': 'equal',
  '[': 'bracketleft',
  ']': 'bracketright',
  '\\': 'backslash',
  ';': 'semicolon',
  "'": 'quote',
  ',': 'comma',
  '.': 'period',
  '/': 'slash',
  '`': 'backquote',
};

const SPECIAL_KEY_NAMES: Record<string, string> = {
  Enter: 'enter',
  Tab: 'tab',
  Backspace: 'backspace',
  Delete: 'delete',
  Insert: 'insert',
  Home: 'home',
  End: 'end',
  PageUp: 'pageup',
  PageDown: 'pagedown',
  Escape: 'escape',
  ArrowUp: 'arrowup',
  ArrowDown: 'arrowdown',
  ArrowLeft: 'arrowleft',
  ArrowRight: 'arrowright',
};

function keyNameFromKeyboardEvent(event: KeyboardEvent): string | undefined {
  if (SPECIAL_KEY_NAMES[event.key]) {
    return SPECIAL_KEY_NAMES[event.key];
  }
  if (/^F([1-9]|1[0-9]|2[0-4])$/.test(event.key)) {
    return event.key.toLowerCase();
  }
  if (event.key.length === 1) {
    const lower = event.key.toLowerCase();
    if (/^[a-z0-9]$/.test(lower)) {
      return lower;
    }
    return PUNCTUATION_KEY_NAMES[event.key];
  }
  const code = event.code;
  if (code.startsWith('Key')) {
    return code.slice(3).toLowerCase();
  }
  if (code.startsWith('Digit')) {
    return code.slice(5);
  }
  if (code.startsWith('Numpad')) {
    return code.toLowerCase();
  }
  return undefined;
}

export function keyboardEventToPtyKey(event: KeyboardEvent): TerminalTransportKeyInput | null {
  if (event.isComposing) {
    return null;
  }
  const key = keyNameFromKeyboardEvent(event);
  if (!key) {
    return null;
  }
  const mods: string[] = [];
  if (event.ctrlKey) {
    mods.push('ctrl');
  }
  if (event.shiftKey) {
    mods.push('shift');
  }
  if (event.altKey) {
    mods.push('alt');
  }
  if (event.metaKey) {
    mods.push('super');
  }
  const isPrintable = event.key.length === 1 && !event.ctrlKey && !event.metaKey;
  const input: TerminalTransportKeyInput = {
    key,
    action: 'press',
    mods,
  };
  if (isPrintable) {
    input.text = event.key;
    input.unshiftedCodepoint = event.key.toLowerCase().codePointAt(0);
  } else if (/^[a-z0-9]$/.test(key) && (event.ctrlKey || event.altKey)) {
    input.unshiftedCodepoint = key.codePointAt(0);
  }
  return input;
}
