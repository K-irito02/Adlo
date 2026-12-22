import { describe, expect, it } from 'vitest';
import { TerminalImageCache } from './terminalImageCache';

describe('TerminalImageCache', () => {
  it('normalizes RGBA, RGB, GrayAlpha and Gray source formats to RGBA', () => {
    const cache = new TerminalImageCache();
    expect(
      cache.apply({
        sessionId: 's1',
        imageId: 1,
        generation: 1,
        width: 1,
        height: 1,
        format: 1,
        pixels: new Uint8Array([1, 2, 3, 4]),
      }),
    ).toBe(true);
    expect(cache.resources().get(1)?.rgba).toEqual(new Uint8Array([1, 2, 3, 4]));

    expect(
      cache.apply({
        sessionId: 's1',
        imageId: 2,
        generation: 1,
        width: 1,
        height: 1,
        format: 0,
        pixels: new Uint8Array([10, 20, 30]),
      }),
    ).toBe(true);
    expect(cache.resources().get(2)?.rgba).toEqual(new Uint8Array([10, 20, 30, 255]));

    expect(
      cache.apply({
        sessionId: 's1',
        imageId: 3,
        generation: 1,
        width: 1,
        height: 1,
        format: 3,
        pixels: new Uint8Array([90, 128]),
      }),
    ).toBe(true);
    expect(cache.resources().get(3)?.rgba).toEqual(new Uint8Array([90, 90, 90, 128]));

    expect(
      cache.apply({
        sessionId: 's1',
        imageId: 4,
        generation: 1,
        width: 1,
        height: 1,
        format: 4,
        pixels: new Uint8Array([45]),
      }),
    ).toBe(true);
    expect(cache.resources().get(4)?.rgba).toEqual(new Uint8Array([45, 45, 45, 255]));
  });

  it('rejects malformed or unsupported payloads and duplicate generations', () => {
    const cache = new TerminalImageCache();
    expect(
      cache.apply({
        sessionId: 's1',
        imageId: 5,
        generation: 1,
        width: 2,
        height: 2,
        format: 1,
        pixels: new Uint8Array([1, 2, 3, 4]),
      }),
    ).toBe(false);
    expect(
      cache.apply({
        sessionId: 's1',
        imageId: 5,
        generation: 1,
        width: 1,
        height: 1,
        format: 2,
        pixels: new Uint8Array([1, 2, 3, 4]),
      }),
    ).toBe(false);
    expect(cache.resources().size).toBe(0);

    const image = {
      sessionId: 's1',
      imageId: 5,
      generation: 1,
      width: 1,
      height: 1,
      format: 1,
      pixels: new Uint8Array([1, 2, 3, 4]),
    };
    expect(cache.apply(image)).toBe(true);
    expect(cache.apply(image)).toBe(false);
    expect(cache.resources().get(5)?.generation).toBe(1);
    expect(cache.apply({ ...image, generation: 2, pixels: new Uint8Array([9, 9, 9, 255]) })).toBe(
      true,
    );
    expect(cache.resources().get(5)?.generation).toBe(2);
    expect(cache.resources().get(5)?.rgba.byteLength).toBe(4);
  });

  it('evicts oldest entries when over budget and releases on prune/clear', () => {
    const cache = new TerminalImageCache(4);
    const image = (imageId: number, generation = 1) => ({
      sessionId: 's1',
      imageId,
      generation,
      width: 1,
      height: 1,
      format: 1,
      pixels: new Uint8Array([imageId, 2, 3, 255]),
    });
    expect(cache.apply(image(1))).toBe(true);
    expect(cache.apply(image(2))).toBe(true);
    expect(cache.resources().has(1)).toBe(false);
    expect(cache.resources().has(2)).toBe(true);

    expect(cache.apply(image(3))).toBe(true);
    expect(cache.resources().size).toBe(1);
    expect(cache.resources().has(2)).toBe(false);
    expect(cache.resources().has(3)).toBe(true);

    cache.prune(new Set([3]));
    expect(cache.resources().size).toBe(1);
    expect(cache.resources().has(3)).toBe(true);
    cache.prune(new Set<number>());
    expect(cache.resources().size).toBe(0);

    expect(cache.apply({ ...image(4), width: 3, height: 3, pixels: new Uint8Array(36) })).toBe(
      false,
    );
    cache.clear();
    expect(cache.resources().size).toBe(0);
  });
});
