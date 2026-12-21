import type { TerminalImageData } from '@shared/ipc/terminal-protocol';

/** 单张已解码的终端图片（当前实现归一化为 RGBA，供 WebGL/Canvas2D 直接消费）。 */
export interface TerminalImageResource {
  imageId: number;
  generation: number;
  width: number;
  height: number;
  rgba: Uint8Array;
}

const DEFAULT_MAX_BYTES = 32 * 1024 * 1024;

function normalizeToRgba(
  width: number,
  height: number,
  format: number,
  pixels: Uint8Array,
): Uint8Array | null {
  const pixelCount = width * height;
  if (width <= 0 || height <= 0 || pixelCount <= 0) {
    return null;
  }
  // KittyImageFormat: 0 RGB / 1 RGBA / 3 GrayAlpha / 4 Gray
  if (format === 1) {
    if (pixels.length < pixelCount * 4) {
      return null;
    }
    return pixels.length === pixelCount * 4 ? pixels : pixels.slice(0, pixelCount * 4);
  }
  if (format === 0) {
    if (pixels.length < pixelCount * 3) {
      return null;
    }
    const out = new Uint8Array(pixelCount * 4);
    for (let i = 0; i < pixelCount; i += 1) {
      out[i * 4] = pixels[i * 3];
      out[i * 4 + 1] = pixels[i * 3 + 1];
      out[i * 4 + 2] = pixels[i * 3 + 2];
      out[i * 4 + 3] = 255;
    }
    return out;
  }
  if (format === 3) {
    if (pixels.length < pixelCount * 2) {
      return null;
    }
    const out = new Uint8Array(pixelCount * 4);
    for (let i = 0; i < pixelCount; i += 1) {
      const gray = pixels[i * 2];
      out[i * 4] = gray;
      out[i * 4 + 1] = gray;
      out[i * 4 + 2] = gray;
      out[i * 4 + 3] = pixels[i * 2 + 1];
    }
    return out;
  }
  if (format === 4) {
    if (pixels.length < pixelCount) {
      return null;
    }
    const out = new Uint8Array(pixelCount * 4);
    for (let i = 0; i < pixelCount; i += 1) {
      const gray = pixels[i];
      out[i * 4] = gray;
      out[i * 4 + 1] = gray;
      out[i * 4 + 2] = gray;
      out[i * 4 + 3] = 255;
    }
    return out;
  }
  return null;
}

/**
 * 有界图片缓存：按 imageId + generation 缓存，超预算按插入顺序淘汰；
 * prune/clear 用于随视口变化与会话销毁释放内存。
 */
export class TerminalImageCache {
  private readonly entries = new Map<number, TerminalImageResource>();
  private totalBytes = 0;
  private readonly maxBytes: number;

  constructor(maxBytes = DEFAULT_MAX_BYTES) {
    this.maxBytes = Math.max(1, maxBytes);
  }

  apply(image: TerminalImageData): boolean {
    const rgba = normalizeToRgba(image.width, image.height, image.format, image.pixels);
    if (!rgba) {
      return false;
    }
    const existing = this.entries.get(image.imageId);
    if (existing && existing.generation === image.generation) {
      return false;
    }
    if (existing) {
      this.totalBytes -= existing.rgba.byteLength;
      this.entries.delete(image.imageId);
    }
    if (rgba.byteLength > this.maxBytes) {
      return false;
    }
    this.entries.set(image.imageId, {
      imageId: image.imageId,
      generation: image.generation,
      width: image.width,
      height: image.height,
      rgba,
    });
    this.totalBytes += rgba.byteLength;
    while (this.totalBytes > this.maxBytes) {
      const oldest = this.entries.keys().next();
      if (oldest.done) {
        break;
      }
      const entry = this.entries.get(oldest.value);
      if (entry) {
        this.totalBytes -= entry.rgba.byteLength;
      }
      this.entries.delete(oldest.value);
    }
    return true;
  }

  get(imageId: number, generation?: number): TerminalImageResource | undefined {
    const entry = this.entries.get(imageId);
    if (!entry) {
      return undefined;
    }
    if (generation !== undefined && entry.generation !== generation) {
      return undefined;
    }
    return entry;
  }

  resources(): ReadonlyMap<number, TerminalImageResource> {
    return this.entries;
  }

  prune(activeImageIds: ReadonlySet<number>): void {
    for (const [imageId, entry] of this.entries) {
      if (!activeImageIds.has(imageId)) {
        this.totalBytes -= entry.rgba.byteLength;
        this.entries.delete(imageId);
      }
    }
  }

  clear(): void {
    this.entries.clear();
    this.totalBytes = 0;
  }

  get sizeBytes(): number {
    return this.totalBytes;
  }

  get size(): number {
    return this.entries.size;
  }
}
