import { useCallback, useEffect, useRef } from 'react';
import { useAppActions } from '@hooks/useAppActions';
import { peekPendingEditorText } from '@stores/actions/editorActions';

interface DebouncedFileEditOptions {
  relativePath: string | undefined;
  workspaceId: string | undefined;
  /** 击键时刻解析目标工作区根路径；解析不到时跳过自动保存（绝不写错位置）。 */
  resolveWorkspacePath: () => string | undefined;
  /** 当前磁盘基线正文（用于脏点判定）。 */
  getBaselineContent: () => string | undefined;
  /** 延迟回调触发时仍应指向同一编辑目标（避免切换文件后写入旧目标）。 */
  isStillActive: () => boolean;
  /** 击键后附带动作（文件面板用于大纲跟手）。 */
  onAfterEdit?: (relativePath: string, workspaceId: string | undefined, value: string) => void;
}

const DIRTY_DEBOUNCE_MS = 300;
const AUTOSAVE_DEBOUNCE_MS = 1000;

/**
 * 右侧文件/变更面板共用的编辑器输入处理：暂存待存盘文本、防抖脏点与空闲自动保存。
 * 文件面板与变更面板在「编辑文件」模式下走同一套保存链路。
 */
export function useDebouncedFileEdit(options: DebouncedFileEditOptions) {
  const actions = useAppActions();
  const latestRef = useRef(options);
  latestRef.current = options;
  const dirtyTimerRef = useRef<number | undefined>(undefined);
  const autosaveTimerRef = useRef<number | undefined>(undefined);

  const clearTimers = useCallback(() => {
    window.clearTimeout(dirtyTimerRef.current);
    window.clearTimeout(autosaveTimerRef.current);
    dirtyTimerRef.current = undefined;
    autosaveTimerRef.current = undefined;
  }, []);

  useEffect(() => clearTimers, [options.relativePath, options.workspaceId, clearTimers]);

  const handleEditorChange = useCallback(
    (value: string | undefined) => {
      const current = latestRef.current;
      const relativePath = current.relativePath;
      if (!relativePath) {
        return;
      }
      const workspaceId = current.workspaceId;
      const workspacePathAtEdit = current.resolveWorkspacePath();
      const text = value ?? '';
      actions.noteEditorText(relativePath, text, workspaceId);

      window.clearTimeout(dirtyTimerRef.current);
      dirtyTimerRef.current = window.setTimeout(() => {
        const live = latestRef.current;
        if (
          live.relativePath !== relativePath ||
          live.workspaceId !== workspaceId ||
          !live.isStillActive()
        ) {
          return;
        }
        const currentText = peekPendingEditorText(relativePath, workspaceId) ?? text;
        const baseline = live.getBaselineContent() ?? '';
        actions.notifyEditorBufferDirty(relativePath, currentText !== baseline, workspaceId);
      }, DIRTY_DEBOUNCE_MS);

      window.clearTimeout(autosaveTimerRef.current);
      autosaveTimerRef.current = window.setTimeout(() => {
        const live = latestRef.current;
        if (
          live.relativePath !== relativePath ||
          live.workspaceId !== workspaceId ||
          !live.isStillActive()
        ) {
          return;
        }
        if (!workspacePathAtEdit) {
          return;
        }
        void actions.saveFile(relativePath, workspacePathAtEdit, { workspaceId });
      }, AUTOSAVE_DEBOUNCE_MS);

      current.onAfterEdit?.(relativePath, workspaceId, text);
    },
    [actions],
  );

  return { handleEditorChange };
}
