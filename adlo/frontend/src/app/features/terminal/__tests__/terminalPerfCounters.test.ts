import { describe, expect, it } from 'vitest';
import {
  dropSessionCounters,
  recordOutputFlush,
  recordOutputFrame,
  resetTerminalPerf,
  setTerminalSessionHidden,
  snapshotTerminalPerf,
} from '../terminalPerfCounters';

describe('terminalPerfCounters', () => {
  it('会话释放后 recordOutputFlush 只累计全局，不复活会话条目', () => {
    resetTerminalPerf();
    recordOutputFrame('perf-guard', 3);
    expect(snapshotTerminalPerf().sessions.some((s) => s.sessionId === 'perf-guard')).toBe(true);

    dropSessionCounters('perf-guard');
    recordOutputFlush('perf-guard', 3, 1);

    const snapshot = snapshotTerminalPerf();
    expect(snapshot.sessions.some((s) => s.sessionId === 'perf-guard')).toBe(false);
    expect(snapshot.totals.flushCount).toBe(1);
  });

  it('reset 清空会话与全局累计', () => {
    recordOutputFrame('perf-reset', 5);
    recordOutputFlush('perf-reset', 5, 2);
    resetTerminalPerf();
    const snapshot = snapshotTerminalPerf();
    expect(snapshot.sessions).toHaveLength(0);
    expect(snapshot.totals.frameCount).toBe(0);
    expect(snapshot.totals.flushCount).toBe(0);
  });

  it('记录新终端会话隐藏状态并在释放时一并清理', () => {
    resetTerminalPerf();
    setTerminalSessionHidden('perf-view', true);
    recordOutputFrame('perf-view', 12);
    recordOutputFlush('perf-view', 12, 3);
    let session = snapshotTerminalPerf().sessions.find((s) => s.sessionId === 'perf-view');
    expect(session).toMatchObject({
      frameCount: 1,
      byteCount: 12,
      flushCount: 1,
      flushByteCount: 12,
      maxFlushMs: 3,
      hidden: true,
    });
    setTerminalSessionHidden('perf-view', false);
    session = snapshotTerminalPerf().sessions.find((s) => s.sessionId === 'perf-view');
    expect(session?.hidden).toBe(false);
    dropSessionCounters('perf-view');
    expect(snapshotTerminalPerf().sessions.some((s) => s.sessionId === 'perf-view')).toBe(false);
  });
});
