/**
 * `/pty` 二进制渲染帧协议解码（与 `crates/server/src/terminal_engine.rs` 的
 * `encode_render_frame` 一一对应）。
 *
 * 帧布局（小端）：
 * - u8 = 1（WIRE_RENDER_FRAME）
 * - str sessionId（u16 长度 + UTF-8）
 * - u8 flags（bit0 = full）
 * - u16 cols / u16 rows / u8 dirty（0 false / 1 partial / 2 full）
 * - cursor: u16 viewportX / i32 viewportY / u8 flags / u8 style
 * - colors: bg rgb / fg rgb / cursor rgb / u8 cursorHasValue
 * - 仅 full：256 × rgb palette
 * - u16 rowCount；每行 i32 y / u8 rowFlags / u16 selStart / u16 selEnd / u16 cellCount；
 *   每 cell：str text / u16 flags / fg rgb / bg rgb / u8 underlinePresent (+rgb) / u8 selected
 * - u16 imageCount；每 placement 19 字段
 * - u64 imagePlacementsGeneration
 *
 * 图片像素帧（WIRE_IMAGE_FRAME = 2，增量发送，按 imageId + generation 缓存）：
 * - u8 = 2
 * - str sessionId
 * - u32 imageId
 * - u64 generation
 * - u32 width / u32 height
 * - u8 format（0 RGB / 1 RGBA / 3 GrayAlpha / 4 Gray）
 * - u32 pixelBytesLength
 * - bytes pixels
 */

export interface TerminalRgb {
  r: number;
  g: number;
  b: number;
}

export interface TerminalCursor {
  viewportX: number;
  viewportY: number;
  viewportHasValue: boolean;
  wideTail: boolean;
  visible: boolean;
  blinking: boolean;
  passwordInput: boolean;
  style: 'bar' | 'block' | 'underline' | 'block-hollow';
}

export interface TerminalColors {
  background: TerminalRgb;
  foreground: TerminalRgb;
  cursor: TerminalRgb;
  cursorHasValue: boolean;
  palette?: TerminalRgb[];
}

export interface TerminalCell {
  text: string;
  flags: number;
  fg: TerminalRgb;
  bg: TerminalRgb;
  underlineColor?: TerminalRgb;
  selected: boolean;
}

export interface TerminalRow {
  y: number;
  dirty: boolean;
  selection?: { start: number; end: number };
  cells: TerminalCell[];
}

export interface TerminalImagePlacement {
  protocol: number;
  imageId: number;
  imageGeneration: number;
  layer: number;
  z: number;
  viewportCol: number;
  viewportRow: number;
  gridCols: number;
  gridRows: number;
  cellOffsetX: number;
  cellOffsetY: number;
  pixelWidth: number;
  pixelHeight: number;
  sourceX: number;
  sourceY: number;
  sourceWidth: number;
  sourceHeight: number;
  kittyPlacementId: number;
  kittyKind: number;
}

export interface TerminalImageData {
  sessionId: string;
  imageId: number;
  generation: number;
  width: number;
  height: number;
  format: number;
  pixels: Uint8Array;
}

export interface TerminalRenderFrame {
  sessionId: string;
  full: boolean;
  cols: number;
  rows: number;
  dirty: 0 | 1 | 2;
  cursor: TerminalCursor;
  colors: TerminalColors;
  rowsData: TerminalRow[];
  images: TerminalImagePlacement[];
  imagePlacementsGeneration: number;
}

export class TerminalProtocolError extends Error {}

class FrameReader {
  private readonly view: DataView;
  private offset = 0;

  constructor(private readonly bytes: Uint8Array) {
    this.view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  }

  get remaining(): number {
    return this.bytes.byteLength - this.offset;
  }

  u8(): number {
    this.need(1);
    return this.view.getUint8(this.offset++);
  }

  u16(): number {
    this.need(2);
    const value = this.view.getUint16(this.offset, true);
    this.offset += 2;
    return value;
  }

  u32(): number {
    this.need(4);
    const value = this.view.getUint32(this.offset, true);
    this.offset += 4;
    return value;
  }

  i32(): number {
    this.need(4);
    const value = this.view.getInt32(this.offset, true);
    this.offset += 4;
    return value;
  }

  u64(): number {
    this.need(8);
    const value = this.view.getBigUint64(this.offset, true);
    this.offset += 8;
    return Number(value);
  }

  rgb(): TerminalRgb {
    this.need(3);
    const r = this.bytes[this.offset];
    const g = this.bytes[this.offset + 1];
    const b = this.bytes[this.offset + 2];
    this.offset += 3;
    return { r, g, b };
  }

  text(): string {
    const length = this.u16();
    this.need(length);
    const slice = this.bytes.subarray(this.offset, this.offset + length);
    this.offset += length;
    return new TextDecoder().decode(slice);
  }

  readBytes(length: number): Uint8Array {
    this.need(length);
    const slice = this.bytes.slice(this.offset, this.offset + length);
    this.offset += length;
    return slice;
  }

  private need(count: number): void {
    if (this.offset + count > this.bytes.byteLength) {
      throw new TerminalProtocolError('render frame truncated');
    }
  }
}

function toUint8Array(data: ArrayBuffer | ArrayBufferView): Uint8Array {
  if (data instanceof Uint8Array) {
    return data;
  }
  if (ArrayBuffer.isView(data)) {
    return new Uint8Array(data.buffer, data.byteOffset, data.byteLength);
  }
  return new Uint8Array(data);
}

export function decodeRenderFrame(input: ArrayBuffer | ArrayBufferView): TerminalRenderFrame {
  const reader = new FrameReader(toUint8Array(input));
  const messageType = reader.u8();
  if (messageType !== 1) {
    throw new TerminalProtocolError(`unsupported terminal frame type ${messageType}`);
  }
  const sessionId = reader.text();
  const flags = reader.u8();
  const full = (flags & 1) !== 0;
  const cols = reader.u16();
  const rows = reader.u16();
  const dirtyRaw = reader.u8();
  const dirty: 0 | 1 | 2 = dirtyRaw === 0 ? 0 : dirtyRaw === 1 ? 1 : 2;

  const viewportX = reader.u16();
  const viewportY = reader.i32();
  const cursorFlags = reader.u8();
  const styleRaw = reader.u8();
  const style: TerminalCursor['style'] =
    styleRaw === 1
      ? 'block'
      : styleRaw === 2
        ? 'underline'
        : styleRaw === 3
          ? 'block-hollow'
          : 'bar';
  const cursor: TerminalCursor = {
    viewportX,
    viewportY,
    viewportHasValue: (cursorFlags & 1) !== 0,
    wideTail: (cursorFlags & 2) !== 0,
    visible: (cursorFlags & 4) !== 0,
    blinking: (cursorFlags & 8) !== 0,
    passwordInput: (cursorFlags & 16) !== 0,
    style,
  };

  const background = reader.rgb();
  const foreground = reader.rgb();
  const cursorColor = reader.rgb();
  const cursorHasValue = reader.u8() !== 0;
  const colors: TerminalColors = {
    background,
    foreground,
    cursor: cursorColor,
    cursorHasValue,
  };
  if (full) {
    const palette: TerminalRgb[] = [];
    for (let i = 0; i < 256; i += 1) {
      palette.push(reader.rgb());
    }
    colors.palette = palette;
  }

  const rowCount = reader.u16();
  const rowsData: TerminalRow[] = [];
  for (let i = 0; i < rowCount; i += 1) {
    const y = reader.i32();
    const rowFlags = reader.u8();
    const selStart = reader.u16();
    const selEnd = reader.u16();
    const cellCount = reader.u16();
    const cells: TerminalCell[] = [];
    for (let c = 0; c < cellCount; c += 1) {
      const text = reader.text();
      const flagsValue = reader.u16();
      const fg = reader.rgb();
      const bg = reader.rgb();
      const underlinePresent = reader.u8() !== 0;
      const underlineColor = underlinePresent ? reader.rgb() : undefined;
      const selected = reader.u8() !== 0;
      cells.push({ text, flags: flagsValue, fg, bg, underlineColor, selected });
    }
    rowsData.push({
      y,
      dirty: (rowFlags & 1) !== 0,
      selection: (rowFlags & 2) !== 0 ? { start: selStart, end: selEnd } : undefined,
      cells,
    });
  }

  const imageCount = reader.u16();
  const images: TerminalImagePlacement[] = [];
  for (let i = 0; i < imageCount; i += 1) {
    images.push({
      protocol: reader.u32(),
      imageId: reader.u32(),
      imageGeneration: reader.u64(),
      layer: reader.u32(),
      z: reader.i32(),
      viewportCol: reader.i32(),
      viewportRow: reader.i32(),
      gridCols: reader.u32(),
      gridRows: reader.u32(),
      cellOffsetX: reader.u32(),
      cellOffsetY: reader.u32(),
      pixelWidth: reader.u32(),
      pixelHeight: reader.u32(),
      sourceX: reader.u32(),
      sourceY: reader.u32(),
      sourceWidth: reader.u32(),
      sourceHeight: reader.u32(),
      kittyPlacementId: reader.u32(),
      kittyKind: reader.u32(),
    });
  }
  const imagePlacementsGeneration = reader.u64();

  return {
    sessionId,
    full,
    cols,
    rows,
    dirty,
    cursor,
    colors,
    rowsData,
    images,
    imagePlacementsGeneration,
  };
}

export function decodeImageFrame(input: ArrayBuffer | ArrayBufferView): TerminalImageData {
  const reader = new FrameReader(toUint8Array(input));
  const messageType = reader.u8();
  if (messageType !== 2) {
    throw new TerminalProtocolError(`unsupported terminal image frame type ${messageType}`);
  }
  const sessionId = reader.text();
  const imageId = reader.u32();
  const generation = reader.u64();
  const width = reader.u32();
  const height = reader.u32();
  const format = reader.u8();
  const byteLength = reader.u32();
  const pixels = reader.readBytes(byteLength);
  return { sessionId, imageId, generation, width, height, format, pixels };
}

export const CELL_FLAG_BOLD = 1;
export const CELL_FLAG_ITALIC = 2;
export const CELL_FLAG_FAINT = 4;
export const CELL_FLAG_INVERSE = 16;
export const CELL_FLAG_INVISIBLE = 32;
export const CELL_FLAG_STRIKETHROUGH = 64;
export const CELL_FLAG_OVERLINE = 128;
export const CELL_UNDERLINE_SHIFT = 8;
export const CELL_UNDERLINE_MASK = 7;
