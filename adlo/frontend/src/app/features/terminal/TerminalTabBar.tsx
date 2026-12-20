import React from 'react';
import { IconArrowUpLeft, IconClose } from '@icons';
import { TooltipSimple } from '@components/Tooltip';
import type { TerminalTabState } from '@stores/slices/terminalSlice';
import type { CopyDict } from '@i18n';
import { useAppStore } from '@stores/slicedStore';
import { TerminalProfileIcon } from './TerminalProfileIcon';

interface TerminalTabBarProps {
  tabs: TerminalTabState[];
  activeTabId: string;
  editingTabId: string | null;
  editValue: string;
  editInputRef: React.RefObject<HTMLInputElement | null>;
  onSelectTab: (tabId: string) => void;
  onCloseTab: (tabId: string) => void;
  onContextMenu: (e: React.MouseEvent, tabId: string) => void;
  onDoubleClick: (tabId: string, title: string) => void;
  onEditChange: (value: string) => void;
  onEditSubmit: () => void;
  onEditKeyDown: (e: React.KeyboardEvent) => void;
  t: CopyDict;
}

export const TerminalTabBar = React.memo(function TerminalTabBar({
  tabs,
  activeTabId,
  editingTabId,
  editValue,
  editInputRef,
  onSelectTab,
  onCloseTab,
  onContextMenu,
  onDoubleClick,
  onEditChange,
  onEditSubmit,
  onEditKeyDown,
  t,
}: TerminalTabBarProps) {
  if (tabs.length === 0) {
    return null;
  }

  return (
    <ul className="adl-tool-list adl-tool-list--terminal">
      {tabs.map((tab) => (
        <li
          key={tab.id}
          className={`adl-tool-list__item adl-tool-list__item--terminal-tab adl-clip-tab${tab.id === activeTabId ? ' is-active' : ''}`}
          data-terminal-tab-id={tab.id}
          onContextMenu={(e) => onContextMenu(e, tab.id)}
        >
          {editingTabId === tab.id ? (
            <input
              ref={editInputRef}
              type="text"
              value={editValue}
              onChange={(e) => onEditChange(e.target.value)}
              onBlur={onEditSubmit}
              onKeyDown={onEditKeyDown}
              className="adl-tool-list__item-editable-input"
              style={{
                flex: 1,
                background: 'var(--surface)',
                border: '1px solid var(--border)',
                color: 'var(--text-primary)',
                borderRadius: 'var(--radius-sm)',
                outline: 'none',
                minWidth: 0,
                boxShadow: '0 0 0 2px var(--surface-hover)',
              }}
            />
          ) : (
            <>
              <button
                type="button"
                className={`adl-tool-list__item-btn${tab.id === activeTabId ? ' is-active' : ''}`}
                onClick={() => onSelectTab(tab.id)}
                onDoubleClick={() => onDoubleClick(tab.id, tab.title)}
                title={tab.title}
              >
                <TerminalProfileIcon profile={tab.profile} size={14} />
                <span className="adl-tool-list__title adl-clip-tab__label">{tab.title}</span>
              </button>
              <span className="adl-tool-list__item-actions">
                <TooltipSimple content={t.centerTabShowInCenter} placement="top">
                  <button
                    type="button"
                    className="adl-tool-list__item-close"
                    onClick={(e) => {
                      e.stopPropagation();
                      useAppStore.getState().centerShowTerminalTab(tab.id);
                    }}
                    aria-label={t.centerTabShowInCenter}
                  >
                    <IconArrowUpLeft size={12} decorative />
                  </button>
                </TooltipSimple>
                <TooltipSimple content={t.close} placement="top">
                  <button
                    type="button"
                    className="adl-tool-list__item-close"
                    onClick={(e) => {
                      e.stopPropagation();
                      onCloseTab(tab.id);
                    }}
                    aria-label={t.close}
                  >
                    <IconClose size={12} decorative />
                  </button>
                </TooltipSimple>
              </span>
            </>
          )}
        </li>
      ))}
    </ul>
  );
});
