import type {
  DshResolvedSource,
  DshVersionCatalog,
  DshVersionSourceMode,
  DshVersionStatus,
  DshVersionTaskResult,
} from './dsh';
import type { IpcResult } from '@adlo/kernel';

/**
 * OpenCode CLI 的版本管理桥接。
 *
 * 版本状态/目录/任务的形状与 DSH 完全相同（同一套 `adl_harness_version` 内核），
 * 因此直接复用 `DshVersion*` 形状；OpenCode 没有运行态（端口/标签/auth）。
 */
export interface OpencodeSystemInfo {
  path: string;
  version: string | null;
}

export interface OpencodeVersionSource {
  mode: DshVersionSourceMode;
  effective: DshResolvedSource;
  resolvedByMode: Record<DshVersionSourceMode, DshResolvedSource>;
  hostVersion: string | null;
}

export interface OpencodeSourceStatus {
  system: OpencodeSystemInfo | null;
  versionSource: OpencodeVersionSource;
  config: {
    version_source: DshVersionSourceMode;
    source_mode: 'auto' | 'manual';
    npm_registry: string;
  };
  /**
   * 宿主托管的 OpenCode CLI 是否使用独立会话数据库。
   *
   * 与「是否使用托管版本」无关：来源解析为宿主托管时总会使用托管版本；
   * 本字段只决定会话库与本应用隔离，还是与系统上的 OpenCode 共用。
   */
  isolatedSessionDb: boolean;
}

export interface OpencodeBridge {
  getVersionTask: () => Promise<IpcResult<DshVersionTaskResult>>;
  cancelVersionTask: () => Promise<IpcResult<boolean>>;
  /**
   * 版本状态。
   *
   * `localOnly` 跳过 registry 查询，只返回本地「当前选中 + 已安装」：
   * 设置卡首帧用它快速刷新（TUI `/update` 后立即显示新版本），随后再用完整状态补齐
   * 远端通道/最新版本读数。
   */
  getVersionStatus: (options?: { localOnly?: boolean }) => Promise<IpcResult<DshVersionStatus>>;
  getVersionCatalog: () => Promise<IpcResult<DshVersionCatalog>>;
  installVersion: (version: string, select?: boolean) => Promise<IpcResult<string>>;
  update: () => Promise<IpcResult<string>>;
  revert: (version: string) => Promise<IpcResult<string>>;
  uninstall: (version: string) => Promise<IpcResult<boolean>>;
  reinstall: () => Promise<IpcResult<string>>;
  getSourceStatus: () => Promise<IpcResult<OpencodeSourceStatus>>;
  saveVersionSource: (mode: DshVersionSourceMode) => Promise<IpcResult<boolean>>;
  setIsolatedSessionDb: (enabled: boolean) => Promise<IpcResult<boolean>>;
}
