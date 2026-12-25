import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import type { RecentWorkspaceEntry } from '@shared/ipc';
import type { TerminalProfile } from '@stores/types';
import {
  isWslProfile,
  terminalProfileLabel,
  terminalProfileOptions,
} from '@stores/slices/terminalSliceTypes';
import { useAppStore } from '@stores/slicedStore';
import { useShallow } from 'zustand/react/shallow';
import { ensureWslProfileUsable } from '@features/terminal/wslProfileGuard';

interface UseTerminalMenuParams {
  workspace: RecentWorkspaceEntry;
  isIndependent: boolean;
  onToggleExpand: () => void;
  /** 点击名称时把该顶层文件夹设为「当前」（灰底 + 竖线）。 */
  onSelectWorkspace?: () => void;
  onHideFromRightPanels: (workspaceId: string) => void;
  onCloseAllTabs: (workspaceId: string) => void;
  onCreateTab: () => void;
}

export function useTerminalMenu({
  workspace,
  isIndependent,
  onToggleExpand,
  onSelectWorkspace,
  onHideFromRightPanels,
  onCloseAllTabs,
  onCreateTab,
}: UseTerminalMenuParams) {
  const [menuOpen, setMenuOpen] = useState(false);
  const [menuPosition, setMenuPosition] = useState<{ top: number; left: number } | null>(null);
  const [subHover, setSubHover] = useState(false);
  const [subMenuPosition, setSubMenuPosition] = useState<{ top: number; left: number } | null>(
    null,
  );
  const [renderKey, setRenderKey] = useState(0);
  const menuId = `ws-term-menu-${workspace.id}`;
  const subMenuId = `ws-term-submenu-${workspace.id}`;
  const subMenuTriggerRef = useRef<HTMLDivElement | null>(null);
  const {
    defaultTerminalProfile,
    workspaceDefaultProfiles,
    setDefaultTerminalProfile,
    setWorkspaceDefaultTerminalProfile,
    injectedWslProfiles,
  } = useAppStore(
    useShallow((state) => ({
      defaultTerminalProfile: state.defaultTerminalProfile,
      workspaceDefaultProfiles: state.workspaceDefaultProfiles,
      setDefaultTerminalProfile: state.setDefaultTerminalProfile,
      setWorkspaceDefaultTerminalProfile: state.setWorkspaceDefaultTerminalProfile,
      injectedWslProfiles: state.injectedWslProfiles,
    })),
  );
  const subHideTimerRef = useRef<ReturnType<typeof setTimeout> | null>(null);
  const headerRef = useRef<HTMLDivElement | null>(null);
  const menuContainerRef = useRef<HTMLDivElement | null>(null);
  const selectionSeqRef = useRef(0);

  useEffect(() => {
    return () => {
      if (subHideTimerRef.current !== null) {
        clearTimeout(subHideTimerRef.current);
        subHideTimerRef.current = null;
      }
    };
  }, []);

  // 使用工作区专属默认终端类型，如果没有则使用全局默认
  const currentProfile = isIndependent
    ? defaultTerminalProfile
    : (workspaceDefaultProfiles[workspace.id] ?? defaultTerminalProfile);

  const defaultProfileLabel = terminalProfileLabel(currentProfile);
  const profileOptions = useMemo(
    () => terminalProfileOptions(injectedWslProfiles),
    [injectedWslProfiles],
  );

  const closeMenu = useCallback(() => {
    if (subHideTimerRef.current) {
      clearTimeout(subHideTimerRef.current);
    }
    setMenuOpen(false);
    setMenuPosition(null);
    setSubHover(false);
  }, []);

  const handleNameClick = useCallback(() => {
    // 点击名称 = 选中该顶层文件夹（灰底 + 竖线）+ 切换展开。
    // 选中与展开分开：只切换展开会让用户无法表达「我在这个文件夹里」。
    onSelectWorkspace?.();
    onToggleExpand();
  }, [onSelectWorkspace, onToggleExpand]);

  const handleNameContextMenu = useCallback((e: React.MouseEvent) => {
    e.preventDefault();
    e.stopPropagation();
    setMenuPosition({ top: e.clientY, left: e.clientX + 4 });
    setMenuOpen(true);
  }, []);

  const showSubMenu = useCallback(() => {
    if (subHideTimerRef.current) {
      clearTimeout(subHideTimerRef.current);
      subHideTimerRef.current = null;
    }
    setSubHover(true);
    if (subMenuTriggerRef.current) {
      const rect = subMenuTriggerRef.current.getBoundingClientRect();
      setSubMenuPosition({ top: rect.top, left: rect.right + 6 });
    }
  }, []);

  const hideSubMenuDelayed = useCallback(() => {
    if (subHideTimerRef.current) {
      clearTimeout(subHideTimerRef.current);
    }
    subHideTimerRef.current = setTimeout(() => {
      setSubHover(false);
    }, 150);
  }, []);

  const handleMoreClick = useCallback((e: React.MouseEvent) => {
    e.stopPropagation();
    if (subHideTimerRef.current) {
      clearTimeout(subHideTimerRef.current);
    }
    setSubHover(false);
    const rect = (e.currentTarget as HTMLElement).getBoundingClientRect();
    setMenuPosition({ top: rect.top, left: rect.right + 4 });
    setMenuOpen((prev) => !prev);
  }, []);

  const handleHideFromRightPanels = useCallback(() => {
    closeMenu();
    onHideFromRightPanels(workspace.id);
  }, [onHideFromRightPanels, workspace.id, closeMenu]);

  const handleSelectDefaultProfile = useCallback(
    (profile: TerminalProfile) => {
      const seq = selectionSeqRef.current + 1;
      selectionSeqRef.current = seq;
      const apply = () => {
        if (isIndependent) {
          setDefaultTerminalProfile(profile);
        } else {
          setWorkspaceDefaultTerminalProfile(workspace.id, profile);
        }
        requestAnimationFrame(() => {
          setRenderKey((prev) => prev + 1);
        });
      };
      if (!isWslProfile(profile)) {
        apply();
        return;
      }
      void (async () => {
        if (await ensureWslProfileUsable(profile, 'select')) {
          if (selectionSeqRef.current !== seq) {
            return;
          }
          apply();
        }
      })();
    },
    [isIndependent, workspace.id, setDefaultTerminalProfile, setWorkspaceDefaultTerminalProfile],
  );

  const handleNameKeyDown = useCallback(
    (e: React.KeyboardEvent) => {
      if (e.key === 'Enter' || e.key === ' ') {
        handleNameClick();
      }
    },
    [handleNameClick],
  );

  const handleCloseAllTabsClick = useCallback(
    (e: React.MouseEvent) => {
      e.stopPropagation();
      onCloseAllTabs(workspace.id);
    },
    [onCloseAllTabs, workspace.id],
  );

  const handleCreateTabClick = useCallback(
    (e: React.MouseEvent) => {
      e.stopPropagation();
      onCreateTab();
    },
    [onCreateTab],
  );

  return {
    menuOpen,
    menuPosition,
    subHover,
    subMenuPosition,
    renderKey,
    menuId,
    subMenuId,
    subMenuTriggerRef,
    headerRef,
    menuContainerRef,
    currentProfile,
    profileOptions,
    defaultProfileLabel,
    handleNameClick,
    handleNameContextMenu,
    handleNameKeyDown,
    showSubMenu,
    hideSubMenuDelayed,
    handleMoreClick,
    closeMenu,
    handleHideFromRightPanels,
    handleSelectDefaultProfile,
    handleCloseAllTabsClick,
    handleCreateTabClick,
  };
}
