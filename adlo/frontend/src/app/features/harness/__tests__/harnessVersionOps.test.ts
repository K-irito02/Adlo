import { describe, expect, it } from 'vitest';
import type { HarnessVersionSnapshot, HarnessVersionStatus } from '../harnessVersionBridge';
import {
  getHarnessVersionOpsStore,
  resetHarnessVersionOps,
  resolveHarnessVersionOpsKey,
} from '../harnessVersionOps';

function status(overrides: Partial<HarnessVersionStatus> = {}): HarnessVersionStatus {
  return {
    currentSelected: null,
    installed: [],
    latestAvailable: null,
    hasUpdate: false,
    prereleaseAvailable: null,
    hasPrereleaseUpdate: false,
    prereleaseUnknown: false,
    ...overrides,
  };
}

function snapshot(current: string | null): HarnessVersionSnapshot<unknown> {
  return {
    status: status({ currentSelected: current }),
    catalog: null,
    source: null,
    failed: false,
  };
}

describe('harnessVersionOps', () => {
  it('only applies the latest initiated load generation', () => {
    const store = getHarnessVersionOpsStore('ops-generation');
    const first = store.nextLoadGeneration();
    const second = store.nextLoadGeneration();

    expect(store.applySnapshotIfLatest(snapshot('1.0.0'), first)).toBe(false);
    expect(store.getSnapshot().snapshot).toBeNull();

    expect(store.applySnapshotIfLatest(snapshot('2.0.0'), second)).toBe(true);
    expect(store.getSnapshot().snapshot?.status?.currentSelected).toBe('2.0.0');
  });

  it('keeps row errors without subscribers and disposes only when idle and clean', () => {
    const store = getHarnessVersionOpsStore('ops-row-error');
    const unsubscribe = store.subscribe(() => {});
    store.setRowError('1.2.3', 'boom');
    unsubscribe();

    // 没有订阅者且空闲，但仍有行内错误 → 同一份状态保留，重挂后能读回。
    expect(getHarnessVersionOpsStore('ops-row-error')).toBe(store);
    expect(store.getRowError('1.2.3')).toBe('boom');

    store.clearRowError('1.2.3');
    // 空闲且无行内错误 → 回收；下一次取到的是新实例（删除 maybeDispose 会让本断言变红）。
    expect(getHarnessVersionOpsStore('ops-row-error')).not.toBe(store);
    expect(getHarnessVersionOpsStore('ops-row-error').getRowError('1.2.3')).toBeUndefined();
  });

  it('reads row errors by own property only', () => {
    const store = getHarnessVersionOpsStore('ops-prototype');
    store.setRowError('constructor', 'boom');
    expect(store.getRowError('constructor')).toBe('boom');
    expect(store.getRowError('toString')).toBeUndefined();
    store.clearRowError('constructor');
    expect(store.getRowError('constructor')).toBeUndefined();
  });

  it('uses the declared opsKey and a stable transient key otherwise', () => {
    expect(resolveHarnessVersionOpsKey({ opsKey: 'dsh' })).toBe('dsh');
    const bridge = {};
    expect(resolveHarnessVersionOpsKey(bridge)).toBe(resolveHarnessVersionOpsKey(bridge));
    expect(resolveHarnessVersionOpsKey(bridge)).not.toBe('dsh');
  });

  it('clears snapshot and row errors on group reset', () => {
    const store = getHarnessVersionOpsStore('ops-reset');
    store.setRowError('1.0.0', 'boom');
    const generation = store.nextLoadGeneration();
    expect(store.applySnapshotIfLatest(snapshot('1.0.0'), generation)).toBe(true);

    resetHarnessVersionOps('ops-reset');

    const reset = getHarnessVersionOpsStore('ops-reset');
    expect(reset.getSnapshot().snapshot).toBeNull();
    expect(reset.getRowError('1.0.0')).toBeUndefined();
  });
});
