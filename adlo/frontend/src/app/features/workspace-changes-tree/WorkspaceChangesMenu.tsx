import React, { useEffect, useMemo } from 'react';
import { createPortal } from 'react-dom';
import type { CopyDict } from '@i18n';
import { IconCopy, IconEyeOff, IconFolderOpen } from '@icons';
import { BranchMenuItem } from '@regions/right-panel/panels/BranchSubCard';
import { MenuHintItem } from '@components/MenuHintItem';
import { MenuScrollArea } from '@components/MenuScrollArea';
import { useClampedMenuPosition } from '@features/tree/treeEntryMenus';

export interface WorkspaceChangesMenuProps {
  menuOpen: boolean;
  menuPosition: { top: number; left: number } | null;
  menuId: string;
  currentBranch: string;
  onRequestBranchOpen: () => void;
  t: CopyDict;
  onHideFromRightPanels: () => void;
  onRevealInFileManager: () => void;
  onCopyFullPath: () => void;
  onCopyRelativePath: () => void;
  onClose: () => void;
  onStageAll: () => void;
  onUnstageAll: () => void;
  onRequestCommit: () => void;
  onPush: () => void;
  onPull: () => void;
  onRequestDiscardAll: () => void;
  hasChanges: boolean;
  hasStaged: boolean;
  busy: boolean;
}

export const WorkspaceChangesMenu = React.memo(function WorkspaceChangesMenu({
  menuOpen,
  menuPosition,
  menuId,
  currentBranch,
  onRequestBranchOpen,
  t,
  onHideFromRightPanels,
  onRevealInFileManager,
  onCopyFullPath,
  onCopyRelativePath,
  onClose,
  onStageAll,
  onUnstageAll,
  onRequestCommit,
  onPush,
  onPull,
  onRequestDiscardAll,
  hasChanges,
  hasStaged,
  busy,
}: WorkspaceChangesMenuProps) {
  // 视口钳制：底部/右侧溢出时上移/左移，避免被应用窗口下边缘裁剪（与文件面板等共用口径）。
  const clampTarget = useMemo(
    () => (menuOpen && menuPosition ? { top: menuPosition.top, left: menuPosition.left } : null),
    // eslint-disable-next-line react-hooks/exhaustive-deps -- 仅坐标参与钳制，避免对象身份每渲染变化
    [menuOpen, menuPosition?.top, menuPosition?.left],
  );
  const { menuRef, adjusted } = useClampedMenuPosition(clampTarget);

  useEffect(() => {
    if (!menuOpen) {
      return;
    }
    const handleClickOutside = (e: MouseEvent) => {
      const target = e.target as Node;
      const menuEl = document.querySelector(`[data-menu-id="${menuId}"]`);
      const btn = document.querySelector(`[data-menu-btn-id="${menuId}"]`);
      if (btn?.contains(target)) {
        return;
      }
      if (menuEl?.contains(target)) {
        return;
      }
      onClose();
    };
    const handleEscape = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        onClose();
      }
    };
    const handleScroll = () => {
      onClose();
    };
    window.addEventListener('mousedown', handleClickOutside);
    window.addEventListener('keydown', handleEscape);
    window.addEventListener('scroll', handleScroll, true);
    return () => {
      window.removeEventListener('mousedown', handleClickOutside);
      window.removeEventListener('keydown', handleEscape);
      window.removeEventListener('scroll', handleScroll, true);
    };
  }, [menuOpen, menuId, onClose]);

  if (!menuOpen || !menuPosition) {
    return null;
  }

  return createPortal(
    <MenuScrollArea
      ref={menuRef}
      className="adl-multitree-entry__menu"
      role="menu"
      data-menu-id={menuId}
      measureDeps={[menuOpen, menuId]}
      style={
        adjusted
          ? { top: adjusted.top, left: adjusted.left }
          : { top: menuPosition.top, left: menuPosition.left }
      }
    >
      <BranchMenuItem currentBranch={currentBranch} onRequestOpen={onRequestBranchOpen} />
      <div className="adl-multitree-entry__menu-sep" role="separator" />
      <button
        type="button"
        className="adl-multitree-entry__menu-item"
        role="menuitem"
        disabled={busy || !hasChanges}
        onClick={onStageAll}
      >
        {t.changesStageAll}
      </button>
      <button
        type="button"
        className="adl-multitree-entry__menu-item"
        role="menuitem"
        disabled={busy || !hasStaged}
        onClick={onUnstageAll}
      >
        {t.changesUnstageAll}
      </button>
      <button
        type="button"
        className="adl-multitree-entry__menu-item"
        role="menuitem"
        disabled={busy || !hasChanges}
        onClick={onRequestCommit}
      >
        {t.changesCommit}
      </button>
      <button
        type="button"
        className="adl-multitree-entry__menu-item"
        role="menuitem"
        disabled={busy}
        onClick={onPush}
      >
        {t.changesPush}
      </button>
      <button
        type="button"
        className="adl-multitree-entry__menu-item"
        role="menuitem"
        disabled={busy}
        onClick={onPull}
      >
        {t.changesPull}
      </button>
      <div className="adl-multitree-entry__menu-sep" role="separator" />
      <button
        type="button"
        className="adl-multitree-entry__menu-item"
        role="menuitem"
        disabled={busy || !hasChanges}
        onClick={onRequestDiscardAll}
      >
        {t.changesDiscardAll}
      </button>
      <div className="adl-multitree-entry__menu-sep" role="separator" />
      <MenuHintItem
        label={t.workspaceRemoveEntry}
        hint={t.workspaceRemoveEntryHint}
        onClick={onHideFromRightPanels}
        icon={<IconEyeOff size={14} />}
      />
      <button
        type="button"
        className="adl-multitree-entry__menu-item"
        role="menuitem"
        onClick={onRevealInFileManager}
      >
        <IconFolderOpen size={14} />
        {t.sessionMenuRevealFolder as string}
      </button>
      <div className="adl-multitree-entry__menu-sep" role="separator" />
      <button
        type="button"
        className="adl-multitree-entry__menu-item"
        role="menuitem"
        onClick={onCopyFullPath}
      >
        <IconCopy size={14} />
        {t.fileCopyFullPath}
      </button>
      <button
        type="button"
        className="adl-multitree-entry__menu-item"
        role="menuitem"
        onClick={onCopyRelativePath}
      >
        <IconCopy size={14} />
        {t.fileCopyRelativePath}
      </button>
    </MenuScrollArea>,
    document.body,
  );
});
