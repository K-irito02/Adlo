import { describe, expect, it } from 'vitest';
import {
  decodeImageFrame,
  decodeRenderFrame,
  TerminalProtocolError,
  type TerminalRenderFrame,
} from '../terminal-protocol';

class FrameBuilder {
  private readonly bytes: number[] = [];
  u8(value: number): this {
    this.bytes.push(value & 0xff);
    return this;
  }
  u16(value: number): this {
    this.bytes.push(value & 0xff, (value >> 8) & 0xff);
    return this;
  }
  u32(value: number): this {
    this.bytes.push(value & 0xff, (value >> 8) & 0xff, (value >> 16) & 0xff, (value >> 24) & 0xff);
    return this;
  }
  i32(value: number): this {
    const view = new DataView(new ArrayBuffer(4));
    view.setInt32(0, value, true);
    for (let i = 0; i < 4; i += 1) {
      this.bytes.push(view.getUint8(i));
    }
    return this;
  }
  u64(value: number): this {
    const view = new DataView(new ArrayBuffer(8));
    view.setBigUint64(0, BigInt(value), true);
    for (let i = 0; i < 8; i += 1) {
      this.bytes.push(view.getUint8(i));
    }
    return this;
  }
  rgb(r: number, g: number, b: number): this {
    return this.u8(r).u8(g).u8(b);
  }
  raw(values: number[] | Uint8Array): this {
    values.forEach((byte) => this.bytes.push(byte));
    return this;
  }
  text(value: string): this {
    const encoded = new TextEncoder().encode(value);
    this.u16(encoded.length);
    encoded.forEach((byte) => this.bytes.push(byte));
    return this;
  }
  finish(): Uint8Array {
    return new Uint8Array(this.bytes);
  }
}

function buildFrame(options: { full: boolean }): Uint8Array {
  const b = new FrameBuilder();
  b.u8(1);
  b.text('pty_1');
  b.u8(options.full ? 1 : 0);
  b.u16(10)
    .u16(2)
    .u8(options.full ? 2 : 1);
  b.u16(3)
    .i32(1)
    .u8(4 | 1 | 2)
    .u8(1);
  b.rgb(10, 20, 30).rgb(200, 210, 220).rgb(255, 0, 0).u8(1);
  if (options.full) {
    for (let i = 0; i < 256; i += 1) {
      b.rgb(i, i, i);
    }
  }
  b.u16(1);
  b.i32(0).u8(3).u16(1).u16(3).u16(2);
  // cell 0: "A" bold + underline color
  b.text('A').u16(1).rgb(1, 2, 3).rgb(4, 5, 6).u8(1).rgb(7, 8, 9).u8(1);
  // cell 1: wide char tail empty
  b.text('').u16(0).rgb(1, 2, 3).rgb(4, 5, 6).u8(0).u8(0);
  b.u16(1);
  b.u32(1).u32(42).u64(99).u32(2).i32(-1).i32(3).i32(4).u32(5).u32(6).u32(7).u32(8);
  b.u32(100).u32(200).u32(1).u32(2).u32(50).u32(60).u32(11).u32(12);
  b.u64(777);
  return b.finish();
}

describe('terminal-protocol render frame decoder', () => {
  it('decodes full frame including palette, cells, selection and images', () => {
    const bytes = buildFrame({ full: true });
    const frame = decodeRenderFrame(bytes);
    expect(frame.sessionId).toBe('pty_1');
    expect(frame.full).toBe(true);
    expect(frame.cols).toBe(10);
    expect(frame.rows).toBe(2);
    expect(frame.dirty).toBe(2);
    expect(frame.cursor).toMatchObject({
      viewportX: 3,
      viewportY: 1,
      viewportHasValue: true,
      wideTail: true,
      visible: true,
      blinking: false,
      passwordInput: false,
      style: 'block',
    });
    expect(frame.colors.palette).toHaveLength(256);
    expect(frame.colors.palette?.[255]).toEqual({ r: 255, g: 255, b: 255 });
    expect(frame.rowsData).toHaveLength(1);
    const row = frame.rowsData[0];
    expect(row).toMatchObject({ y: 0, dirty: true, selection: { start: 1, end: 3 } });
    expect(row.cells[0]).toEqual({
      text: 'A',
      flags: 1,
      fg: { r: 1, g: 2, b: 3 },
      bg: { r: 4, g: 5, b: 6 },
      underlineColor: { r: 7, g: 8, b: 9 },
      selected: true,
    });
    expect(row.cells[1].text).toBe('');
    expect(frame.images).toHaveLength(1);
    expect(frame.images[0]).toMatchObject({
      protocol: 1,
      imageId: 42,
      imageGeneration: 99,
      layer: 2,
      z: -1,
      viewportCol: 3,
      viewportRow: 4,
      gridCols: 5,
      gridRows: 6,
      cellOffsetX: 7,
      cellOffsetY: 8,
      pixelWidth: 100,
      pixelHeight: 200,
      sourceX: 1,
      sourceY: 2,
      sourceWidth: 50,
      sourceHeight: 60,
      kittyPlacementId: 11,
      kittyKind: 12,
    });
    expect(frame.imagePlacementsGeneration).toBe(777);
  });

  it('decodes image pixel frames with generation and format', () => {
    const pixels = new Uint8Array([255, 0, 0, 255, 0, 255, 0, 128]);
    const bytes = new FrameBuilder()
      .u8(2)
      .text('pty_1')
      .u32(42)
      .u64(99)
      .u32(2)
      .u32(1)
      .u8(1)
      .u32(pixels.length)
      .raw(pixels)
      .finish();
    const image = decodeImageFrame(bytes);
    expect(image).toEqual({
      sessionId: 'pty_1',
      imageId: 42,
      generation: 99,
      width: 2,
      height: 1,
      format: 1,
      pixels: new Uint8Array([255, 0, 0, 255, 0, 255, 0, 128]),
    });
    expect(() => decodeImageFrame(new Uint8Array([1, 0, 0]))).toThrow(TerminalProtocolError);
    expect(() => decodeImageFrame(bytes.slice(0, bytes.length - 1))).toThrow(TerminalProtocolError);
  });

  it('decodes partial frame without palette and copies ArrayBuffer input', () => {
    const bytes = buildFrame({ full: false });
    const buffer = bytes.buffer.slice(bytes.byteOffset, bytes.byteOffset + bytes.byteLength);
    const frame = decodeRenderFrame(buffer);
    expect(frame.full).toBe(false);
    expect(frame.colors.palette).toBeUndefined();
    expect(frame.dirty).toBe(1);
    expect(frame.rowsData[0].cells[0].selected).toBe(true);
  });

  it('rejects unsupported frame type and truncated input', () => {
    expect(() => decodeRenderFrame(new Uint8Array([2, 0, 0]))).toThrow(TerminalProtocolError);
    const bytes = buildFrame({ full: true });
    expect(() => decodeRenderFrame(bytes.slice(0, 10))).toThrow(TerminalProtocolError);
  });

  it('round-trips values matching server layout typed shape', () => {
    const frame: TerminalRenderFrame = decodeRenderFrame(buildFrame({ full: true }));
    expect(frame.rowsData[0].cells).toHaveLength(2);
  });
});
