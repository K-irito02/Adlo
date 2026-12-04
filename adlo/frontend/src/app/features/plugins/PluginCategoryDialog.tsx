import { useCallback, useEffect, useRef, useState } from 'react';
import { createPortal } from 'react-dom';
import { useTCopy } from '@i18n/useTCopy';

interface PluginCategoryDialogProps {
  open: boolean;
  /** 对话框标题与可访问名（新建 / 重命名共用）。 */
  title: string;
  /** 初值（重命名时填入当前名称）。 */
  initialValue?: string;
  /** 提交新分类名称；空名由调用方兜底默认名。 */
  onSubmit: (name: string) => void;
  onCancel: () => void;
}

/**
 * 插件分类的命名对话框（票 14 新建 / 票 16 重命名）。复用文件创建对话框的
 * `adl-prompt-modal` 视觉与键盘语义（Enter 提交 / Escape 取消），避免自造模态。
 */
export function PluginCategoryDialog({
  open,
  title,
  initialValue = '',
  onSubmit,
  onCancel,
}: PluginCategoryDialogProps) {
  const { t } = useTCopy();
  const [value, setValue] = useState('');
  const inputRef = useRef<HTMLInputElement | null>(null);

  useEffect(() => {
    if (open) {
      setValue(initialValue);
      inputRef.current?.focus();
    }
  }, [open, initialValue]);

  const handleKeyDown = useCallback(
    (event: React.KeyboardEvent) => {
      if (event.key === 'Enter') {
        onSubmit(value);
      } else if (event.key === 'Escape') {
        onCancel();
      }
    },
    [onSubmit, onCancel, value],
  );

  if (!open) {
    return null;
  }

  return createPortal(
    <div
      className="adl-prompt-modal"
      onKeyDown={handleKeyDown}
      onClick={(event) => {
        if (event.target === event.currentTarget) {
          onCancel();
        }
      }}
    >
      <div className="adl-prompt-modal__panel" role="dialog" aria-modal="true" aria-label={title}>
        <div className="adl-prompt-modal__header">
          {title}
          <button
            type="button"
            className="adl-prompt-modal__header-close"
            onClick={onCancel}
            aria-label={t.close}
          >
            ✕
          </button>
        </div>
        <input
          ref={inputRef}
          className="adl-prompt-modal__input"
          type="text"
          value={value}
          placeholder={t.pluginCategoryNamePlaceholder}
          onChange={(event) => setValue(event.currentTarget.value)}
        />
        <div className="adl-prompt-modal__actions adl-prompt-modal__actions--fill">
          <button
            type="button"
            className="adl-btn adl-btn--ghost adl-btn--square"
            onClick={onCancel}
          >
            {t.cancel}
          </button>
          <button
            type="button"
            className="adl-btn adl-btn--ghost adl-btn--square"
            onClick={() => onSubmit(value)}
          >
            {t.confirm}
          </button>
        </div>
      </div>
    </div>,
    document.body,
  );
}
