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

const EXTENDED_KEY_NAMES = new Set([
  'ArrowUp',
  'ArrowDown',
  'ArrowLeft',
  'ArrowRight',
  'Insert',
  'Delete',
  'Home',
  'End',
  'PageUp',
  'PageDown',
]);

function isExtendedKey(event: KeyboardEvent): boolean {
  return (
    EXTENDED_KEY_NAMES.has(event.key) ||
    event.code === 'NumpadEnter' ||
    event.code === 'NumpadDivide'
  );
}

/** DOM 键事件 → win32-input-mode 记录所需的 Windows 键元数据（缺 keyCode 的合成事件返回 undefined）。 */
function win32KeyFromEvent(
  event: KeyboardEvent,
  printable: boolean,
): NonNullable<TerminalTransportKeyInput['win32']> | undefined {
  const virtualKey = event.keyCode;
  if (!Number.isInteger(virtualKey) || virtualKey <= 0 || virtualKey > 0xff) {
    return undefined;
  }
  const hasUnicodeChar = printable && !event.altKey;
  return {
    virtualKey,
    scanCode: 0,
    extended: isExtendedKey(event),
    hasUnicodeChar,
    unicodeChar: hasUnicodeChar ? event.key.charCodeAt(0) : 0,
  };
}

export function keyboardEventToPtyKey(
  event: KeyboardEvent,
  action: 'press' | 'release' = 'press',
): TerminalTransportKeyInput | null {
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
    action: action === 'release' ? 'release' : event.repeat ? 'repeat' : 'press',
    mods,
  };
  if (isPrintable) {
    input.text = event.key;
    input.unshiftedCodepoint = event.key.toLowerCase().codePointAt(0);
  } else if (/^[a-z0-9]$/.test(key) && (event.ctrlKey || event.altKey)) {
    input.unshiftedCodepoint = key.codePointAt(0);
  }
  const win32 = win32KeyFromEvent(event, isPrintable);
  if (win32) {
    input.win32 = win32;
  }
  return input;
}
