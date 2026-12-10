import { useTCopy } from '@i18n/useTCopy';
import { IconClose } from '@icons';

interface RowErrorNoteProps {
  /** 已本地化的失败原因；空值时整行不渲染。 */
  message?: string;
  onDismiss?: () => void;
}

/**
 * 设置行内可关闭的红色失败原因（版本安装/卸载/重装等操作失败时）。
 * 与 toast 并存：toast 负责即时提醒，行内小字让用户回到设置组后仍能看到原因。
 */
export function RowErrorNote({ message, onDismiss }: RowErrorNoteProps) {
  const { t } = useTCopy();
  if (!message) {
    return null;
  }
  return (
    <div className="adl-harness-version__row-error" role="alert">
      <span className="adl-harness-version__row-error-text">{message}</span>
      {onDismiss ? (
        <button
          type="button"
          className="adl-harness-version__row-error-dismiss"
          aria-label={t.close}
          title={t.close}
          onClick={onDismiss}
        >
          <IconClose size={12} decorative />
        </button>
      ) : null}
    </div>
  );
}
