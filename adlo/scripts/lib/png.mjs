// Minimal dependency-free PNG codec for 8-bit RGB/RGBA images produced by
// Rune `--snap` and for writing diff images. No external packages.

import zlib from 'node:zlib';

const SIGNATURE = Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]);

const CRC_TABLE = (() => {
  const table = new Uint32Array(256);
  for (let n = 0; n < 256; n += 1) {
    let c = n;
    for (let k = 0; k < 8; k += 1) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
    table[n] = c >>> 0;
  }
  return table;
})();

function crc32(buffer) {
  let crc = 0xffffffff;
  for (let i = 0; i < buffer.length; i += 1) {
    crc = CRC_TABLE[(crc ^ buffer[i]) & 0xff] ^ (crc >>> 8);
  }
  return (crc ^ 0xffffffff) >>> 0;
}

function chunk(type, data) {
  const length = Buffer.alloc(4);
  length.writeUInt32BE(data.length, 0);
  const body = Buffer.concat([Buffer.from(type, 'ascii'), data]);
  const crc = Buffer.alloc(4);
  crc.writeUInt32BE(crc32(body), 0);
  return Buffer.concat([length, body, crc]);
}

/** Encode RGBA bytes as an 8-bit colour-type-6 PNG. */
export function encodePng(width, height, rgba) {
  if (!Number.isInteger(width) || !Number.isInteger(height) || width <= 0 || height <= 0) {
    throw new Error(`invalid PNG dimensions ${width}x${height}`);
  }
  if (rgba.length !== width * height * 4) {
    throw new Error('RGBA buffer size does not match dimensions');
  }
  const stride = width * 4;
  const raw = Buffer.alloc((stride + 1) * height);
  for (let y = 0; y < height; y += 1) {
    const out = y * (stride + 1);
    raw[out] = 0;
    Buffer.from(rgba.buffer, rgba.byteOffset + y * stride, stride).copy(raw, out + 1);
  }
  const ihdr = Buffer.alloc(13);
  ihdr.writeUInt32BE(width, 0);
  ihdr.writeUInt32BE(height, 4);
  ihdr[8] = 8;
  ihdr[9] = 6;
  ihdr[10] = 0;
  ihdr[11] = 0;
  ihdr[12] = 0;
  return Buffer.concat([
    SIGNATURE,
    chunk('IHDR', ihdr),
    chunk('IDAT', zlib.deflateSync(raw)),
    chunk('IEND', Buffer.alloc(0)),
  ]);
}

function paeth(a, b, c) {
  const p = a + b - c;
  const pa = Math.abs(p - a);
  const pb = Math.abs(p - b);
  const pc = Math.abs(p - c);
  if (pa <= pb && pa <= pc) return a;
  if (pb <= pc) return b;
  return c;
}

/** Decode an 8-bit non-interlaced RGB or RGBA PNG into RGBA. */
export function decodePng(buffer) {
  if (!buffer.subarray(0, 8).equals(SIGNATURE)) throw new Error('not a PNG file');
  let offset = 8;
  let width = 0;
  let height = 0;
  let colorType = 0;
  let bitDepth = 0;
  let interlace = 0;
  const idat = [];
  while (offset + 8 <= buffer.length) {
    const length = buffer.readUInt32BE(offset);
    const type = buffer.toString('ascii', offset + 4, offset + 8);
    const data = buffer.subarray(offset + 8, offset + 8 + length);
    offset += 12 + length;
    if (type === 'IHDR') {
      width = data.readUInt32BE(0);
      height = data.readUInt32BE(4);
      bitDepth = data[8];
      colorType = data[9];
      interlace = data[12];
    } else if (type === 'IDAT') {
      idat.push(data);
    } else if (type === 'IEND') {
      break;
    }
  }
  if (!width || !height) throw new Error('PNG has no IHDR');
  if (bitDepth !== 8 || interlace !== 0) {
    throw new Error(`unsupported PNG (bitDepth=${bitDepth}, interlace=${interlace})`);
  }
  const channels = colorType === 6 ? 4 : colorType === 2 ? 3 : colorType === 0 ? 1 : colorType === 4 ? 2 : 0;
  if (!channels) throw new Error(`unsupported PNG colour type ${colorType}`);
  const inflated = zlib.inflateSync(Buffer.concat(idat));
  const stride = width * channels;
  const unfiltered = Buffer.alloc(stride * height);
  for (let y = 0; y < height; y += 1) {
    const src = y * (stride + 1);
    const filter = inflated[src];
    const dst = y * stride;
    for (let x = 0; x < stride; x += 1) {
      const left = x >= channels ? unfiltered[dst + x - channels] : 0;
      const up = y > 0 ? unfiltered[dst - stride + x] : 0;
      const upLeft = y > 0 && x >= channels ? unfiltered[dst - stride + x - channels] : 0;
      let value = inflated[src + 1 + x];
      if (filter === 1) value = (value + left) & 0xff;
      else if (filter === 2) value = (value + up) & 0xff;
      else if (filter === 3) value = (value + Math.floor((left + up) / 2)) & 0xff;
      else if (filter === 4) value = (value + paeth(left, up, upLeft)) & 0xff;
      else if (filter !== 0) throw new Error(`unsupported PNG filter ${filter}`);
      unfiltered[dst + x] = value;
    }
  }
  if (channels === 4) return { width, height, data: unfiltered };
  const rgba = Buffer.alloc(width * height * 4);
  for (let i = 0; i < width * height; i += 1) {
    const s = i * channels;
    const d = i * 4;
    if (channels === 3) {
      rgba[d] = unfiltered[s];
      rgba[d + 1] = unfiltered[s + 1];
      rgba[d + 2] = unfiltered[s + 2];
      rgba[d + 3] = 255;
    } else if (channels === 1) {
      rgba[d] = unfiltered[s];
      rgba[d + 1] = unfiltered[s];
      rgba[d + 2] = unfiltered[s];
      rgba[d + 3] = 255;
    } else {
      rgba[d] = unfiltered[s];
      rgba[d + 1] = unfiltered[s];
      rgba[d + 2] = unfiltered[s];
      rgba[d + 3] = unfiltered[s + 1];
    }
  }
  return { width, height, data: rgba };
}

/**
 * Compare two RGBA images. The diff image shows common pixels dimmed and
 * changed/extra pixels in red (or magenta for size mismatch extra area).
 */
export function diffImages(before, after, tolerance = 0) {
  const width = Math.max(before.width, after.width);
  const height = Math.max(before.height, after.height);
  const diff = Buffer.alloc(width * height * 4);
  let changedPixels = 0;
  let maxChannelDelta = 0;
  let channelDeltaSum = 0;
  for (let y = 0; y < height; y += 1) {
    for (let x = 0; x < width; x += 1) {
      const d = (y * width + x) * 4;
      const inBefore = x < before.width && y < before.height;
      const inAfter = x < after.width && y < after.height;
      if (!inBefore || !inAfter) {
        diff[d] = 255;
        diff[d + 1] = 0;
        diff[d + 2] = 255;
        diff[d + 3] = 255;
        changedPixels += 1;
        continue;
      }
      const b = (y * before.width + x) * 4;
      const a = (y * after.width + x) * 4;
      const delta = Math.max(
        Math.abs(before.data[b] - after.data[a]),
        Math.abs(before.data[b + 1] - after.data[a + 1]),
        Math.abs(before.data[b + 2] - after.data[a + 2]),
        Math.abs(before.data[b + 3] - after.data[a + 3]),
      );
      maxChannelDelta = Math.max(maxChannelDelta, delta);
      channelDeltaSum += delta;
      if (delta > tolerance) {
        changedPixels += 1;
        diff[d] = 255;
        diff[d + 1] = Math.max(0, 170 - Math.min(170, delta));
        diff[d + 2] = 0;
        diff[d + 3] = 255;
      } else {
        const lum = Math.round((after.data[a] * 0.2126 + after.data[a + 1] * 0.7152 + after.data[a + 2] * 0.0722) * 0.35);
        diff[d] = lum;
        diff[d + 1] = lum;
        diff[d + 2] = lum;
        diff[d + 3] = 255;
      }
    }
  }
  const totalPixels = width * height;
  return {
    diff,
    width,
    height,
    changedPixels,
    totalPixels,
    diffRatio: changedPixels / totalPixels,
    maxChannelDelta,
    meanChannelDelta: channelDeltaSum / totalPixels,
    sizeMismatch: before.width !== after.width || before.height !== after.height,
  };
}
