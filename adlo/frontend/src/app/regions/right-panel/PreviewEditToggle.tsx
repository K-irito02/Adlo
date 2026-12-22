import { useTCopy } from '@i18n/useTCopy';
import { TooltipSimple } from '@components/Tooltip';
import { IconEye } from '@icons';

interface PreviewEditToggleProps {
  previewEnabled: boolean;
  onToggle: () => void;
  disabled?: boolean;
}

/** 右侧文件/变更面板共用的「预览文件 / 编辑文件」模式切换按钮。 */
export function PreviewEditToggle({ previewEnabled, onToggle, disabled }: PreviewEditToggleProps) {
  const { t } = useTCopy();
  const label = previewEnabled ? t.filePreview : t.fileEdit;
  return (
    <TooltipSimple content={label} placement="top">
      <button
        type="button"
        className={`adl-tool-context__iconbtn${previewEnabled ? ' is-active' : ''}`}
        onClick={onToggle}
        aria-label={label}
        aria-pressed={previewEnabled ? 'true' : 'false'}
        disabled={disabled}
      >
        <IconEye size={14} decorative />
      </button>
    </TooltipSimple>
  );
}
