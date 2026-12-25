import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { useAppStore } from '@stores/slicedStore';
import { useShallow } from 'zustand/react/shallow';
import type { TerminalProfile } from '@stores/types';
import {
  activePaneOf,
  isWslProfile,
  terminalProfileLabel,
  terminalProfileOptions,
} from '@stores/slices/terminalSliceTypes';
import { terminalPtyRuntime } from './terminalPtyRuntime';
import { ensureWslProfileUsable } from './wslProfileGuard';
import {
  TERMINAL_FONT_SIZE_DEFAULT,
  TERMINAL_FONT_SIZE_MAX,
  TERMINAL_FONT_SIZE_MIN,
} from '@stores/slices/terminalSliceTypes';
import type {
  TerminalMenuItem,
  TerminalShellMenuItem,
  WorkspaceMenuItem,
} from './useTerminalPanel';
import { useTCopy } from '@i18n/useTCopy';

export function useTerminalMenus() {
  const { t } = useTCopy();
  const [terminalMenuOpen, setTerminalMenuOpen] = useState(false);
  const [shellMenuOpen, setShellMenuOpen] = useState(false);

  const terminalMenuRef = useRef<HTMLDivElement | null>(null);
  const shellMenuRef = useRef<HTMLDivElement | null>(null);
  const selectionSeqRef = useRef(0);

  const recentWorkspaces = useAppStore((state) => state.recentWorkspaces);
  // 窗格边界线 / 活动高亮总开关（更多操作，仿文件面板行号开关）
  const terminalShowPaneBorders = useAppStore((state) => state.terminalShowPaneBorders);
  const setTerminalShowPaneBorders = useAppStore((state) => state.setTerminalShowPaneBorders);
  const terminalShowActiveHighlight = useAppStore((state) => state.terminalShowActiveHighlight);
  const setTerminalShowActiveHighlight = useAppStore(
    (state) => state.setTerminalShowActiveHighlight,
  );
  const terminalFontSize = useAppStore((state) => state.terminalFontSize);
  const setTerminalFontSize = useAppStore((state) => state.setTerminalFontSize);

  // 杀死进程的目标：当前标签的活动窗格（仅此一格，其它标签/窗格不受影响）。
  // 直接读 store 派生，不经调用方透传（菜单消费链精简，能力仍走运行时统一出口）。
  // 对象选择器必须经 useShallow 比较字段，否则每次 store 更新都重渲染。
  // 兜底与面板同源：活动 id 失配（标签删除瞬间）时取首标签（面板 activeTab ?? tabs[0]）。
  const killTarget = useAppStore(
    useShallow((state) => {
      const tab = state.terminalTabsById[state.terminalActiveTabId] ?? state.terminalTabs[0];
      if (!tab) {
        return undefined;
      }
      const pane = activePaneOf(tab);
      if (!pane) {
        return undefined;
      }
      return { tabId: tab.id, paneId: pane.id, sessionId: pane.sessionId };
    }),
  );

  const handleKillActivePane = useCallback(() => {
    if (!killTarget?.sessionId) {
      return;
    }
    // 用户语义（跟进 22）：结束旧进程后立即为同一窗格起新会话并清空显示。
    // 时序安全：handleKillPane 的状态变更全同步（IPC kill 自身 fire-and-forget），
    // activatePane 内部永不 reject（自 catch），故 void 调用无未处理 rejection；
    // 并发经 activating 按 paneId 汇流，不会建出双 PTY。
    terminalPtyRuntime.handleKillPane(killTarget);
    void terminalPtyRuntime.activatePane(killTarget.tabId, killTarget.paneId);
  }, [killTarget]);

  const setShellSelectorProfile = useAppStore((state) => state.setShellSelectorProfile);
  const injectedWslProfiles = useAppStore((state) => state.injectedWslProfiles);

  /**
   * 选择 shell 类型：内置类型同步写入；WSL 先验证发行版仍存在（用户点选触发，
   * 非轮询）。失效时 guard 弹右下角提示卡并把条目从三处入口同步移出，不应用选择。
   */
  const updateProfile = useCallback(
    (profile: TerminalProfile) => {
      const seq = selectionSeqRef.current + 1;
      selectionSeqRef.current = seq;
      if (!isWslProfile(profile)) {
        setShellSelectorProfile(profile);
        return;
      }
      void (async () => {
        if (await ensureWslProfileUsable(profile, 'select')) {
          if (selectionSeqRef.current !== seq) {
            return;
          }
          setShellSelectorProfile(profile);
        }
      })();
    },
    [setShellSelectorProfile],
  );

  useEffect(() => {
    if (!terminalMenuOpen && !shellMenuOpen) {
      return;
    }
    const handlePointerDown = (event: PointerEvent) => {
      const target = event.target as Node;
      if (!terminalMenuRef.current?.contains(target)) {
        setTerminalMenuOpen(false);
      }
      if (!shellMenuRef.current?.contains(target)) {
        setShellMenuOpen(false);
      }
    };
    // 用 pointerdown 捕获：终端 canvas 的 pointerdown 调用 preventDefault（抑制兼容 mousedown），
    // 且捕获阶段先于子元素 stopPropagation 触发。
    document.addEventListener('pointerdown', handlePointerDown, true);
    return () => document.removeEventListener('pointerdown', handlePointerDown, true);
  }, [shellMenuOpen, terminalMenuOpen]);

  // 数组每次渲染新建会击穿下拉菜单的 React.memo：按依赖 memo 化。
  const terminalMenuItems: TerminalMenuItem[] = useMemo(
    () => [
      {
        id: 'pane-borders',
        label: t.terminalPaneBorders,
        checked: terminalShowPaneBorders,
        keepOpen: true,
        action: () => setTerminalShowPaneBorders(!terminalShowPaneBorders),
      },
      {
        id: 'active-highlight',
        label: t.terminalActiveHighlight,
        checked: terminalShowActiveHighlight,
        keepOpen: true,
        action: () => setTerminalShowActiveHighlight(!terminalShowActiveHighlight),
      },
      { id: 'sep-view', separator: true },
      {
        id: 'font-increase',
        label: t.terminalFontIncrease,
        disabled: terminalFontSize >= TERMINAL_FONT_SIZE_MAX,
        keepOpen: true,
        action: () => setTerminalFontSize(terminalFontSize + 1),
      },
      {
        id: 'font-decrease',
        label: t.terminalFontDecrease,
        disabled: terminalFontSize <= TERMINAL_FONT_SIZE_MIN,
        keepOpen: true,
        action: () => setTerminalFontSize(terminalFontSize - 1),
      },
      {
        id: 'font-reset',
        label: t.terminalFontReset,
        disabled: terminalFontSize === TERMINAL_FONT_SIZE_DEFAULT,
        keepOpen: true,
        action: () => setTerminalFontSize(TERMINAL_FONT_SIZE_DEFAULT),
      },
      { id: 'sep-kill', separator: true },
      {
        id: 'kill-pane',
        label: t.terminalKillProcess,
        hint: `# ${t.terminalKillProcessHintTitle}\n${t.terminalKillProcessHintBody}`,
        hintLabel: t.terminalKillProcessHintTitle,
        disabled: !killTarget?.sessionId,
        action: handleKillActivePane,
      },
    ],
    [
      t,
      terminalShowPaneBorders,
      setTerminalShowPaneBorders,
      terminalShowActiveHighlight,
      setTerminalShowActiveHighlight,
      terminalFontSize,
      setTerminalFontSize,
      // killTarget 与派生自它的 handleKillActivePane 同源同频：同时列出有冗余，
      // 但去掉任一都会触发 exhaustive-deps；lint 正确性优先于去重，保留现状。
      killTarget,
      handleKillActivePane,
    ],
  );

  const workspaceMenuItems = useMemo(() => {
    const items: WorkspaceMenuItem[] = [
      { id: 'workspace-independent', label: t.terminalIndependent, workspaceId: '' },
    ];
    const validWorkspaces = recentWorkspaces.filter((w) => !w.removedFromSidebar && w.available);
    for (const ws of validWorkspaces) {
      items.push({
        id: `workspace-${ws.id}`,
        label: ws.name,
        workspaceId: ws.id,
      });
    }
    return items;
  }, [recentWorkspaces, t.terminalIndependent]);

  const shellMenuItems: TerminalShellMenuItem[] = useMemo(() => {
    const items: TerminalShellMenuItem[] = [
      {
        id: 'workspace-section',
        label: t.terminalBindWorkspace,
        hasSubMenu: true,
        subMenu: workspaceMenuItems,
      },
      { id: 'sep-1', separator: true },
      {
        id: 'powershell',
        label: terminalProfileLabel('powershell'),
        profile: 'powershell',
        action: () => updateProfile('powershell'),
      },
      {
        id: 'bash',
        label: terminalProfileLabel('bash'),
        profile: 'bash',
        action: () => updateProfile('bash'),
      },
      {
        id: 'cmd',
        label: terminalProfileLabel('cmd'),
        profile: 'cmd',
        action: () => updateProfile('cmd'),
      },
    ];
    const wslOptions = terminalProfileOptions(injectedWslProfiles).filter((option) =>
      isWslProfile(option.value),
    );
    if (wslOptions.length > 0) {
      items.push({ id: 'sep-wsl', separator: true });
      for (const option of wslOptions) {
        items.push({
          id: option.value,
          label: option.label,
          profile: option.value,
          action: () => updateProfile(option.value),
        });
      }
    }
    return items;
  }, [t, workspaceMenuItems, updateProfile, injectedWslProfiles]);

  return {
    terminalMenuOpen,
    setTerminalMenuOpen,
    shellMenuOpen,
    setShellMenuOpen,
    terminalMenuRef,
    shellMenuRef,
    terminalMenuItems,
    shellMenuItems,
    updateProfile,
  };
}
