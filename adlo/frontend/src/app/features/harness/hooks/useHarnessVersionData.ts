import { useCallback, useEffect, useMemo, useSyncExternalStore } from 'react';
import { useTCopy } from '@i18n/useTCopy';
import type {
  HarnessVersionBridge,
  HarnessVersionCatalog,
  HarnessVersionMutation,
  HarnessVersionResult,
  HarnessVersionSnapshot,
} from '../harnessVersionBridge';
import { describeHarnessVersionError } from '../harnessVersionError';
import { getHarnessVersionOpsStore, resolveHarnessVersionOpsKey } from '../harnessVersionOps';
import { useHarnessVersionTaskPoll } from './useHarnessVersionTaskPoll';

/**
 * semver 预发布判定（忽略 `+build` 段）。
 *
 * 只用于「已安装但不在展示窗口内」的补录版本：目录内条目已带通道归属，
 * 这里没有可见条目可依，只能按 semver 语义兜底；`1.2.3+build-7` 是正式版，
 * `0.0.0-beta-x` 是预发布。
 */
function isPrereleaseVersion(version: string): boolean {
  const plus = version.indexOf('+');
  const core = plus === -1 ? version : version.slice(0, plus);
  return core.includes('-');
}

/** 每个通道下拉框展示的官方目录窗口：只保留较新的前 25 个版本。 */
const CHANNEL_MENU_LIMIT = 25;

/**
 * 把目录窗口截到前 25 个，并把已安装、但不在展示窗口内的版本补进对应通道。
 *
 * 删除「已安装版本」独立卡后，通道行承担切换/卸载/重装的入口；已安装版本即使
 * 落在目录窗口外也不能从菜单消失。目录内被截掉的已安装条目保留原发布时间，目录外
 * 版本用 `publishedAt: null`。合成在数据层完成，让通道行、菜单与宽度测量尺消费同一份数组。
 */
function withInstalledInfos(
  infos: HarnessVersionCatalog['stable'],
  installed: string[],
  channel: 'stable' | 'prerelease',
) {
  const visible = infos.slice(0, CHANNEL_MENU_LIMIT);
  const known = new Set(visible.map((info) => info.version));
  const byVersion = new Map(infos.map((info) => [info.version, info]));
  const extra = installed
    .filter(
      (version) =>
        !known.has(version) && isPrereleaseVersion(version) === (channel === 'prerelease'),
    )
    .map((version) => byVersion.get(version) ?? { version, publishedAt: null });
  return extra.length > 0 ? [...visible, ...extra] : visible;
}

/**
 * 版本卡片的数据面：快照、忙碌门与变更执行（任务行由
 * {@link useHarnessVersionTaskPoll} 单独负责）。
 *
 * 状态按 `bridge.opsKey` 存在模块级 ops store：设置面板切组会卸载卡片，但在途
 * 操作与完成后的快照必须跨卸载存活（否则重挂后像是被中止）。`run` 负责忙碌态、
 * 取消/失败映射、适配器的 `afterMutation` 收尾、行内错误与成功文案。
 */
export function useHarnessVersionData<TSource>(bridge: HarnessVersionBridge<TSource>) {
  const { t } = useTCopy();
  const opsKey = resolveHarnessVersionOpsKey(bridge);
  const ops = useMemo(() => getHarnessVersionOpsStore(opsKey), [opsKey]);

  // 会话级种子：切组重挂首帧即瞬显（store/模块缓存常驻），后台仍静默再验证；
  // 冷启动无种子时为 null，卡片画骨架。ops 已有快照时以它为准（可能比缓存更新）。
  // 播种必须在首次 useSyncExternalStore 读取前完成（静默写入，不触发渲染期更新）。
  if (ops.getSnapshot().snapshot === null) {
    try {
      ops.seedSnapshot(bridge.peekSnapshot?.() ?? null);
    } catch {
      // peek 失败按冷启动处理；错误态由 refresh 的 failed 支路承载。
    }
  }
  const opsState = useSyncExternalStore(ops.subscribe, ops.getSnapshot);

  const snapshot = opsState.snapshot as HarnessVersionSnapshot<TSource> | null;
  const busy = opsState.busy;
  const task = useHarnessVersionTaskPoll(bridge, busy, ops);

  // 只有「最后发起」的那次 load 允许写回：首屏 effect、显式刷新与操作收尾
  // 各发起一次 load。代际存在 ops store（跨组件实例共享），非最新代际的写回
  // 会被丢弃（契约见 harnessVersionOps.test.ts）。
  const refresh = useCallback(
    async (options?: { notifyFailure?: boolean }) => {
      const generation = ops.nextLoadGeneration();
      try {
        // 渐进加载：先应用本地快照（当前选中/已安装），让卡片立即反映最新版本；
        // 随后完整 load 再用目录/来源覆盖。快速腿失败不影响主路径。
        if (bridge.loadFast) {
          try {
            const fast = await bridge.loadFast();
            if (fast !== null && ops.applySnapshotIfLatest(fast, generation)) {
              bridge.onSnapshot?.(fast);
            }
          } catch {
            // 快速腿只用于首帧，失败由完整 load 兜底。
          }
        }
        const next = await bridge.load();
        if (!ops.applySnapshotIfLatest(next, generation)) {
          return;
        }
        bridge.onSnapshot?.(next);
        if (options?.notifyFailure && next.failed === true) {
          bridge.notify(t.harnessVersionLoadFailed, 'error');
        }
      } catch {
        if (
          !ops.applySnapshotIfLatest(
            {
              status: null,
              catalog: null,
              source: null,
              sourceExtra: null,
              failed: true,
            },
            generation,
          )
        ) {
          return;
        }
        if (options?.notifyFailure) {
          bridge.notify(t.harnessVersionLoadFailed, 'error');
        }
      }
    },
    [bridge, ops, t],
  );

  // 首屏与操作后共用同一刷新路径（避免两处各写一份失败快照字面量）。
  useEffect(() => {
    void refresh();
  }, [refresh]);

  const describeFailure = useCallback(
    (result: HarnessVersionResult) =>
      describeHarnessVersionError(t, result.errorCode, result.error),
    [t],
  );

  const run = useCallback(
    async (
      rowKey: string | null,
      action: () => Promise<HarnessVersionResult>,
      successMessage: string | null,
      mutation?: HarnessVersionMutation,
    ) => {
      if (!bridge.available) {
        return;
      }
      ops.setBusy(true);
      ops.clearTask();
      if (rowKey !== null) {
        ops.clearRowError(rowKey);
      }
      try {
        const result = await action();
        if (!result.ok) {
          if (result.cancelled) {
            bridge.notify(t.harnessVersionCancelled, 'warning');
          } else if (!result.silent) {
            bridge.notify(result.error || t.harnessVersionOpFailed, 'error');
          }
          if (!result.cancelled && rowKey !== null) {
            ops.setRowError(rowKey, describeFailure(result));
          }
          return;
        }
        let follow: HarnessVersionResult | null = null;
        if (mutation && bridge.afterMutation) {
          follow = await bridge.afterMutation(mutation);
          if (!follow.ok) {
            if (follow.cancelled) {
              bridge.notify(t.harnessVersionCancelled, 'warning');
            } else if (!follow.silent) {
              bridge.notify(follow.error || t.harnessVersionOpFailed, 'error');
            }
            if (!follow.cancelled && rowKey !== null) {
              ops.setRowError(rowKey, describeFailure(follow));
            }
            return;
          }
        }
        // 适配器可提供工具专属完成文案；`null` 表示由适配器自行提示。
        const message = follow?.message ?? result.message ?? successMessage;
        if (message) {
          bridge.notify(message, 'success');
        }
      } catch {
        bridge.notify(t.harnessVersionOpFailed, 'error');
        if (rowKey !== null) {
          ops.setRowError(rowKey, t.harnessVersionOpFailed);
        }
      } finally {
        ops.clearTask();
        // 先刷新再降 busy：刷新期间读数保持扫光、任务行沿用上次阶段（收尾中），
        // 避免「安装成功 → 短暂显示未安装 → 徽章才出现」的闪变（与 DSH 重启长尾同口径）。
        // 内层 finally 兜底：refresh 的 notify 抛错时也必须释放忙碌态，否则整卡永久禁用。
        try {
          await refresh();
        } finally {
          ops.setBusy(false);
        }
      }
    },
    [bridge, describeFailure, ops, refresh, t],
  );

  const status = snapshot?.status ?? null;
  const catalog = snapshot?.catalog ?? null;
  const source = snapshot?.source ?? null;
  const current = status?.currentSelected ?? null;
  const installed = useMemo(() => status?.installed ?? [], [status]);
  const stable = useMemo(() => catalog?.stable ?? [], [catalog]);
  // 稳定桶为空但后端给出 latestStable 时，稳定行仍要能解析到该版本。
  const stableBase = useMemo(() => {
    if (stable.length > 0) {
      return stable;
    }
    return catalog?.latestStable ? [{ version: catalog.latestStable, publishedAt: null }] : [];
  }, [catalog?.latestStable, stable]);
  const prereleaseBase = useMemo(() => catalog?.prerelease ?? [], [catalog]);
  // 展示窗口外已安装版本并入通道（见 withInstalledInfos）；菜单与尺子消费同一份结果。
  const stableInfos = useMemo(
    () => withInstalledInfos(stableBase, installed, 'stable'),
    [stableBase, installed],
  );
  const prereleaseInfos = useMemo(
    () => withInstalledInfos(prereleaseBase, installed, 'prerelease'),
    [prereleaseBase, installed],
  );
  // 目录拉取失败 / 预发布未知：该通道没有任何可展示版本时显示「未知」，不得误报「官方暂无」；
  // 有已安装版本时会并入通道（仍可管理），失败信号由「检查更新」行的提示承担。
  const channelUnknown = snapshot?.catalogFailed === true || status?.prereleaseUnknown === true;
  const disabled = busy || !bridge.available;
  // 适配器拥有来源模型（DSH）时，来源未就绪前不渲染管理项，避免首帧闪现。
  const manageVisible = bridge.capabilities?.sourceManaged
    ? source?.ready === true && source.managed !== false
    : source?.managed !== false;
  /**
   * 系统安装真实在生效（适配器显式给出）：此时没有任何可管理的版本，
   * 「当前版本」行也一并隐藏 —— 它读的是宿主的选中版本（系统安装生效时
   * `currentSelected` 仍是宿主值，运行中甚至会退化成「版本未知」），留着就是
   * 显示一个不是正在用的版本。
   *
   * 不能用 `managed === false` 反推：那还包含「下次启动生效」（本次仍在用原来源）
   * 与「钉住系统但本机没有副本」（解析为无，读数按「未安装」处理）两种情形。
   * 未就绪时无法判断是否系统托管，先保留该行；解析为系统安装时会在落定后隐藏
   *（冷启动骨架同理）。
   */
  const systemManaged = source?.systemManaged === true;
  /**
   * 来源快照未到（且状态也没到、加载未失败）：此刻无法判断是否系统托管。
   * **先不渲染**「当前版本」行，否则它会先出现、拿到快照后再被隐藏
   *（DSH 冷启动进组时闪一下）。加载失败时 `sourcePending=false`，错误读数照常显示；
   * 只失败来源腿而状态已到时同样不算 pending（否则该行永远不出现）。
   */
  const sourcePending = source === null && status === null && snapshot?.failed !== true;
  /**
   * 偏好钉住系统安装、但本机没有系统副本（解析为无）：行要保留（见上），但宿主
   * 选中版本并不在生效，读数必须显示「未安装」，不能拿它冒充当前版本。
   * 只在适配器显式给了 `systemManaged: false` 时成立，未提供该字段的适配器不受影响。
   */
  const currentUnavailable =
    source !== null &&
    source.ready !== false &&
    source.mode === 'system' &&
    source.systemManaged === false;

  return {
    snapshot,
    busy,
    refresh,
    run,
    status,
    source,
    sourceExtra: snapshot?.sourceExtra ?? null,
    current,
    installed,
    stableInfos,
    prereleaseInfos,
    channelUnknown,
    disabled,
    manageVisible,
    sourcePending,
    systemManaged,
    currentUnavailable,
    shownTask: task.shownTask,
    hasLiveTask: task.hasLiveTask,
    stageText: task.stageText,
    cancelLabel: task.cancelLabel,
    rowErrorFor: (key: string) => ops.getRowError(key),
    dismissRowError: (key: string) => ops.clearRowError(key),
  };
}
