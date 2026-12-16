import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import type { Window } from '@tauri-apps/api/window';
import type { DefaultBrowserStatus, WindowBridge } from '../shared/ipc/window';
import { invokeIpc } from './tauri-shared';

interface TauriWindowModule {
  getCurrentWindow(): Window;
}

let windowModule: TauriWindowModule | undefined;

async function getWin() {
  windowModule ??= await import('@tauri-apps/api/window');
  return windowModule.getCurrentWindow();
}

export function createTauriWindowBridge(): WindowBridge {
  return {
    minimize: () => getWin().then((w) => w.minimize()),
    maximize: () => getWin().then((w) => w.toggleMaximize()),
    close: () => getWin().then((w) => w.close()),
    isMaximized: () => getWin().then((w) => w.isMaximized()),
    setTitle: (title: string) => getWin().then((w) => w.setTitle(title)),
    show: () => getWin().then((w) => w.show()),
    openExternal: async (url: string) => {
      const result = await invokeIpc<boolean>('window_open_external_url', { url });
      if (!result.ok) {
        throw new Error(result.error.message);
      }
    },
    openPath: (path: string) => invokeIpc<boolean>('platform_open_path', { path }),
    getDefaultBrowserStatus: async () => {
      const result = await invokeIpc<DefaultBrowserStatus>('default_browser_get_status');
      if (result.ok) {
        return result.data;
      }
      return {
        supported: false,
        isDefault: false,
        httpDefault: false,
        httpsDefault: false,
        htmlDefault: false,
      };
    },
    openDefaultBrowserSettings: async () => {
      const result = await invokeIpc<DefaultBrowserStatus>('default_browser_open_settings');
      if (!result.ok) {
        throw new Error(result.error.message);
      }
      return result.data;
    },
    takePendingExternalOpen: async () => {
      const result = await invokeIpc<string[]>('external_open_take_pending');
      return result.ok ? result.data : [];
    },
    onExternalOpenReady: (listener: () => void) => {
      let active = true;
      let ul: UnlistenFn | undefined;
      void listen('digital-life://external-open-ready', () => {
        if (active) {
          listener();
        }
      }).then((unlisten) => {
        if (active) {
          ul = unlisten;
        } else {
          void Promise.resolve(unlisten()).catch(() => {});
        }
      });
      return () => {
        active = false;
        void Promise.resolve(ul?.()).catch(() => {});
      };
    },
    onResized: (listener: () => void) => {
      let active = true;
      let ul: UnlistenFn | undefined;
      void getWin()
        .then((w) =>
          w.onResized(() => {
            if (active) {
              listener();
            }
          }),
        )
        .then((unlisten) => {
          if (active) {
            ul = unlisten;
          } else {
            void Promise.resolve(unlisten()).catch(() => {});
          }
        });
      return () => {
        active = false;
        void Promise.resolve(ul?.()).catch(() => {});
      };
    },
  };
}
