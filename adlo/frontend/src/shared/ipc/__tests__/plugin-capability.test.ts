import { describe, expect, it } from 'vitest';
import { capabilityAvailability } from '../plugin';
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
