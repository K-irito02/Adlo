/**
 * 按工作区持久化状态的共享 store 形状：load / save / remove / prune 一份实现。
 *
 * 为什么独立：`{ workspaces }` 信封的解析、坏 JSON 回退、删除即清与读写剪枝此前在
 * 每个持久端各写一遍（Rust 的 `workspace_scoped_state` 已收拢 SQLite 侧）。前端这里
 * 把同样的生命周期固定成一个 interface，持久端只提供「读一段文本 / 写一段文本」的
 * adapter（localStorage、dev JSON 文件、内存）。
 *
 * 剪枝语义与 Rust 对齐：有效工作区集合为 null 或空集合时跳过（构造期 / 未加载不
 * 代表全删）；读取时剪掉幽灵工作区并回写，写入前先剪枝防止复活。
 */
import {
  isPlainObject,
  sanitizeWorkspaceBuckets,
  type WorkspaceBucketMap,
} from './workspaceScopedState';

/** 持久端只负责原始文本：store 拥有信封、schema 与生命周期。 */
export interface WorkspaceScopedAdapter {
  read: () => Promise<string | null> | string | null;
  write: (raw: string) => Promise<void> | void;
}

export interface WorkspaceScopedStoreOptions<T> {
  adapter: WorkspaceScopedAdapter;
  /** 单桶校验器：返回 undefined 的条目被丢弃。 */
  sanitizeBucket: (value: unknown) => T | undefined;
  /** 当前有效工作区 id；返回 null / 空集合时跳过剪枝。 */
  activeWorkspaceIds?: () =>
    | Promise<ReadonlySet<string> | null | undefined>
    | ReadonlySet<string>
    | null
    | undefined;
}

export interface WorkspaceScopedStore<T> {
  load: () => Promise<WorkspaceBucketMap<T>>;
  save: (state: WorkspaceBucketMap<T>) => Promise<void>;
  /** 删除一个工作区的桶；返回是否真的删掉了条目。 */
  remove: (workspaceId: string) => Promise<boolean>;
  /** 剪掉不在有效集合里的桶；返回是否有变化（空集合视为「未加载」，跳过）。 */
  prune: (state: WorkspaceBucketMap<T>) => Promise<boolean>;
}

function parseBuckets<T>(raw: string | null, sanitizeBucket: (value: unknown) => T | undefined) {
  if (raw === null) {
    return { corrupted: false, state: { workspaces: {} } as WorkspaceBucketMap<T> };
  }
  let parsed: unknown;
  try {
    parsed = JSON.parse(raw);
  } catch {
    return { corrupted: true, state: { workspaces: {} } as WorkspaceBucketMap<T> };
  }
  // 损坏的顶层形状按「没有状态」处理；形状合法但单桶畸形时按共享 schema 丢弃该桶。
  if (!isPlainObject(parsed) || !isPlainObject(parsed.workspaces)) {
    return { corrupted: true, state: { workspaces: {} } as WorkspaceBucketMap<T> };
  }
  return { corrupted: false, state: sanitizeWorkspaceBuckets(parsed, sanitizeBucket) };
}

export function createWorkspaceScopedStore<T>(
  options: WorkspaceScopedStoreOptions<T>,
): WorkspaceScopedStore<T> {
  const read = async (): Promise<WorkspaceBucketMap<T>> =>
    parseBuckets(await options.adapter.read(), options.sanitizeBucket).state;

  const activeIds = async (): Promise<ReadonlySet<string> | null> => {
    if (!options.activeWorkspaceIds) {
      return null;
    }
    const ids = await options.activeWorkspaceIds();
    if (!ids || ids.size === 0) {
      return null;
    }
    return ids;
  };

  const prune = async (state: WorkspaceBucketMap<T>): Promise<boolean> => {
    const ids = await activeIds();
    if (!ids) {
      return false;
    }
    let changed = false;
    for (const workspaceId of Object.keys(state.workspaces)) {
      if (!ids.has(workspaceId)) {
        delete state.workspaces[workspaceId];
        changed = true;
      }
    }
    return changed;
  };

  return {
    load: async () => {
      const state = await read();
      if (await prune(state)) {
        await options.adapter.write(JSON.stringify(state));
      }
      return state;
    },
    save: async (state) => {
      await prune(state);
      await options.adapter.write(JSON.stringify(state));
    },
    remove: async (workspaceId) => {
      const state = await read();
      if (!(workspaceId in state.workspaces)) {
        return false;
      }
      delete state.workspaces[workspaceId];
      await options.adapter.write(JSON.stringify(state));
      return true;
    },
    prune,
  };
}

/** localStorage 适配器：键归属调用方，store 只看到文本。 */
export function createLocalStorageAdapter(key: string): WorkspaceScopedAdapter {
  return {
    read: () => localStorage.getItem(key),
    write: (raw) => localStorage.setItem(key, raw),
  };
}

/** 内存适配器（mock / 测试）：写入立即生效，读取拿到最新值。 */
export function createMemoryAdapter(initial: string | null = null): WorkspaceScopedAdapter {
  let raw = initial;
  return {
    read: () => raw,
    write: (next) => {
      raw = next;
    },
  };
}
