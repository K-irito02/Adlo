// src/app/components/terminal/TerminalPaneView.tsx
import { IconAlertCircle } from '@icons';
import { useTCopy } from '@i18n/useTCopy';
import type { TerminalPane } from '@stores/slices/terminalSliceTypes';
import { TerminalView } from './TerminalView';
import { TerminalPaneActions } from './TerminalPaneActions';

interface TerminalPaneViewProps {
  pane: TerminalPane;
  isActive: boolean;
  isMaximized: boolean;
  /** 宿主（右侧面板 / 中心视图）当前是否在屏幕上；透传给写入预算。 */
  hostVisible: boolean;
  onActivate: () => void;
  onClose: () => void;
  onToggleMaximize: () => void;
  onData: (data: string) => void;
  onResize: (cols: number, rows: number) => void;
  titles: { maximize: string; restore: string; close: string };
}

/**
 * 单个终端窗格：渲染实时画布 + 右上角动作叠加层。
 *
 * 窗格容器带 `data-pane-id`，PTY 运行时据此量取正确容器尺寸（见 `findPaneCanvas`）。
 * 会话终止且无 session 时，在窗格底部叠加「未找到终端程序」提示。
 */
export function TerminalPaneView({
  pane,
  isActive,
  isMaximized,
  hostVisible,
  onActivate,
  onClose,
  onToggleMaximize,
  onData,
  onResize,
  titles,
}: TerminalPaneViewProps) {
  const { t } = useTCopy();
  const hasError = pane.status === 'terminated' && !pane.sessionId;
  // 新 TerminalView 经 bridge transport 直接发送编码后的输入；onData 保留为兼容 props。
  void onData;

  return (
    <div
      className={`adl-terminal-live${isActive ? ' is-active' : ''}${isMaximized ? ' is-maximized' : ''}`}
      data-pane-id={pane.id}
      onPointerDown={onActivate}
    >
      <TerminalView
        sessionId={pane.sessionId ?? null}
        className="adl-terminal-canvas"
        hostVisible={hostVisible}
        isActive={isActive}
        onResize={onResize}
      />
      <TerminalPaneActions
        onClose={onClose}
        isMaximized={isMaximized}
        onToggleMaximize={onToggleMaximize}
        titles={titles}
      />
      {hasError && (
        <div className="adl-terminal-error-note">
          <IconAlertCircle size={14} decorative />
          <span>{t.terminalShellNotFound}</span>
        </div>
      )}
    </div>
  );
}
