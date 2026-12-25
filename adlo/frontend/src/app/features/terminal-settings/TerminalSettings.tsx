import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { useAppStore } from '@stores/slicedStore';
import { useTCopy } from '@i18n/useTCopy';
import { formatT } from '@i18n/formatT';
import { IconResetDefaults, IconTrash } from '@icons';
import { SettingsHeader } from '@components/settings/SettingsHeader';
import { anchorFor } from '@components/settings/settingsSearchIndex';
import type { InjectedWslStatus } from '@stores/slices/terminalSliceTypes';

type DetectionStatus = 'idle' | 'detecting' | 'error';

interface WslRow {
  name: string;
  version: number | null;
  staleStatus: InjectedWslStatus | null;
  injected: boolean;
  isDefault: boolean;
  duplicateCount: number;
}

function emptyBlock(title: string, desc: string) {
  return (
    <div className="adl-terminal-settings__empty" role="status">
      <div className="adl-terminal-settings__empty-title">{title}</div>
      <p className="adl-terminal-settings__empty-desc">{desc}</p>
    </div>
  );
}

/**
 * 「终端」设置组：WSL 发行版检测与注入管理。
 *
 * - 检测只在用户点击「检测」时触发（不挂载自动检测、不轮询）；完成后 toast 提示。
 * - 三处终端入口读取 store 的 injectedWslProfiles（inMenus=true）；失效条目首次被点选/
 *   用于打开终端后由 wslProfileGuard 标为失效并 inMenus=false（三处同步移出）。
 * - 本组保留失效条目置灰显示「已删除/已失效」，仅用户手动「移出」才真正删除。
 */
export function TerminalSettings() {
  const { t } = useTCopy();
  const showToast = useAppStore((s) => s.showToast);
  const injectedWslProfiles = useAppStore((s) => s.injectedWslProfiles);
  const wslDetectionResult = useAppStore((s) => s.wslDetectionResult);
  const setWslDetectionResult = useAppStore((s) => s.setWslDetectionResult);
  const setWslProfileInjected = useAppStore((s) => s.setWslProfileInjected);
  const reconcileWslProfilesAfterDetection = useAppStore(
    (s) => s.reconcileWslProfilesAfterDetection,
  );
  const removeInjectedWslProfile = useAppStore((s) => s.removeInjectedWslProfile);
  const resetTerminalGroup = useAppStore((s) => s.resetTerminalGroup);
  const resetToken = useAppStore((s) => s.terminalWslResetToken);

  const [detectionStatus, setDetectionStatus] = useState<DetectionStatus>('idle');
  const detecting = detectionStatus === 'detecting';
  const detectSeqRef = useRef(0);
  const seenResetTokenRef = useRef(resetToken);

  // 块级与组级重置入口经 resetTerminalGroup 写 resetToken 并清空持久化检测快照；
  // 本 effect 在 token 变化时复位本地检测状态并递增 detectSeqRef 使在途请求失效。
  useEffect(() => {
    if (seenResetTokenRef.current !== resetToken) {
      seenResetTokenRef.current = resetToken;
      detectSeqRef.current += 1;
      setDetectionStatus('idle');
    }
  }, [resetToken]);

  // 卸载时失效本组件发起的在途检测；重挂载后的新请求使用独立 ref。
  useEffect(
    () => () => {
      detectSeqRef.current += 1;
    },
    [],
  );

  const handleDetect = useCallback(async () => {
    if (detecting) {
      return;
    }
    const seq = detectSeqRef.current + 1;
    detectSeqRef.current = seq;
    const resetTokenAtStart = useAppStore.getState().terminalWslResetToken;
    const isCurrentRequest = () =>
      seq === detectSeqRef.current &&
      useAppStore.getState().terminalWslResetToken === resetTokenAtStart;
    setDetectionStatus('detecting');
    const env = typeof window !== 'undefined' ? window.digitalLife?.env : undefined;
    if (!env?.detectWsl) {
      setDetectionStatus('error');
      showToast(t.terminalWslDetectErrorToast, 'error');
      return;
    }
    try {
      const result = await env.detectWsl();
      if (!isCurrentRequest()) {
        return;
      }
      if (!result.ok) {
        setDetectionStatus('error');
        showToast(t.terminalWslDetectErrorToast, 'error');
        return;
      }
      if (result.data.supported) {
        reconcileWslProfilesAfterDetection(
          result.data.distros.map((distro) => ({ name: distro.name, version: distro.version })),
        );
      }
      setWslDetectionResult(result.data);
      setDetectionStatus('idle');
      if (!result.data.supported) {
        showToast(t.terminalWslDetectUnsupportedToast, 'warning');
      } else if (result.data.distros.length === 0) {
        showToast(t.terminalWslDetectEmptyToast, 'warning');
      } else {
        showToast(
          formatT(t, 'terminalWslDetectFoundToast', { count: result.data.distros.length }),
          'success',
        );
      }
    } catch {
      if (isCurrentRequest()) {
        setDetectionStatus('error');
        showToast(t.terminalWslDetectErrorToast, 'error');
      }
    }
  }, [detecting, reconcileWslProfilesAfterDetection, setWslDetectionResult, showToast, t]);

  const handleResetBlock = useCallback(() => {
    resetTerminalGroup();
  }, [resetTerminalGroup]);

  const result = wslDetectionResult;

  const rows: WslRow[] = useMemo(() => {
    const detectedByName = new Map(
      (result?.supported ? result.distros : []).map((distro) => [distro.name, distro]),
    );
    const persistedByName = new Map(injectedWslProfiles.map((entry) => [entry.name, entry]));
    const seen = new Set<string>();
    const next: WslRow[] = [];
    const add = (name: string) => {
      if (seen.has(name)) {
        return;
      }
      seen.add(name);
      const saved = persistedByName.get(name);
      const detected = detectedByName.get(name);
      if (saved && saved.status !== 'active') {
        next.push({
          name,
          version: saved.version ?? detected?.version ?? null,
          staleStatus: saved.status,
          injected: false,
          isDefault: false,
          duplicateCount: detected?.duplicateCount ?? 1,
        });
        return;
      }
      next.push({
        name,
        version: detected?.version ?? saved?.version ?? null,
        staleStatus: null,
        injected: Boolean(saved && saved.status === 'active' && saved.inMenus),
        isDefault: Boolean(detected?.isDefault),
        duplicateCount: detected?.duplicateCount ?? 1,
      });
    };
    if (result?.supported) {
      for (const distro of result.distros) {
        add(distro.name);
      }
    }
    for (const entry of injectedWslProfiles) {
      add(entry.name);
    }
    return next;
  }, [injectedWslProfiles, result]);

  // 首次检测加载中保持禁用（图标稳定不变），已有结果时重复检测不切换禁用态，
  // 避免「恢复 WSL 发行版 全部默认」图标在点击检测时闪一下。
  const resetDisabled =
    result === null && detectionStatus !== 'error' && injectedWslProfiles.length === 0;
  const resetLabel = formatT(t, 'settingsResetGroupToDefault', { group: t.terminalWslTitle });

  return (
    <div className="adl-settings-section adl-terminal-settings">
      <div
        className="adl-terminal-settings__header"
        data-settings-anchor={anchorFor('terminal', 'wsl')}
      >
        <button
          type="button"
          className="adl-settings-row__reset"
          aria-label={resetLabel}
          title={resetLabel}
          data-testid="terminal-wsl-reset"
          disabled={resetDisabled}
          onClick={handleResetBlock}
        >
          <IconResetDefaults size={14} decorative />
        </button>
        <SettingsHeader title={t.terminalWslTitle} />
      </div>

      <div className="adl-settings-card">
        <div
          className="adl-settings-row adl-settings-row--center"
          data-settings-row={t.terminalWslDetectTitle}
        >
          <div className="adl-settings-row__label">
            <div className="adl-settings-row__label-text">
              <span>{t.terminalWslDetectTitle}</span>
            </div>
            <small>{t.terminalWslDetectDesc}</small>
          </div>
          <div className="adl-settings-row__control">
            <button
              type="button"
              className="adl-btn adl-btn--primary adl-btn--sm"
              disabled={detecting}
              aria-busy={detecting || undefined}
              onClick={() => void handleDetect()}
            >
              {t.terminalWslDetect}
            </button>
          </div>
        </div>

        {detectionStatus === 'error' && emptyBlock(t.terminalWslErrorTitle, t.terminalWslErrorDesc)}

        {detectionStatus !== 'error' &&
          result?.supported === false &&
          emptyBlock(t.terminalWslUnsupportedTitle, t.terminalWslUnsupportedDesc)}

        {detectionStatus !== 'error' &&
          result?.supported !== false &&
          rows.length === 0 &&
          (result?.supported
            ? emptyBlock(t.terminalWslEmptyTitle, t.terminalWslEmptyDesc)
            : emptyBlock(t.terminalWslNotDetectedTitle, t.terminalWslNotDetectedDesc))}

        {detectionStatus !== 'error' && rows.length > 0 && (
          <>
            <div
              className="adl-settings-row adl-terminal-settings__results-header"
              data-settings-row={t.terminalWslResultsTitle}
            >
              <div className="adl-settings-row__label">
                <div className="adl-settings-row__label-text">
                  <span>{t.terminalWslResultsTitle}</span>
                </div>
                <small>{t.terminalWslResultsDesc}</small>
              </div>
            </div>
            <div className="adl-terminal-settings__table">
              {rows.map((row) => {
                const stale = row.staleStatus !== null;
                return (
                  <div
                    key={row.name}
                    className={`adl-settings-row adl-terminal-settings__row${stale ? ' is-stale' : ''}`}
                    data-settings-row={row.name}
                  >
                    <span className="adl-terminal-settings__name">{row.name}</span>
                    <div className="adl-terminal-settings__badges">
                      {row.version !== null && (
                        <span className="adl-terminal-settings__badge adl-terminal-settings__badge--version">
                          {formatT(t, 'terminalWslVersion', { version: row.version })}
                        </span>
                      )}
                      {!stale && row.isDefault && (
                        <span className="adl-terminal-settings__badge adl-terminal-settings__badge--default">
                          {t.terminalWslDefault}
                        </span>
                      )}
                      {!stale && row.duplicateCount > 1 && (
                        <span className="adl-terminal-settings__badge adl-terminal-settings__badge--duplicate">
                          {formatT(t, 'terminalWslDuplicateBadge', { count: row.duplicateCount })}
                        </span>
                      )}
                      {row.staleStatus === 'deleted' && (
                        <span className="adl-terminal-settings__badge adl-terminal-settings__badge--deleted">
                          {t.terminalWslDeleted}
                        </span>
                      )}
                      {row.staleStatus === 'invalid' && (
                        <span className="adl-terminal-settings__badge adl-terminal-settings__badge--invalid">
                          {t.terminalWslInvalid}
                        </span>
                      )}
                    </div>
                    <div className="adl-terminal-settings__control">
                      {stale ? (
                        <button
                          type="button"
                          className="adl-btn adl-btn--ghost adl-btn--sm"
                          aria-label={formatT(t, 'terminalWslRemoveLabel', { name: row.name })}
                          onClick={() => removeInjectedWslProfile(row.name)}
                        >
                          <IconTrash size={12} decorative />
                          {t.terminalWslRemove}
                        </button>
                      ) : (
                        <button
                          type="button"
                          role="switch"
                          aria-checked={row.injected}
                          aria-label={formatT(t, 'terminalWslInjectToggle', { name: row.name })}
                          className={`adl-settings-toggle${row.injected ? ' is-on' : ''}`}
                          onClick={() =>
                            setWslProfileInjected(row.name, row.version, !row.injected)
                          }
                        >
                          <span className="adl-settings-toggle__track">
                            <span className="adl-settings-toggle__thumb" />
                          </span>
                        </button>
                      )}
                    </div>
                  </div>
                );
              })}
            </div>
          </>
        )}
      </div>
    </div>
  );
}
