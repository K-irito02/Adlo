import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest';
import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import { DshRestartConfirmDialog } from './DshRestartConfirmDialog';
import { TCopyProvider } from '@i18n/TCopyContext';
import { useAppStore } from '@stores/slicedStore';
import type { CopyDict } from '@i18n/types';

const t = {
  dshRestartConfirmTitle: '重启 DeepSeek Harness？',
  dshRestartConfirmMessage: '确认后会断开当前页面并重新启动助手。',
  dshRestartButton: '重启',
  cancel: '取消',
  dshRestartSuccess: 'DeepSeek Harness 已重启',
  dshRestartManualFailed: '重启 DeepSeek Harness 失败，请稍后重试',
  dshOpenNoVersion: '暂无可用版本',
} as unknown as CopyDict;

function renderDialog() {
  return render(
    <TCopyProvider t={t} locale="zh-CN">
      <DshRestartConfirmDialog />
    </TCopyProvider>,
  );
}

function stubRestart(restart: ReturnType<typeof vi.fn>) {
  const getRunning = vi.fn(async () => ({
    ok: true,
    data: { running: null, starting: false },
  }));
  vi.stubGlobal('digitalLife', { dsh: { restart, getRunning } });
  return { getRunning };
}

describe('DshRestartConfirmDialog', () => {
  beforeEach(() => {
    useAppStore.setState({
      dshRestartConfirmOpen: false,
      dshRestarting: false,
      toasts: [],
    });
  });

  afterEach(() => {
    vi.unstubAllGlobals();
    vi.restoreAllMocks();
    useAppStore.setState({
      dshRestartConfirmOpen: false,
      dshRestarting: false,
      toasts: [],
    });
  });

  it('未打开时不渲染对话框', () => {
    renderDialog();
    expect(screen.queryByRole('dialog')).toBeNull();
  });

  it('打开时展示标题与说明；取消只关闭确认框，不调用重启', () => {
    const restart = vi.fn();
    stubRestart(restart);
    useAppStore.setState({ dshRestartConfirmOpen: true });
    renderDialog();

    const dialog = screen.getByRole('dialog', { name: '重启 DeepSeek Harness？' });
    expect(dialog.textContent).toContain('确认后会断开当前页面并重新启动助手。');
    fireEvent.click(screen.getByRole('button', { name: '取消' }));

    expect(useAppStore.getState().dshRestartConfirmOpen).toBe(false);
    expect(restart).not.toHaveBeenCalled();
  });

  it('确认后才调用重启，成功后关闭并提示成功', async () => {
    const restart = vi.fn(async () => ({
      ok: true,
      data: { restarted: true, url: 'http://127.0.0.1:3080/?token=new' },
    }));
    stubRestart(restart);
    useAppStore.setState({ dshRestartConfirmOpen: true });
    renderDialog();

    fireEvent.click(screen.getByRole('button', { name: '重启' }));

    await waitFor(() => expect(restart).toHaveBeenCalledTimes(1));
    await waitFor(() => expect(useAppStore.getState().dshRestartConfirmOpen).toBe(false));
    expect(useAppStore.getState().toasts[0]?.message).toBe('DeepSeek Harness 已重启');
  });

  it('重启失败时关闭并提示错误', async () => {
    const restart = vi.fn(async () => ({
      ok: false,
      error: { code: 'IO', message: 'boom' },
    }));
    stubRestart(restart);
    useAppStore.setState({ dshRestartConfirmOpen: true });
    renderDialog();

    fireEvent.click(screen.getByRole('button', { name: '重启' }));

    await waitFor(() => expect(restart).toHaveBeenCalledTimes(1));
    await waitFor(() => expect(useAppStore.getState().dshRestartConfirmOpen).toBe(false));
    expect(useAppStore.getState().toasts[0]?.message).toBe(
      '重启 DeepSeek Harness 失败，请稍后重试',
    );
  });

  it('无可用版本（restarted=false）时提示暂无可用版本', async () => {
    const restart = vi.fn(async () => ({
      ok: true,
      data: { restarted: false, url: null },
    }));
    stubRestart(restart);
    useAppStore.setState({ dshRestartConfirmOpen: true });
    renderDialog();

    fireEvent.click(screen.getByRole('button', { name: '重启' }));

    await waitFor(() => expect(useAppStore.getState().dshRestartConfirmOpen).toBe(false));
    expect(useAppStore.getState().toasts[0]?.message).toBe('暂无可用版本');
  });

  it('重启进行中禁用确认与取消，防重复点击', async () => {
    let resolveRestart: (value: unknown) => void = () => {};
    const restart = vi.fn(
      () =>
        new Promise((resolve) => {
          resolveRestart = resolve;
        }),
    );
    stubRestart(restart);
    useAppStore.setState({ dshRestartConfirmOpen: true });
    renderDialog();

    const confirm = screen.getByRole('button', { name: '重启' }) as HTMLButtonElement;
    const cancel = screen.getByRole('button', { name: '取消' }) as HTMLButtonElement;
    fireEvent.click(confirm);

    await waitFor(() => {
      expect(confirm.disabled).toBe(true);
      expect(cancel.disabled).toBe(true);
    });
    fireEvent.click(confirm);
    fireEvent.click(cancel);
    expect(restart).toHaveBeenCalledTimes(1);
    expect(useAppStore.getState().dshRestartConfirmOpen).toBe(true);

    resolveRestart({ ok: true, data: { restarted: true, url: null } });
    await waitFor(() => expect(useAppStore.getState().dshRestartConfirmOpen).toBe(false));
  });
});
