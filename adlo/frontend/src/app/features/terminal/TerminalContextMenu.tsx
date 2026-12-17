import React from 'react';
import { createPortal } from 'react-dom';
import { IconPin, IconPinOff, IconEdit, IconDelete, IconArrowUpLeft } from '@icons';
import type { ContextMenuState } from './useTerminalPanel';
import { useTCopy } from '@i18n/useTCopy';
import { MenuScrollArea } from '@components/MenuScrollArea';
import { useMenuSurface } from '@components/menuSurface';

interface TerminalContextMenuProps {
  contextMenu: ContextMenuState;
  onTogglePin: () => void;
  onRename: () => void;
  onOpenInCenter: () => void;
  onDelete: () => void;
  onClose: () => void;
}

export const TerminalContextMenu = React.memo(function TerminalContextMenu({
  contextMenu,
  onTogglePin,
  onRename,
  onOpenInCenter,
  onDelete,
  onClose,
}: TerminalContextMenuProps) {
  const { t } = useTCopy();
  const open = contextMenu.open;
  const surface = useMenuSurface({
    open,
    position: open ? { top: contextMenu.y, left: contextMenu.x } : null,
    onClose,
  });

  if (!open) {
    return null;
  }

  return createPortal(
    <MenuScrollArea
      ref={surface.menuRef}
      className="adl-sidebar-menu"
      style={{
        position: 'fixed',
        left: surface.style.left,
        top: surface.style.top,
        zIndex: 'var(--z-toast-top)',
      }}
      role="menu"
      onMouseDown={(e) => e.stopPropagation()}
    >
      <button type="button" className="adl-sidebar-menu__item" onClick={onTogglePin}>
        <span className="adl-sidebar-menu__icon">
          {contextMenu.isPinned ? (
            <IconPinOff size={16} decorative />
          ) : (
            <IconPin size={16} decorative />
          )}
        </span>
        <span>{contextMenu.isPinned ? t.unpin : t.pin}</span>
      </button>
      <button type="button" className="adl-sidebar-menu__item" onClick={onRename}>
        <span className="adl-sidebar-menu__icon">
          <IconEdit size={16} decorative />
        </span>
        <span>{t.rename}</span>
      </button>
      <button type="button" className="adl-sidebar-menu__item" onClick={onOpenInCenter}>
        <span className="adl-sidebar-menu__icon">
          <IconArrowUpLeft size={16} decorative />
        </span>
        <span>{t.centerTabShowInCenter}</span>
      </button>
      <div className="adl-sidebar-menu__sep" role="separator" />
      <button type="button" className="adl-sidebar-menu__item is-danger" onClick={onDelete}>
        <span className="adl-sidebar-menu__icon">
          <IconDelete size={16} decorative />
        </span>
        <span>{t.delete}</span>
      </button>
    </MenuScrollArea>,
    document.body,
  );
});
