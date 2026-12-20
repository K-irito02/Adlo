import { useCallback, useState } from 'react';

/** 「更多操作 → 删除全部书签」共享确认流程状态：先弹确认框，确认后再清空书签。 */
export function useDeleteAllBookmarksDialog() {
  const [open, setOpen] = useState(false);
  const requestDeleteAllBookmarks = useCallback(() => setOpen(true), []);
  const closeDeleteAllBookmarksDialog = useCallback(() => setOpen(false), []);
  return {
    deleteAllBookmarksConfirmOpen: open,
    requestDeleteAllBookmarks,
    closeDeleteAllBookmarksDialog,
  };
}
