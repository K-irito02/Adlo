import { ConfirmDialog } from '@components/ConfirmDialog';
import type { CopyDict } from '@i18n/types';
import { clearAllBrowserBookmarks } from './clearAllBrowserBookmarks';

interface DeleteAllBookmarksConfirmDialogProps {
  open: boolean;
  t: CopyDict;
  onClose: () => void;
}

export function DeleteAllBookmarksConfirmDialog({
  open,
  t,
  onClose,
}: DeleteAllBookmarksConfirmDialogProps) {
  return (
    <ConfirmDialog
      open={open}
      title={t.browserDeleteAllBookmarksConfirmTitle as string}
      message={t.browserDeleteAllBookmarksConfirmMessage as string}
      confirmLabel={t.browserDeleteAllBookmarksConfirmAction as string}
      cancelLabel={t.cancel as string}
      onConfirm={() => {
        onClose();
        clearAllBrowserBookmarks();
      }}
      onCancel={onClose}
    />
  );
}
