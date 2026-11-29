import { useEffect, useSyncExternalStore } from 'react';
import { useTCopy } from '@i18n/useTCopy';
import type { CopyDict } from '@i18n/types';
import type { HarnessVersionBridge, HarnessVersionTask } from '../harnessVersionBridge';
import type { getHarnessVersionOpsStore } from '../harnessVersionOps';

type OpsStore = ReturnType<typeof getHarnessVersionOpsStore>;

/** 通用阶段文案（无适配器文案时的兜底；不伪造进度，总量未知按真实阶段显示）。 */
function fallbackStageText(task: HarnessVersionTask, t: CopyDict): string {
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
}

/**
 * 任务行数据面：忙碌时轮询任务，任务短暂归零（重启长尾/轮询间隙）时沿用最后
 * 一次非 null 快照，彻底空闲才清空 —— 避免进度行闪烁或提前消失。
 *
 * 任务状态写进按工具共享的 ops store：卡片卸载（切设置组）时轮询暂停，重挂后
 * 从同一份状态恢复，不会把在途任务误当成空闲。
 */
export function useHarnessVersionTaskPoll<TSource>(
  bridge: HarnessVersionBridge<TSource>,
  busy: boolean,
  ops: OpsStore,
) {
  const { t } = useTCopy();
  const state = useSyncExternalStore(ops.subscribe, ops.getSnapshot);
  const task = state.task;
  const lastTask = state.lastTask;
  const hasLiveTask = task !== null;

  useEffect(() => {
    if (!busy || !bridge.available) {
      ops.clearTask();
      return;
    }
    let alive = true;
    const poll = () => {
      void bridge
        .getTask()
        .then((next) => {
          if (alive) {
            ops.setTask(next);
          }
        })
        .catch(() => undefined);
    };
    // 首次立即拉一次：重挂（切回设置组）时不必等 800ms 才恢复任务行。
    poll();
    const id = setInterval(poll, 800);
    return () => {
      alive = false;
      clearInterval(id);
    };
  }, [busy, bridge, ops]);

  const shownTask = task ?? (busy ? lastTask : null);
  const stageText =
    shownTask === null
      ? ''
      : task !== null
        ? (bridge.taskStageText?.(task) ?? fallbackStageText(task, t))
        : (bridge.taskStageText?.(null) ?? t.harnessVersionPhaseFinalizing);
  const cancelLabel = shownTask
    ? (bridge.taskCancelLabel?.(shownTask) ?? t.harnessVersionCancel)
    : '';

  return { hasLiveTask, shownTask, stageText, cancelLabel };
}
