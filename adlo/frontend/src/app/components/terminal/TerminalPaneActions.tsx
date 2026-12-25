// src/app/components/terminal/TerminalPaneActions.tsx
import { IconWindowClose, IconWindowMaximize, IconWindowRestore } from '@icons';

interface TerminalPaneActionsProps {
  onClose: () => void;
  isMaximized: boolean;
  onToggleMaximize: () => void;
  titles: { close: string; maximize: string; restore: string };
}

/**
 * 单个终端窗格右上角的操作叠加层：最大化/还原 · 关闭窗口。
 *
 * 两颗按钮的 `aria-label` 与原生 `title` 都取同一份 `titles` 文案；
 * 「关闭窗口」最右并带 `--danger` 类（hover 变红）。
 */
export function TerminalPaneActions({
  onClose,
  isMaximized,
  onToggleMaximize,
  titles,
}: TerminalPaneActionsProps) {
  const maximizeTitle = isMaximized ? titles.restore : titles.maximize;
  return (
    <div
      className="adl-terminal-region-actions"
      // 动作按钮区域不触发窗格激活（TerminalPaneView 捕获阶段跳过本区域）；
      // 同时阻止 pointerdown 继续冒泡到外层。
      onPointerDown={(event) => event.stopPropagation()}
    >
      <button
        type="button"
        className="adl-terminal-region-actions__btn"
        aria-label={maximizeTitle}
        title={maximizeTitle}
        onClick={onToggleMaximize}
      >
        {isMaximized ? (
          <IconWindowRestore size={14} decorative />
        ) : (
          <IconWindowMaximize size={14} decorative />
        )}
      </button>
      <button
        type="button"
        className="adl-terminal-region-actions__btn adl-terminal-region-actions__btn--danger"
        aria-label={titles.close}
        title={titles.close}
        onClick={onClose}
      >
        <IconWindowClose size={14} decorative />
      </button>
    </div>
  );
}
