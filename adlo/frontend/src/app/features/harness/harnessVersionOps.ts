import type { HarnessVersionSnapshot, HarnessVersionTask } from './harnessVersionBridge';

/**
 * 版本卡片的会话级操作状态（按工具一份，模块级存活）。
 *
 * 设置面板切组会卸载卡片组件：忙碌门、任务行、快照与行内错误如果只放在组件
 * state 里，重挂后就会回到操作前的样子（用户实测：安装/卸载像被中止）。这里把
 * 这些状态提升为模块级存储，卸载不丢；在途操作完成后仍会刷新同一份快照，重挂
 * 的卡片立即读到最后结果。
 */
interface HarnessVersionOpsSnapshot {
  snapshot: HarnessVersionSnapshot<unknown> | null;
  busy: boolean;
  task: HarnessVersionTask | null;
  lastTask: HarnessVersionTask | null;
  /** 行内错误：键为发起操作的行（版本号 / `source` / `update` / `reset`）。 */
  rowErrors: Record<string, string>;
}

type Listener = () => void;

const INITIAL: HarnessVersionOpsSnapshot = {
  snapshot: null,
  busy: false,
  task: null,
  lastTask: null,
  rowErrors: {},
};

class HarnessVersionOpsStore {
  private state: HarnessVersionOpsSnapshot = INITIAL;
  private cache: HarnessVersionOpsSnapshot = INITIAL;
  private listeners = new Set<Listener>();
  /** 快照代际：只有最后发起的 load 允许写回（跨组件实例共享，防迟到响应覆盖）。 */
  private loadGeneration = 0;

  constructor(private readonly key: string) {}

  readonly getSnapshot = (): HarnessVersionOpsSnapshot => this.cache;

  readonly subscribe = (listener: Listener): (() => void) => {
    this.listeners.add(listener);
    return () => {
      this.listeners.delete(listener);
      this.maybeDispose();
    };
  };

  private publish(next: HarnessVersionOpsSnapshot): void {
    this.state = next;
    this.cache = next;
    for (const listener of this.listeners) {
      listener();
    }
  }

  /** 仅在空闲且没有行内错误时回收；有错误要留到用户重挂后仍能看见并手动关闭。 */
  private maybeDispose(): void {
    if (
      this.listeners.size === 0 &&
      !this.state.busy &&
      Object.keys(this.state.rowErrors).length === 0
    ) {
      stores.delete(this.key);
    }
  }

  /**
   * 首次挂载时用适配器缓存播种（不通知监听者）：只在快照仍为空时写入，
   * 调用点位于 `useSyncExternalStore` 首次读取之前，不会形成渲染期更新。
   */
  seedSnapshot(seed: HarnessVersionSnapshot<unknown> | null): void {
    if (this.state.snapshot !== null || seed === null) {
      return;
    }
    this.state = { ...this.state, snapshot: seed };
    this.cache = this.state;
  }

  /** 取一次代际号；`applySnapshotIfLatest` 只接受最新代际的写回。 */
  nextLoadGeneration(): number {
    this.loadGeneration += 1;
    return this.loadGeneration;
  }

  /** 腿级降级合并；返回 false 表示该响应已过期，调用方不应再同步宿主派生态。 */
  applySnapshotIfLatest(next: HarnessVersionSnapshot<unknown>, generation: number): boolean {
    if (generation !== this.loadGeneration) {
      return false;
    }
    const previous = this.state.snapshot;
    this.publish({
      ...this.state,
      snapshot: {
        status: next.status ?? previous?.status ?? null,
        catalog: next.catalog ?? previous?.catalog ?? null,
        source: next.source ?? previous?.source ?? null,
        sourceExtra: next.sourceExtra ?? previous?.sourceExtra ?? null,
        failed: next.failed === true && next.status === null && (previous?.status ?? null) === null,
        catalogFailed: next.catalogFailed === true,
      },
    });
    return true;
  }

  setBusy(busy: boolean): void {
    if (this.state.busy === busy) {
      return;
    }
    this.publish({ ...this.state, busy });
    if (!busy) {
      this.maybeDispose();
    }
  }

  setTask(task: HarnessVersionTask | null): void {
    this.publish({
      ...this.state,
      task,
      lastTask: task ?? this.state.lastTask,
    });
  }

  clearTask(): void {
    if (this.state.task === null && this.state.lastTask === null) {
      return;
    }
    this.publish({ ...this.state, task: null, lastTask: null });
  }

  /** 读行内错误：版本号来自运行时，必须走自有属性，避免原型链成员冒充错误文案。 */
  getRowError(key: string): string | undefined {
    return Object.hasOwn(this.state.rowErrors, key) ? this.state.rowErrors[key] : undefined;
  }

  setRowError(key: string, message: string): void {
    if (this.getRowError(key) === message) {
      return;
    }
    this.publish({ ...this.state, rowErrors: { ...this.state.rowErrors, [key]: message } });
  }

  clearRowError(key: string): void {
    if (!Object.hasOwn(this.state.rowErrors, key)) {
      return;
    }
    const next = { ...this.state.rowErrors };
    delete next[key];
    this.publish({ ...this.state, rowErrors: next });
    this.maybeDispose();
  }

  /** 组级恢复默认后丢弃旧快照：重挂用适配器重新预热的缓存播种。 */
  resetSnapshot(): void {
    this.publish({ ...this.state, snapshot: null, task: null, lastTask: null, rowErrors: {} });
    this.maybeDispose();
  }
}

const stores = new Map<string, HarnessVersionOpsStore>();

/** 未声明 `opsKey` 的临时适配器（测试/嵌入方）：按桥对象身份隔离，避免共用状态。 */
const transientKeys = new WeakMap<object, string>();
let transientSeq = 0;

/** 解析操作状态键：生产适配器显式给 `opsKey`；缺省按桥对象身份生成临时键。 */
export function resolveHarnessVersionOpsKey(bridge: object): string {
  const declared = (bridge as { opsKey?: unknown }).opsKey;
  if (typeof declared === 'string' && declared !== '') {
    return declared;
  }
  let key = transientKeys.get(bridge);
  if (!key) {
    transientSeq += 1;
    key = `transient:${transientSeq}`;
    transientKeys.set(bridge, key);
  }
  return key;
}

/** 取（或创建）某个工具的版本操作状态；不同 `opsKey` 隔离，同一 `opsKey` 的多个桥实例共享（重挂恢复依赖此语义）。 */
export function getHarnessVersionOpsStore(key: string): HarnessVersionOpsStore {
  let store = stores.get(key);
  if (!store) {
    store = new HarnessVersionOpsStore(key);
    stores.set(key, store);
  }
  return store;
}

/** 丢弃某个工具的全部会话态（组级恢复默认等需要重新播种的场景）。 */
export function resetHarnessVersionOps(key: string): void {
  stores.get(key)?.resetSnapshot();
}
