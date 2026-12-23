import { describe, expect, it, afterEach, vi } from 'vitest';
import { createPtyWsClient, setPtyWsDiagnosticsHook, type PtyWsClient } from '../pty-ws';
import type { TerminalRenderFrame } from '../terminal-protocol';
import type { PtyControlEvent } from '../pty';

class FakeSocket {
  readyState = 1;
  binaryType = 'blob';
  sent: string[] = [];
  onopen: ((event: unknown) => void) | null = null;
  onmessage: ((event: { data: unknown }) => void) | null = null;
  onclose: (() => void) | null = null;
  onerror: ((event: unknown) => void) | null = null;
  send(text: string): void {
    this.sent.push(text);
  }
  close(): void {
    this.readyState = 3;
    this.onclose?.();
  }
  pushJson(frame: unknown): void {
    this.onmessage?.({ data: JSON.stringify(frame) });
  }
  pushBinary(bytes: Uint8Array): void {
    const buffer = bytes.buffer.slice(bytes.byteOffset, bytes.byteOffset + bytes.byteLength);
    this.onmessage?.({ data: buffer });
  }
}

function minimalFrameBytes(sessionId = 's1'): Uint8Array {
  const bytes: number[] = [];
  const pushU8 = (v: number) => bytes.push(v & 0xff);
  const pushU16 = (v: number) => bytes.push(v & 0xff, (v >> 8) & 0xff);
  const pushU32 = (v: number) =>
    bytes.push(v & 0xff, (v >> 8) & 0xff, (v >> 16) & 0xff, (v >> 24) & 0xff);
  const pushU64 = (v: number) => {
    const view = new DataView(new ArrayBuffer(8));
    view.setBigUint64(0, BigInt(v), true);
    for (let i = 0; i < 8; i += 1) {
      bytes.push(view.getUint8(i));
    }
  };
  pushU8(1);
  const sid = new TextEncoder().encode(sessionId);
  pushU16(sid.length);
  for (const b of sid) {
    bytes.push(b);
  }
  pushU8(0);
  pushU16(80);
  pushU16(24);
  pushU8(0);
  // cursor: u16 + i32 + u8 + u8
  pushU16(0);
  pushU32(0);
  pushU8(0);
  pushU8(0);
  // colors: bg/fg/cursor rgb + cursor_has_value
  bytes.push(0, 0, 0, 255, 255, 255, 255, 255, 0, 0);
  pushU16(0);
  pushU16(0);
  pushU64(0);
  return new Uint8Array(bytes);
}

function imageBytes(sessionId: string, pixels: Uint8Array): Uint8Array {
  const bytes: number[] = [2];
  const pushU16 = (v: number) => bytes.push(v & 0xff, (v >> 8) & 0xff);
  const pushU32 = (v: number) =>
    bytes.push(v & 0xff, (v >> 8) & 0xff, (v >> 16) & 0xff, (v >> 24) & 0xff);
  const pushU64 = (v: number) => {
    const view = new DataView(new ArrayBuffer(8));
    view.setBigUint64(0, BigInt(v), true);
    for (let i = 0; i < 8; i += 1) {
      bytes.push(view.getUint8(i));
    }
  };
  const sid = new TextEncoder().encode(sessionId);
  pushU16(sid.length);
  sid.forEach((b) => bytes.push(b));
  pushU32(42);
  pushU64(7);
  pushU32(2);
  pushU32(1);
  bytes.push(1);
  pushU32(pixels.length);
  pixels.forEach((b) => bytes.push(b));
  return new Uint8Array(bytes);
}

let client: PtyWsClient | null = null;

afterEach(() => {
  client?.close();
  client = null;
});

describe('pty-ws render frame and engine command protocol', () => {
  it('decodes binary frames to frame listeners and forwards control events', () => {
    const socket = new FakeSocket();
    client = createPtyWsClient('http://127.0.0.1:1', {
      wsFactory: () => socket as unknown as WebSocket,
    });
    const frames: TerminalRenderFrame[] = [];
    const events: PtyControlEvent[] = [];
    const unsubFrames = client.pty.subscribeFrames((frame) => frames.push(frame));
    const unsubEvents = client.pty.subscribeEvents((event) => events.push(event));
    expect(socket.binaryType).toBe('arraybuffer');
    socket.pushBinary(minimalFrameBytes('s1'));
    expect(frames).toHaveLength(1);
    expect(frames[0]).toMatchObject({ sessionId: 's1', cols: 80, rows: 24, full: false });
    socket.pushJson({ kind: 'pwd', sessionId: 's1', cwd: 'C:\\work' });
    socket.pushJson({ kind: 'mouseShape', sessionId: 's1', shape: 'default' });
    socket.pushJson({
      kind: 'scrollbar',
      sessionId: 's1',
      total: 100,
      offset: 10,
      len: 20,
      mouseTracking: true,
    });
    socket.pushJson({
      kind: 'search',
      sessionId: 's1',
      query: 'alpha',
      total: 2,
      index: 0,
      selected: { start: { x: 0, y: 1 }, end: { x: 4, y: 1 } },
      matches: [{ start: { x: 0, y: 1 }, end: { x: 4, y: 1 } }],
    });
    expect(events).toEqual([
      { kind: 'pwd', sessionId: 's1', cwd: 'C:\\work' },
      { kind: 'mouseShape', sessionId: 's1', shape: 'default' },
      { kind: 'scrollbar', sessionId: 's1', total: 100, offset: 10, len: 20, mouseTracking: true },
      {
        kind: 'search',
        sessionId: 's1',
        query: 'alpha',
        total: 2,
        index: 0,
        selected: { start: { x: 0, y: 1 }, end: { x: 4, y: 1 } },
        matches: [{ start: { x: 0, y: 1 }, end: { x: 4, y: 1 } }],
      },
    ]);
    unsubFrames();
    unsubEvents();
    socket.pushBinary(minimalFrameBytes('s2'));
    socket.pushJson({ kind: 'pwd', sessionId: 's2', cwd: 'C:\\other' });
    expect(frames).toHaveLength(1);
    expect(events).toHaveLength(4);
  });

  it('decodes binary image frames to image control events without emitting render frames', () => {
    const socket = new FakeSocket();
    client = createPtyWsClient('http://127.0.0.1:1', {
      wsFactory: () => socket as unknown as WebSocket,
    });
    const frames: TerminalRenderFrame[] = [];
    const events: PtyControlEvent[] = [];
    const unsubFrames = client.pty.subscribeFrames((frame) => frames.push(frame));
    const unsubEvents = client.pty.subscribeEvents((event) => events.push(event));
    const pixels = new Uint8Array([255, 0, 0, 255, 0, 255, 0, 128]);
    socket.pushBinary(imageBytes('s1', pixels));
    expect(frames).toHaveLength(0);
    expect(events).toEqual([
      {
        kind: 'image',
        sessionId: 's1',
        imageId: 42,
        generation: 7,
        width: 2,
        height: 1,
        format: 1,
        pixels,
      },
    ]);
    socket.pushBinary(minimalFrameBytes('s1'));
    expect(frames).toHaveLength(1);
    expect(events).toHaveLength(1);
    unsubFrames();
    unsubEvents();
  });

  it('propagates binary subscriber errors without misreporting decode failures', () => {
    const socket = new FakeSocket();
    client = createPtyWsClient('http://127.0.0.1:1', {
      wsFactory: () => socket as unknown as WebSocket,
    });
    const onDecodeError = vi.fn();
    setPtyWsDiagnosticsHook({
      onDecodeError,
      onWsError: vi.fn(),
      onReconnectScheduled: vi.fn(),
      onErrorFrame: vi.fn(),
    });
    try {
      const unsubFrames = client.pty.subscribeFrames(() => {
        throw new Error('frame subscriber failed');
      });
      expect(() => socket.pushBinary(minimalFrameBytes('s1'))).toThrow('frame subscriber failed');
      unsubFrames();

      const unsubEvents = client.pty.subscribeEvents(() => {
        throw new Error('image subscriber failed');
      });
      const pixels = new Uint8Array([255, 0, 0, 255, 0, 255, 0, 128]);
      expect(() => socket.pushBinary(imageBytes('s1', pixels))).toThrow('image subscriber failed');
      unsubEvents();
      expect(onDecodeError).not.toHaveBeenCalled();
    } finally {
      setPtyWsDiagnosticsHook(null);
    }
  });

  it('sends key, paste and visibility commands over the shared socket', () => {
    const socket = new FakeSocket();
    client = createPtyWsClient('http://127.0.0.1:1', {
      wsFactory: () => socket as unknown as WebSocket,
    });
    client.pty.sendKey({
      sessionId: 's1',
      key: 'enter',
      action: 'press',
      mods: ['ctrl'],
    });
    void client.pty.paste('s1', 'hello', true);
    client.pty.setVisibility('s1', true);
    client.pty.sendMouse({
      sessionId: 's1',
      action: 'press',
      button: 'left',
      mods: ['shift'],
      x: 10,
      y: 20,
    });
    client.pty.scroll({ sessionId: 's1', action: 'delta', delta: -6 });
    client.pty.setTheme('s1', {
      foreground: [1, 2, 3],
      background: [4, 5, 6],
      cursor: [7, 8, 9],
    });
    client.pty.search({ sessionId: 's1', action: 'set', query: 'alpha' });
    client.pty.search({ sessionId: 's1', action: 'next' });
    client.pty.search({ sessionId: 's1', action: 'prev' });
    client.pty.search({ sessionId: 's1', action: 'clear' });
    const sent = socket.sent.map((line) => JSON.parse(line) as Record<string, unknown>);
    expect(sent[0]).toMatchObject({
      kind: 'key',
      sessionId: 's1',
      key: 'enter',
      action: 'press',
      mods: ['ctrl'],
    });
    expect(sent[1]).toMatchObject({
      kind: 'paste',
      sessionId: 's1',
      text: 'hello',
      bracketed: true,
    });
    expect(sent[2]).toMatchObject({ kind: 'visibility', sessionId: 's1', hidden: true });
    expect(sent[3]).toMatchObject({
      kind: 'mouse',
      sessionId: 's1',
      action: 'press',
      button: 'left',
      mods: ['shift'],
      x: 10,
      y: 20,
    });
    expect(sent[4]).toMatchObject({ kind: 'scroll', sessionId: 's1', action: 'delta', delta: -6 });
    expect(sent[5]).toMatchObject({
      kind: 'theme',
      sessionId: 's1',
      foreground: [1, 2, 3],
      background: [4, 5, 6],
      cursor: [7, 8, 9],
    });
    expect(sent[6]).toMatchObject({ kind: 'search', sessionId: 's1', query: 'alpha' });
    expect(sent[7]).toMatchObject({ kind: 'searchNext', sessionId: 's1' });
    expect(sent[8]).toMatchObject({ kind: 'searchPrev', sessionId: 's1' });
    expect(sent[9]).toMatchObject({ kind: 'searchClear', sessionId: 's1' });
  });

  it('sends fractional cell metrics on resize and mouse geometry', async () => {
    const socket = new FakeSocket();
    client = createPtyWsClient('http://127.0.0.1:1', {
      wsFactory: () => socket as unknown as WebSocket,
    });
    await client.pty.resize('s1', 120, 30, 7.6171875, 15.25);
    client.pty.sendMouse({
      sessionId: 's1',
      action: 'press',
      button: 'left',
      x: 15.5,
      y: 25.25,
      geometry: {
        screenWidth: 400.5,
        screenHeight: 300.25,
        cellWidth: 7.6171875,
        cellHeight: 15.25,
      },
    });
    const sent = socket.sent.map((raw) => JSON.parse(raw) as Record<string, unknown>);
    expect(sent[0]).toMatchObject({
      kind: 'resize',
      sessionId: 's1',
      cols: 120,
      rows: 30,
      cellWidth: 7.6171875,
      cellHeight: 15.25,
    });
    expect(sent[1]).toMatchObject({
      kind: 'mouse',
      sessionId: 's1',
      x: 15.5,
      y: 25.25,
      geometry: {
        screenWidth: 400.5,
        screenHeight: 300.25,
        cellWidth: 7.6171875,
        cellHeight: 15.25,
      },
    });
  });
});
