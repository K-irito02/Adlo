import { describe, expect, it, vi, beforeEach } from 'vitest';
import type { DigitalLifeBridge } from '../shared/ipc/digital-life';
import { UNAVAILABLE_DEFAULT_BROWSER_STATUS } from '../shared/ipc/unsupported';
import { mockWindow } from '../mock/mock-window';
import { createPreviewWindowBridge } from './preview-window';

const requestPreviewApi = vi.hoisted(() => vi.fn(async () => ({ ok: true as const, data: true })));

vi.mock('../shared/ipc/preview-api', () => ({ requestPreviewApi }));

type MockWindow = DigitalLifeBridge['window'];

function createBridge(mockWindow: MockWindow) {
  return createPreviewWindowBridge(mockWindow).window;
}

describe('preview window bridge', () => {
  beforeEach(() => {
    vi.clearAllMocks();
  });

  it('routes openPath to the same-machine preview service instead of pretending it worked', async () => {
    const window = createBridge({} as MockWindow);

    const result = await window.openPath('C:/adlo/logs');

    expect(requestPreviewApi).toHaveBeenCalledWith('/system/open-path', {
      method: 'POST',
      body: JSON.stringify({ path: 'C:/adlo/logs' }),
    });
    expect(result).toEqual({ ok: true, data: true });
  });

  it('inherits the mock window shared unavailable default-browser status', async () => {
    const window = createPreviewWindowBridge(mockWindow).window;

    expect(await window.getDefaultBrowserStatus()).toBe(UNAVAILABLE_DEFAULT_BROWSER_STATUS);
    expect(await window.openDefaultBrowserSettings()).toBe(UNAVAILABLE_DEFAULT_BROWSER_STATUS);
  });

  it('does not override default-browser methods provided by the injected mock window', async () => {
    const status = {
      supported: true,
      isDefault: false,
      httpDefault: true,
      httpsDefault: false,
      htmlDefault: false,
    };
    const injectedStatus = vi.fn(async () => status);
    const injectedSettings = vi.fn(async () => status);
    const window = createBridge({
      ...mockWindow,
      getDefaultBrowserStatus: injectedStatus,
      openDefaultBrowserSettings: injectedSettings,
    } as MockWindow);

    expect(window.getDefaultBrowserStatus).toBe(injectedStatus);
    expect(window.openDefaultBrowserSettings).toBe(injectedSettings);
    expect(await window.getDefaultBrowserStatus()).toBe(status);
    expect(await window.openDefaultBrowserSettings()).toBe(status);
  });
});
