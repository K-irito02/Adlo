import { useCallback, useState } from 'react';
import { useTCopy } from '@i18n/useTCopy';
import { useAppStore } from '@stores/slicedStore';
import { isDshBusySnap, isDshConfirmedUnusable } from '@features/dsh/dshOpenGuard';
import { IconDeepSeek, IconGlobe, IconPower, IconTerminal } from '@icons';

interface CenterEntryPageProps {
  centerTabId: string;
}

/**
 * 中心统一入口页（三入口）。
 *
 * 中心不再专属 dsh，而是统一入口，可打开三种内容之一：
 * - 打开 deepseek harness：新建承载标签时把当前入口页**就地**转为普通浏览器标签
 *   （不新增中心标签，避免打开瞬间重排闪烁）；复用已在中心的 dsh 标签时只聚焦它，
 *   入口页保持 launcher 并在打开后移除。
 * - 打开浏览器：以 center 归属直接新建浏览器标签并登记到当前中心入口页（就地把入口页
 *   转为 browser，面板活动标签保持原值）。
 * - 打开终端：就地转为 `kind='terminal', refId=null`（渲染终端选择器）。
 *
 * dsh 版本管理已移入右侧设置面板「DSH」设置组，此处只保留三入口。
 */
export function CenterEntryPage({ centerTabId }: CenterEntryPageProps) {
  const { t } = useTCopy();
  const openDsh = useAppStore((s) => s.openDsh);
  const browserOpenTab = useAppStore((s) => s.browserOpenTab);
  const centerUpdateTab = useAppStore((s) => s.centerUpdateTab);
  const centerRemoveTab = useAppStore((s) => s.centerRemoveTab);
  const showToast = useAppStore((s) => s.showToast);
  const openDshRestartConfirm = useAppStore((s) => s.openDshRestartConfirm);
  // openDsh 在途标志：拉起进程可能耗时数秒；入口按钮保持可用，
  // 重复点击走 in-flight 复用＋busy 提示。dsh 迟到完成时仅当本标签仍为
  // launcher 才移除（stillLauncher 守卫），不会误删已转换的标签。
  const [openingDsh, setOpeningDsh] = useState(false);

  const handleOpenDsh = useCallback(async () => {
    // 在途复用不灰按钮（用户明确要求：入口按钮永不灰化禁用）。
    // 并发安全由 action 内 openDshInFlight 复用同一 promise 保证，不会重复拉起；
    // 重复点击给 busy 提示而非静默无反应。
    if (openingDsh) {
      showToast(t.dshVersionBusyRetry, 'warning');
      return;
    }
    // 版本操作在途守卫（用户实测 2026-10-21）：
    // 安装/切换/重装/卸载及其重启长尾完成前拦截，toast 提示稍候，不建标签。
    if (isDshBusySnap()) {
      showToast(t.dshVersionBusyRetry, 'warning');
      return;
    }
    setOpeningDsh(true);
    try {
      // 无可用版本守卫（用户实测 2026-10-21）：宿主无任何可用版本时不调桥、
      // 不建标签，直接 toast，由 isDshConfirmedUnusable 新鲜判定（fail-open）。
      if (await isDshConfirmedUnusable()) {
        showToast(t.dshOpenNoVersion, 'warning');
        return;
      }
      const result = await openDsh({ centerTabId, t });
      if (!result) {
        // openDsh 失败时已由 action 记录全局错误卡片；用户取消端口确认不算失败。
        return;
      }
      // 新建 dsh 标签时 openDsh 已把本入口页标签**就地**转为 browser（kind 不再是
      // launcher）；复用面板中的 dsh 标签时也会就地转换入口页；只有复用已在中心的
      // dsh 标签时入口页保持 launcher，需要在这里移除。
      const stillLauncher =
        useAppStore.getState().centerTabs.find((tab) => tab.id === centerTabId)?.kind ===
        'launcher';
      if (stillLauncher) {
        centerRemoveTab(centerTabId);
      }
    } catch {
      // 意外异常兜底；常规失败（openDsh 返回 null）已由 action 记录全局错误卡片。
      showToast(t.dshOpenFailed, 'error');
    } finally {
      setOpeningDsh(false);
    }
  }, [openDsh, openingDsh, showToast, centerRemoveTab, centerTabId, t]);

  const handleOpenBrowser = useCallback(() => {
    // 直接以 center 归属创建：不触碰面板活动标签（旧路径先手动新建面板标签再 clamp，
    // 多标签时会回退到最后一个面板标签，导致右侧面板跳到后台标签）。
    const newId = browserOpenTab(undefined, undefined, undefined, undefined, 'center');
    if (!newId) {
      return;
    }
    centerUpdateTab(centerTabId, { kind: 'browser', refId: newId });
  }, [browserOpenTab, centerUpdateTab, centerTabId]);

  const handleOpenTerminal = useCallback(() => {
    centerUpdateTab(centerTabId, { kind: 'terminal', refId: null });
  }, [centerUpdateTab, centerTabId]);

  const handleRestartDsh = useCallback(() => {
    if (openingDsh || isDshBusySnap()) {
      showToast(t.dshVersionBusyRetry, 'warning');
      return;
    }
    void (async () => {
      if (await isDshConfirmedUnusable()) {
        showToast(t.dshOpenNoVersion, 'warning');
        return;
      }
      if (!openDshRestartConfirm()) {
        showToast(t.dshVersionBusyRetry, 'warning');
      }
    })();
  }, [openDshRestartConfirm, openingDsh, showToast, t]);

  return (
    <section className="adl-center-entry" aria-label={t.centerLauncherLabel}>
      <div className="adl-launcher-entries" aria-busy={openingDsh}>
        <div className="adl-launcher-entry-row">
          <button type="button" className="adl-launcher-entry" onClick={handleOpenDsh}>
            <IconDeepSeek size={16} decorative />
            <span>{t.centerLauncherOpenDsh}</span>
          </button>
          <button
            type="button"
            className="adl-launcher-restart"
            title={t.dshRestartButton}
            aria-label={t.dshRestartButton}
            onClick={handleRestartDsh}
          >
            <IconPower size={16} decorative />
          </button>
        </div>
        <button type="button" className="adl-launcher-entry" onClick={handleOpenBrowser}>
          <IconGlobe size={16} decorative />
          <span>{t.centerLauncherOpenBrowser}</span>
        </button>
        <button type="button" className="adl-launcher-entry" onClick={handleOpenTerminal}>
          <IconTerminal size={16} decorative />
          <span>{t.centerLauncherOpenTerminal}</span>
        </button>
      </div>
    </section>
  );
}
