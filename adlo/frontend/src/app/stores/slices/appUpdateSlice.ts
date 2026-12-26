import type { AppUpdateProgress } from '../../../shared/ipc/update';
import type { StoreState } from '../StoreState';
import { persistField } from '../persisted/apply';
import { resolveAppLanguage } from '../../i18n/resolveLanguage';

export type AppUpdateStatus =
  | 'idle'
  | 'checking'
  | 'available'
  | 'downloading'
  | 'downloaded'
  | 'installing'
  | 'error';

/**
 * 跨重启需要记住的更新偏好（persisted registry `adl:update.state`）。
 *
 * - `skippedVersion`：用户点过「跳过此版本」的版本号，只对该版本静默。
 * - `lastCheckedAt`：关于页展示「刚刚检查 / 昨天检查」。
 */
export interface AppUpdatePersistedState {
  skippedVersion: string | null;
  lastCheckedAt: number | null;
}

export const DEFAULT_APP_UPDATE_PERSISTED: AppUpdatePersistedState = {
  skippedVersion: null,
  lastCheckedAt: null,
};

export interface AppUpdateSlice {
  appUpdateStatus: AppUpdateStatus;
  appUpdateVersion: string | null;
  appUpdateNotes: string | null;
  appUpdatePublishedAt: string | null;
  appUpdateSource: string | null;
  appUpdateError: string | null;
  appUpdateProgress: AppUpdateProgress | null;
  appUpdatePersisted: AppUpdatePersistedState;
  /**
   * 最近一次检查的结果是「已是最新」。仅会话内有效：`idle` 同时表示「从未检查」
   * 和「检查完没更新」，缺这个标记时关于页只能显示「上次检查：刚刚」，
   * 用户会以为点击没反应。
   */
  appUpdateUpToDate: boolean;

  /** 检查更新。`manual` 只影响被「跳过版本」的卡片是否补回。 */
  checkAppUpdate: (options?: { manual?: boolean }) => Promise<void>;
  /** 启动时快速恢复已暂存但未安装的更新（不访问网络）。 */
  restoreAppUpdate: () => Promise<void>;
  /** 下载当前可用更新（不安装）。 */
  downloadAppUpdate: () => Promise<void>;
  /** 安装已下载更新；成功时进程会退出，因此不要在此之后再更新 UI。 */
  installAppUpdate: () => Promise<void>;
  /** 由 `digital-life://app-update-progress` 事件驱动。 */
  setAppUpdateProgress: (progress: AppUpdateProgress) => void;
  /** 跳过当前版本：清掉该版本的通知，之后不再提示它。 */
  skipAppUpdateVersion: () => void;
}

const bridge = () => {
  const candidate = typeof window === 'undefined' ? undefined : window.digitalLife?.update;
  return candidate?.supported ? candidate : null;
};

const updateNotificationTitle = (version: string) => `v${version}`;

const notesLanguageOf = (state: StoreState) =>
  resolveAppLanguage(state.appInfo?.config?.language) === 'en-US' ? 'en' : 'zh';

export const createAppUpdateSlice = (
  set: (partial: Partial<StoreState> | ((state: StoreState) => Partial<StoreState>)) => void,
  get: () => StoreState,
): AppUpdateSlice => {
  /** 一个版本只留一条更新卡片；卡片只是通知，不改变更新状态。 */
  const ensureUpdateCard = (version: string, notes: string | null) => {
    const title = updateNotificationTitle(version);
    const state = get();
    for (const notification of state.notifications) {
      if (notification.type === 'update' && notification.title !== title) {
        state.removeNotification(notification.id);
      }
    }
    if (get().notifications.some((n) => n.type === 'update' && n.title === title)) {
      return;
    }
    get().addNotification({
      type: 'update',
      title,
      summary: notes ?? '',
      fullInfo: notes ?? '',
      silent: true,
    });
  };

  const clearUpdateCards = () => {
    for (const notification of get().notifications) {
      if (notification.type === 'update') {
        get().removeNotification(notification.id);
      }
    }
  };

  return {
    appUpdateStatus: 'idle',
    appUpdateVersion: null,
    appUpdateNotes: null,
    appUpdatePublishedAt: null,
    appUpdateSource: null,
    appUpdateError: null,
    appUpdateProgress: null,
    appUpdatePersisted: DEFAULT_APP_UPDATE_PERSISTED,
    appUpdateUpToDate: false,

    checkAppUpdate: async (options = {}) => {
      const update = bridge();
      if (!update) {
        return;
      }
      const manual = options.manual === true;
      const status = get().appUpdateStatus;
      if (status === 'checking' || status === 'downloading' || status === 'installing') {
        return;
      }
      // 检查期间的失败不能把已下载待安装的状态打回可下载；保留上一次已下载状态以便恢复。
      const previousDownloaded = status === 'downloaded';
      const previousVersion = get().appUpdateVersion;
      const previousNotes = get().appUpdateNotes;
      const previousPublishedAt = get().appUpdatePublishedAt;
      const previousSource = get().appUpdateSource;

      set({ appUpdateStatus: 'checking', appUpdateError: null });
      const result = await update.check(notesLanguageOf(get()));
      const checkedAt = Date.now();
      const persisted: AppUpdatePersistedState = {
        ...get().appUpdatePersisted,
        lastCheckedAt: checkedAt,
      };

      const restoreFailure = (message: string): void => {
        if (previousDownloaded && previousVersion) {
          set({
            ...persistField('adl:update.state', persisted),
            appUpdateStatus: 'downloaded',
            appUpdateVersion: previousVersion,
            appUpdateNotes: previousNotes,
            appUpdatePublishedAt: previousPublishedAt,
            appUpdateSource: previousSource,
            appUpdateError: message,
            appUpdateProgress: null,
            appUpdateUpToDate: false,
          });
          return;
        }
        set({
          ...persistField('adl:update.state', persisted),
          appUpdateStatus: 'error',
          appUpdateError: message,
          appUpdateProgress: null,
          appUpdateUpToDate: false,
        });
      };

      if (!result.ok) {
        restoreFailure(result.error.message);
        return;
      }

      const data = result.data;
      // 后端把来源失败的结论放进 error 字段；按失败展示，不当作已是最新。
      if (data.error) {
        restoreFailure(data.error);
        return;
      }
      if (!data.available || !data.version) {
        set({
          ...persistField('adl:update.state', persisted),
          appUpdateStatus: 'idle',
          appUpdateVersion: null,
          appUpdateNotes: null,
          appUpdatePublishedAt: null,
          appUpdateSource: null,
          appUpdateError: null,
          appUpdateProgress: null,
          appUpdateUpToDate: true,
        });
        // 已是最新时清掉旧的更新卡片，避免留下指向旧版本的僵尸卡。
        clearUpdateCards();
        return;
      }

      const version = data.version;
      const skipped = persisted.skippedVersion === version;
      const downloaded = data.downloaded === true;
      set({
        ...persistField('adl:update.state', persisted),
        appUpdateStatus: downloaded ? 'downloaded' : 'available',
        appUpdateVersion: version,
        appUpdateNotes: data.notes,
        appUpdatePublishedAt: data.publishedAt,
        appUpdateSource: data.source,
        appUpdateError: null,
        appUpdateProgress: null,
        appUpdateUpToDate: false,
      });
      // 未跳过该版本就补齐卡片（即便卡片被关闭或应用重启）；手动检查无视「跳过此版本」。
      if (!manual && skipped) {
        return;
      }
      ensureUpdateCard(version, data.notes);
    },

    restoreAppUpdate: async () => {
      const update = bridge();
      if (!update || get().appUpdateStatus !== 'idle') {
        return;
      }
      const result = await update.staged(notesLanguageOf(get()));
      if (!result.ok || !result.data || get().appUpdateStatus !== 'idle') {
        return;
      }
      const data = result.data;
      if (get().appUpdatePersisted.skippedVersion === data.version) {
        return;
      }
      set({
        appUpdateStatus: 'downloaded',
        appUpdateVersion: data.version,
        appUpdateNotes: data.notes,
        appUpdatePublishedAt: data.publishedAt,
        appUpdateSource: data.source,
        appUpdateError: null,
        appUpdateProgress: null,
        appUpdateUpToDate: false,
      });
      ensureUpdateCard(data.version, data.notes);
    },

    downloadAppUpdate: async () => {
      const update = bridge();
      const version = get().appUpdateVersion;
      if (!update || !version) {
        return;
      }
      if (get().appUpdateStatus === 'downloading' || get().appUpdateStatus === 'installing') {
        return;
      }

      set({
        appUpdateStatus: 'downloading',
        appUpdateProgress: { downloaded: 0, total: null },
        appUpdateError: null,
      });
      const result = await update.download();
      if (!result.ok) {
        set({
          appUpdateStatus: 'error',
          appUpdateError: result.error.message,
          appUpdateProgress: null,
        });
        return;
      }
      set({ appUpdateStatus: 'downloaded', appUpdateProgress: null });

      // 用户可能先把通知卡片删掉了：下载完成后没有卡片，绿点就成了「点了什么也没有」。
      // 这里按当前版本补一张（静默，不弹浮层），让绿点对应一张可操作的卡片。
      const currentVersion = get().appUpdateVersion;
      if (!currentVersion) {
        return;
      }
      ensureUpdateCard(currentVersion, get().appUpdateNotes);
    },

    installAppUpdate: async () => {
      const update = bridge();
      if (!update) {
        return;
      }
      const previousVersion = get().appUpdateVersion;
      set({ appUpdateStatus: 'installing', appUpdateError: null });
      const result = await update.install();
      if (!result.ok) {
        // 启动安装器失败时后端保留暂存包；探测通过后恢复可安装状态，避免用户重新下载。
        const staged = previousVersion ? await update.staged(notesLanguageOf(get())) : null;
        if (staged?.ok && staged.data && staged.data.version === previousVersion) {
          set({
            appUpdateStatus: 'downloaded',
            appUpdateVersion: staged.data.version,
            appUpdateNotes: staged.data.notes,
            appUpdatePublishedAt: staged.data.publishedAt,
            appUpdateSource: staged.data.source,
            appUpdateError: result.error.message,
            appUpdateProgress: null,
          });
          return;
        }
        set({ appUpdateStatus: 'error', appUpdateError: result.error.message });
      }
    },

    setAppUpdateProgress: (progress) => {
      if (get().appUpdateStatus !== 'downloading') {
        return;
      }
      set({ appUpdateProgress: progress });
    },

    skipAppUpdateVersion: () => {
      const version = get().appUpdateVersion;
      if (!version) {
        return;
      }
      const persisted: AppUpdatePersistedState = {
        ...get().appUpdatePersisted,
        skippedVersion: version,
      };
      set({
        ...persistField('adl:update.state', persisted),
        appUpdateStatus: 'idle',
        appUpdateVersion: null,
        appUpdateNotes: null,
        appUpdatePublishedAt: null,
        appUpdateSource: null,
        appUpdateError: null,
        appUpdateProgress: null,
        appUpdateUpToDate: false,
      });

      const title = updateNotificationTitle(version);
      for (const notification of get().notifications) {
        if (notification.type === 'update' && notification.title === title) {
          get().removeNotification(notification.id);
        }
      }
    },
  };
};
