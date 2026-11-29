import { useTCopy } from '@i18n/useTCopy';
import { RowErrorNote } from './RowErrorNote';

interface ResetSourceRowProps {
  disabled: boolean;
  /** 来源已是 auto 时禁用（恢复默认无意义）。 */
  atDefault: boolean;
  /** 恢复默认失败原因；可关闭。 */
  error?: string;
  onDismissError?: () => void;
  onReset: () => void;
}

/** 「恢复默认」来源操作卡（仅 OpenCode 提供）。 */
export function ResetSourceRow({
  disabled,
  atDefault,
  error,
  onDismissError,
  onReset,
}: ResetSourceRowProps) {
  const { t } = useTCopy();
  return (
    <div className="adl-settings-card">
      <div className="adl-settings-row">
        <div className="adl-settings-row__label">
          <div className="adl-settings-row__label-text">
            <span>{t.harnessVersionResetDefaults}</span>
          </div>
          <RowErrorNote message={error} onDismiss={onDismissError} />
        </div>
        <div className="adl-settings-row__control">
          <button
            type="button"
            className="adl-harness-version__action-btn"
            disabled={disabled || atDefault}
            onClick={onReset}
          >
            {t.harnessVersionResetDefaults}
          </button>
        </div>
      </div>
    </div>
  );
}
