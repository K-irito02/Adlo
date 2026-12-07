import React, { useCallback, useMemo } from 'react';
import { IconClose, IconMoreVertical, IconRefreshCw } from '@icons';
import { TooltipSimple } from '@components/Tooltip';
import { BrowserFavicon } from '@components/BrowserFavicon';
import { BrowserAudioIndicator } from '@components/BrowserAudioIndicator';
import { useAppStore } from '@stores/slicedStore';
import { useTCopy } from '@i18n/useTCopy';
import { FlatEntryList, type FlatEntry } from '@features/tree/FlatEntryList';
import type { BrowserTreeNode } from './types';
import type { FlatItem } from './browserTreeEntryUtils';
import { faviconPropsForNode } from './browserTreeFavicon';

export { FLAT_LIST_PAGE_SIZE } from '@features/tree/FlatEntryList';

interface BrowserTreeEntryFlatListProps {
  flatItems: FlatItem[];
  selectedTreePath: string | null;
  onFlatTabClick: (node: BrowserTreeNode) => void;
  onTabContextMenu: (x: number, y: number, node: BrowserTreeNode) => void;
  onRefreshTab: (tabId: string | undefined, url: string) => void;
  onCloseTab?: (tabId: string) => void;
}

/**
 * 书签列表的扁平行视图。
 *
 * 行渲染与窗口化（80 行/页 + 滚动续渲染）已下沉到通用 `FlatEntryList`，
 * 插件列表复用同一实现。本组件只负责把 `BrowserTreeNode` 映射成通用行：
 * favicon / 音频指示 / 关闭·刷新·更多按钮。
 */
export const BrowserTreeEntryFlatList = React.memo(function BrowserTreeEntryFlatList({
  flatItems,
  selectedTreePath,
  onFlatTabClick,
  onTabContextMenu,
  onRefreshTab,
  onCloseTab,
}: BrowserTreeEntryFlatListProps) {
  const { t } = useTCopy();

  const handleActivate = useCallback(
    (entry: FlatEntry<BrowserTreeNode>) => {
      if (entry.kind === 'row') {
        onFlatTabClick(entry.source);
      }
    },
    [onFlatTabClick],
  );

  const handleContextMenu = useCallback(
    (entry: FlatEntry<BrowserTreeNode>, position: { x: number; y: number }) => {
      if (entry.kind === 'row') {
        onTabContextMenu(position.x, position.y, entry.source);
      }
    },
    [onTabContextMenu],
  );

  const entries = useMemo<FlatEntry<BrowserTreeNode>[]>(
    () =>
      flatItems.map((item) => {
        if (item.type === 'separator') {
          return {
            kind: 'separator',
            key: `sep:${item.label}`,
            label: item.label,
          };
        }
        const node = item.node;
        const buttons = [
          ...(onCloseTab
            ? [
                {
                  id: 'close' as const,
                  label: t.browserClose,
                  icon: <IconClose size={12} decorative />,
                  isClose: true,
                },
              ]
            : []),
          {
            id: 'refresh' as const,
            label: t.browserRefreshMeta,
            icon: <IconRefreshCw size={12} decorative />,
          },
          {
            id: 'more' as const,
            label: t.browserContextMore,
            icon: <IconMoreVertical size={12} decorative />,
          },
        ];

        const handleButtonClick = (buttonId: string, event: React.MouseEvent) => {
          event.stopPropagation();
          if (buttonId === 'close') {
            if (node.tabId && onCloseTab) {
              onCloseTab(node.tabId);
            }
            return;
          }
          if (buttonId === 'more') {
            const rect = (event.currentTarget as HTMLElement).getBoundingClientRect();
            onTabContextMenu(rect.right + 4, rect.top, node);
            return;
          }
          if (node.url) {
            onRefreshTab(node.tabId, node.url);
          }
        };

        return {
          kind: 'row' as const,
          key: node.path,
          icon: <BrowserFavicon {...faviconPropsForNode(node)} />,
          iconTrailing:
            node.isPlayingAudio || node.isAudioMuted ? (
              <BrowserAudioIndicator
                isPlaying={node.isPlayingAudio ?? false}
                isMuted={node.isAudioMuted ?? false}
                onToggleMute={() => {
                  const tabId = node.associatedTabId ?? node.tabId;
                  if (tabId) {
                    const store = useAppStore.getState();
                    const nextMuted = !store.browserTabsById[tabId]?.isAudioMuted;
                    store.browserToggleTabMute(tabId);
                    window.digitalLife?.browser?.muteTab?.(tabId, nextMuted);
                  }
                }}
              />
            ) : undefined,
          label: node.name,
          actions: (
            <span className="adl-browser-node__actions">
              {buttons.map((btn) => (
                <TooltipSimple key={btn.id} content={btn.label} placement="top">
                  <button
                    type="button"
                    className={`adl-icon-btn adl-icon-btn--xs${btn.isClose ? ' adl-icon-btn--danger-hover' : ''}`}
                    onClick={(event) => handleButtonClick(btn.id, event)}
                    aria-label={btn.label}
                  >
                    {btn.icon}
                  </button>
                </TooltipSimple>
              ))}
            </span>
          ),
          source: node,
        };
      }),
    [flatItems, onCloseTab, onRefreshTab, onTabContextMenu, t],
  );

  return (
    <FlatEntryList<BrowserTreeNode>
      entries={entries}
      selectedKey={selectedTreePath}
      onActivate={handleActivate}
      onContextMenu={handleContextMenu}
      ariaLabel={t.browserCategoryWorkspace ?? 'list'}
      baseClassName="adl-browser-entry__flat"
      rootClassName="adl-browser-entry__tree adl-browser-entry__tree--flat"
      listClassName="adl-browser-entry__flat-list"
      separatorClassName="adl-browser-entry__flat-separator"
      sepLineLeftClassName="adl-browser-entry__flat-sep-line--left"
      sepLineRightClassName="adl-browser-entry__flat-sep-line--right"
      sepTextClassName="adl-browser-entry__flat-sep-text"
      sentinelClassName="adl-browser-entry__flat-sentinel"
    />
  );
});
