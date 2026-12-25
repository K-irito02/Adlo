import React, { useState, useRef, useEffect, useMemo, useCallback } from 'react';
import { IconCheck, IconChevronDown, IconChevronRight, IconPlus } from '@icons';
import { TooltipSimple } from '@components/Tooltip';
import { MenuScrollArea } from '@components/MenuScrollArea';
import type { TerminalProfile } from '@stores/types';
import type { TerminalShellMenuItem, WorkspaceMenuItem } from './useTerminalPanel';
import { useAppStore } from '@stores/slicedStore';
import { useShallow } from 'zustand/react/shallow';
import { useTCopy } from '@i18n/useTCopy';

/** 右半 toggle 悬停意图延迟：过滤路过误触 */
const HOVER_OPEN_DELAY_MS = 120;

/** 是否允许悬停开门：仅悬停设备启用；未知环境默认启用（触屏靠点击，鼠标靠悬停）。 */
function canHoverDismiss(): boolean {
  return (
    typeof window === 'undefined' ||
    typeof window.matchMedia !== 'function' ||
    window.matchMedia('(hover: hover)').matches
  );
}

interface TerminalShellSelectorProps {
  currentProfile: TerminalProfile;
  currentProfileLabel: string;
  menuOpen: boolean;
  menuItems: TerminalShellMenuItem[];
  menuRef: React.RefObject<HTMLDivElement | null>;
  onCreateTab: (profile?: TerminalProfile, workspaceId?: string) => void;
  onToggle: () => void;
  onClose: () => void;
  onSelect: (profile: TerminalProfile) => void;
}

export const TerminalShellSelector = React.memo(function TerminalShellSelector({
  currentProfile,
  currentProfileLabel,
  menuOpen,
  menuItems,
  menuRef,
  onCreateTab,
  onToggle,
  onClose,
  onSelect,
}: TerminalShellSelectorProps) {
  const { t } = useTCopy();
  const [activeSubMenuId, setActiveSubMenuId] = useState<string | null>(null);
  const subMenuRef = useRef<HTMLDivElement | null>(null);

  const { terminalWorkspaceId, setTerminalWorkspaceId, recentWorkspaces } = useAppStore(
    useShallow((s) => ({
      terminalWorkspaceId: s.terminalWorkspaceId,
      setTerminalWorkspaceId: s.setTerminalWorkspaceId,
      recentWorkspaces: s.recentWorkspaces,
    })),
  );

  const boundWorkspace = useMemo(() => {
    if (!terminalWorkspaceId) {
      return null;
    }
    // 与菜单子卡片（useTerminalMenus）、导航分组（TerminalPanel）同谓词：
    // 已从侧栏移除或不可用的工作区视为孤儿，显示与建 tab 统一回退为独立
    return recentWorkspaces.find(
      (w) => w.id === terminalWorkspaceId && !w.removedFromSidebar && w.available,
    );
  }, [terminalWorkspaceId, recentWorkspaces]);

  const boundWorkspaceLabel = useMemo(() => {
    if (!boundWorkspace) {
      return t.terminalIndependent;
    }
    return boundWorkspace.name;
  }, [boundWorkspace, t.terminalIndependent]);

  useEffect(() => {
    if (!menuOpen) {
      setActiveSubMenuId(null);
    }
  }, [menuOpen]);

  useEffect(() => {
    const handleClickOutside = (e: MouseEvent) => {
      const target = e.target as Node;
      if (!menuRef.current?.contains(target) && !subMenuRef.current?.contains(target)) {
        setActiveSubMenuId(null);
      }
    };
    if (activeSubMenuId) {
      document.addEventListener('mousedown', handleClickOutside);
      return () => document.removeEventListener('mousedown', handleClickOutside);
    }
  }, [activeSubMenuId, menuRef]);

  const openTimerRef = useRef<ReturnType<typeof setTimeout> | null>(null);
  // menuOpen 的新鲜镜像：悬停开门回调读新鲜值，避免闭包拿到过期值
  //（hover 后 120ms 内若已通过点击开门，开门回调不再 toggle，保证语义恒为 open）
  const menuOpenRef = useRef(menuOpen);
  useEffect(() => {
    menuOpenRef.current = menuOpen;
  }, [menuOpen]);

  useEffect(() => {
    return () => {
      if (openTimerRef.current !== null) {
        clearTimeout(openTimerRef.current);
        openTimerRef.current = null;
      }
    };
  }, []);

  // 指针移出「toggle + 菜单 + 子菜单」整体才关闭；在整体内部移动不关。
  // 子菜单 DOM 嵌套在菜单内，故离开子菜单回到父菜单属于内部移动。
  const handleMenuContainerMouseLeave = useCallback(
    (event: React.MouseEvent<HTMLDivElement>) => {
      const next = event.relatedTarget;
      if (!(next instanceof Node) || !event.currentTarget.contains(next)) {
        onClose();
      }
    },
    [onClose],
  );

  const handleMouseEnterSubMenu = useCallback((itemId: string) => {
    setActiveSubMenuId(itemId);
  }, []);

  /** 父项离开时收起子卡片（子卡片自身离开也走同一出口）。 */
  const handleMouseLeaveSubMenu = useCallback(() => {
    setActiveSubMenuId(null);
  }, []);

  const handleMouseLeaveSubMenuContent = useCallback(() => {
    setActiveSubMenuId(null);
  }, []);

  const handleWorkspaceSelect = useCallback(
    (workspaceId: string) => {
      setTerminalWorkspaceId(workspaceId);
      setActiveSubMenuId(null);
    },
    [setTerminalWorkspaceId],
  );

  // 关闭菜单时清空子菜单与悬置的开门计时（120ms 内双击 toggle 后不再误重开）。
  useEffect(() => {
    if (!menuOpen) {
      setActiveSubMenuId(null);
      if (openTimerRef.current !== null) {
        clearTimeout(openTimerRef.current);
        openTimerRef.current = null;
      }
    }
  }, [menuOpen]);

  // 右半 toggle 的悬停开门：意图延迟过滤路过误触，离开即取消；
  // 无悬停能力设备（触屏）保持纯点击，避免 tap 的 mouseEnter+click 双触发把菜单闪关。
  const handleToggleMouseEnter = useCallback(() => {
    if (menuOpenRef.current) {
      return;
    }
    if (!canHoverDismiss()) {
      return;
    }
    if (openTimerRef.current !== null) {
      clearTimeout(openTimerRef.current);
    }
    openTimerRef.current = setTimeout(() => {
      openTimerRef.current = null;
      if (!menuOpenRef.current) {
        onToggle();
      }
    }, HOVER_OPEN_DELAY_MS);
  }, [onToggle]);

  const handleToggleMouseLeave = useCallback(() => {
    if (openTimerRef.current !== null) {
      clearTimeout(openTimerRef.current);
      openTimerRef.current = null;
    }
  }, []);

  return (
    <div
      ref={menuRef}
      className={`adl-menu adl-file-context__menu adl-terminal-shell-menu${menuOpen ? ' is-open' : ''}`}
      onMouseLeave={handleMenuContainerMouseLeave}
    >
      <div className={`adl-split-pill${menuOpen ? ' is-open' : ''}`}>
        <TooltipSimple content={t.menuNewTerminal} placement="top">
          <button
            type="button"
            className="adl-split-pill__main"
            // 孤儿绑定策略：持久化的 workspaceId 若已不在工作区列表（如删除后重启），
            // 显示已回退为"独立"，建 tab 时同样按独立处理，避免建出不可见的脏 workspaceId 标签
            onClick={() => onCreateTab(currentProfile, boundWorkspace ? terminalWorkspaceId : '')}
            aria-label={t.menuNewTerminal}
          >
            <IconPlus size={12} decorative />
            <span className="adl-clip-x">{currentProfileLabel}</span>
          </button>
        </TooltipSimple>
        <TooltipSimple content={boundWorkspaceLabel} placement="top">
          <button
            type="button"
            className={`adl-split-pill__toggle${menuOpen ? ' is-open' : ''}`}
            onClick={onToggle}
            onMouseEnter={handleToggleMouseEnter}
            onMouseLeave={handleToggleMouseLeave}
            // 可见名称在窄宽下被省略号截断、触屏下 tooltip 不显示，故可访问名补全完整工作区名
            aria-label={`${t.shellTypeSelect} ${boundWorkspaceLabel}`}
            aria-haspopup="menu"
            aria-expanded={menuOpen}
          >
            <span className="adl-split-pill__workspace-label adl-clip-x">
              {boundWorkspaceLabel}
            </span>
            <IconChevronDown size={12} decorative />
          </button>
        </TooltipSimple>
      </div>
      {menuOpen ? (
        <MenuScrollArea
          className="adl-menu__dropdown adl-file-context__dropdown adl-terminal-shell-dropdown"
          role="menu"
          measureDeps={[menuOpen, menuItems.length]}
        >
          {menuItems.map((item) =>
            'separator' in item ? (
              <div key={item.id} className="adl-menu__sep" role="separator" />
            ) : 'hasSubMenu' in item ? (
              <div
                key={item.id}
                className={`adl-menu__item adl-menu__item--has-sub${activeSubMenuId === item.id ? ' is-open' : ''}`}
                title={item.label}
                onMouseEnter={() => handleMouseEnterSubMenu(item.id)}
                onMouseLeave={handleMouseLeaveSubMenu}
              >
                <span>{item.label}</span>
                <IconChevronRight size={12} decorative />
                {activeSubMenuId === item.id && (
                  <MenuScrollArea
                    className="adl-menu__dropdown adl-menu__dropdown--sub adl-menu__dropdown--right"
                    role="menu"
                    ref={subMenuRef}
                    onMouseLeave={handleMouseLeaveSubMenuContent}
                    measureDeps={[activeSubMenuId, item.id]}
                  >
                    {item.subMenu.map((subItem: WorkspaceMenuItem) => (
                      <button
                        key={subItem.id}
                        type="button"
                        role="menuitem"
                        className={`adl-menu__item${subItem.workspaceId === terminalWorkspaceId ? ' is-active' : ''}`}
                        onClick={() => handleWorkspaceSelect(subItem.workspaceId)}
                        title={subItem.label}
                      >
                        <span>{subItem.label}</span>
                        {subItem.workspaceId === terminalWorkspaceId && (
                          <span className="adl-menu__check">
                            <IconCheck size={14} decorative />
                          </span>
                        )}
                      </button>
                    ))}
                  </MenuScrollArea>
                )}
              </div>
            ) : (
              <button
                key={item.id}
                type="button"
                role="menuitemradio"
                aria-checked={item.profile ? item.profile === currentProfile : false}
                className="adl-menu__item"
                title={item.label}
                onClick={() => {
                  if (item.profile) {
                    onSelect(item.profile);
                  } else {
                    item.action?.();
                  }
                }}
              >
                <span>{item.label}</span>
                {item.profile && item.profile === currentProfile && (
                  <span className="adl-menu__check">
                    <IconCheck size={14} decorative />
                  </span>
                )}
              </button>
            ),
          )}
        </MenuScrollArea>
      ) : null}
    </div>
  );
});
