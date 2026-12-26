import { describe, expect, it } from 'vitest';
import {
  createUnsupportedMediaSessionBridge,
  createUnsupportedUpdateBridge,
  UNAVAILABLE_DEFAULT_BROWSER_STATUS,
} from '../unsupported';
import { mockWindow } from '../../../mock/mock-window';

describe('UNAVAILABLE_DEFAULT_BROWSER_STATUS', () => {
  it('is the single frozen unsupported default-browser status source', () => {
    expect(UNAVAILABLE_DEFAULT_BROWSER_STATUS).toEqual({
      supported: false,
      isDefault: false,
      httpDefault: false,
      httpsDefault: false,
      htmlDefault: false,
    });
    expect(Object.isFrozen(UNAVAILABLE_DEFAULT_BROWSER_STATUS)).toBe(true);
  });

  it('is shared by the mock window bridge', async () => {
    expect(await mockWindow.getDefaultBrowserStatus()).toBe(UNAVAILABLE_DEFAULT_BROWSER_STATUS);
    expect(await mockWindow.openDefaultBrowserSettings()).toBe(UNAVAILABLE_DEFAULT_BROWSER_STATUS);
  });
});

describe('createUnsupportedMediaSessionBridge', () => {
  it('标记 supported=false，供消费端回落到 navigator.mediaSession', () => {
    expect(createUnsupportedMediaSessionBridge().supported).toBe(false);
  });

  it('update / clear 是 no-op 且返回 Promise', async () => {
    const bridge = createUnsupportedMediaSessionBridge();
    await expect(bridge.update({ title: 'x', status: 'playing' })).resolves.toBeUndefined();
    await expect(bridge.clear()).resolves.toBeUndefined();
  });

  it('onCommand 返回同步取消订阅函数', () => {
    const unsubscribe = createUnsupportedMediaSessionBridge().onCommand(() => undefined);
    expect(typeof unsubscribe).toBe('function');
    expect(unsubscribe()).toBeUndefined();
  });
});

describe('createUnsupportedUpdateBridge', () => {
  it('标记 supported=false 并让四个动作返回 NOT_SUPPORTED', async () => {
    const bridge = createUnsupportedUpdateBridge();
    expect(bridge.supported).toBe(false);
    for (const result of [
      await bridge.check('zh'),
      await bridge.staged('zh'),
      await bridge.download(),
      await bridge.install(),
    ]) {
      expect(result.ok).toBe(false);
      if (!result.ok) {
        expect(result.error.code).toBe('NOT_SUPPORTED');
      }
    }
  });

  it('进度与安装订阅返回同步取消函数', () => {
    const bridge = createUnsupportedUpdateBridge();
    expect(typeof bridge.onProgress(() => undefined)).toBe('function');
    expect(typeof bridge.onInstalling(() => undefined)).toBe('function');
  });
});
