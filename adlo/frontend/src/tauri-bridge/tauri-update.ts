import type {
  AppUpdateCheckResult,
  AppUpdateProgress,
  AppUpdateStagedResult,
  UpdateBridge,
} from '../shared/ipc/update';
import { invokeIpc, subscribeChannel } from './tauri-shared';

/** 桌面壳的更新桥接：四个命令 + 两个事件通道。 */
export function createTauriUpdateBridge(): UpdateBridge {
  return {
    supported: true,
    check: (language) => invokeIpc<AppUpdateCheckResult>('app_update_check', { language }),
    staged: (language) =>
      invokeIpc<AppUpdateStagedResult | null>('app_update_staged', { language }),
    download: () => invokeIpc<void>('app_update_download'),
    install: () => invokeIpc<void>('app_update_install'),
    onProgress: (listener) =>
      subscribeChannel<AppUpdateProgress>('digital-life://app-update-progress', listener),
    onInstalling: (listener) =>
      subscribeChannel<null>('digital-life://app-update-installing', () => {
        listener();
      }),
  };
}
