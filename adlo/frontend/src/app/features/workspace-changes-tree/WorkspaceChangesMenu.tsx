import React from 'react';
import { createPortal } from 'react-dom';
import type { CopyDict } from '@i18n';
import { IconCopy, IconEyeOff, IconFolderOpen } from '@icons';
import { BranchMenuItem } from '@regions/right-panel/panels/BranchSubCard';
import { MenuHintItem } from '@components/MenuHintItem';
import { MenuScrollArea } from '@components/MenuScrollArea';
import { useMenuSurface } from '@components/menuSurface';

export interface WorkspaceChangesMenuProps {
  menuOpen: boolean;
  menuPosition: { top: number; left: number } | null;
  menuId: string;
  /** Trigger button exempt from outside-click dismissal while toggling the menu. */
  triggerRef?: React.RefObject<Element | null>;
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
  triggerRef,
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
  const surface = useMenuSurface({
    open: menuOpen,
    position: menuOpen ? menuPosition : null,
    onClose,
    closeOnScroll: true,
    exemptRefs: triggerRef ? [triggerRef] : [],
  });

  if (!menuOpen || !menuPosition) {
    return null;
  }

  return createPortal(
    <MenuScrollArea
      ref={surface.menuRef}
      className="adl-multitree-entry__menu"
      role="menu"
      data-menu-id={menuId}
      measureDeps={[menuOpen, menuId]}
      style={surface.style}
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
