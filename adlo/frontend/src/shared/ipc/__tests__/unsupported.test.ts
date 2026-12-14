import { describe, expect, it } from 'vitest';
import { createUnsupportedMediaSessionBridge } from '../unsupported';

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
