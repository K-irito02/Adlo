import { describe, it, expect } from 'vitest';
import {
  isModifier,
  isMacPlatform,
  normalizeKey,
  recordKeybind,
  parseKeybind,
  signatures,
  formatKeybind,
  eventSignatures,
  matchesKeybind,
  isReservedSystemKeybind,
  isAltGraphEvent,
  EMPTY_KEYBINDS,
} from './keybinds';
import { DEFAULT_COMMANDS } from '../app/commands/defaultCommands';

describe('keybinds', () => {
  it('detects macOS from userAgentData.platform without a Mac user agent', () => {
    const userAgentDataDescriptor = Object.getOwnPropertyDescriptor(navigator, 'userAgentData');
    const userAgentDescriptor = Object.getOwnPropertyDescriptor(navigator, 'userAgent');
    Object.defineProperty(navigator, 'userAgentData', {
      value: { platform: 'macOS' },
      configurable: true,
    });
    Object.defineProperty(navigator, 'userAgent', {
      value: 'Mozilla/5.0 (X11; Linux x86_64)',
      configurable: true,
    });
    try {
      expect(isMacPlatform()).toBe(true);
    } finally {
      if (userAgentDataDescriptor) {
        Object.defineProperty(navigator, 'userAgentData', userAgentDataDescriptor);
      } else {
        delete (navigator as unknown as { userAgentData?: unknown }).userAgentData;
      }
      if (userAgentDescriptor) {
        Object.defineProperty(navigator, 'userAgent', userAgentDescriptor);
      } else {
        delete (navigator as unknown as { userAgent?: unknown }).userAgent;
      }
    }
  });

  it('isModifier detects modifier keys', () => {
    expect(isModifier('Control')).toBe(true);
    expect(isModifier('Shift')).toBe(true);
    expect(isModifier('Alt')).toBe(true);
    expect(isModifier('Meta')).toBe(true);
    expect(isModifier('AltGraph')).toBe(true);
    expect(isModifier('A')).toBe(false);
    expect(isModifier('Enter')).toBe(false);
  });

  it('normalizeKey maps special keys', () => {
    expect(normalizeKey(',')).toBe('comma');
    expect(normalizeKey('+')).toBe('plus');
    expect(normalizeKey(' ')).toBe('space');
    expect(normalizeKey('ArrowUp')).toBe('up');
    expect(normalizeKey('ArrowDown')).toBe('down');
    expect(normalizeKey('ArrowLeft')).toBe('left');
    expect(normalizeKey('ArrowRight')).toBe('right');
    expect(normalizeKey('Enter')).toBe('enter');
    expect(normalizeKey('Escape')).toBe('escape');
    expect(normalizeKey('Backspace')).toBe('backspace');
    expect(normalizeKey('Delete')).toBe('delete');
    expect(normalizeKey('Tab')).toBe('tab');
    expect(normalizeKey('A')).toBe('a');
    expect(normalizeKey('P')).toBe('p');
  });

  it('parseKeybind splits parts', () => {
    expect(parseKeybind('mod+shift+p')).toEqual(['mod', 'shift', 'p']);
    expect(parseKeybind('none')).toEqual([]);
    expect(parseKeybind('')).toEqual([]);
  });

  it('signatures returns sorted signature for conflict detection', () => {
    // 顺序无关比较：不同顺序的相同键应产生相同签名
    const sig1 = signatures('mod+shift+p');
    const sig2 = signatures('shift+mod+p');
    expect(sig1).toEqual(sig2);
    expect(sig1.length).toBe(1);
    expect(sig1[0]).toContain('mod');
    expect(sig1[0]).toContain('shift');
    expect(sig1[0]).toContain('p');
    expect(signatures(undefined)).toEqual([]);
    expect(signatures('none')).toEqual([]);
  });

  it('formatKeybind formats for display', () => {
    const result = formatKeybind('mod+shift+p');
    expect(result).toBeTruthy();
    expect(result).toMatch(/p/i); // 包含字母键

    expect(formatKeybind('none')).toBe('');
    expect(formatKeybind(undefined)).toBe('');
    expect(formatKeybind('')).toBe('');
  });

  it('recordKeybind returns null for modifier-only presses', () => {
    expect(recordKeybind(new KeyboardEvent('keydown', { key: 'Shift' }))).toBeNull();
    expect(recordKeybind(new KeyboardEvent('keydown', { key: 'Control' }))).toBeNull();
    expect(recordKeybind(new KeyboardEvent('keydown', { key: 'Alt' }))).toBeNull();
    expect(recordKeybind(new KeyboardEvent('keydown', { key: 'Meta' }))).toBeNull();
  });

  it('recordKeybind returns normalized keybind string', () => {
    const event = new KeyboardEvent('keydown', { key: 'p', ctrlKey: true, shiftKey: true });
    const result = recordKeybind(event);
    expect(result).toBeTruthy();
    expect(result).toContain('shift');
    expect(result).toContain('p');
  });

  it('recordKeybind includes alt modifier', () => {
    const event = new KeyboardEvent('keydown', { key: 'k', altKey: true });
    const result = recordKeybind(event);
    expect(result).toBeTruthy();
    expect(result).toContain('alt');
    expect(result).toContain('k');
  });

  it('EMPTY_KEYBINDS returns stable reference for Zustand selector fallback', () => {
    // 验证 EMPTY_KEYBINDS 始终是同一个引用 — 防止 useSyncExternalStore 无限循环
    const ref1 = EMPTY_KEYBINDS;
    const ref2 = EMPTY_KEYBINDS;
    expect(ref1).toBe(ref2);
    expect(EMPTY_KEYBINDS).toEqual({});
  });

  it('matchesKeybind matches recorded event signatures across modifier ordering', () => {
    const event = new KeyboardEvent('keydown', { key: 'f', ctrlKey: true, altKey: true });
    expect(eventSignatures(event)).toEqual(expect.arrayContaining(['alt+f+mod']));
    expect(matchesKeybind(event, 'mod+alt+f')).toBe(true);
    expect(matchesKeybind(event, 'alt+mod+f')).toBe(true);
    expect(matchesKeybind(event, 'mod+shift+f')).toBe(false);
    expect(matchesKeybind(event, 'none')).toBe(false);
    expect(matchesKeybind(event, undefined)).toBe(false);
  });

  it('matchesKeybind falls back to physical Key/Digit codes for layout-shifted keys', () => {
    // macOS Option+F 产出 ƒ；非拉丁布局 F 键产出非拉丁字符，均应按物理 KeyF 命中。
    const optionF = new KeyboardEvent('keydown', {
      key: 'ƒ',
      code: 'KeyF',
      ctrlKey: true,
      altKey: true,
    });
    expect(matchesKeybind(optionF, 'mod+alt+f')).toBe(true);
    const cyrillicF = new KeyboardEvent('keydown', {
      key: 'а',
      code: 'KeyF',
      ctrlKey: true,
      altKey: true,
    });
    expect(matchesKeybind(cyrillicF, 'mod+alt+f')).toBe(true);
    const shiftedDigit = new KeyboardEvent('keydown', {
      key: '!',
      code: 'Digit1',
      ctrlKey: true,
    });
    expect(matchesKeybind(shiftedDigit, 'mod+1')).toBe(true);
    expect(matchesKeybind(cyrillicF, 'mod+alt+g')).toBe(false);
  });

  it('does not match app shortcuts for AltGraph third-level input events', () => {
    const altGrC = new KeyboardEvent('keydown', {
      key: 'ć',
      code: 'KeyC',
      ctrlKey: true,
      altKey: true,
    });
    Object.defineProperty(altGrC, 'getModifierState', {
      value: (key: string) => key === 'AltGraph',
    });
    expect(eventSignatures(altGrC)).toEqual([]);
    expect(matchesKeybind(altGrC, 'mod+alt+c')).toBe(false);

    const altGrF = new KeyboardEvent('keydown', {
      key: 'f',
      code: 'KeyF',
      ctrlKey: true,
      altKey: true,
    });
    Object.defineProperty(altGrF, 'getModifierState', {
      value: (key: string) => key === 'AltGraph',
    });
    expect(matchesKeybind(altGrF, 'mod+alt+f')).toBe(false);
  });

  it('does not record AltGraph third-level input as a keybind', () => {
    const altGrC = new KeyboardEvent('keydown', {
      key: 'ć',
      code: 'KeyC',
      ctrlKey: true,
      altKey: true,
    });
    Object.defineProperty(altGrC, 'getModifierState', {
      value: (key: string) => key === 'AltGraph',
    });
    expect(isAltGraphEvent(altGrC)).toBe(true);
    expect(recordKeybind(altGrC)).toBeNull();
  });

  it('treats system / IME reserved combinations as reserved', () => {
    // Windows：mod = ctrl。Microsoft Pinyin 默认占用 Ctrl+Shift+F（简繁）、Ctrl+Space、Shift+Space 等。
    expect(isReservedSystemKeybind('mod+shift+f')).toBe(true);
    expect(isReservedSystemKeybind('ctrl+space')).toBe(true);
    expect(isReservedSystemKeybind('shift+space')).toBe(true);
    expect(isReservedSystemKeybind('alt+tab')).toBe(true);
    expect(isReservedSystemKeybind('mod+alt+f')).toBe(false);
    expect(isReservedSystemKeybind('mod+shift+e')).toBe(false);
    expect(isReservedSystemKeybind('none')).toBe(false);
    expect(isReservedSystemKeybind(undefined)).toBe(false);
  });

  it('keeps every default command binding free of reserved system combinations', () => {
    const reservedDefaults = DEFAULT_COMMANDS.filter((cmd) =>
      isReservedSystemKeybind(cmd.defaultKeybind),
    );
    expect(reservedDefaults).toEqual([]);
    expect(DEFAULT_COMMANDS.find((cmd) => cmd.id === 'terminal.search')).toMatchObject({
      defaultKeybind: 'mod+alt+f',
      scope: 'terminal',
      group: 'terminal',
    });
    // 四向分屏默认键（Alt+Shift+方向键）同样不能命中保留组合
    for (const keybind of ['alt+shift+up', 'alt+shift+down', 'alt+shift+left', 'alt+shift+right']) {
      expect(isReservedSystemKeybind(keybind)).toBe(false);
    }
  });

  it('formats arrow keys as direction glyphs', () => {
    expect(formatKeybind('alt+shift+up')).toContain('↑');
    expect(formatKeybind('alt+shift+down')).toContain('↓');
    expect(formatKeybind('alt+shift+left')).toContain('←');
    expect(formatKeybind('alt+shift+right')).toContain('→');
  });

  it('groups the five terminal-only commands under terminal; view.terminal stays in View', () => {
    const terminalCommands = DEFAULT_COMMANDS.filter((cmd) => cmd.group === 'terminal');
    expect(terminalCommands.map((cmd) => cmd.id)).toEqual([
      'terminal.search',
      'terminal.split-up',
      'terminal.split-down',
      'terminal.split-left',
      'terminal.split-right',
    ]);
    expect(terminalCommands.every((cmd) => cmd.scope === 'terminal')).toBe(true);
    expect(terminalCommands.find((cmd) => cmd.id === 'terminal.split-up')?.defaultKeybind).toBe(
      'alt+shift+up',
    );
    expect(terminalCommands.find((cmd) => cmd.id === 'terminal.split-down')?.defaultKeybind).toBe(
      'alt+shift+down',
    );
    expect(terminalCommands.find((cmd) => cmd.id === 'terminal.split-left')?.defaultKeybind).toBe(
      'alt+shift+left',
    );
    expect(terminalCommands.find((cmd) => cmd.id === 'terminal.split-right')?.defaultKeybind).toBe(
      'alt+shift+right',
    );
    // 用户 2026-12-25 第二轮 Q4 选定：打开终端面板留在视图组
    expect(DEFAULT_COMMANDS.find((cmd) => cmd.id === 'view.terminal')).toMatchObject({
      group: 'view',
      defaultKeybind: 'mod+shift+`',
    });
    // 所有默认键互不冲突（同签名只出现一次）
    const bySignature = new Map<string, string>();
    for (const cmd of DEFAULT_COMMANDS) {
      if (!cmd.defaultKeybind) {
        continue;
      }
      const [sig] = signatures(cmd.defaultKeybind);
      expect(bySignature.get(sig)).toBeUndefined();
      bySignature.set(sig, cmd.id);
    }
  });

  it('matches the prototype shortcut combination for split-up against the keyboard event', () => {
    const event = new KeyboardEvent('keydown', {
      key: 'ArrowUp',
      altKey: true,
      shiftKey: true,
    });
    expect(matchesKeybind(event, 'alt+shift+up')).toBe(true);
    expect(matchesKeybind(event, 'alt+shift+down')).toBe(false);
  });
});
