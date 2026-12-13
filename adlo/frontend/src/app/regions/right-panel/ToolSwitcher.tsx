import React from 'react';
import {
  IconChevronDown,
  IconChevronUp,
  IconFiles,
  IconGitFork,
  IconGlobe,
  IconPanelRight,
  IconPanelRightClose,
  IconPlug,
  IconTerminal,
  IconSettings,
} from '@icons';
import { TooltipSimple } from '@components/Tooltip';
import { useAppStore } from '@stores/slicedStore';
import { EMPTY_KEYBINDS } from '@shared/keybinds';
import { displayShortcut, type CommandMeta } from '@app/commands/defaultCommands';
import type { ToolId } from '@stores/types';
import type { CopyDict } from '@i18n';
import { useTCopy } from '@i18n/useTCopy';

interface ToolSwitcherProps {
  activeTool: ToolId;
  badges: Record<ToolId, number>;
  idBase: string;
  onSelect: (tool: ToolId) => void;
  rightPanelExpanded: boolean;
  onToggleRightPanelExpanded: () => void;
}

const TAB_META: {
  id: ToolId;
  commandId: CommandMeta['id'];
  icon: React.ReactNode;
  labelKey: keyof CopyDict;
}[] = [
  {
    id: 'files',
    commandId: 'view.files',
    icon: <IconFiles size={16} decorative />,
    labelKey: 'toolFiles',
  },
  {
    id: 'changes',
    commandId: 'view.changes',
    icon: <IconGitFork size={16} decorative />,
    labelKey: 'toolChanges',
  },
  {
    id: 'browser',
    commandId: 'view.browser',
    icon: <IconGlobe size={16} decorative />,
    labelKey: 'toolBrowser',
  },
  {
    id: 'terminal',
    commandId: 'view.terminal',
    icon: <IconTerminal size={16} decorative />,
    labelKey: 'toolTerminal',
  },
  {
    id: 'plugins',
    commandId: 'view.plugins',
    icon: <IconPlug size={16} decorative />,
    labelKey: 'toolPlugins',
  },
  {
    id: 'settings',
    commandId: 'settings.open',
    icon: <IconSettings size={16} decorative />,
    labelKey: 'toolSettings',
  },
];

export const ToolSwitcher = React.memo(function ToolSwitcher({
  activeTool,
  badges,
  idBase,
  onSelect,
  rightPanelExpanded,
  onToggleRightPanelExpanded,
}: ToolSwitcherProps) {
  const { t } = useTCopy();
  const [hoveredTool, setHoveredTool] = React.useState<ToolId | null>(null);
  const keybinds = useAppStore((s) => s.appInfo?.config?.keybinds) ?? EMPTY_KEYBINDS;
  const toolbarCollapsed = useAppStore((s) => s.toolbarCollapsedByTool[activeTool]);
  const toggleRightPanelToolbar = useAppStore((s) => s.toggleRightPanelToolbar);
  const toolbarToggleLabel = toolbarCollapsed
    ? t.rightPanelToolbarExpand
    : t.rightPanelToolbarCollapse;

  const handleKeyDown = React.useCallback(
    (event: React.KeyboardEvent<HTMLButtonElement>, currentTool: ToolId) => {
      const currentIndex = TAB_META.findIndex((tab) => tab.id === currentTool);
      if (currentIndex === -1) {
        return;
      }

      let nextIndex = currentIndex;
      if (event.key === 'ArrowRight') {
        nextIndex = (currentIndex + 1) % TAB_META.length;
      } else if (event.key === 'ArrowLeft') {
        nextIndex = (currentIndex - 1 + TAB_META.length) % TAB_META.length;
      } else if (event.key === 'Home') {
        nextIndex = 0;
      } else if (event.key === 'End') {
        nextIndex = TAB_META.length - 1;
      } else {
        return;
      }

      event.preventDefault();
      const nextTool = TAB_META[nextIndex];
      onSelect(nextTool.id);
      requestAnimationFrame(() => {
        const nextTab = document.getElementById(`${idBase}-${nextTool.id}-tab`);
        nextTab?.focus();
      });
    },
    [onSelect, idBase],
  );

  return (
    <div className="adl-toolswitcher">
      <div
        className="adl-toolswitcher__tabs adl-iconstrip"
        role="tablist"
        aria-label={t.toolSwitcher}
        aria-orientation="horizontal"
      >
        {TAB_META.map((tab, index) => {
          const label = t[tab.labelKey] as string;
          const badge = badges[tab.id];
          const isActive = activeTool === tab.id;
          const isHighlighted = isActive || hoveredTool === tab.id;
          const tabId = `${idBase}-${tab.id}-tab`;
          const panelId = `${idBase}-${tab.id}-panel`;
          const nextTab = TAB_META[index + 1];
          const shouldShowSeparator =
            !!nextTab && isHighlighted && (activeTool === nextTab.id || hoveredTool === nextTab.id);
          const hint = displayShortcut(keybinds, tab.commandId);
          return (
            <React.Fragment key={tab.id}>
              <TooltipSimple content={hint ? `${label} · ${hint}` : label} placement="top">
                <button
                  type="button"
                  id={tabId}
                  role="tab"
                  aria-selected={isActive}
                  aria-controls={panelId}
                  aria-label={label}
                  tabIndex={isActive ? 0 : -1}
                  className={`adl-toolswitcher__tab adl-iconstrip__button${isActive ? ' is-active' : ''}`}
                  onClick={() => onSelect(tab.id)}
                  onKeyDown={(event) => handleKeyDown(event, tab.id)}
                  onMouseEnter={() => setHoveredTool(tab.id)}
                  onMouseLeave={() =>
                    setHoveredTool((current) => (current === tab.id ? null : current))
                  }
                >
                  <span className="adl-toolswitcher__icon">{tab.icon}</span>
                  <span className="adl-toolswitcher__label">{label}</span>
                  {badge > 0 ? (
                    <span className="adl-toolswitcher__badge adl-iconstrip__badge">{badge}</span>
                  ) : null}
                </button>
              </TooltipSimple>
              {index < TAB_META.length - 1 ? (
                <span
                  className={`adl-toolswitcher__separator adl-iconstrip__separator${shouldShowSeparator ? ' is-visible' : ''}`}
                  aria-hidden="true"
                />
              ) : null}
            </React.Fragment>
          );
        })}
      </div>
      <div className="adl-toolswitcher__actions">
        <TooltipSimple content={toolbarToggleLabel} placement="top">
          <button
            type="button"
            className="adl-iconstrip__button"
            aria-label={toolbarToggleLabel}
            onClick={() => toggleRightPanelToolbar(activeTool)}
          >
            <span className="adl-toolswitcher__icon">
              {toolbarCollapsed ? (
                <IconChevronDown size={16} decorative />
              ) : (
                <IconChevronUp size={16} decorative />
              )}
            </span>
          </button>
        </TooltipSimple>
        <span className="adl-toolswitcher__actions-separator" aria-hidden="true" />
        <TooltipSimple
          content={rightPanelExpanded ? t.rightPanelRestore : t.rightPanelExpand}
          placement="top"
        >
          <button
            type="button"
            className={`adl-toolswitcher__expand adl-iconstrip__button${rightPanelExpanded ? ' is-active' : ''}`}
            aria-label={rightPanelExpanded ? t.rightPanelRestore : t.rightPanelExpand}
            aria-pressed={rightPanelExpanded}
            onClick={onToggleRightPanelExpanded}
          >
            <span className="adl-toolswitcher__icon">
              {rightPanelExpanded ? (
                <IconPanelRightClose size={16} decorative />
              ) : (
                <IconPanelRight size={16} decorative />
              )}
            </span>
          </button>
        </TooltipSimple>
      </div>
    </div>
  );
});
