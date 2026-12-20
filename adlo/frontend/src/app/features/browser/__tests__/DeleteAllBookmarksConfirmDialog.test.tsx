import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { cleanup, fireEvent, render, screen } from '@testing-library/react';
import type { CopyDict } from '@i18n/types';
import { useAppStore } from '@stores/slicedStore';
import { useDeleteAllBookmarksDialog } from '../useDeleteAllBookmarksDialog';
import { DeleteAllBookmarksConfirmDialog } from '../DeleteAllBookmarksConfirmDialog';

const t = {
  browserDeleteAllBookmarksConfirmTitle: 'Confirm delete bookmarks',
  browserDeleteAllBookmarksConfirmMessage: 'This deletes bookmarks but keeps folders.',
  browserDeleteAllBookmarksConfirmAction: 'Delete bookmarks',
  cancel: 'Cancel',
} as unknown as CopyDict;

function Harness() {
  const {
    deleteAllBookmarksConfirmOpen,
    requestDeleteAllBookmarks,
    closeDeleteAllBookmarksDialog,
  } = useDeleteAllBookmarksDialog();
  return (
    <>
      <button type="button" onClick={requestDeleteAllBookmarks}>
        Request delete
      </button>
      <DeleteAllBookmarksConfirmDialog
        open={deleteAllBookmarksConfirmOpen}
        t={t}
        onClose={closeDeleteAllBookmarksDialog}
      />
    </>
  );
}

describe('useDeleteAllBookmarksDialog', () => {
  const clearFolders = vi.fn();
  const clearWorkspace = vi.fn();
  const removeOrphans = vi.fn();

  beforeEach(() => {
    clearFolders.mockClear();
    clearWorkspace.mockClear();
    removeOrphans.mockClear();
    useAppStore.setState({
      browserClearAllFolderBookmarks: clearFolders,
      browserClearAllWorkspaceBookmarks: clearWorkspace,
      browserRemoveOrphanedBookmarks: removeOrphans,
    });
  });

  afterEach(() => cleanup());

  it('opens a confirmation dialog and clears all bookmark sources only after confirming', () => {
    render(<Harness />);

    expect(screen.queryByRole('dialog', { name: 'Confirm delete bookmarks' })).toBeNull();
    fireEvent.click(screen.getByRole('button', { name: 'Request delete' }));

    expect(screen.getByRole('dialog', { name: 'Confirm delete bookmarks' })).toBeInTheDocument();
    expect(clearFolders).not.toHaveBeenCalled();

    fireEvent.click(screen.getByRole('button', { name: 'Delete bookmarks' }));

    expect(clearFolders).toHaveBeenCalledTimes(1);
    expect(clearWorkspace).toHaveBeenCalledTimes(1);
    expect(removeOrphans).toHaveBeenCalledTimes(1);
    expect(screen.queryByRole('dialog', { name: 'Confirm delete bookmarks' })).toBeNull();
  });

  it('cancels without clearing bookmarks', () => {
    render(<Harness />);
    fireEvent.click(screen.getByRole('button', { name: 'Request delete' }));
    fireEvent.click(screen.getByRole('button', { name: 'Cancel' }));

    expect(clearFolders).not.toHaveBeenCalled();
    expect(clearWorkspace).not.toHaveBeenCalled();
    expect(removeOrphans).not.toHaveBeenCalled();
    expect(screen.queryByRole('dialog', { name: 'Confirm delete bookmarks' })).toBeNull();
  });
});
