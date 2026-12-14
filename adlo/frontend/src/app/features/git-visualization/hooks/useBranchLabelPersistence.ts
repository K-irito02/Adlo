import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import type { GitVisBranchLabelState, GitVisBranchLabelWorkspaceState } from '@shared/ipc';
import {
  createWorkspaceScopedStore,
  type WorkspaceScopedAdapter,
  type WorkspaceScopedStore,
} from '@shared/workspaceScopedStore';
import { EMPTY_BRANCH_LABEL_STATE, sanitizeBranchLabelBucket } from '../utils/branchLabelState';

/** 分支标签状态的落盘去抖窗口（与旧内联实现的 200ms 一致）。 */
const PERSIST_DEBOUNCE_MS = 200;

/**
 * 通过 workspace bridge 读写原始文本的 adapter。
 *
 * 桌面 / 浏览器 / mock 三端都提供 Get/Set；缺 `get` 时不水合，缺 `set` 时按只读处理
 * （水合照常，落盘 no-op），避免把空基线当整表写回覆盖其它工作区。
 */
function bridgeAdapter(): WorkspaceScopedAdapter | null {
  const bridge = window.digitalLife?.workspace;
  const get = bridge?.gitVisBranchLabelStateGet;
  const set = bridge?.gitVisBranchLabelStateSet;
  if (!get) {
    // 没有读取通道就不水合，避免把空基线当整表写回覆盖其它工作区。
    return null;
  }
  return {
    read: async () => {
      const result = await get();
      if (!result.ok) {
        // 读取失败要区别于「没有状态」：否则会把空基线当已加载并整表写回。
        throw new Error(result.error.message);
      }
      return JSON.stringify(result.data);
    },
    write: async (raw) => {
      if (!set) {
        return;
      }
      await set(JSON.parse(raw) as GitVisBranchLabelState);
    },
  };
}

/**
 * 分支标签状态的水合与落盘（从 `BranchGraph` 卸下的持久化编排）。
 *
 * 读取失败保持「未水合」：此时落盘会把空基线当整表写回，覆盖其它工作区。
 * 组件只消费 `labelState` / `persistLabelState`，不再直接碰 bridge。
 */
export function useBranchLabelPersistence(workspaceKey: string) {
  const store = useMemo<WorkspaceScopedStore<GitVisBranchLabelWorkspaceState> | null>(() => {
    const adapter = bridgeAdapter();
    if (!adapter) {
      return null;
    }
    return createWorkspaceScopedStore({
      adapter,
      sanitizeBucket: sanitizeBranchLabelBucket,
    });
  }, []);
  const [labelState, setLabelState] = useState<GitVisBranchLabelState>(EMPTY_BRANCH_LABEL_STATE);
  const [hydrated, setHydrated] = useState(false);
  const persistTimerRef = useRef<ReturnType<typeof setTimeout> | null>(null);
  const pendingPersistRef = useRef<GitVisBranchLabelState | null>(null);

  const writeLabelState = useCallback(
    (next: GitVisBranchLabelState) => {
      if (!store) {
        return;
      }
      void store.save(next).catch(() => {
        // 落盘失败不阻塞界面；下一次拖拽/配色变化会带上完整状态重试。
      });
    },
    [store],
  );

  useEffect(() => {
    if (!store) {
      return;
    }
    let cancelled = false;
    void store
      .load()
      .then((state) => {
        if (cancelled) {
          return;
        }
        setLabelState(state);
        setHydrated(true);
      })
      .catch(() => {
        // 读取失败不落盘，本次会话保持默认配色。
      });
    return () => {
      cancelled = true;
    };
  }, [store]);

  useEffect(() => {
    return () => {
      // 卸载前把最后一个防抖窗口内的状态落地，避免拖拽顺序静默丢失。
      if (persistTimerRef.current) {
        clearTimeout(persistTimerRef.current);
        persistTimerRef.current = null;
      }
      const pending = pendingPersistRef.current;
      pendingPersistRef.current = null;
      if (pending) {
        writeLabelState(pending);
      }
    };
  }, [writeLabelState]);

  const persistLabelState = useCallback(
    (next: GitVisBranchLabelState) => {
      if (!hydrated || !workspaceKey || !store) {
        return;
      }
      if (persistTimerRef.current) {
        clearTimeout(persistTimerRef.current);
      }
      pendingPersistRef.current = next;
      persistTimerRef.current = setTimeout(() => {
        persistTimerRef.current = null;
        pendingPersistRef.current = null;
        writeLabelState(next);
      }, PERSIST_DEBOUNCE_MS);
    },
    [hydrated, workspaceKey, store, writeLabelState],
  );

  return { labelState, setLabelState, persistLabelState, hydrated };
}
