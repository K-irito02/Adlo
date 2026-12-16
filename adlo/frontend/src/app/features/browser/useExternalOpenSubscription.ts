import { useEffect } from 'react';
import { useAppStore } from '@stores/slicedStore';
import { isTauriShell } from '@shared/env';

export function openIncomingTarget(target: string): void {
  const state = useAppStore.getState();
  if (state.browserDefaultOpenLocation === 'panel') {
    state.browserOpenTab(target);
    state.navigateRightTool('browser');
    return;
  }
  const tabId = state.browserOpenTab(target, undefined, undefined, undefined, 'center');
  if (tabId) {
    state.centerShowBrowserTab(tabId);
  }
}

export function useExternalOpenSubscription(): void {
  useEffect(() => {
    if (!isTauriShell()) {
      return;
    }
    const bridge = window.digitalLife?.window;
    if (!bridge?.takePendingExternalOpen) {
      return;
    }
    let active = true;
    const drain = async () => {
      try {
        const targets = await bridge.takePendingExternalOpen();
        if (!active) {
          return;
        }
        for (const target of targets) {
          if (target) {
            openIncomingTarget(target);
          }
        }
      } catch {
        // 读取失败时忽略；窗口聚焦时会再次尝试。
      }
    };
    const onFocus = () => {
      void drain();
    };
    const unsubscribe = bridge.onExternalOpenReady(() => {
      void drain();
    });
    void drain();
    window.addEventListener('focus', onFocus);
    return () => {
      active = false;
      unsubscribe();
      window.removeEventListener('focus', onFocus);
    };
  }, []);
}
