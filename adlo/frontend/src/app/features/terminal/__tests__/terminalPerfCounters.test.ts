import { describe, expect, it } from 'vitest';
import {
  dropSessionCounters,
  recordOutputFlush,
  recordOutputFrame,
  recordPtyWsError,
  recordPtyWsReconnect,
  recordTerminalComposingSkip,
  recordTerminalComposition,
  recordTerminalErrorFrame,
  recordTerminalFocus,
  recordTerminalInputKey,
  recordTerminalInputText,
  recordTerminalPaste,
  recordTerminalProtocolError,
  recordTerminalRenderState,
  recordTerminalRendererFallback,
  recordTerminalRendererResize,
  recordTerminalResizeRequest,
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
    recordTerminalInputKey('perf-reset', 1);
    recordTerminalInputText('perf-reset', 3);
    recordTerminalComposition('perf-reset', 'start');
    recordTerminalResizeRequest('perf-reset');
    recordTerminalRendererResize('perf-reset');
    recordTerminalRendererFallback();
    recordTerminalProtocolError();
    recordPtyWsError();
    recordPtyWsReconnect();
    recordTerminalErrorFrame();
    resetTerminalPerf();
    const snapshot = snapshotTerminalPerf();
    expect(snapshot.sessions).toHaveLength(0);
    expect(snapshot.totals.frameCount).toBe(0);
    expect(snapshot.totals.flushCount).toBe(0);
    expect(snapshot.totals.inputKeyCount).toBe(0);
    expect(snapshot.totals.inputTextChars).toBe(0);
    expect(snapshot.totals.compositionStartCount).toBe(0);
    expect(snapshot.totals.resizeRequestCount).toBe(0);
    expect(snapshot.totals.rendererResizeCount).toBe(0);
    expect(snapshot.totals.rendererFallbackCount).toBe(0);
    expect(snapshot.totals.protocolErrorCount).toBe(0);
    expect(snapshot.totals.wsErrorCount).toBe(0);
    expect(snapshot.totals.wsReconnectCount).toBe(0);
    expect(snapshot.totals.errorFrameCount).toBe(0);
  });

  it('记录输入/焦点/IME/尺寸/渲染诊断并保留会话字段', () => {
    resetTerminalPerf();
    setTerminalSessionHidden('perf-diag', false);
    recordTerminalInputKey('perf-diag', 1);
    recordTerminalInputText('perf-diag', 2);
    recordTerminalPaste('perf-diag', 4);
    recordTerminalComposingSkip('perf-diag');
    recordTerminalFocus('perf-diag', true);
    recordTerminalFocus('perf-diag', false);
    recordTerminalComposition('perf-diag', 'start');
    recordTerminalComposition('perf-diag', 'update');
    recordTerminalComposition('perf-diag', 'end');
    recordTerminalResizeRequest('perf-diag');
    recordTerminalRendererResize('perf-diag');
    recordTerminalRenderState('perf-diag', {
      rendererKind: 'webgl2',
      cols: 80,
      rows: 24,
      viewportWidth: 640,
      viewportHeight: 400,
      dpr: 1.25,
      cellWidth: 7.62,
      cellHeight: 15,
    });
    recordTerminalRendererFallback();
    recordTerminalProtocolError();
    recordPtyWsError();
    recordPtyWsReconnect();
    recordTerminalErrorFrame();

    const snapshot = snapshotTerminalPerf();
    const session = snapshot.sessions.find((s) => s.sessionId === 'perf-diag');
    expect(session).toMatchObject({
      inputKeyCount: 1,
      inputKeyChars: 1,
      inputTextCount: 1,
      inputTextChars: 2,
      inputPasteCount: 1,
      inputPasteChars: 4,
      inputComposingSkipCount: 1,
      focusGainCount: 1,
      focusLostCount: 1,
      compositionStartCount: 1,
      compositionUpdateCount: 1,
      compositionEndCount: 1,
      resizeRequestCount: 1,
      rendererResizeCount: 1,
      rendererKind: 'webgl2',
      cols: 80,
      rows: 24,
      viewportWidth: 640,
      viewportHeight: 400,
      dpr: 1.25,
      cellWidth: 7.62,
      cellHeight: 15,
    });
    expect(session?.lastInputAt).toBeGreaterThan(0);
    expect(session?.lastResizeAt).toBeGreaterThan(0);
    expect(session?.lastRenderAt).toBeGreaterThan(0);
    expect(snapshot.totals).toMatchObject({
      inputKeyCount: 1,
      inputKeyChars: 1,
      inputTextCount: 1,
      inputTextChars: 2,
      inputPasteCount: 1,
      inputPasteChars: 4,
      inputComposingSkipCount: 1,
      focusGainCount: 1,
      focusLostCount: 1,
      compositionStartCount: 1,
      compositionUpdateCount: 1,
      compositionEndCount: 1,
      resizeRequestCount: 1,
      rendererResizeCount: 1,
      rendererFallbackCount: 1,
      protocolErrorCount: 1,
      wsErrorCount: 1,
      wsReconnectCount: 1,
      errorFrameCount: 1,
    });
  });

  it('会话释放后输入计数只累计全局，不复活会话条目', () => {
    resetTerminalPerf();
    setTerminalSessionHidden('perf-dropped', false);
    dropSessionCounters('perf-dropped');
    recordTerminalInputKey('perf-dropped', 1);
    const snapshot = snapshotTerminalPerf();
    expect(snapshot.sessions).toHaveLength(0);
    expect(snapshot.totals.inputKeyCount).toBe(1);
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
