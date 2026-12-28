import { useTCopy } from '@i18n/useTCopy';
import { useAppStore } from '@stores/slicedStore';
import { anchorFor } from '@components/settings/settingsSearchIndex';
import { SettingsHintButton } from '@components/settings/SettingsHintButton';

/**
 * 「DSH」设置组的运行状态卡：展示当前运行状态，并提供手动「重启」入口。
 *
 * 点击重启只打开全局确认对话框（`openDshRestartConfirm`），不在本卡片直接调用
 * `restartDsh`；版本任务 / 重启长尾 / 行内操作进行中时按钮禁用。
 */
export function DshRuntimeCard() {
  const { t } = useTCopy();
  const sourceStatus = useAppStore((s) => s.sourceStatus);
  const busy = useAppStore((s) => s.versionTask != null || s.dshRestarting || s.dshOpBusy);
  const openRestartConfirm = useAppStore((s) => s.openDshRestartConfirm);

  // 只展示实时真实状态两类：运行中 / 未运行（不显示启动中、重启中等过渡文案）。
  const running = sourceStatus?.running != null;
  const statusText = running ? t.dshRuntimeRunning : t.dshRuntimeStopped;

  return (
    <div
      className="adl-settings-card"
      data-testid="dsh-runtime-card"
      data-settings-anchor={anchorFor('dsh', 'runtime')}
    >
      <div className="adl-settings-row" data-settings-row={t.dshRuntimeStatus}>
        <div className="adl-settings-row__label">
          <div className="adl-settings-row__label-text">
            <SettingsHintButton content={t.dshRuntimeHint} />
            <span>{t.dshRuntimeStatus}</span>
            <span
              className={`adl-dsh-settings__runtime-state adl-settings-status adl-settings-status--compact ${
                running ? 'adl-settings-status--success' : 'adl-settings-status--neutral'
              }`}
            >
              {statusText}
            </span>
          </div>
          <small>{t.dshRuntimeDesc}</small>
        </div>
        <div className="adl-settings-row__control">
          <button
            type="button"
            className="adl-dsh-settings__action-btn"
            disabled={busy}
            onClick={() => openRestartConfirm()}
          >
            {t.dshRestartButton}
          </button>
        </div>
      </div>
    </div>
  );
}
