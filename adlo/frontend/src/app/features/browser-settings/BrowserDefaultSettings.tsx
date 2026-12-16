import { useCallback, useEffect, useMemo, useState } from 'react';
import { useAppStore } from '@stores/slicedStore';
import { useTCopy } from '@i18n/useTCopy';
import { formatT } from '@i18n/formatT';
import { DEFAULT_BROWSER_DEFAULT_OPEN_LOCATION } from '@shared/defaultPreferences';
import type { DefaultBrowserStatus } from '@shared/ipc/window';
import { SettingsHeader } from '../../components/settings/SettingsHeader';
import { SettingsSelect } from '../../components/settings/SettingsSelect';
import { ConfirmDialog } from '../../components/ConfirmDialog';
import { IconResetDefaults } from '../../icons';

const UNAVAILABLE_STATUS: DefaultBrowserStatus = {
  supported: false,
  isDefault: false,
  httpDefault: false,
  httpsDefault: false,
  htmlDefault: false,
};

export function BrowserDefaultSettings({
  anchor,
  onOpenChange,
}: {
  anchor?: string;
  onOpenChange?: (open: boolean) => void;
}) {
  const { t } = useTCopy();
  const isTauri = useAppStore((s) => s.isTauri);
  const isLoadingSettings = useAppStore((s) => s.isLoadingSettings);
  const openLocation = useAppStore((s) => s.browserDefaultOpenLocation);
  const setOpenLocation = useAppStore((s) => s.setBrowserDefaultOpenLocation);
  const showToast = useAppStore((s) => s.showToast);
  const [status, setStatus] = useState<DefaultBrowserStatus | null>(null);
  const [busy, setBusy] = useState(false);
  const [confirm, setConfirm] = useState(false);

  useEffect(() => {
    onOpenChange?.(confirm);
  }, [confirm, onOpenChange]);

  const refreshStatus = useCallback(async () => {
    const bridge = window.digitalLife?.window;
    if (!bridge) {
      setStatus(UNAVAILABLE_STATUS);
      return;
    }
    try {
      const next = await bridge.getDefaultBrowserStatus();
      setStatus(next);
    } catch {
      setStatus(UNAVAILABLE_STATUS);
    }
  }, []);

  useEffect(() => {
    if (!isTauri) {
      setStatus(UNAVAILABLE_STATUS);
      return;
    }
    void refreshStatus();
    const onFocus = () => {
      void refreshStatus();
    };
    const onVisibility = () => {
      if (document.visibilityState === 'visible') {
        void refreshStatus();
      }
    };
    const timer = window.setInterval(() => {
      void refreshStatus();
    }, 1500);
    window.addEventListener('focus', onFocus);
    document.addEventListener('visibilitychange', onVisibility);
    return () => {
      window.clearInterval(timer);
      window.removeEventListener('focus', onFocus);
      document.removeEventListener('visibilitychange', onVisibility);
    };
  }, [isTauri, refreshStatus]);

  const supported = isTauri && status?.supported === true;
  const isDefault = status?.isDefault === true;
  const partial = status ? status.httpDefault || status.httpsDefault || status.htmlDefault : false;
  const statusText = !supported
    ? t.browserDefaultBrowserWindowsOnly
    : isDefault
      ? t.browserDefaultBrowserStatusDefault
      : partial
        ? t.browserDefaultBrowserStatusPartial
        : t.browserDefaultBrowserStatusNone;

  const handleOpenSettings = useCallback(() => {
    if (busy || !supported) {
      return;
    }
    const bridge = window.digitalLife?.window;
    if (!bridge) {
      return;
    }
    setBusy(true);
    void bridge
      .openDefaultBrowserSettings()
      .then((next) => {
        setStatus(next);
        showToast(t.browserDefaultBrowserSettingsOpened, 'success');
      })
      .catch(() => {
        showToast(t.settingsUpdateFailed, 'error');
      })
      .finally(() => {
        setBusy(false);
      });
  }, [busy, supported, showToast, t]);

  const handleLocationChange = useCallback(
    (value: string) => {
      setOpenLocation(value === 'panel' ? 'panel' : 'center');
    },
    [setOpenLocation],
  );

  const options = useMemo(
    () => [
      { value: 'center', label: t.browserDefaultOpenCenter },
      { value: 'panel', label: t.browserDefaultOpenPanel },
    ],
    [t],
  );

  const showOpenTarget = supported && isDefault;
  const atDefault = openLocation === DEFAULT_BROWSER_DEFAULT_OPEN_LOCATION;
  const resetDisabled = !showOpenTarget || atDefault || isLoadingSettings;
  const resetLabel = formatT(t, 'settingsResetGroupToDefault', {
    group: t.browserDefaultBrowserTitle,
  });

  return (
    <>
      <div
        className="adl-settings-browser__header adl-settings-browser__header--section"
        data-settings-anchor={anchor}
      >
        <button
          type="button"
          className="adl-settings-row__reset"
          aria-label={resetLabel}
          title={resetLabel}
          data-testid="default-browser-reset"
          disabled={resetDisabled}
          onClick={() => setConfirm(true)}
        >
          <IconResetDefaults size={14} decorative />
        </button>
        <SettingsHeader title={t.browserDefaultBrowserTitle} />
      </div>
      <div className="adl-settings-card adl-browser-settings">
        <div
          className={`adl-settings-row adl-settings-row--center${showOpenTarget ? ' adl-settings-row--no-divider' : ''}`}
          data-settings-row={t.browserDefaultBrowserToggle}
        >
          <div className="adl-settings-row__label">
            <div className="adl-settings-row__label-text">
              <span>{t.browserDefaultBrowserToggle}</span>
            </div>
            <small>{t.browserDefaultBrowserToggleDesc}</small>
            <span
              className={`adl-settings-browser__status${supported ? ' adl-settings-browser__status--info' : ''}`}
              role="status"
              data-testid="default-browser-status"
            >
              {statusText}
            </span>
          </div>
          <div className="adl-settings-row__control">
            <button
              type="button"
              className="adl-btn adl-btn--path-pick adl-settings-browser__open-btn"
              data-testid="default-browser-open-settings"
              disabled={!supported || busy || isLoadingSettings}
              onClick={handleOpenSettings}
            >
              {t.browserDefaultBrowserOpenSettings}
            </button>
          </div>
        </div>
        {showOpenTarget ? (
          <div
            className="adl-settings-row adl-settings-row--center"
            data-settings-row={t.browserDefaultOpenTarget}
          >
            <div className="adl-settings-row__label">
              <div className="adl-settings-row__label-text">
                <span>{t.browserDefaultOpenTarget}</span>
              </div>
              <small>{t.browserDefaultOpenTargetDesc}</small>
            </div>
            <div className="adl-settings-row__control">
              <SettingsSelect
                value={openLocation}
                options={options}
                onChange={handleLocationChange}
                label={t.browserDefaultOpenTarget}
                disabled={!supported || isLoadingSettings}
              />
            </div>
          </div>
        ) : null}
      </div>
      <ConfirmDialog
        open={confirm}
        title={formatT(t, 'settingsResetGroupConfirmTitle', {
          group: t.browserDefaultBrowserTitle,
        })}
        message={formatT(t, 'settingsResetGroupConfirmMessage', {
          group: t.browserDefaultBrowserTitle,
        })}
        confirmLabel={t.confirm}
        cancelLabel={t.cancel}
        onConfirm={() => {
          setOpenLocation(DEFAULT_BROWSER_DEFAULT_OPEN_LOCATION);
          setConfirm(false);
        }}
        onCancel={() => setConfirm(false)}
      />
    </>
  );
}
