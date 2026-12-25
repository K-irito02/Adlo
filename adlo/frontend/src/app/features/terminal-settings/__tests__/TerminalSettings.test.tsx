import { act, cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { TCopyProvider } from '@i18n/TCopyContext';
import { zhCN } from '@i18n/zh-CN';
import type { CopyDict } from '@i18n/types';
import type { WslDetectionResult } from '@shared/ipc/env';
import { useAppStore } from '@stores/slicedStore';
import { TerminalSettings } from '../TerminalSettings';

const t = zhCN as unknown as CopyDict;
let detectWsl: ReturnType<typeof vi.fn>;

function detection(overrides: Partial<WslDetectionResult> = {}): WslDetectionResult {
  return { supported: true, distros: [], ...overrides };
}

function setBridge(env: unknown) {
  (window as unknown as { digitalLife?: unknown }).digitalLife = { env };
}

function renderSettings() {
  return render(
    <TCopyProvider t={t} locale="zh-CN">
      <TerminalSettings />
    </TCopyProvider>,
  );
}

beforeEach(() => {
  detectWsl = vi.fn();
  setBridge({ detectWsl });
  window.localStorage.clear();
  useAppStore.setState({
    injectedWslProfiles: [],
    wslDetectionResult: null,
    terminalWslResetToken: 0,
    errorToasts: [],
    toasts: [],
    defaultTerminalProfile: 'powershell',
    workspaceDefaultProfiles: {},
    shellSelectorProfile: 'powershell',
  });
});

afterEach(() => {
  cleanup();
  delete (window as unknown as { digitalLife?: unknown }).digitalLife;
  useAppStore.setState({
    injectedWslProfiles: [],
    wslDetectionResult: null,
    errorToasts: [],
    toasts: [],
  });
});

describe('TerminalSettings', () => {
  it('does not detect on mount; the button stays labelled 检测 while loading and results render as aligned badges', async () => {
    let resolveDetect!: (value: unknown) => void;
    detectWsl.mockReturnValue(
      new Promise((resolve) => {
        resolveDetect = resolve;
      }),
    );
    renderSettings();

    expect(detectWsl).not.toHaveBeenCalled();
    expect(screen.getByText('尚未检测 WSL 发行版')).toBeTruthy();
    expect(screen.getByText('点击「检测」读取本机已安装的 WSL 发行版。')).toBeTruthy();
    expect(screen.queryByText(/自动检测或轮询/)).toBeNull();
    expect(screen.queryByText('检测到的发行版')).toBeNull();

    const detectButton = screen.getByRole('button', { name: '检测' });
    expect(detectButton.textContent).toBe('检测');
    expect(detectButton.querySelector('svg')).toBeNull();
    fireEvent.click(detectButton);
    expect(detectWsl).toHaveBeenCalledTimes(1);
    // 加载中按钮仍保持「检测」；不替换为空骨架/空状态导致高度跳动。
    const busyButton = screen.getByRole('button', { name: '检测' }) as HTMLButtonElement;
    expect(busyButton.disabled).toBe(true);
    expect(busyButton.textContent).toBe('检测');
    expect(screen.getByText('尚未检测 WSL 发行版')).toBeTruthy();
    // 首次检测加载中：恢复按钮保持禁用，不因 detecting 状态切换。
    expect((screen.getByTestId('terminal-wsl-reset') as HTMLButtonElement).disabled).toBe(true);
    expect(useAppStore.getState().toasts).toEqual([]);

    await act(async () => {
      resolveDetect({
        ok: true,
        data: detection({
          distros: [
            { name: 'Ubuntu 24.04', version: 2, isDefault: true, duplicateCount: 1 },
            { name: 'Debian 12', version: 1, isDefault: false, duplicateCount: 2 },
          ],
        }),
      });
    });

    expect(screen.getByText('Ubuntu 24.04')).toBeTruthy();
    expect(screen.getByText('检测到的发行版')).toBeTruthy();
    expect(
      screen.getByText('开启右侧开关后，该发行版会出现在终端菜单和新建终端选择器中。'),
    ).toBeTruthy();
    // 检测出的行：发行版名称下方不显示灰色提示小字；信息改用中间徽章。
    const ubuntuRow = screen.getByText('Ubuntu 24.04').closest('.adl-terminal-settings__row');
    expect(ubuntuRow?.querySelector('small')).toBeNull();
    expect(screen.getByText('Ubuntu 24.04').getAttribute('title')).toBeNull();
    expect(ubuntuRow?.textContent).toContain('WSL默认');
    expect(screen.getByText('WSL 2')).toBeTruthy();
    expect(screen.getByText('WSL 1')).toBeTruthy();
    expect(screen.getByText('x2')).toBeTruthy();
    expect(screen.queryByText(/默认发行版/)).toBeNull();
    expect(screen.queryByText(/同名/)).toBeNull();
    // 检测完成后按钮仍叫「检测」，不变成「重新检测」；并弹出完成 toast。
    const afterButton = screen.getByRole('button', { name: '检测' });
    expect(afterButton.textContent).toBe('检测');
    expect(afterButton.querySelector('svg')).toBeNull();
    expect(useAppStore.getState().toasts.at(-1)).toMatchObject({
      message: '检测完成，发现 2 个 WSL 发行版。',
      type: 'success',
    });
    expect(useAppStore.getState().wslDetectionResult).toEqual({
      supported: true,
      distros: [
        { name: 'Ubuntu 24.04', version: 2, isDefault: true, duplicateCount: 1 },
        { name: 'Debian 12', version: 1, isDefault: false, duplicateCount: 2 },
      ],
    });
    expect((screen.getByTestId('terminal-wsl-reset') as HTMLButtonElement).disabled).toBe(false);
  });

  it('renders a growing duplicate badge (x3) for three same-name entries', async () => {
    detectWsl.mockResolvedValue({
      ok: true,
      data: detection({
        distros: [{ name: 'Ubuntu 24.04', version: 2, isDefault: false, duplicateCount: 3 }],
      }),
    });
    renderSettings();
    fireEvent.click(screen.getByRole('button', { name: '检测' }));
    await waitFor(() => expect(screen.getByText('Ubuntu 24.04')).toBeTruthy());
    expect(screen.getByText('x3')).toBeTruthy();
  });

  it('renders persisted detection result on mount without calling detectWsl', () => {
    useAppStore.setState({
      wslDetectionResult: detection({
        distros: [{ name: 'Ubuntu 24.04', version: 2, isDefault: true, duplicateCount: 1 }],
      }),
      injectedWslProfiles: [{ name: 'Ubuntu 24.04', version: 2, status: 'active', inMenus: true }],
    });
    renderSettings();

    expect(detectWsl).not.toHaveBeenCalled();
    expect(screen.getByText('检测到的发行版')).toBeTruthy();
    expect(screen.getByText('Ubuntu 24.04')).toBeTruthy();
    expect(screen.getByText('WSL默认')).toBeTruthy();
    expect(
      screen.getByRole('switch', { name: '注入 Ubuntu 24.04' }).getAttribute('aria-checked'),
    ).toBe('true');
  });

  it('injects and un-injects detected distros through the switches', async () => {
    detectWsl.mockResolvedValue({
      ok: true,
      data: detection({
        distros: [{ name: 'Ubuntu 24.04', version: 2, isDefault: true, duplicateCount: 1 }],
      }),
    });
    renderSettings();
    fireEvent.click(screen.getByRole('button', { name: '检测' }));
    await waitFor(() => expect(screen.getByText('Ubuntu 24.04')).toBeTruthy());

    const toggle = screen.getByRole('switch', { name: '注入 Ubuntu 24.04' });
    expect(toggle.getAttribute('aria-checked')).toBe('false');
    fireEvent.click(toggle);
    expect(useAppStore.getState().injectedWslProfiles).toEqual([
      { name: 'Ubuntu 24.04', version: 2, status: 'active', inMenus: true },
    ]);
    expect(
      screen.getByRole('switch', { name: '注入 Ubuntu 24.04' }).getAttribute('aria-checked'),
    ).toBe('true');

    fireEvent.click(screen.getByRole('switch', { name: '注入 Ubuntu 24.04' }));
    expect(useAppStore.getState().injectedWslProfiles).toEqual([]);
  });

  it('reconciles injected entries on manual detection and keeps stale rows until manual removal', async () => {
    useAppStore.setState({
      injectedWslProfiles: [
        { name: 'Ubuntu 24.04', version: 2, status: 'active', inMenus: true },
        { name: 'CentOS 7', version: 2, status: 'active', inMenus: true },
      ],
    });
    detectWsl.mockResolvedValue({
      ok: true,
      data: detection({
        distros: [{ name: 'Ubuntu 24.04', version: 2, isDefault: true, duplicateCount: 1 }],
      }),
    });
    renderSettings();
    fireEvent.click(screen.getByRole('button', { name: '检测' }));
    await waitFor(() => expect(screen.getByText('CentOS 7')).toBeTruthy());

    // 缺失的已注入项：设置组置灰保留「已删除」；三处菜单入口仍保留 until first click（inMenus=true）。
    const stored = useAppStore.getState().injectedWslProfiles;
    expect(stored.find((entry) => entry.name === 'CentOS 7')).toEqual({
      name: 'CentOS 7',
      version: 2,
      status: 'deleted',
      inMenus: true,
    });
    expect(screen.getByText('已删除')).toBeTruthy();
    const staleRow = screen.getByText('CentOS 7').closest('.adl-terminal-settings__row');
    expect(staleRow?.className).toContain('is-stale');
    expect(staleRow?.querySelector('small')).toBeNull();
    expect(screen.queryByText(/已从终端菜单移出/)).toBeNull();

    fireEvent.click(screen.getByRole('button', { name: '移出 CentOS 7' }));
    expect(useAppStore.getState().injectedWslProfiles.map((entry) => entry.name)).toEqual([
      'Ubuntu 24.04',
    ]);
  });

  it('block reset clears the detection state and injected profiles without a confirm dialog', async () => {
    detectWsl.mockResolvedValue({
      ok: true,
      data: detection({
        distros: [{ name: 'Ubuntu 24.04', version: 2, isDefault: true, duplicateCount: 1 }],
      }),
    });
    useAppStore.setState({ defaultTerminalProfile: 'wsl:Ubuntu 24.04' });
    renderSettings();
    const resetButton = screen.getByTestId('terminal-wsl-reset') as HTMLButtonElement;
    expect(resetButton.disabled).toBe(true);

    fireEvent.click(screen.getByRole('button', { name: '检测' }));
    await waitFor(() => expect(screen.getByText('Ubuntu 24.04')).toBeTruthy());
    fireEvent.click(screen.getByRole('switch', { name: '注入 Ubuntu 24.04' }));
    expect(useAppStore.getState().injectedWslProfiles).toHaveLength(1);
    expect((screen.getByTestId('terminal-wsl-reset') as HTMLButtonElement).disabled).toBe(false);

    fireEvent.click(screen.getByTestId('terminal-wsl-reset'));
    expect(useAppStore.getState().injectedWslProfiles).toEqual([]);
    expect(useAppStore.getState().wslDetectionResult).toBeNull();
    expect(useAppStore.getState().defaultTerminalProfile).toBe('powershell');
    expect(screen.getByText('尚未检测 WSL 发行版')).toBeTruthy();
    expect((screen.getByTestId('terminal-wsl-reset') as HTMLButtonElement).disabled).toBe(true);
    // 无二次确认对话框（直接清除）。
    expect(screen.queryByRole('dialog')).toBeNull();
  });

  it('keeps the block reset button enabled without flicker during repeat detection', async () => {
    let resolveSecond!: (value: unknown) => void;
    detectWsl.mockResolvedValueOnce({
      ok: true,
      data: detection({
        distros: [{ name: 'Ubuntu 24.04', version: 2, isDefault: true, duplicateCount: 1 }],
      }),
    });
    renderSettings();
    fireEvent.click(screen.getByRole('button', { name: '检测' }));
    await waitFor(() => expect(screen.getByText('Ubuntu 24.04')).toBeTruthy());
    const resetButton = screen.getByTestId('terminal-wsl-reset') as HTMLButtonElement;
    expect(resetButton.disabled).toBe(false);

    detectWsl.mockReturnValueOnce(
      new Promise((resolve) => {
        resolveSecond = resolve;
      }),
    );
    fireEvent.click(screen.getByRole('button', { name: '检测' }));
    // 本用例覆盖：再次检测加载中，已有结果时恢复按钮保持启用（避免图标闪烁）。
    expect((screen.getByTestId('terminal-wsl-reset') as HTMLButtonElement).disabled).toBe(false);
    expect(screen.getByText('Ubuntu 24.04')).toBeTruthy();

    await act(async () => {
      resolveSecond({
        ok: true,
        data: detection({
          distros: [{ name: 'Ubuntu 24.04', version: 2, isDefault: true, duplicateCount: 1 }],
        }),
      });
    });
    expect((screen.getByTestId('terminal-wsl-reset') as HTMLButtonElement).disabled).toBe(false);
  });

  it('group reset token clears the error state back to the initial view', async () => {
    detectWsl.mockRejectedValue(new Error('boom'));
    renderSettings();
    fireEvent.click(screen.getByRole('button', { name: '检测' }));
    await waitFor(() => expect(screen.getByText('检测失败')).toBeTruthy());

    act(() => {
      useAppStore.getState().resetTerminalGroup();
    });
    expect(screen.queryByText('检测失败')).toBeNull();
    expect(useAppStore.getState().wslDetectionResult).toBeNull();
    expect(screen.getByText('尚未检测 WSL 发行版')).toBeTruthy();
  });

  it('drops an in-flight detection response when reset happens while mounted', async () => {
    let resolveDetect!: (value: unknown) => void;
    detectWsl.mockReturnValue(
      new Promise((resolve) => {
        resolveDetect = resolve;
      }),
    );
    renderSettings();
    fireEvent.click(screen.getByRole('button', { name: '检测' }));
    expect((screen.getByRole('button', { name: '检测' }) as HTMLButtonElement).disabled).toBe(true);

    act(() => {
      useAppStore.getState().resetTerminalGroup();
    });
    await act(async () => {
      resolveDetect({
        ok: true,
        data: detection({
          distros: [{ name: 'Ubuntu 24.04', version: 2, isDefault: true, duplicateCount: 1 }],
        }),
      });
    });

    expect(useAppStore.getState().wslDetectionResult).toBeNull();
    expect(useAppStore.getState().injectedWslProfiles).toEqual([]);
    expect(useAppStore.getState().toasts).toEqual([]);
    expect(screen.getByText('尚未检测 WSL 发行版')).toBeTruthy();
    expect((screen.getByRole('button', { name: '检测' }) as HTMLButtonElement).disabled).toBe(
      false,
    );
  });

  it('drops an in-flight detection response after unmount and reset', async () => {
    let resolveDetect!: (value: unknown) => void;
    detectWsl.mockReturnValue(
      new Promise((resolve) => {
        resolveDetect = resolve;
      }),
    );
    const view = renderSettings();
    fireEvent.click(screen.getByRole('button', { name: '检测' }));

    view.unmount();
    act(() => {
      useAppStore.getState().resetTerminalGroup();
    });
    await act(async () => {
      resolveDetect({
        ok: true,
        data: detection({
          distros: [{ name: 'Ubuntu 24.04', version: 2, isDefault: true, duplicateCount: 1 }],
        }),
      });
    });

    expect(useAppStore.getState().wslDetectionResult).toBeNull();
    expect(useAppStore.getState().injectedWslProfiles).toEqual([]);
    expect(useAppStore.getState().toasts).toEqual([]);
  });

  it('shows unsupported / empty / error states from the manual detection result', async () => {
    const view = renderSettings();
    detectWsl.mockResolvedValueOnce({ ok: true, data: { supported: false, distros: [] } });
    fireEvent.click(screen.getByRole('button', { name: '检测' }));
    await waitFor(() => expect(screen.getByText('当前环境不支持 WSL 检测')).toBeTruthy());
    expect(useAppStore.getState().toasts.at(-1)).toMatchObject({
      message: '当前环境不支持 WSL 检测。',
      type: 'warning',
    });
    expect(screen.queryByText('检测到的发行版')).toBeNull();
    view.unmount();

    detectWsl.mockResolvedValueOnce({ ok: true, data: detection({ distros: [] }) });
    const emptyView = renderSettings();
    fireEvent.click(screen.getByRole('button', { name: '检测' }));
    await waitFor(() => expect(screen.getByText('未检测到 WSL 发行版')).toBeTruthy());
    expect(useAppStore.getState().toasts.at(-1)).toMatchObject({
      message: '检测完成，未发现 WSL 发行版。',
      type: 'warning',
    });
    expect(screen.queryByText('检测到的发行版')).toBeNull();
    emptyView.unmount();

    detectWsl.mockResolvedValueOnce({
      ok: false,
      error: { code: 'INTERNAL_ERROR', message: 'boom' },
    });
    renderSettings();
    fireEvent.click(screen.getByRole('button', { name: '检测' }));
    await waitFor(() => expect(screen.getByText('检测失败')).toBeTruthy());
    expect(screen.getByText('请稍后重试。')).toBeTruthy();
    expect(useAppStore.getState().toasts.at(-1)).toMatchObject({
      message: '检测 WSL 失败，请稍后重试。',
      type: 'error',
    });
  });
});
