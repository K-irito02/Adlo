import type { IpcResult } from '@adlo/kernel';

/**
 * 更新说明按界面语言取段：
 * - `'zh'`：取 `## English`（或 `## 英文`）之前的中文部分；
 * - `'en'`：取该标题之后的英文部分。
 *
 * 说明里没有英文分区时，两种语言都退回全文（旧版本说明只有一种语言）。
 */
export type AppUpdateNotesLanguage = 'zh' | 'en';

/** `app_update_check` 的返回载荷（Rust 侧 `UpdateCheck`，camelCase）。 */
export interface AppUpdateCheckResult {
  /** 当前安装版本，取自壳层 `package_info`，与「关于」页同源。 */
  currentVersion: string;
  available: boolean;
  version: string | null;
  /** 已按界面语言整理成纯文本（保留段落换行）；卡片不渲染 Markdown。 */
  notes: string | null;
  publishedAt: string | null;
  /** 命中的更新源 URL。 */
  source: string | null;
  /** 仅当所有来源都失败时给出。 */
  error: string | null;
  /** 当前可用版本是否已有校验通过的暂存安装包。 */
  downloaded: boolean;
}

/** `app_update_staged` 的返回载荷（Rust 侧 `StagedUpdateInfo`，camelCase）；无暂存包时为 null。 */
export interface AppUpdateStagedResult {
  version: string;
  /** 已按请求语言整理成纯文本的更新说明。 */
  notes: string | null;
  publishedAt: string | null;
  source: string;
  downloadedAt: number;
}

/** 下载进度（`digital-life://app-update-progress`）。 */
export interface AppUpdateProgress {
  downloaded: number;
  total: number | null;
}

/**
 * 应用自身更新桥接能力。
 *
 * 只覆盖 Tauri 桌面端：浏览器模式没有可被替换的安装体，`supported` 为 `false`，
 * 所有方法返回失败、订阅为空操作（见 ADR-0026）。
 */
export interface UpdateBridge {
  readonly supported: boolean;
  /** @command app_update_check */
  check: (language: AppUpdateNotesLanguage) => Promise<IpcResult<AppUpdateCheckResult>>;
  /** 快速恢复已暂存但未安装的更新；不访问网络，无暂存返回 null。 @command app_update_staged */
  staged: (language: AppUpdateNotesLanguage) => Promise<IpcResult<AppUpdateStagedResult | null>>;
  /** 只下载、不安装；校验后暂存到应用数据目录，重启后仍可恢复（ADR-0027）。 @command app_update_download */
  download: () => Promise<IpcResult<void>>;
  /** 安装已暂存的更新；Windows 上会关闭应用并自动重启。 @command app_update_install */
  install: () => Promise<IpcResult<void>>;
  onProgress: (listener: (event: AppUpdateProgress) => void) => () => void;
  onInstalling: (listener: () => void) => () => void;
}
