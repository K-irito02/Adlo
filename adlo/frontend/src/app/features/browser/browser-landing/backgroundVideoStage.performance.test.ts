// @vitest-environment jsdom
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import * as mod from './backgroundVideoStage';

let rafId = 0;
const rafQueue = new Map<number, FrameRequestCallback>();

function installRafStubs() {
  vi.stubGlobal('requestAnimationFrame', (cb: FrameRequestCallback) => {
    rafId += 1;
    rafQueue.set(rafId, cb);
    return rafId;
  });
  vi.stubGlobal('cancelAnimationFrame', (id: number) => {
    rafQueue.delete(id);
  });
}

function setVisibility(state: DocumentVisibilityState) {
  Object.defineProperty(document, 'visibilityState', {
    configurable: true,
    get: () => state,
  });
  Object.defineProperty(document, 'hidden', {
    configurable: true,
    get: () => state === 'hidden',
  });
}

function createVideoSpies() {
  const play = vi.fn(() => Promise.resolve());
  const pause = vi.fn();
  const load = vi.fn();
  Object.defineProperty(HTMLMediaElement.prototype, 'play', {
    configurable: true,
    value: play,
  });
  Object.defineProperty(HTMLMediaElement.prototype, 'pause', {
    configurable: true,
    value: pause,
  });
  Object.defineProperty(HTMLMediaElement.prototype, 'load', {
    configurable: true,
    value: load,
  });
  return { play, pause };
}

beforeEach(() => {
  document.body.innerHTML = '';
  rafQueue.clear();
  rafId = 0;
  installRafStubs();
  setVisibility('visible');
});

afterEach(() => {
  document.body.innerHTML = '';
  vi.unstubAllGlobals();
});

describe('backgroundVideoStage 隐藏面资源控制', () => {
  it('所有 surface 不可见时不启动 rAF，也不在后台播放主视频', () => {
    const { play, pause } = createVideoSpies();
    const canvas = document.createElement('canvas');
    document.body.appendChild(canvas);

    const dispose = mod.registerVideoSurface(canvas, {
      fit: 'cover',
      adjust: { scale: 1, offsetX: 0, offsetY: 0 },
    });
    mod.applyVideoStageConfig({ key: 'bg-1', url: 'blob:bg', muted: true, volume: 0 });

    expect(rafQueue.size).toBe(0);
    expect(play).not.toHaveBeenCalled();

    mod.setVideoSurfaceActive(canvas, true);
    expect(play).toHaveBeenCalledTimes(1);
    expect(rafQueue.size).toBe(1);

    mod.setVideoSurfaceActive(canvas, false);
    expect(pause).toHaveBeenCalled();
    expect(rafQueue.size).toBe(0);

    dispose();
  });

  it('文档隐藏时停止 rAF 并暂停，恢复可见后按活动面恢复', () => {
    const { play, pause } = createVideoSpies();
    const canvas = document.createElement('canvas');
    document.body.appendChild(canvas);
    const dispose = mod.registerVideoSurface(canvas, {
      fit: 'cover',
      adjust: { scale: 1, offsetX: 0, offsetY: 0 },
    });
    mod.applyVideoStageConfig({ key: 'bg-2', url: 'blob:bg2', muted: true, volume: 0 });
    mod.setVideoSurfaceActive(canvas, true);
    const playCallsBefore = play.mock.calls.length;
    expect(rafQueue.size).toBe(1);

    setVisibility('hidden');
    document.dispatchEvent(new Event('visibilitychange'));
    expect(pause).toHaveBeenCalled();
    expect(rafQueue.size).toBe(0);

    setVisibility('visible');
    document.dispatchEvent(new Event('visibilitychange'));
    expect(play.mock.calls.length).toBeGreaterThan(playCallsBefore);
    expect(rafQueue.size).toBe(1);

    dispose();
  });
});
