import { describe, expect, it } from 'vitest';
import { capabilityAvailability, capabilityPurposeKey } from '../plugin';
import type { CapabilityUnavailableReason } from '../plugin';

/** 桌面壳：全部能力可用（对应 tauri-bridge 的覆盖实现）。 */
const desktopReason = (): CapabilityUnavailableReason | null => null;

/** 浏览器模式：内容脚本注入不可用（对应 httpBridge 的实现）。 */
const browserReason = (id: string): CapabilityUnavailableReason | null =>
  id === 'browser.contentScript' ? 'NOT_SUPPORTED_IN_BROWSER' : null;

describe('capabilityAvailability', () => {
  it('marks every declared capability available on the desktop shell', () => {
    const result = capabilityAvailability(
      ['panel.ui', 'plugin.storage', 'browser.contentScript'],
      desktopReason,
    );

    expect(result).toEqual([
      { id: 'panel.ui', available: true, reason: null },
      { id: 'plugin.storage', available: true, reason: null },
      { id: 'browser.contentScript', available: true, reason: null },
    ]);
  });

  it('flags content-script injection unavailable in browser mode with a reason', () => {
    const result = capabilityAvailability(
      ['panel.ui', 'plugin.storage', 'browser.contentScript'],
      browserReason,
    );

    expect(result).toEqual([
      { id: 'panel.ui', available: true, reason: null },
      { id: 'plugin.storage', available: true, reason: null },
      { id: 'browser.contentScript', available: false, reason: 'NOT_SUPPORTED_IN_BROWSER' },
    ]);
  });

  it('preserves declared order and marks only flagged capabilities unavailable', () => {
    const result = capabilityAvailability(['panel.ui', 'plugin.storage'], browserReason);

    expect(result.map((entry) => entry.id)).toEqual(['panel.ui', 'plugin.storage']);
    expect(result.every((entry) => entry.available && entry.reason === null)).toBe(true);
  });
});

describe('capabilityPurposeKey', () => {
  it('maps the three declared capabilities to their i18n keys', () => {
    expect(capabilityPurposeKey('panel.ui')).toBe('pluginCapabilityPurposePanelUi');
    expect(capabilityPurposeKey('plugin.storage')).toBe('pluginCapabilityPurposeStorage');
    expect(capabilityPurposeKey('browser.contentScript')).toBe(
      'pluginCapabilityPurposeContentScript',
    );
  });

  it('returns null for unknown capabilities', () => {
    expect(capabilityPurposeKey('browser.teleport')).toBeNull();
    expect(capabilityPurposeKey('')).toBeNull();
  });

  it('does not leak Object.prototype members as capability purposes', () => {
    // 能力 id 是外部字符串：原型链键必须走 Object.hasOwn，否则会返回函数/对象，
    // 调用方 `t[key]` 拿到 undefined 而渲染空白（兜底文案失效）。
    expect(capabilityPurposeKey('constructor')).toBeNull();
    expect(capabilityPurposeKey('__proto__')).toBeNull();
    expect(capabilityPurposeKey('toString')).toBeNull();
    expect(capabilityPurposeKey('hasOwnProperty')).toBeNull();
  });
});
