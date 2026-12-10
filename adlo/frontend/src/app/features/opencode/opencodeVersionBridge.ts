import type { DshSourceConfig, DshTestResult, IpcResult } from '@shared/ipc/dsh';
import type { CopyDict } from '@i18n/types';
import { formatT } from '@i18n/formatT';
import type { OpencodeBridge, OpencodeSourceStatus } from '@shared/ipc/opencode';
import { detectFastestSource } from '@features/network/sourceAutoDetect';
import { pickHarnessUpdateCandidate } from '@features/harness/harnessVersionUpdateNotice';
import { getHarnessVersionOpsStore } from '@features/harness/harnessVersionOps';
import type {
  HarnessVersionBridge,
  HarnessVersionResult,
  HarnessVersionSnapshot,
  HarnessVersionSourceMode,
  HarnessVersionSourceStatus,
  HarnessVersionTask,
  HarnessVersionTone,
} from '@features/harness/harnessVersionBridge';

export interface OpencodeVersionBridgeDeps {
  bridge: OpencodeBridge | undefined;
  /** 已本地化的工具名（通用文案 `{tool}` 插值）。 */
  toolName: string;
  t: CopyDict;
  testSource: (url: string, silent?: boolean) => Promise<DshTestResult | null>;
  saveSourceConfig: (config: DshSourceConfig, silent?: boolean) => Promise<boolean>;
  notify: (message: string, tone: HarnessVersionTone) => void;
  /** 来源到达回调（供设置组维护侧边栏聚合信号；重挂/刷新都会触发）。 */
  onSource?: (source: OpencodeSourceStatus | null) => void;
}

function toResult(result: IpcResult<unknown>): HarnessVersionResult {
  return result.ok
    ? { ok: true }
    : { ok: false, error: result.error.message, errorCode: result.error.code };
}

function toSourceStatus(source: OpencodeSourceStatus): HarnessVersionSourceStatus {
  const mode = source.versionSource.mode;
  const resolved = source.versionSource.resolvedByMode?.[mode] ?? null;
  return {
    mode,
    // 系统安装生效时隐藏管理项（与 DSH `managed` 语义一致；含「钉住 system」的偏好）。
    managed: !(mode === 'system' || resolved === 'system'),
    // 只有偏好解析真的落在系统安装才算「系统生效」（OpenCode 无 pending/运行态），
    // 用于隐藏「当前版本」行：钉住 system 但本机没有副本时不隐藏。
    systemManaged: resolved === 'system',
    ready: true,
  };
}

const OFFLINE_RESULT: HarnessVersionResult = { ok: false };

/**
 * 把 `window.digitalLife.opencode` 适配为通用版本卡片唯一的依赖面。
 *
 * 这里保留 OpenCode 组迁移前的全部前置逻辑：自动选源只在 `source_mode=auto`
 * 时执行，manual 模式不覆盖用户选择；任务轮询与重置默认行为由卡片统一驱动。
 *
 * 会话级快照缓存（stale-while-revalidate）：模块级 `cachedSnapshot` 在每次
 * `load` 成功后更新；卡片重挂时经 `peekSnapshot` 首帧即瞬显，后台仍静默再验证。
 * 来源偏好另落 localStorage（`peekSourceMode`），供冷启动骨架按来源定形。
 */
const MODE_KEY = 'adl:opencode.versionSourceMode';

let cachedSnapshot: HarnessVersionSnapshot<OpencodeSourceStatus> | null = null;

/**
 * 会话级缓存代际：本地写入（会话库开关）与 `reset` 各调用一次代际自增，并直接改写/清空缓存；
 * 更早发起的 `load` / `loadFast` / `prefetchOpencodeSnapshot` 落定时不得覆写，
 * 否则旧读数会把开关按回旧值（表现：切组重挂首帧闪回）。
 */
let cacheEpoch = 0;

function readPersistedMode(): HarnessVersionSourceMode | null {
  try {
    const raw = window.localStorage?.getItem(MODE_KEY);
    if (raw === 'auto' || raw === 'system' || raw === 'host') {
      return raw;
    }
  } catch {
    // 隐私模式 localStorage 抛异常：回退未知，骨架按自动定形。
  }
  return null;
}

function writePersistedMode(mode: HarnessVersionSourceMode): void {
  try {
    window.localStorage?.setItem(MODE_KEY, mode);
  } catch {
    // 写失败静默忽略：只影响冷启动骨架形状，不影响功能。
  }
}

/** 设置面板打开时的冷填充预热：仅缓存为空时拉取，命中后 no-op。 */
export function prefetchOpencodeSnapshot(): Promise<void> {
  if (cachedSnapshot !== null) {
    return Promise.resolve();
  }
  const bridge = typeof window !== 'undefined' ? window.digitalLife?.opencode : undefined;
  if (!bridge) {
    return Promise.resolve();
  }
  return (async () => {
    const epoch = cacheEpoch;
    try {
      const [status, catalog, source] = await Promise.all([
        bridge.getVersionStatus(),
        bridge.getVersionCatalog(),
        bridge.getSourceStatus(),
      ]);
      if ((status.ok || catalog.ok || source.ok) && epoch === cacheEpoch) {
        if (source.ok) {
          writePersistedMode(source.data.versionSource.mode);
        }
        cachedSnapshot = {
          status: status.ok ? status.data : null,
          catalog: catalog.ok ? catalog.data : null,
          source: source.ok ? toSourceStatus(source.data) : null,
          sourceExtra: source.ok ? source.data : null,
          // 目录腿失败必须透出：卡片据此显示「未知」，而不是误报「官方暂无」。
          catalogFailed: !catalog.ok,
        };
      }
    } catch {
      // 预热失败静默：挂载再验证兜底。
    }
  })();
}

/** 测试隔离：模块级缓存跨用例泄漏会让首帧骨架类断言失真。 */
export function resetOpencodeSnapshotCache(): void {
  cachedSnapshot = null;
  // 推进代际：reset 之后仍可能在途的旧读不得把缓存写回来。
  cacheEpoch += 1;
}

/** 组间切换复用：上次快照里的 OpenCode source-status（避免每次进组都闪扫光骨架）。 */
export function peekOpencodeSource(): OpencodeSourceStatus | null {
  return cachedSnapshot?.sourceExtra ?? null;
}

/**
 * 会话库开关写盘成功后同步会话级缓存（模块快照 + 版本卡 ops 快照）。
 *
 * 不发起网络重载：开关是来源级偏好，重读整卡会让「写盘成功但目录腿失败」弹加载失败、
 * 并可能让更早发起、更晚落地的旧快照把开关按回旧值。这里提升缓存代际并直接改写快照，
 * 仍在途的旧读落定时因代际不匹配被跳过；版本卡 ops 快照用新代际写回，后落地的旧代际
 * 写回会被 `applySnapshotIfLatest` 丢弃。
 */
export function patchOpencodeIsolatedSessionDb(enabled: boolean): OpencodeSourceStatus | null {
  const current = cachedSnapshot?.sourceExtra;
  if (!current) {
    return null;
  }
  const sourceExtra: OpencodeSourceStatus = { ...current, isolatedSessionDb: enabled };
  cacheEpoch += 1;
  cachedSnapshot = { ...cachedSnapshot!, sourceExtra };
  const ops = getHarnessVersionOpsStore('opencode');
  const snapshot = ops.getSnapshot().snapshot;
  if (snapshot) {
    ops.applySnapshotIfLatest(
      { ...snapshot, sourceExtra } as HarnessVersionSnapshot<unknown>,
      ops.nextLoadGeneration(),
    );
  }
  return sourceExtra;
}
export function createOpencodeVersionBridge(
  deps: OpencodeVersionBridgeDeps,
): HarnessVersionBridge<OpencodeSourceStatus> {
  const { bridge, toolName, t, testSource, saveSourceConfig, notify, onSource } = deps;
  let lastSource: OpencodeSourceStatus | null = null;

  const available = Boolean(bridge);

  /** 显示用版本：预发布去掉 semver 的 `0.0.0-` 前缀；安装/选择仍用原始版本。 */
  const formatVersion = (version: string) =>
    version.startsWith('0.0.0-') ? version.slice('0.0.0-'.length) : version;

  const call = async (
    action: ((raw: OpencodeBridge) => Promise<IpcResult<unknown>>) | null,
  ): Promise<HarnessVersionResult> => {
    if (!bridge || !action) {
      return OFFLINE_RESULT;
    }
    return toResult(await action(bridge));
  };

  const install = async (version: string): Promise<HarnessVersionResult> => {
    const trimmed = version.trim();
    if (!bridge || !trimmed) {
      return OFFLINE_RESULT;
    }
    // 仅在「自动检测」模式下，安装前重新选源；manual 一律不覆盖用户选择。
    const currentSource = lastSource;
    if (currentSource?.config.source_mode === 'auto') {
      const winner = await detectFastestSource(testSource, true);
      if (winner && winner !== currentSource.config.npm_registry) {
        await saveSourceConfig({ source_mode: 'auto', npm_registry: winner }, true);
      }
    }
    const result = await bridge.installVersion(trimmed, true);
    if (!result.ok) {
      return toResult(result);
    }
    return {
      ok: true,
      message: formatT(t, 'harnessVersionInstalledVersion', { version: formatVersion(trimmed) }),
    };
  };

  const saveSourceMode = (mode: HarnessVersionSourceMode) =>
    call((raw) => raw.saveVersionSource(mode));

  /** OpenCode 的阶段文案：与 DSH 同口径（总量未知时按下载/准备，不伪造进度）。 */
  const taskStageText = (task: HarnessVersionTask | null): string => {
    if (!task) {
      return t.harnessVersionPhaseFinalizing;
    }
    switch (task.phase) {
      case 'preparing':
        return t.harnessVersionPhasePreparing;
      case 'installing':
        return task.total > 0 ? t.harnessVersionPhaseInstalling : t.harnessVersionPhaseDownloading;
      case 'removing':
        return task.total > 0 ? t.harnessVersionPhaseRemoving : t.harnessVersionPhasePreparing;
      default:
        return t.harnessVersionPhaseFinalizing;
    }
  };

  return {
    toolName,
    opsKey: 'opencode',
    available,
    // 预发布版本显示为 `beta-xxxx`，不展示 semver 的 `0.0.0-` 前缀；安装仍用原始版本。
    formatVersion,
    capabilities: {
      uninstallConfirm: false,
      sourceModeChange: 'immediate',
      // 检查更新只查询并提示（用户要求：不做升级动作）。
      updateAction: 'check',
      taskCounts: false,
      resetSourceAction: false,
      // 行级刷新：来源 / 当前版本 / 正式版本 / 预发布版本（检查更新行由行内按钮承担）。
      refreshRows: { source: true, current: true, stable: true, prerelease: true },
      // 来源就绪/托管语义：首帧来源未到时隐藏管理项（与 DSH 同口径）。
      sourceManaged: true,
    },
    labels: {
      stable: t.opencodeStable,
      prerelease: t.opencodePrerelease,
    },
    taskStageText,
    load: async (): Promise<HarnessVersionSnapshot<OpencodeSourceStatus>> => {
      const epoch = cacheEpoch;
      if (!bridge) {
        return { status: null, catalog: null, source: null, sourceExtra: null, failed: false };
      }
      const [status, catalog, source] = await Promise.all([
        bridge.getVersionStatus(),
        bridge.getVersionCatalog(),
        bridge.getSourceStatus(),
      ]);
      if (source.ok) {
        lastSource = source.data;
        writePersistedMode(source.data.versionSource.mode);
      }
      const snapshot = {
        status: status.ok ? status.data : null,
        catalog: catalog.ok ? catalog.data : null,
        source: source.ok ? toSourceStatus(source.data) : null,
        sourceExtra: source.ok ? source.data : null,
        // 任一条腿失败都标记 failed：显式刷新要能提示失败（首屏由静默忽略）。
        // 行内「未知」仍由 catalogFailed 单独表达，不把旧读数打成错误态。
        failed: !status.ok || !catalog.ok || !source.ok,
        // 与 DSH 适配器同口径：目录拉取失败 → 通道显示「未知」，不得误报「官方暂无」。
        catalogFailed: !catalog.ok,
      };
      if (epoch === cacheEpoch) {
        cachedSnapshot = snapshot;
      }
      return snapshot;
    },
    peekSnapshot: () => cachedSnapshot,
    /**
     * 首帧快速快照：只查本地「当前选中 + 已安装」（不查 registry），目录/来源沿用
     * 上一次完整快照。TUI `/update` 后设置组重挂时先立即显示新版本，再由 `load`
     * 补齐远端通道读数，避免等待 registry 的 1–2 秒里仍显示旧版本。
     */
    loadFast: async (): Promise<HarnessVersionSnapshot<OpencodeSourceStatus> | null> => {
      const epoch = cacheEpoch;
      if (!bridge) {
        return null;
      }
      try {
        const status = await bridge.getVersionStatus({ localOnly: true });
        if (!status.ok) {
          return null;
        }
        const snapshot: HarnessVersionSnapshot<OpencodeSourceStatus> = {
          status: status.data,
          catalog: cachedSnapshot?.catalog ?? null,
          source: cachedSnapshot?.source ?? null,
          sourceExtra: cachedSnapshot?.sourceExtra ?? null,
          catalogFailed: cachedSnapshot?.catalogFailed ?? false,
        };
        if (epoch === cacheEpoch) {
          cachedSnapshot = snapshot;
        }
        return snapshot;
      } catch {
        return null;
      }
    },
    // 宿主派生态跟随「最后发起」的快照；source 腿失败时传 null，摘要卡可如实进入失败态。
    onSnapshot: (snapshot) => {
      onSource?.(snapshot.sourceExtra ?? null);
    },
    peekSourceMode: () => cachedSnapshot?.source?.mode ?? readPersistedMode(),
    /**
     * 只检查更新（「检查更新」行）：查询 + 提示，不安装。
     *
     * 结果分支：发现正式/预发布（双候选按发布时间择一）/ 预发布通道未知 /
     * 暂无可安装版本 / 已是最新 / 检查失败。失败也给提示，保证点击必有反馈。
     */
    checkUpdate: async (): Promise<HarnessVersionResult> => {
      if (!bridge) {
        return OFFLINE_RESULT;
      }
      try {
        const [status, catalog] = await Promise.all([
          bridge.getVersionStatus(),
          bridge.getVersionCatalog(),
        ]);
        // 状态腿失败时不得按旧目录推断"暂无正式版本"：如实报检查失败。
        if (!status.ok) {
          notify(t.opencodeCheckUpdateFailed, 'error');
          return { ok: true };
        }
        const next = status.data;
        const nextCatalog = catalog.ok ? catalog.data : (cachedSnapshot?.catalog ?? null);
        cachedSnapshot = {
          status: next,
          // 目录腿失败时保留旧目录值（通道行仍可展示上次结果），但失败标记必须如实置位。
          catalog: nextCatalog,
          source: cachedSnapshot?.source ?? null,
          sourceExtra: cachedSnapshot?.sourceExtra ?? null,
          catalogFailed: !catalog.ok,
        };
        const notice = pickHarnessUpdateCandidate(next, nextCatalog);
        if (notice) {
          const template =
            notice.channel === 'stable'
              ? t.opencodeCheckUpdateFound
              : t.opencodeCheckUpdatePrerelease;
          notify(template.replace('{version}', formatVersion(notice.version)), 'success');
          return { ok: true };
        }
        // 预发布通道未知时不能断言「已是最新」：稳定版读数存在也可能漏掉
        // 目录腿失败而缺失的预发布更新。
        if (next.prereleaseUnknown) {
          notify(t.harnessVersionUpdateUnknown, 'warning');
          return { ok: true };
        }
        if (!next.latestAvailable && !next.prereleaseAvailable) {
          notify(t.harnessVersionNoReleases, 'warning');
          return { ok: true };
        }
        notify(t.harnessVersionNoUpdate, 'success');
        return { ok: true };
      } catch {
        notify(t.opencodeCheckUpdateFailed, 'error');
        return { ok: true };
      }
    },
    getTask: async () => {
      if (!bridge) {
        return null;
      }
      const result = await bridge.getVersionTask();
      return result.ok ? result.data.task : null;
    },
    install,
    update: () => call((raw) => raw.update()),
    revert: (version) => call((raw) => raw.revert(version)),
    uninstall: (version) => call((raw) => raw.uninstall(version)),
    reinstall: () => call((raw) => raw.reinstall()),
    cancel: () => call((raw) => raw.cancelVersionTask()),
    saveSourceMode,
    resetSourceMode: () => saveSourceMode('auto'),
    notify,
  };
}
