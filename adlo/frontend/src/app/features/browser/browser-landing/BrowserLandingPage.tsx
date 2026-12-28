import { useCallback, useState } from 'react';
import { copyToClipboard, type CopyDict } from '@i18n';
import { useAppStore } from '@stores/slicedStore';
import { useShallow } from 'zustand/react/shallow';
import { invokeIpc } from '../../../../tauri-bridge/tauri-shared';
import { useOpenInCenterAction } from '../useOpenInCenterAction';
import { BackgroundLayer } from './BackgroundLayer';
import { LandingVolumeControl } from './LandingVolumeControl';
import { ShortcutGrid } from './ShortcutGrid';
import { LocalPortSection } from './LocalPortSection';
import { AddShortcutDialog } from './AddShortcutDialog';
import { AddManualPortDialog } from './AddManualPortDialog';
import { BackgroundSettingsDialog } from './BackgroundSettingsDialog';
import { PortConfigDialog } from './PortConfigDialog';
import type { ShortcutSite, LocalPort } from '@stores/slices/browserSlice';
import { ContextMenu } from '@components/ContextMenu';
import { routeLocalUrl } from './localAuthPorts';
import { resolveDshAuthUrl } from '@features/dsh/dshAuthUrl';
import { isDshBusySnap, isDshConfirmedUnusable } from '@features/dsh/dshOpenGuard';
import './BrowserLandingPage.css';

interface BrowserLandingPageProps {
  t: CopyDict;
  /**
   * 覆盖默认的「打开为新标签」回调：
   * - 中心宿主传就地导航实现（只更新当前中心浏览器标签 URL）；
   * - 面板宿主传遵循「在当前标签页打开」开关的处理器（就地导航或新建面板标签）；
   * 缺省回退到 `browserOpenTab`（新建面板标签）。
   */
  onOpenUrl?: (url: string) => void;
  /**
   * 宿主是否可见。右侧面板收起 / 切到非浏览器工具 / 中心被浮层遮挡时为 `false`：
   * 视频面停止绘制、暂停主视频并静音；切回可见时恢复播放。
   */
  active?: boolean;
}

export function BrowserLandingPage({ t, onOpenUrl, active = true }: BrowserLandingPageProps) {
  const {
    browserBgConfig,
    browserSetBgConfig,
    browserOpenTab,
    browserAddShortcut,
    browserRenameShortcut,
    browserDeleteShortcut,
    browserAddManualPort,
    browserDeleteLocalPort,
    browserUpdateLocalPort,
  } = useAppStore(
    useShallow((state) => ({
      browserBgConfig: state.browserBgConfig,
      browserSetBgConfig: state.browserSetBgConfig,
      browserOpenTab: state.browserOpenTab,
      browserAddShortcut: state.browserAddShortcut,
      browserRenameShortcut: state.browserRenameShortcut,
      browserDeleteShortcut: state.browserDeleteShortcut,
      browserAddManualPort: state.browserAddManualPort,
      browserDeleteLocalPort: state.browserDeleteLocalPort,
      browserUpdateLocalPort: state.browserUpdateLocalPort,
    })),
  );

  const [dialogOpen, setDialogOpen] = useState(false);
  const [dialogMode, setDialogMode] = useState<'add' | 'rename'>('add');
  const [renameSite, setRenameSite] = useState<ShortcutSite | null>(null);
  const [manualPortOpen, setManualPortOpen] = useState(false);

  const [shortcutMenu, setShortcutMenu] = useState<{
    open: boolean;
    x: number;
    y: number;
    site: ShortcutSite | null;
  }>({ open: false, x: 0, y: 0, site: null });

  const [portMenu, setPortMenu] = useState<{
    open: boolean;
    x: number;
    y: number;
    port: LocalPort | null;
  }>({ open: false, x: 0, y: 0, port: null });

  const [renamePortId, setRenamePortId] = useState<string | null>(null);
  const [renamePortValue, setRenamePortValue] = useState('');

  const [bgSettingsOpen, setBgSettingsOpen] = useState(false);
  const [portConfigOpen, setPortConfigOpen] = useState(false);

  const [portDetailsOpen, setPortDetailsOpen] = useState(false);
  const [portDetails, setPortDetails] = useState<{
    port: number;
    isOpen: boolean;
    protocol: string;
    localAddress: string;
    processes: { pid: number; name: string; command: string }[];
    processError: string | null;
  } | null>(null);

  const openFallback = useCallback(
    (url: string) => {
      if (onOpenUrl) {
        onOpenUrl(url);
        return;
      }
      browserOpenTab(url, undefined, undefined);
    },
    [browserOpenTab, onOpenUrl],
  );

  const handleOpenUrl = useCallback(
    (url: string) => {
      // 需认证本地端口分流（事项 2，见 dshAuthUrl.ts）：
      // 取后端返回的真实入口 URL（含 `?token=`，首次访问种 cookie，后续靠 cookie）
      // 再走调用方的归属落点（中心就地导航当前标签 / 面板遵循「在当前标签页打开」
      // 开关就地或新建面板标签），
      // 而非直接打开裸地址，避免 "authentication required" 401。
      // 取真实地址失败时回退裸开（用户仍可看到服务本身或 dsh 的 401 指引页）。
      // 注意：此处刻意不用 openDsh——它会把标签劫持到中心并聚焦，
      // 面板欢迎页点击会显得“没有任何反应”。
      // 非分发表 URL 保持原同步行为（回归测试同步断言依赖）。
      if (routeLocalUrl(url)?.opener !== 'dsh') {
        openFallback(url);
        return;
      }
      void (async () => {
        // 版本操作在途守卫（用户实测 2026-10-21）：安装/切换/重装/卸载及其重启
        // 长尾完成前拦截，toast 提示稍候，不建标签（判定逻辑与入口页共用）。
        if (isDshBusySnap()) {
          useAppStore.getState().showToast(t.dshVersionBusyRetry, 'warning');
          return;
        }
        // 无可用版本守卫（用户实测 2026-10-21）：宿主无任何可用版本时不解析、
        // 不建标签，直接 toast（fail-open：源状态未知时放行，由后端裁决）。
        if (await isDshConfirmedUnusable()) {
          useAppStore.getState().showToast(t.dshOpenNoVersion, 'warning');
          return;
        }
        const authed = await resolveDshAuthUrl(url, t);
        if (authed && 'canceled' in authed) {
          return;
        }
        if (!authed) {
          openFallback(url);
          useAppStore.getState().dismissDshRecoveryToast();
          return;
        }
        openFallback(authed.url);
        useAppStore.getState().dismissDshRecoveryToast();
      })();
    },
    [openFallback, t],
  );

  const { openUrlInCenter } = useOpenInCenterAction();

  const handleAddClick = () => {
    setDialogMode('add');
    setRenameSite(null);
    setDialogOpen(true);
  };

  const handleAddConfirm = useCallback(
    (name: string, url: string) => {
      if (dialogMode === 'add') {
        browserAddShortcut({ name, url });
      } else if (renameSite) {
        browserRenameShortcut(renameSite.id, name);
      }
      setDialogOpen(false);
      setRenameSite(null);
    },
    [dialogMode, renameSite, browserAddShortcut, browserRenameShortcut],
  );

  const handleAddCancel = () => {
    setDialogOpen(false);
    setRenameSite(null);
  };

  const handleShortcutContextMenu = (e: React.MouseEvent, site: ShortcutSite) => {
    e.preventDefault();
    setShortcutMenu({ open: true, x: e.clientX, y: e.clientY, site });
  };

  const handlePortContextMenu = (e: React.MouseEvent, port: LocalPort) => {
    e.preventDefault();
    setPortMenu({ open: true, x: e.clientX, y: e.clientY, port });
  };

  const handleContextMenuClose = useCallback(() => {
    setShortcutMenu({ open: false, x: 0, y: 0, site: null });
    setPortMenu({ open: false, x: 0, y: 0, port: null });
  }, []);

  const handleShowShortcutInCenter = useCallback(() => {
    if (shortcutMenu.site) {
      openUrlInCenter(shortcutMenu.site.url, shortcutMenu.site.name);
    }
    handleContextMenuClose();
  }, [shortcutMenu.site, openUrlInCenter, handleContextMenuClose]);

  const handleShowPortInCenter = useCallback(() => {
    if (portMenu.port) {
      openUrlInCenter(
        `http://${portMenu.port.host}:${portMenu.port.port}`,
        portMenu.port.label ?? `localhost:${portMenu.port.port}`,
      );
    }
    handleContextMenuClose();
  }, [portMenu.port, openUrlInCenter, handleContextMenuClose]);

  /** 右键「复制链接」：快捷站点复制保存的 URL。 */
  const handleCopyShortcutLink = useCallback(() => {
    const site = shortcutMenu.site;
    handleContextMenuClose();
    if (!site) {
      return;
    }
    void (async () => {
      const result = await copyToClipboard(site.url);
      if (!result.ok) {
        useAppStore.getState().showToast(t.browserCopyFailed, 'warning');
      }
    })();
  }, [shortcutMenu.site, handleContextMenuClose, t]);

  /** 右键「复制链接」：端口复制完整的 `http://{host}:{port}` 地址（不校验监听状态）。 */
  const handleCopyPortLink = useCallback(() => {
    const port = portMenu.port;
    handleContextMenuClose();
    if (!port) {
      return;
    }
    void (async () => {
      const result = await copyToClipboard(`http://${port.host}:${port.port}`);
      if (!result.ok) {
        useAppStore.getState().showToast(t.browserCopyFailed, 'warning');
      }
    })();
  }, [portMenu.port, handleContextMenuClose, t]);

  /**
   * 右键「复制PID」：LocalPort 不持久化 pid，按端口实时查询占用进程。
   * 查询失败/无权限与「确实没有进程」分开提示，不把空串写进剪贴板。
   */
  const handleCopyPortPid = useCallback(() => {
    const port = portMenu.port;
    handleContextMenuClose();
    if (!port) {
      return;
    }
    void (async () => {
      const result = await invokeIpc<{
        processes: { pid: number }[];
        processError: string | null;
      }>('browser_get_port_details', { port: port.port });
      if (!result.ok || result.data.processError) {
        useAppStore.getState().showToast(t.browserCopyPidUnavailable, 'warning');
        return;
      }
      const pids = result.data.processes.map((process) => process.pid);
      if (pids.length === 0) {
        useAppStore.getState().showToast(t.browserCopyPidNotFound, 'warning');
        return;
      }
      const copied = await copyToClipboard(pids.join('\n'));
      if (!copied.ok) {
        useAppStore.getState().showToast(t.browserCopyFailed, 'warning');
      }
    })();
  }, [portMenu.port, handleContextMenuClose, t]);

  const handleRenameShortcutFromMenu = useCallback(() => {
    if (shortcutMenu.site) {
      setRenameSite(shortcutMenu.site);
      setDialogMode('rename');
      setDialogOpen(true);
    }
    handleContextMenuClose();
  }, [shortcutMenu.site, handleContextMenuClose]);

  const handleDeleteShortcutFromMenu = useCallback(() => {
    if (shortcutMenu.site) {
      browserDeleteShortcut(shortcutMenu.site.id);
    }
    handleContextMenuClose();
  }, [shortcutMenu.site, browserDeleteShortcut, handleContextMenuClose]);

  const handleRenamePortFromMenu = useCallback(() => {
    if (portMenu.port) {
      setRenamePortId(portMenu.port.id);
      setRenamePortValue(portMenu.port.label ?? `localhost:${portMenu.port.port}`);
    }
    handleContextMenuClose();
  }, [portMenu.port, handleContextMenuClose]);

  const handleDeletePortFromMenu = useCallback(() => {
    if (portMenu.port) {
      browserDeleteLocalPort(portMenu.port.id);
    }
    handleContextMenuClose();
  }, [portMenu.port, browserDeleteLocalPort, handleContextMenuClose]);

  const handleViewPortDetailsFromMenu = useCallback(async () => {
    if (!portMenu.port) {
      return;
    }
    const portNum = portMenu.port.port;
    handleContextMenuClose();
    try {
      const result = await invokeIpc<{
        port: number;
        isOpen: boolean;
        protocol: string;
        localAddress: string;
        processes: { pid: number; name: string; command: string }[];
        processError: string | null;
      }>('browser_get_port_details', { port: portNum });
      if (result.ok) {
        setPortDetails(result.data);
        setPortDetailsOpen(true);
      } else {
        setPortDetails({
          port: portNum,
          isOpen: false,
          protocol: 'TCP',
          localAddress: `127.0.0.1:${portNum}`,
          processes: [],
          processError: null,
        });
        setPortDetailsOpen(true);
      }
    } catch {
      setPortDetails({
        port: portNum,
        isOpen: false,
        protocol: 'TCP',
        localAddress: `127.0.0.1:${portNum}`,
        processes: [],
        processError: null,
      });
      setPortDetailsOpen(true);
    }
  }, [portMenu.port, handleContextMenuClose]);

  const handleRenamePortSubmit = useCallback(() => {
    if (renamePortId) {
      browserUpdateLocalPort(renamePortId, { label: renamePortValue.trim() || undefined });
    }
    setRenamePortId(null);
    setRenamePortValue('');
  }, [renamePortId, renamePortValue, browserUpdateLocalPort]);

  const handleRenamePortKeyDown = useCallback(
    (e: React.KeyboardEvent) => {
      if (e.key === 'Enter') {
        handleRenamePortSubmit();
      } else if (e.key === 'Escape') {
        setRenamePortId(null);
        setRenamePortValue('');
      }
    },
    [handleRenamePortSubmit],
  );

  const shortcutContextMenuItems = [
    {
      id: 'show-in-center',
      label: t.centerTabShowInCenter,
      action: handleShowShortcutInCenter,
    },
    {
      id: 'copy-link',
      label: t.browserContextCopyLink,
      action: handleCopyShortcutLink,
    },
    {
      id: 'rename',
      label: t.browserRename,
      action: handleRenameShortcutFromMenu,
    },
    {
      id: 'delete',
      label: t.browserDelete,
      danger: true as const,
      action: handleDeleteShortcutFromMenu,
    },
  ];

  const handleRestartDshFromMenu = useCallback(() => {
    handleContextMenuClose();
    if (isDshBusySnap()) {
      useAppStore.getState().showToast(t.dshVersionBusyRetry, 'warning');
      return;
    }
    void (async () => {
      if (await isDshConfirmedUnusable()) {
        useAppStore.getState().showToast(t.dshOpenNoVersion, 'warning');
        return;
      }
      if (!useAppStore.getState().openDshRestartConfirm()) {
        useAppStore.getState().showToast(t.dshVersionBusyRetry, 'warning');
      }
    })();
  }, [handleContextMenuClose, t]);

  // 仅 3080（分发表中的 DSH 端口）显示手动重启项；其它本地端口菜单保持原样。
  const portMenuIsDsh =
    portMenu.port !== null &&
    routeLocalUrl(`http://${portMenu.port.host}:${portMenu.port.port}`)?.opener === 'dsh';

  const portContextMenuItems = [
    {
      id: 'show-in-center',
      label: t.centerTabShowInCenter,
      action: handleShowPortInCenter,
    },
    ...(portMenuIsDsh
      ? [
          {
            id: 'restart-dsh',
            label: t.dshRestartButton,
            action: handleRestartDshFromMenu,
          },
        ]
      : []),
    {
      id: 'copy-link',
      label: t.browserContextCopyLink,
      action: handleCopyPortLink,
    },
    {
      id: 'copy-pid',
      label: t.browserContextCopyPid,
      action: handleCopyPortPid,
    },
    {
      id: 'rename',
      label: t.browserLabelPort,
      action: handleRenamePortFromMenu,
    },
    {
      id: 'delete',
      label: t.browserDelete,
      danger: true as const,
      action: handleDeletePortFromMenu,
    },
    {
      id: 'details',
      label: t.browserViewDetails,
      action: handleViewPortDetailsFromMenu,
    },
  ];

  return (
    <div className="adl-browser-landing">
      <BackgroundLayer
        config={browserBgConfig}
        active={active}
        muted={browserBgConfig.muted ?? true}
      />
      <div className="adl-browser-landing__container">
        <div className="adl-browser-landing__content">
          <ShortcutGrid
            t={t}
            onOpenUrl={handleOpenUrl}
            onAddClick={handleAddClick}
            onContextMenu={handleShortcutContextMenu}
          />
          <LocalPortSection
            t={t}
            onOpenUrl={handleOpenUrl}
            onAddManualPort={() => setManualPortOpen(true)}
            onContextMenu={handlePortContextMenu}
          />
        </div>
        <div className="adl-browser-landing__footer">
          <button
            type="button"
            className="adl-browser-landing__footer-btn"
            onClick={() => setPortConfigOpen(true)}
          >
            {t.browserPortSettings}
          </button>
          <span className="adl-browser-landing__footer-divider" />
          <button
            type="button"
            className="adl-browser-landing__footer-btn"
            onClick={() => setBgSettingsOpen(true)}
          >
            {t.browserCustomBg}
          </button>
        </div>
      </div>

      {browserBgConfig.mode === 'video' && (
        <LandingVolumeControl
          volume={browserBgConfig.volume ?? 0}
          muted={browserBgConfig.muted ?? true}
          onVolumeChange={(volume) => {
            browserSetBgConfig({ ...browserBgConfig, volume, muted: volume === 0 });
          }}
          onToggleMute={() =>
            browserSetBgConfig({
              ...browserBgConfig,
              muted: !(browserBgConfig.muted ?? true),
            })
          }
          label={t.browserBgVolume}
          editHint={t.browserBgVolumeEditHint}
        />
      )}

      <AddShortcutDialog
        open={dialogOpen}
        mode={dialogMode}
        t={t}
        initialName={renameSite?.name ?? ''}
        onConfirm={handleAddConfirm}
        onCancel={handleAddCancel}
      />

      <AddManualPortDialog
        open={manualPortOpen}
        t={t}
        onConfirm={(port, label) => {
          browserAddManualPort(port, label);
          setManualPortOpen(false);
        }}
        onCancel={() => setManualPortOpen(false)}
      />

      <BackgroundSettingsDialog
        open={bgSettingsOpen}
        t={t}
        onClose={() => setBgSettingsOpen(false)}
      />

      <PortConfigDialog open={portConfigOpen} t={t} onClose={() => setPortConfigOpen(false)} />

      {shortcutMenu.open && shortcutMenu.site && (
        <ContextMenu
          items={shortcutContextMenuItems}
          position={{ x: shortcutMenu.x, y: shortcutMenu.y }}
          onClose={handleContextMenuClose}
        />
      )}

      {portMenu.open && portMenu.port && (
        <ContextMenu
          items={portContextMenuItems}
          position={{ x: portMenu.x, y: portMenu.y }}
          onClose={handleContextMenuClose}
        />
      )}

      {portDetailsOpen && portDetails && (
        <div
          className="adl-prompt-modal"
          onClick={() => {
            setPortDetailsOpen(false);
            setPortDetails(null);
          }}
        >
          <div
            className="adl-prompt-modal__panel"
            role="dialog"
            aria-modal="true"
            aria-label={t.browserPortDetailsTitle}
            onClick={(e) => e.stopPropagation()}
          >
            <div className="adl-prompt-modal__header">
              {t.browserPortDetailsTitle}
              <button
                type="button"
                className="adl-prompt-modal__header-close"
                onClick={() => {
                  setPortDetailsOpen(false);
                  setPortDetails(null);
                }}
                aria-label={t.browserClose}
              >
                ✕
              </button>
            </div>
            <div className="adl-prompt-modal__body">
              <div className="adl-browser-landing__port-details">
                <div className="adl-browser-landing__port-details-row">
                  <span className="adl-browser-landing__port-details-label">
                    {t.browserPortDetailsPort}
                  </span>
                  <span className="adl-browser-landing__port-details-value">
                    {portDetails.port}
                  </span>
                </div>
                <div className="adl-browser-landing__port-details-row">
                  <span className="adl-browser-landing__port-details-label">
                    {t.browserPortDetailsStatus}
                  </span>
                  <span
                    className={`adl-browser-landing__port-details-value ${
                      portDetails.isOpen
                        ? 'adl-browser-landing__port-details-value--open'
                        : 'adl-browser-landing__port-details-value--closed'
                    }`}
                  >
                    {portDetails.isOpen
                      ? t.browserPortDetailsStatusOpen
                      : t.browserPortDetailsStatusClosed}
                  </span>
                </div>
                <div className="adl-browser-landing__port-details-row">
                  <span className="adl-browser-landing__port-details-label">
                    {t.browserPortDetailsProtocol}
                  </span>
                  <span className="adl-browser-landing__port-details-value">
                    {portDetails.protocol}
                  </span>
                </div>
                <div className="adl-browser-landing__port-details-row">
                  <span className="adl-browser-landing__port-details-label">
                    {t.browserPortDetailsLocalAddress}
                  </span>
                  <span className="adl-browser-landing__port-details-value">
                    {portDetails.localAddress}
                  </span>
                </div>
                <div className="adl-browser-landing__port-details-section">
                  <span className="adl-browser-landing__port-details-label">
                    {t.browserPortDetailsProcesses}
                  </span>
                  {portDetails.processes.length > 0 ? (
                    <div className="adl-browser-landing__port-details-processes">
                      {portDetails.processes.map((proc) => (
                        <div key={proc.pid} className="adl-browser-landing__port-details-process">
                          <span className="adl-browser-landing__port-details-process-name">
                            {proc.name}
                          </span>
                          <span className="adl-browser-landing__port-details-process-pid">
                            PID: {proc.pid}
                          </span>
                        </div>
                      ))}
                    </div>
                  ) : (
                    <div className="adl-browser-landing__port-details-no-process">
                      {portDetails.processError
                        ? t.browserPortDetailsPermissionError
                        : t.browserPortDetailsNoProcess}
                    </div>
                  )}
                </div>
              </div>
            </div>
          </div>
        </div>
      )}

      {renamePortId && (
        <div
          className="adl-prompt-modal"
          onClick={() => {
            setRenamePortId(null);
            setRenamePortValue('');
          }}
        >
          <div
            className="adl-prompt-modal__panel"
            role="dialog"
            aria-modal="true"
            aria-label={t.browserLabelPort}
            onClick={(e) => e.stopPropagation()}
          >
            <div className="adl-prompt-modal__header">
              {t.browserLabelPort}
              <button
                type="button"
                className="adl-prompt-modal__header-close"
                onClick={() => {
                  setRenamePortId(null);
                  setRenamePortValue('');
                }}
                aria-label={t.browserClose}
              >
                ✕
              </button>
            </div>
            <div className="adl-prompt-modal__body">
              <input
                className="adl-prompt-modal__input"
                type="text"
                value={renamePortValue}
                onChange={(e) => setRenamePortValue(e.currentTarget.value)}
                onKeyDown={handleRenamePortKeyDown}
                autoFocus
              />
            </div>
            <div className="adl-prompt-modal__actions adl-prompt-modal__actions--fill">
              <button
                type="button"
                className="adl-btn adl-btn--ghost adl-btn--square"
                onClick={() => {
                  setRenamePortId(null);
                  setRenamePortValue('');
                }}
              >
                {t.browserCancel}
              </button>
              <button
                type="button"
                className="adl-btn adl-btn--primary adl-btn--square"
                onClick={handleRenamePortSubmit}
              >
                {t.browserSave}
              </button>
            </div>
          </div>
        </div>
      )}
    </div>
  );
}
