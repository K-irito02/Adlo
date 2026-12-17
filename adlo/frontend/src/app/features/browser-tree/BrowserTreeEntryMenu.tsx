import { useCallback } from 'react';
import { createPortal } from 'react-dom';
import { useAppStore } from '@stores/slicedStore';
import { isUrlBookmarked } from '@utils/browserDisplayUtils';
import { useOpenInCenterAction } from '@features/browser/useOpenInCenterAction';
import { getTabContextMenuItems } from './browserEntrySubEntriesUtils';
import { useHintCard, HintCard } from '../../components/HintCard';
import { MenuScrollArea } from '@components/MenuScrollArea';
import { useMenuSurface } from '@components/menuSurface';
import type { BrowserTreeNode } from './types';
import type { SectionCallbacks } from './BrowserCategorySection';
import type { CopyDict } from '@i18n';

interface TreeMenuViewItem {
  id: string;
  label: string;
  icon?: React.ReactNode;
  badge?: string;
  danger?: boolean;
  hint?: string;
  action: () => void;
}

interface UseBrowserTreeEntryMenuInput {
  node: BrowserTreeNode;
  callbacks: SectionCallbacks;
  menuOpen: boolean;
  setMenuOpen: (open: boolean) => void;
  menuPosition: { top: number; left: number } | null;
  contextMenuForTab: { x: number; y: number; node: BrowserTreeNode } | null;
  setContextMenuForTab: (ctx: { x: number; y: number; node: BrowserTreeNode } | null) => void;
  moreBtnRef: React.RefObject<HTMLButtonElement | null>;
  menuId: string;
  entryMenuItems: TreeMenuViewItem[];
  t: CopyDict;
}

export interface BrowserTreeEntryMenuSlots {
  entryMenuSlot: React.ReactNode;
  tabContextMenuSlot: React.ReactNode;
}

export function useBrowserTreeEntryMenu({
  node,
  callbacks,
  menuOpen,
  setMenuOpen,
  menuPosition,
  contextMenuForTab,
  setContextMenuForTab,
  moreBtnRef,
  menuId,
  entryMenuItems,
  t,
}: UseBrowserTreeEntryMenuInput): BrowserTreeEntryMenuSlots {
  const {
    hintState,
    showHint: showHintCard,
    hideHint,
    scheduleHide,
    hintCardProps,
  } = useHintCard();

  const { openUrlInCenter, moveTabToCenter } = useOpenInCenterAction();

  const entryMenuPosition = menuOpen ? menuPosition : null;
  const tabMenuPosition = contextMenuForTab
    ? { top: contextMenuForTab.y, left: contextMenuForTab.x }
    : null;
  const closeEntryMenu = useCallback(() => {
    setMenuOpen(false);
    hideHint();
  }, [setMenuOpen, hideHint]);
  const closeTabMenu = useCallback(() => {
    setContextMenuForTab(null);
    hideHint();
  }, [setContextMenuForTab, hideHint]);
  const entrySurface = useMenuSurface({
    open: menuOpen,
    position: entryMenuPosition,
    onClose: closeEntryMenu,
    exemptRefs: [moreBtnRef],
    onCleanup: hideHint,
  });
  const tabSurface = useMenuSurface({
    open: Boolean(contextMenuForTab),
    position: tabMenuPosition,
    onClose: closeTabMenu,
    onCleanup: hideHint,
  });

  const showNodeInCenter = useCallback(
    (target: BrowserTreeNode) => {
      if (target.tabId) {
        moveTabToCenter(target.tabId);
      } else if (target.url) {
        openUrlInCenter(target.url, target.name);
      }
    },
    [moveTabToCenter, openUrlInCenter],
  );

  const handleShowHint = useCallback(
    (e: React.MouseEvent, hintText: string) => {
      const buttonEl = (e.target as HTMLElement).closest('button');
      const originalTitle = buttonEl?.getAttribute('title');
      if (originalTitle) {
        buttonEl?.setAttribute('data-original-title', originalTitle);
        buttonEl?.removeAttribute('title');
      }
      const btnRect = buttonEl?.getBoundingClientRect();
      if (btnRect) {
        showHintCard(hintText, btnRect);
      }
    },
    [showHintCard],
  );

  const handleMenuItemClick = useCallback(
    (action: () => void) => () => {
      action();
      setMenuOpen(false);
      hideHint();
    },
    [setMenuOpen, hideHint],
  );

  const handleTabMenuAction = useCallback(
    (fn: () => void) => () => {
      fn();
      setContextMenuForTab(null);
      hideHint();
    },
    [setContextMenuForTab, hideHint],
  );

  // 两处 portal 菜单共用同一套按钮渲染，避免再次出现「列表菜单复制漂移」。
  const renderMenuButtons = useCallback(
    (items: TreeMenuViewItem[], wrapClick: (action: () => void) => () => void) =>
      items.map((item) => (
        <button
          key={item.id}
          type="button"
          className={`adl-multitree-entry__menu-item${item.danger ? ' is-danger' : ''}`}
          role="menuitem"
          onClick={wrapClick(item.action)}
        >
          {item.icon ? <span className="adl-sidebar-menu__icon">{item.icon}</span> : null}
          <span>{item.label}</span>
          {item.badge ? <span className="adl-menu-item__badge">{item.badge}</span> : null}
          {item.hint ? (
            <span
              className={`adl-menu-item__hint${item.danger ? ' is-danger' : ''}`}
              onMouseEnter={(e) => handleShowHint(e, item.hint!)}
              onMouseLeave={scheduleHide}
            >
              !
            </span>
          ) : null}
        </button>
      )),
    [handleShowHint, scheduleHide],
  );

  const entryMenuViewItems: TreeMenuViewItem[] = [
    ...entryMenuItems,
    ...(node.url || node.tabId
      ? [
          {
            id: 'show-in-center',
            label: t.centerTabShowInCenter,
            action: () => showNodeInCenter(node),
          },
        ]
      : []),
  ];

  // 列表模式右键菜单与树模式共用同一套叶子项；「显示」插在危险项「删除」之前，
  // 避免菜单末尾出现「删除 → 显示」的反常顺序。
  const tabMenuViewItems: TreeMenuViewItem[] = contextMenuForTab
    ? (() => {
        const node = contextMenuForTab.node;
        const items: TreeMenuViewItem[] = getTabContextMenuItems(
          node,
          callbacks,
          t,
          isUrlBookmarked(useAppStore.getState().browserBookmarks, node.url),
        );
        if (node.nodeType !== 'tab') {
          return items;
        }
        const showItem: TreeMenuViewItem = {
          id: 'show-in-center',
          label: t.centerTabShowInCenter,
          action: () => showNodeInCenter(node),
        };
        const deleteIndex = items.findIndex((item) => item.id === 'delete');
        return deleteIndex < 0
          ? [...items, showItem]
          : [...items.slice(0, deleteIndex), showItem, ...items.slice(deleteIndex)];
      })()
    : [];

  const entryMenuSlot =
    menuOpen && entryMenuPosition
      ? createPortal(
          <>
            <MenuScrollArea
              ref={entrySurface.menuRef}
              className="adl-multitree-entry__menu"
              role="menu"
              data-menu-id={menuId}
              measureDeps={[menuOpen, menuId]}
              style={entrySurface.style}
            >
              {renderMenuButtons(entryMenuViewItems, handleMenuItemClick)}
            </MenuScrollArea>
            <HintCard {...hintCardProps} placement="right">
              {hintState?.content}
            </HintCard>
          </>,
          document.body,
        )
      : null;

  const tabContextMenuSlot = contextMenuForTab
    ? createPortal(
        <>
          <MenuScrollArea
            ref={tabSurface.menuRef}
            className="adl-multitree-entry__menu"
            role="menu"
            data-menu-id="browser-tab-context-menu"
            measureDeps={[Boolean(contextMenuForTab)]}
            style={tabSurface.style}
          >
            {renderMenuButtons(tabMenuViewItems, handleTabMenuAction)}
          </MenuScrollArea>
          <HintCard {...hintCardProps} placement="right">
            {hintState?.content}
          </HintCard>
        </>,
        document.body,
      )
    : null;

  return { entryMenuSlot, tabContextMenuSlot };
}
