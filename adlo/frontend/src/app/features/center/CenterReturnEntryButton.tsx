import { useCallback } from 'react';
import { IconArrowLeft } from '@icons';
import { useTCopy } from '@i18n/useTCopy';
import { useAppStore } from '@stores/slicedStore';
import { browserPool } from '@features/browser/browserPoolSingleton';
import './CenterReturnEntryButton.css';

interface CenterReturnEntryButtonProps {
  centerTabId: string;
}

/**
 * 中心「新建终端 / 新建标签页」主内容区右上角的返回入口页按钮。
 *
 * 仅挂在中心视图（终端选择器与中心空白新标签页）；共享的
 * `BrowserLandingPage` 未引入本组件，右侧面板的新建标签页不经过它。
 * 点击后当前中心标签原地退回入口页；空白浏览器标签由 store 移除，
 * 这里补共享 WebView 池回收（与中心标签条关闭路径同口径）。
 */
export function CenterReturnEntryButton({ centerTabId }: CenterReturnEntryButtonProps) {
  const { t } = useTCopy();

  const handleClick = useCallback(() => {
    const result = useAppStore.getState().centerReturnToEntry(centerTabId);
    if (result.closedBrowserTabId) {
      void browserPool.destroyTab(result.closedBrowserTabId).catch((e) => {
        console.warn('[center] destroyTab on return-to-entry failed:', e);
      });
    }
  }, [centerTabId]);

  return (
    <button
      type="button"
      className="adl-center-return-entry"
      title={t.centerReturnEntryTitle}
      aria-label={t.centerReturnEntryTitle}
      onClick={handleClick}
    >
      <IconArrowLeft size={16} decorative />
      <span>{t.centerReturnEntryLabel}</span>
    </button>
  );
}
