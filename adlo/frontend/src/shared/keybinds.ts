/** Stable empty object for Zustand selector fallback — prevents useSyncExternalStore infinite loops. */
export const EMPTY_KEYBINDS: Record<string, string> = {};

const MODIFIER_KEYS = new Set(['Control', 'Shift', 'Alt', 'Meta', 'AltGraph']);

export function isModifier(key: string): boolean {
  return MODIFIER_KEYS.has(key);
}

/**
 * macOS 平台判定单点（modifier 映射与显示分支共用）。
 * 优先读取同步低熵的 navigator.userAgentData.platform（不调用异步高熵 getHighEntropyValues），
 * 缺省回退 navigator.platform 与 userAgent 启发式，避免 Mac 用户被误判为 Win
 * （mod 映射到 Ctrl 则 ⌘ 无反应）。
 */
export function isMacPlatform(): boolean {
  const plat =
    (navigator as unknown as { userAgentData?: { platform?: unknown } }).userAgentData?.platform ??
    (navigator as unknown as { platform?: unknown }).platform ??
    '';
  if (/mac|iphone|ipad/i.test(String(plat))) {
    return true;
  }
  const ua = navigator.userAgent ?? '';
  return /Mac/i.test(ua) && !/Windows/i.test(ua);
}

export function normalizeKey(key: string): string {
  const map: Record<string, string> = {
    ',': 'comma',
    '+': 'plus',
    ' ': 'space',
    ArrowUp: 'up',
    ArrowDown: 'down',
    ArrowLeft: 'left',
    ArrowRight: 'right',
    Enter: 'enter',
    Escape: 'escape',
    Backspace: 'backspace',
    Delete: 'delete',
    Tab: 'tab',
  };
  return map[key] ?? key.toLowerCase();
}

interface ModifierFlags {
  ctrlKey: boolean;
  metaKey: boolean;
  altKey: boolean;
  shiftKey: boolean;
}

/** 按下事件中的修饰键原始部分串（与 recordKeybind 同一平台映射），供预览与录制共用。 */
export function modifierParts(event: ModifierFlags): string[] {
  const isMac = isMacPlatform();
  const parts: string[] = [];
  if (isMac ? event.metaKey : event.ctrlKey) {
    parts.push('mod');
  }
  if (isMac ? event.ctrlKey : event.metaKey) {
    parts.push(isMac ? 'ctrl' : 'meta');
  }
  if (event.altKey) {
    parts.push('alt');
  }
  if (event.shiftKey) {
    parts.push('shift');
  }
  return parts;
}

/** AltGraph（AltGr）用于输入第三层字符，不作为应用快捷键匹配或录制。 */
export function isAltGraphEvent(event: { getModifierState?: (key: string) => boolean }): boolean {
  return typeof event.getModifierState === 'function' && event.getModifierState('AltGraph');
}

export function recordKeybind(event: KeyboardEvent): string | null {
  const key = event.key;
  if (isModifier(key) || isAltGraphEvent(event)) {
    return null;
  }

  const parts = modifierParts(event);
  parts.push(normalizeKey(key));
  return parts.join('+');
}

function keyFromCode(code: string): string | null {
  if (/^Key[A-Z]$/.test(code)) {
    return code.slice(3).toLowerCase();
  }
  if (/^Digit[0-9]$/.test(code)) {
    return code.slice(5);
  }
  return null;
}

/**
 * 当前按键事件归一化签名候选：平台 modifier 映射与 recordKeybind/signatures 一致，
 * 并按 signatures 的排序规则输出；同时包含 `event.key` 与按 `event.code` 推导的
 * 字母/数字键，覆盖 macOS Option+F 产出 `ƒ` 或非拉丁布局下 key 非拉丁字符的场景。
 * AltGraph（AltGr）事件用于输入第三层字符，不作为应用快捷键匹配。
 */
export function eventSignatures(event: KeyboardEvent): string[] {
  if (isAltGraphEvent(event)) {
    return [];
  }
  const parts = modifierParts(event);
  const keys = new Set<string>([normalizeKey(event.key)]);
  const codeKey = event.code ? keyFromCode(event.code) : null;
  if (codeKey !== null) {
    keys.add(codeKey);
  }
  return Array.from(keys).map((key) => [...parts, key].sort().join('+'));
}

/** 判断按键事件是否命中指定 keybind（none/空/非法返回 false）。 */
export function matchesKeybind(event: KeyboardEvent, keybind: string | undefined): boolean {
  if (!keybind || keybind === 'none') {
    return false;
  }
  const targetSigs = signatures(keybind);
  return eventSignatures(event).some((signature) => targetSigs.includes(signature));
}

export function parseKeybind(keybind: string): string[] {
  if (!keybind || keybind === 'none') {
    return [];
  }
  return keybind.split('+').map((p) => p.trim().toLowerCase());
}

export function signatures(keybind: string | undefined): string[] {
  if (!keybind) {
    return [];
  }
  const parts = parseKeybind(keybind);
  if (parts.length === 0) {
    return [];
  }
  return [parts.slice().sort().join('+')];
}

/**
 * 平台解析后的完整签名（`mod` 展开为 Windows/Linux 的 ctrl 或 macOS 的 meta），
 * 用于系统/输入法保留组合判定。
 */
function resolvedSignature(keybind: string): string {
  const isMac = isMacPlatform();
  return parseKeybind(keybind)
    .map((part) => (part === 'mod' ? (isMac ? 'meta' : 'ctrl') : part))
    .sort()
    .join('+');
}

// 常见系统 / 输入法独占或默认占用的组合（Windows 微软拼音默认：
// Ctrl+Shift+F 简繁切换、Ctrl+Space 中英切换、Shift+Space 全半角、Ctrl+. 标点切换等）。
const RESERVED_SYSTEM_KEYBINDS = [
  'ctrl+space',
  'ctrl+shift+space',
  'shift+space',
  'ctrl+.',
  'ctrl+shift+f',
  'alt+tab',
  'alt+escape',
  'alt+f4',
  'ctrl+escape',
  'ctrl+shift+escape',
  'ctrl+alt+delete',
];

const RESERVED_MAC_KEYBINDS = ['mod+space', 'mod+tab', 'ctrl+space', 'ctrl+shift+space'];

const reservedSignatureCache = new Map<boolean, Set<string>>();

function getReservedSignatures(): Set<string> {
  const isMac = isMacPlatform();
  const cached = reservedSignatureCache.get(isMac);
  if (cached) {
    return cached;
  }
  const list = isMac
    ? [...RESERVED_SYSTEM_KEYBINDS, ...RESERVED_MAC_KEYBINDS]
    : RESERVED_SYSTEM_KEYBINDS;
  const set = new Set(list.map(resolvedSignature));
  reservedSignatureCache.set(isMac, set);
  return set;
}

/**
 * 该 keybind 是否属于系统 / 输入法保留组合（Windows 下任何 `meta`=Win 键组合也视为保留）。
 * 快捷键录制应拒绝并提示用户改选；默认命令表也不应使用保留组合。
 */
export function isReservedSystemKeybind(keybind: string | undefined): boolean {
  if (!keybind || keybind === 'none') {
    return false;
  }
  const parts = parseKeybind(keybind);
  if (parts.length === 0) {
    return false;
  }
  if (!isMacPlatform() && parts.includes('meta')) {
    return true;
  }
  return getReservedSignatures().has(resolvedSignature(keybind));
}

export function formatKeybind(keybind: string | undefined): string {
  if (!keybind || keybind === 'none') {
    return '';
  }
  const isMac = isMacPlatform();
  return keybind
    .split('+')
    .map((p) => {
      if (p === 'mod') {
        return isMac ? '⌘' : 'Ctrl';
      }
      if (p === 'ctrl') {
        return isMac ? '⌃' : 'Ctrl';
      }
      if (p === 'meta') {
        return isMac ? '⌘' : 'Win';
      }
      if (p === 'alt') {
        return isMac ? '⌥' : 'Alt';
      }
      if (p === 'shift') {
        return isMac ? '⇧' : 'Shift';
      }
      // 方向键存为 up/down/left/right（normalizeKey 归一化），显示为箭头符号（亮暗 / 平台一致）。
      if (p === 'up') {
        return '↑';
      }
      if (p === 'down') {
        return '↓';
      }
      if (p === 'left') {
        return '←';
      }
      if (p === 'right') {
        return '→';
      }
      return p.charAt(0).toUpperCase() + p.slice(1);
    })
    .join(isMac ? '' : '+');
}
