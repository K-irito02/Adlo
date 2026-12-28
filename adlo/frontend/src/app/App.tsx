import { lazy, Suspense, useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { useAppStore } from './stores/slicedStore';
import { useShallow } from 'zustand/react/shallow';
import { useAppActions } from './hooks/useAppActions';
import { useKeyboardShortcuts } from './hooks/useKeyboardShortcuts';
import { useAppZoom, ZOOM_STEP } from './hooks/useAppZoom';
import { useDragDropWorkspace } from './hooks/useDragDropWorkspace';
import { useAppStartup } from './hooks/useAppStartup';
import { usePatchReviewWithEditor } from './hooks/usePatchReviewWithEditor';
import { TitleBar } from './regions/TitleBar';
import { TCopyProvider } from './i18n';
import { ErrorBoundary } from './components/ErrorBoundary';
import { LeftSidebar } from './regions/LeftSidebar';
import { CenterPane } from './regions/CenterPane';
const RightPanel = lazy(() =>
  import('./regions/RightPanel').then((m) => ({ default: m.RightPanel })),
);
import { CreateWorkspaceModal } from './components/CreateWorkspaceModal';
import { FirstRunProvisioningWizard } from './features/environment/FirstRunProvisioningWizard';
import { BookmarkTransferDialogs } from './features/bookmarks/BookmarkTransferDialogs';
import { shouldShowAutomaticFirstRunWizard } from './features/environment/firstRunGate';
import { ToastContainer } from './components/Toast';
import { ToastRegion } from './components/ToastRegion';
import { ConflictModal } from './components/ConflictModal';
import { StartupOverlayWrapper } from './components/StartupOverlayWrapper';
import { useBrowserAgentLinkSubscription } from './features/browser/useBrowserAgentLinkSubscription';
import { useBrowserNewTabSubscription } from './features/browser/useBrowserNewTabSubscription';
import { useExternalOpenSubscription } from './features/browser/useExternalOpenSubscription';
import { useBrowserDownloads } from './features/browser/useBrowserDownloads';
import { useGlobalBrowserMeta } from './features/browser/useGlobalBrowserMeta';
import { useBrowserSystemMedia } from './features/browser/useBrowserSystemMedia';
import { DshPortConflictDialog } from './features/dsh/DshPortConflictDialog';
import { DshRestartConfirmDialog } from './features/dsh/DshRestartConfirmDialog';
import { ensureDshStartupRecovery } from './features/dsh/dshStartupRecovery';
import { useAppUpdateWatcher } from './hooks/useAppUpdateWatcher';
import type { BrowserNewTabRequest } from '@shared/ipc/browser';

/**
 * 开发期「首启完成态」预览开关（localStorage）。
 *
 * 只为查看完成态 UI（尤其是可选的翻译模型卡片），不会真的安装依赖。
 * 生产构建里 `import.meta.env.DEV` 为 false，读取处整段被静态剔除。
 *
 * 键名刻意不用 `adl:` 前缀：启动时的 `cleanupUnregisteredKeys` 会删掉所有不在
 * 登记表内的 `adl:*` 键，用该前缀会让开关在重启后静默失效。
 */
const DEV_FIRST_RUN_PREVIEW_KEY = 'dev:firstRunPreview';

export function App() {
  const errorToasts = useAppStore((state) => state.errorToasts);
  const { appInfo, leftCollapsed, leftbarWidth, rightCollapsed, rightPanelWidth } = useAppStore(
    useShallow((state) => ({
      appInfo: state.appInfo,
      leftCollapsed: state.leftCollapsed,
      leftbarWidth: state.leftbarWidth,
      rightCollapsed: state.rightCollapsed,
      rightPanelWidth: state.rightPanelWidth,
    })),
  );
  const actions = useAppActions();
  const navigateRightTool = useAppStore((s) => s.navigateRightTool);
  const toasts = useAppStore((s) => s.toasts);
  const removeToast = useAppStore((s) => s.removeToast);
  const dismissErrorToast = useAppStore((s) => s.dismissErrorToast);
  const clearErrorToasts = useAppStore((s) => s.clearErrorToasts);
  const notifications = useAppStore((s) => s.notifications);
  const activePopupId = useAppStore((s) => s.activePopupId);
  const dismissPopup = useAppStore((s) => s.dismissPopup);
  const fileOpNotices = useAppStore((s) => s.fileOpNotices);
  const dismissFileOpNotice = useAppStore((s) => s.dismissFileOpNotice);
  const resolveFileConflict = useAppStore((s) => s.resolveFileConflict);
  const appReady = useAppStore((s) => s.appReady);

  const activeNotification = useMemo(
    () => notifications.find((n) => n.id === activePopupId),
    [notifications, activePopupId],
  );

  useDragDropWorkspace(actions);
  useBrowserAgentLinkSubscription();

  // 页面内新窗口请求（target=_blank / window.open）：由 store 按发起标签所在宿主
  // 路由（中心 → 中心标签条，面板 → 面板）；全局只保留这一处订阅。
  // 注：已评估「隐藏 WebView 触发下载、不开标签」方案；WebView2 在非标签/1×1
  // 触发面上不会发起下载（P0 实测）。已覆盖的下载 URL 走当前文档原生下载；未覆盖的
  // 路径仍保留新标签兜底，由生命周期在收到下载记录后结束加载态、下载结束自动关闭。
  const handleBrowserNewTab = useCallback((request: BrowserNewTabRequest) => {
    useAppStore.getState().browserOpenNewWindowTab(request);
  }, []);
  useBrowserNewTabSubscription(handleBrowserNewTab);
  useExternalOpenSubscription();

  useGlobalBrowserMeta();
  // 下载事件订阅属于 App 级能力：中心标签条的下载按钮、A+ 自动关闭下载标签都
  // 依赖它，不能只在右侧面板挂载浏览器工具时才生效。
  useBrowserDownloads();
  // 事项 17 路线 A：浏览器标签页的站点媒体 → 系统卡片（与本地预览同级、多源 3s 轮播）。
  useBrowserSystemMedia();
  useAppUpdateWatcher();

  const { locale, t } = useAppStartup(appInfo);

  // 搜索引擎：应用启动即初始化内置目录；首次（从未选择过）后台探测一次可达引擎。
  // 不阻塞启动、不弹窗；用户手动选择后 `searchEngineAutoSelected` 落盘，后续启动不再探测。
  const initializeSearchEngines = useAppStore((s) => s.initializeSearchEngines);
  const ensureSearchEngineAutoSelected = useAppStore((s) => s.ensureSearchEngineAutoSelected);
  useEffect(() => {
    initializeSearchEngines();
    void ensureSearchEngineAutoSelected();
  }, [initializeSearchEngines, ensureSearchEngineAutoSelected]);

  // All hooks MUST be called unconditionally (React Hooks Rule).
  const patchReview = usePatchReviewWithEditor();
  const {
    standardEditorRef,
    selectedPatchFilePath,
    selectedPatchHunkId,
    collapsedPatchHunkIds,
    patchReviewFilter,
    handleOpenFileAtLine,
    handleDiffMount,
    handleSelectPatchFile,
    handleSelectPatchHunk,
    handleTogglePatchHunkCollapse,
    handleSetAllPatchHunksCollapsed,
    setPatchReviewFilter,
    handleJumpPatchHunk,
  } = patchReview;

  const [createWorkspaceModalOpen, setCreateWorkspaceModalOpen] = useState(false);
  const [isOpeningWorkspace, setIsOpeningWorkspace] = useState(false);

  const handleTriggerCreateWorkspace = useCallback(() => {
    setCreateWorkspaceModalOpen(true);
  }, []);

  const handleOpenFolder = useCallback(() => {
    void actions.pickWorkspaceDirectory().then(async (picked) => {
      if (picked) {
        setIsOpeningWorkspace(true);
        try {
          await actions.openWorkspace(picked);
        } catch {
          // openWorkspace 内部会 captureError；此处仅保证 loading 复位
        } finally {
          setIsOpeningWorkspace(false);
        }
      }
    });
  }, [actions]);

  const handleOpenSettings = useCallback(() => {
    navigateRightTool('settings');
  }, [navigateRightTool]);

  const handleOpenShortcutsSettings = useCallback(() => {
    useAppStore.getState().openShortcutsSettings();
  }, []);

  const { zoomBy, resetZoom } = useAppZoom();

  useKeyboardShortcuts({
    openCreateWorkspaceDialog: () => setCreateWorkspaceModalOpen(true),
    openWorkspace: handleOpenFolder,
    openSettings: handleOpenSettings,
    openShortcutsSettings: handleOpenShortcutsSettings,
    openFilesView: () => navigateRightTool('files'),
    openChangesView: () => navigateRightTool('changes'),
    openBrowserView: () => navigateRightTool('browser'),
    openPluginsView: () => navigateRightTool('plugins'),
    openTerminalView: () => navigateRightTool('terminal'),
    zoomIn: () => zoomBy(ZOOM_STEP),
    zoomOut: () => zoomBy(-ZOOM_STEP),
    resetZoom,
  });

  const setStartupOverlayHidden = useAppStore((s) => s.setStartupOverlayHidden);
  const [overlayHidden, setOverlayHidden] = useState(false);
  const startedAt = useRef(0);

  // 覆盖层超时逻辑
  const OVERLAY_MIN_MS = 3500;
  const OVERLAY_MAX_MS = 8000;

  // 最长 8s 超时强制退出
  useEffect(() => {
    startedAt.current = performance.now();
    const maxTimer = setTimeout(() => {
      setOverlayHidden(true);
    }, OVERLAY_MAX_MS);
    return () => clearTimeout(maxTimer);
  }, []);

  // appReady + 最短 3.5s 双条件
  useEffect(() => {
    if (!t || !appReady) {
      return;
    }
    const elapsed = performance.now() - startedAt.current;
    const remaining = Math.max(0, OVERLAY_MIN_MS - elapsed);
    const timer = setTimeout(() => {
      setOverlayHidden(true);
    }, remaining);
    return () => clearTimeout(timer);
  }, [t, appReady]);

  // 同步 overlayHidden 到 UI store，供右侧面板（hasOverlayActive）与中心浏览器
  // （computeCenterOverlayActive）纳入 overlay 计算，确保开屏显示期间 WebView2 保持离屏。
  useEffect(() => {
    setStartupOverlayHidden(overlayHidden);
  }, [overlayHidden, setStartupOverlayHidden]);

  // 启动自检（事项 5）：每次启动先兑现“下次启动生效”（落盘 + 静默重启），
  // 再静默拉一次 dsh 版本状态（含预发布通道）；只写 store 供设置项内徽章/行提示
  // 展示，不弹 toast、不记错误卡片。串行是刻意的：自检读到的徽章/来源才是兑现后
  // 的终态，避免先自检旧源再被兑现刷新导致的闪烁（R1-Medium）。
  // Task 8 追加：同串行内再静默拉一次 env 全量状态，随后判定首启向导
  //（`!envWizardDone` 才展示；overlayHidden 逻辑外独立 showEnvWizard，避免闪烁）。
  const fetchDshVersionStatus = useAppStore((s) => s.fetchDshVersionStatus);
  const applyPendingVersionSource = useAppStore((s) => s.applyPendingVersionSource);
  const fetchEnvStatus = useAppStore((s) => s.fetchEnvStatus);
  const envWizardDone = useAppStore((s) => s.envWizardDone);
  const envWizardRequestId = useAppStore((s) => s.envWizardRequestId);
  const [envWizardResolved, setEnvWizardResolved] = useState(false);
  const [showEnvWizard, setShowEnvWizard] = useState(false);
  // Dev-only: let visual-verification sessions skip the automatic provisioning
  // wizard (set VITE_ADL_SKIP_FIRST_RUN=1). E2E builds use the same switch so
  // shell smoke tests are not blocked by a first-run overlay. Explicit "continue
  // wizard" still works.
  const skipAutomaticFirstRun =
    (import.meta.env.DEV || import.meta.env.VITE_ADL_E2E === '1') &&
    import.meta.env.VITE_ADL_SKIP_FIRST_RUN === '1';
  // Dev-only: 直接打开「完成态」的首启向导，用来查看可选的翻译模型卡片等 UI，
  // 不会真的去安装 node / git。用 localStorage 键 `dev:firstRunPreview` 打开
  //（刻意不用 `adl:` 前缀：启动清理会删掉未登记的 `adl:*` 键）。
  // 生产构建里 `import.meta.env.DEV` 为 false，整段被静态剔除。
  //
  // **访问 `localStorage` 本身**也要在 try 内：禁用存储 / opaque origin 时，
  // 连 `typeof localStorage` 求值都可能先抛 `SecurityError`（属性访问器抛错），
  // 放在 try 外同样会拦住整个 App 挂载。
  const [previewFirstRun] = useState(() => {
    if (!import.meta.env.DEV) {
      return false;
    }
    try {
      return localStorage.getItem(DEV_FIRST_RUN_PREVIEW_KEY) === '1';
    } catch {
      return false;
    }
  });
  useEffect(() => {
    if (!previewFirstRun) {
      return;
    }
    setShowEnvWizard(true);
  }, [previewFirstRun]);
  useEffect(() => {
    void (async () => {
      await applyPendingVersionSource();
      // 遗留 DSH 标签的启动认证恢复与版本/环境自检并行：不阻塞首启向导展示，
      // 恢复标签的 WebView 生命周期会 await 同一个启动恢复 promise。
      void ensureDshStartupRecovery();
      await fetchDshVersionStatus(true);
      await fetchEnvStatus(true);
      setEnvWizardResolved(true);
    })();
  }, [fetchDshVersionStatus, applyPendingVersionSource, fetchEnvStatus]);

  // 首启向导展示：串行自检完成后，若引导未完成则打开；设置组 resume 横幅把
  // envWizardDone 置回 false 即可重新打开（向导关闭恒落盘 done=true）。
  useEffect(() => {
    if (
      shouldShowAutomaticFirstRunWizard({
        resolved: envWizardResolved,
        done: envWizardDone,
        skip: skipAutomaticFirstRun,
      })
    ) {
      setShowEnvWizard(true);
    }
  }, [envWizardResolved, envWizardDone, skipAutomaticFirstRun]);

  // 「继续向导」nonce：done 已为 false 时单纯置 false 无状态变化，必须由
  // requestEnvWizard() 自增的序号驱动重新打开（含 goManualPath 已写 done=true 的场景）。
  useEffect(() => {
    if (envWizardResolved && envWizardRequestId > 0) {
      setShowEnvWizard(true);
    }
  }, [envWizardResolved, envWizardRequestId]);

  // Guard: wait for i18n before rendering (safe to return after all hooks)
  if (!t) {
    return (
      <>
        <div className="adl-shell adl-ide" />
        <StartupOverlayWrapper visible={!overlayHidden} />
      </>
    );
  }

  return (
    <ErrorBoundary
      t={t}
      fallback={
        <div
          className="adl-error-boundary"
          role="alert"
          style={{
            display: 'flex',
            flexDirection: 'column',
            alignItems: 'center',
            justifyContent: 'center',
            padding: '32px',
            gap: '12px',
            color: 'var(--text-secondary, #888)',
            fontSize: '13px',
            textAlign: 'center',
            height: '100vh',
          }}
        >
          <p>{t.appCrashFallback}</p>
          <button
            onClick={() => window.location.reload()}
            style={{
              background: 'var(--surface-hover, #333)',
              color: 'var(--text-primary, #fff)',
              border: '1px solid var(--border, #444)',
              borderRadius: '6px',
              padding: '6px 16px',
              cursor: 'pointer',
              fontSize: '12px',
            }}
          >
            {t.appCrashReload}
          </button>
        </div>
      }
    >
      <TCopyProvider t={t} locale={locale}>
        <main className="adl-shell adl-ide">
          <TitleBar
            onOpenSettings={handleOpenSettings}
            onTriggerCreateWorkspace={handleTriggerCreateWorkspace}
            onOpenFolder={handleOpenFolder}
            isOpeningWorkspace={isOpeningWorkspace}
          />

          <div
            className={`adl-shell__body${leftCollapsed ? ' is-left-collapsed' : ''}${rightCollapsed ? ' is-right-collapsed' : ''}`}
            style={
              {
                '--leftbar-width': `${leftbarWidth}px`,
                '--rightpanel-width': `${rightPanelWidth}px`,
              } as React.CSSProperties
            }
          >
            <ErrorBoundary t={t}>
              <LeftSidebar collapsed={leftCollapsed} />
            </ErrorBoundary>

            <ErrorBoundary t={t}>
              <CenterPane />
            </ErrorBoundary>

            <ErrorBoundary t={t}>
              <Suspense fallback={<div className="skeleton" style={{ flex: 1 }} />}>
                <RightPanel
                  collapsed={rightCollapsed}
                  standardEditorRef={standardEditorRef}
                  selectedPatchFilePath={selectedPatchFilePath}
                  selectedPatchHunkId={selectedPatchHunkId}
                  collapsedPatchHunkIds={collapsedPatchHunkIds}
                  patchReviewFilter={patchReviewFilter}
                  onOpenFileAtLine={handleOpenFileAtLine}
                  onDiffMount={handleDiffMount}
                  onSelectPatchFile={handleSelectPatchFile}
                  onSelectPatchHunk={handleSelectPatchHunk}
                  onTogglePatchHunkCollapse={handleTogglePatchHunkCollapse}
                  onSetAllPatchHunksCollapsed={handleSetAllPatchHunksCollapsed}
                  onSetPatchReviewFilter={setPatchReviewFilter}
                  onJumpPatchHunk={handleJumpPatchHunk}
                />
              </Suspense>
            </ErrorBoundary>
          </div>

          <CreateWorkspaceModal
            open={createWorkspaceModalOpen}
            onPickWorkspaceDirectory={actions.pickWorkspaceDirectory}
            onOpenWorkspace={actions.openWorkspace}
            onClose={() => setCreateWorkspaceModalOpen(false)}
          />
        </main>
        <BookmarkTransferDialogs />
        <DshPortConflictDialog />
        <DshRestartConfirmDialog />
        <ToastContainer toasts={toasts} onRemove={removeToast} />
        <ToastRegion
          errorToasts={errorToasts}
          onDismissError={dismissErrorToast}
          onClearAllError={clearErrorToasts}
          notices={fileOpNotices}
          onDismissNotice={dismissFileOpNotice}
          onResolveConflict={resolveFileConflict}
        />
        {activeNotification && (
          <ConflictModal notification={activeNotification} onDismiss={dismissPopup} />
        )}
        {showEnvWizard && (
          <FirstRunProvisioningWizard
            onClose={() => setShowEnvWizard(false)}
            previewOnly={previewFirstRun}
          />
        )}
      </TCopyProvider>
      <StartupOverlayWrapper visible={!overlayHidden} />
    </ErrorBoundary>
  );
}
