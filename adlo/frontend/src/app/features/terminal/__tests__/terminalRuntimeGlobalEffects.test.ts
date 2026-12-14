import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { useAppStore } from '@stores/slicedStore';
import { terminalPtyRuntime } from '../terminalPtyRuntime';
import { terminalXtermPool } from '../terminalXtermPool';

describe('terminal runtime global effects', () => {
  beforeEach(() => {
    terminalPtyRuntime.reset();
  });

  afterEach(() => {
    terminalPtyRuntime.reset();
    vi.restoreAllMocks();
  });

  it('ensureStarted 只启动一次字号跟随：重复调用不重复套用', () => {
    const setFontSize = vi.spyOn(terminalXtermPool, 'setFontSize').mockImplementation(() => {});
    terminalPtyRuntime.ensureStarted();
    terminalPtyRuntime.ensureStarted();
    expect(setFontSize).toHaveBeenCalledTimes(1);
  });

  it('store 字号变化时把新值套用到存活终端', () => {
    const setFontSize = vi.spyOn(terminalXtermPool, 'setFontSize').mockImplementation(() => {});
    terminalPtyRuntime.ensureStarted();
    useAppStore.getState().setTerminalFontSize(18);
    expect(setFontSize).toHaveBeenLastCalledWith(18);
  });

  it('reset 后退订字号跟随：store 变化不再套用', () => {
    const setFontSize = vi.spyOn(terminalXtermPool, 'setFontSize').mockImplementation(() => {});
    terminalPtyRuntime.ensureStarted();
    terminalPtyRuntime.reset();
    setFontSize.mockClear();
    useAppStore.getState().setTerminalFontSize(16);
    expect(setFontSize).not.toHaveBeenCalled();
  });

  it('ensureStarted 只建一个主题观察者：主题属性变化只触发一次同步', async () => {
    const syncTheme = vi.spyOn(terminalXtermPool, 'syncTheme').mockImplementation(() => {});
    terminalPtyRuntime.ensureStarted();
    terminalPtyRuntime.ensureStarted();
    document.documentElement.setAttribute('data-theme', 'dark');
    await new Promise((resolve) => setTimeout(resolve, 0));
    expect(syncTheme).toHaveBeenCalledTimes(1);
    document.documentElement.removeAttribute('data-theme');
  });
});
