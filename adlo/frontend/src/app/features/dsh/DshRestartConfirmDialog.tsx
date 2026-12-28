import { useState } from 'react';
import { ConfirmDialog } from '@components/ConfirmDialog';
import { useTCopy } from '@i18n/useTCopy';
import { useAppStore } from '@stores/slicedStore';

/**
 * 手动重启 DeepSeek Harness 的全局确认对话框。
 *
 * 设置面板「DSH」运行状态卡、入口页「打开 deepseek harness」旁的重启按钮、
 * 3080 本地端口卡片右键菜单三处入口共用同一份 store 状态（`dshRestartConfirmOpen`）：
 * 点击入口只打开本确认框，用户确认后才真正调用 `restartDsh`。
 * 重启期间禁用两键防重复触发；完成后关闭并给出成功/失败/无可用版本提示。
 */
export function DshRestartConfirmDialog() {
  const { t } = useTCopy();
  const open = useAppStore((s) => s.dshRestartConfirmOpen);
  const restarting = useAppStore((s) => s.dshRestarting);
  const closeConfirm = useAppStore((s) => s.closeDshRestartConfirm);
  const restartDsh = useAppStore((s) => s.restartDsh);
  const showToast = useAppStore((s) => s.showToast);
  const [submitting, setSubmitting] = useState(false);

  if (!open) {
    return null;
  }

  const busy = submitting || restarting;

  const handleCancel = () => {
    if (busy) {
      return;
    }
    closeConfirm();
  };

  const handleConfirm = () => {
    if (busy) {
      return;
    }
    setSubmitting(true);
    void (async () => {
      try {
        const result = await restartDsh();
        if (result.failed) {
          showToast(t.dshRestartManualFailed, 'error');
        } else if (!result.restarted) {
          showToast(t.dshOpenNoVersion, 'warning');
        } else {
          showToast(t.dshRestartSuccess, 'success');
        }
      } catch {
        showToast(t.dshRestartManualFailed, 'error');
      } finally {
        setSubmitting(false);
        closeConfirm();
      }
    })();
  };

  return (
    <ConfirmDialog
      open
      title={t.dshRestartConfirmTitle}
      message={t.dshRestartConfirmMessage}
      confirmLabel={t.dshRestartButton}
      cancelLabel={t.cancel}
      busy={busy}
      tone="warning"
      onConfirm={handleConfirm}
      onCancel={handleCancel}
    />
  );
}
