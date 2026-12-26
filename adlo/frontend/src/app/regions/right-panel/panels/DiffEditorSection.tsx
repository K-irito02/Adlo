import React, { lazy, Suspense, useCallback, useEffect, useMemo, useRef, useState } from 'react';
import type { ChangesPanelProps } from '../types';
import type { DiffEditorRef, EditorRef } from '@stores/types';
import { useDebouncedFileEdit } from '../hooks/useDebouncedFileEdit';
import { peekPendingEditorText } from '@stores/actions/editorActions';
import { shouldIgnoreStalePreviewEcho } from '@features/diff-viewer/editorDocSync';

import { detectEditorLanguage } from '@utils/workspacePaths';
import { categorizeFile, usesBinaryMediaChannel } from '../fileTypeRouter';
import { shouldSkipChangeOutline } from '@features/diff-viewer/diffCostTier';
import { computePreviewDiffVisualRanges } from '@features/diff-viewer/changePreviewDiffRanges';
import { LazyMarkdownPreviewWrapper } from '@features/preview';
import { resolvePreviewOwner } from '@features/preview/previewExternal';
import { FilePreviewRenderers } from '../FilePreviewRenderers';
import { openMarkdownFileLink, openUrlByMethod } from '@features/preview/openByMethod';
import { useMarkdownEmbedSrc } from '@features/preview/useMarkdownEmbedSrc';
import { StickyContext } from '../editor-support/stickyContextView';
import { usePreviewStickyContext, useStickyContext } from '../hooks';
import { outlineForChangePreview } from '@features/outline';
import { ChunkLoadingFallback } from '@components/LazyComponents';
import { useAppStore } from '@stores/slicedStore';
import { useTCopy } from '@i18n/useTCopy';
import { resolveAppLanguage } from '@i18n/resolveLanguage';
import { useResolvedTheme } from '@hooks/useResolvedTheme';

const CodeEditor = lazy(() =>
  import('../../../features/editor').then((m) => ({ default: m.CodeEditor })),
);
const DiffViewer = lazy(() =>
  import('../../../features/diff-viewer/DiffViewer').then((m) => ({ default: m.DiffViewer })),
);

interface DiffEditorSectionProps extends Pick<
  ChangesPanelProps,
  | 'changePreview'
  | 'changePreviewLoading'
  | 'changePreviewMedia'
  | 'changePreviewMediaLoading'
  | 'changePreviewMediaError'
  | 'diffSideBySide'
  | 'latestPatchApplication'
  | 'appInfo'
  | 'onDiffMount'
  | 'onOpenChangePreview'
  | 'selectedChangePreviewPath'
  | 'selectedChangePreviewWorkspaceId'
> {
  previewEnabled: boolean;
  lineNumbersEnabled: boolean;
  wordWrapEnabled: boolean;
  collapseUnchanged: boolean;
  previewContainerRef?: React.RefObject<HTMLDivElement | null>;
}

const DiffEditorSection = React.memo(function DiffEditorSection({
  changePreview,
  changePreviewLoading,
  changePreviewMedia,
  changePreviewMediaLoading,
  changePreviewMediaError,
  diffSideBySide,
  latestPatchApplication,
  appInfo,
  previewEnabled,
  lineNumbersEnabled,
  wordWrapEnabled,
  collapseUnchanged,
  onDiffMount,
  onOpenChangePreview,
  selectedChangePreviewPath,
  selectedChangePreviewWorkspaceId,
  previewContainerRef,
}: DiffEditorSectionProps) {
  const { t } = useTCopy();
  const localPreviewShellRef = useRef<HTMLDivElement | null>(null);
  const markdownSurfaceRef = useRef<HTMLDivElement | null>(null);
  const mediaSurfaceRef = useRef<HTMLDivElement | null>(null);
  const localEditorRef = useRef<DiffEditorRef | EditorRef | null>(null);
  const [editorMountVersion, setEditorMountVersion] = useState(0);
  const [markdownSurfaceVersion, setMarkdownSurfaceVersion] = useState(0);
  const [mediaSurfaceVersion, setMediaSurfaceVersion] = useState(0);
  const setMarkdownSurfaceRef = useCallback((element: HTMLDivElement | null) => {
    markdownSurfaceRef.current = element;
    if (element) {
      setMarkdownSurfaceVersion((version) => version + 1);
    }
  }, []);
  const setMediaSurfaceRef = useCallback((element: HTMLDivElement | null) => {
    mediaSurfaceRef.current = element;
    if (element) {
      setMediaSurfaceVersion((version) => version + 1);
    }
  }, []);
  const setPreviewShellRef = useCallback(
    (el: HTMLDivElement | null) => {
      localPreviewShellRef.current = el;
      if (previewContainerRef) {
        (previewContainerRef as React.MutableRefObject<HTMLDivElement | null>).current = el;
      }
    },
    [previewContainerRef],
  );

  const validation = latestPatchApplication?.validation;
  const changePreviewContent = changePreview?.currentContent ?? '';
  const recentWorkspaces = useAppStore((s) => s.recentWorkspaces);
  const selectedChangePreviewWorkspacePath = useAppStore(
    (s) => s.selectedChangePreviewWorkspacePath,
  );
  const changeWorkspaceMatch = selectedChangePreviewWorkspacePath
    ? recentWorkspaces.find(
        (w) =>
          w.path === selectedChangePreviewWorkspacePath ||
          w.rootPath === selectedChangePreviewWorkspacePath,
      )
    : undefined;
  const deletedChange =
    !!changePreview &&
    (changePreview.changeKind === 'deleted' || changePreview.currentExists === false);

  const changeWorkspaceId =
    selectedChangePreviewWorkspaceId ?? changeWorkspaceMatch?.id ?? appInfo?.currentWorkspace?.id;
  const previewPathKey = changePreview?.path ?? '';
  const previewScopeKey = `${changeWorkspaceId ?? 'global'}:${previewPathKey}`;
  const latestEditedRef = useRef<{
    workspaceId: string | undefined;
    path: string;
    value: string;
  } | null>(null);
  // 编辑面修改稿按作用域（工作区 + 路径）存储：切换文件时首个渲染即同步回落到
  // 新文件内容，不再先显示上一个文件的 editedContent 等 passive effect 更正。
  const [editedState, setEditedState] = useState<{ scopeKey: string; content: string }>(() => ({
    scopeKey: previewScopeKey,
    content: changePreviewContent,
  }));
  // 预览面与编辑面读同一份「最新输入优先」正文：仅当同一工作区+路径仍有未落盘草稿时
  // 用内存输入覆盖磁盘基线；保存完成或切换工作区/路径后回落到预览基线。
  const latestEdit = latestEditedRef.current;
  const pendingPreviewText = changePreview?.path
    ? peekPendingEditorText(changePreview.path, changeWorkspaceId)
    : undefined;
  const latestEditMatches =
    !!changePreview?.path &&
    latestEdit?.path === changePreview.path &&
    latestEdit?.workspaceId === changeWorkspaceId;
  const previewContent =
    latestEditMatches && latestEdit && pendingPreviewText !== undefined
      ? latestEdit.value
      : (pendingPreviewText ?? changePreviewContent);
  const editedStateMatches = editedState.scopeKey === previewScopeKey;
  const fallbackEditedContent = pendingPreviewText ?? changePreviewContent;
  const editedContent = editedStateMatches ? editedState.content : fallbackEditedContent;
  useEffect(() => {
    const path = changePreview?.path;
    const updateEditedState = (content: string) => {
      setEditedState((prev) =>
        prev.scopeKey === previewScopeKey && prev.content === content
          ? prev
          : { scopeKey: previewScopeKey, content },
      );
    };
    if (!editedStateMatches) {
      if (
        latestEditedRef.current &&
        (latestEditedRef.current.path !== path ||
          latestEditedRef.current.workspaceId !== changeWorkspaceId)
      ) {
        latestEditedRef.current = null;
      }
      updateEditedState(fallbackEditedContent);
      return;
    }
    const latest = latestEditedRef.current;
    if (!latest || latest.path !== path || latest.workspaceId !== changeWorkspaceId) {
      updateEditedState(fallbackEditedContent);
      return;
    }
    if (previewEnabled) {
      updateEditedState(changePreviewContent);
      return;
    }
    // 编辑模式：保存回声可能比在途新草稿旧（或在途预览刷新滞后），此时不能用
    // 磁盘回声覆盖编辑器文档，否则会整篇替换导致光标跳位/吞字。
    const pending = path ? peekPendingEditorText(path, changeWorkspaceId) : undefined;
    if (
      shouldIgnoreStalePreviewEcho({
        pendingDraft: pending,
        previewContent: changePreviewContent,
      })
    ) {
      return;
    }
    updateEditedState(changePreviewContent);
  }, [
    editedStateMatches,
    previewScopeKey,
    changePreview?.path,
    changePreviewContent,
    fallbackEditedContent,
    previewEnabled,
    changeWorkspaceId,
  ]);
  useEffect(() => {
    // 离开编辑模式时保留最新输入给再次进入编辑面；预览面通过 previewContent 读取最新值。
    const latest = latestEditedRef.current;
    if (
      previewEnabled &&
      latest &&
      latest.path === changePreview?.path &&
      latest.workspaceId === changeWorkspaceId
    ) {
      setEditedState((prev) =>
        prev.scopeKey === previewScopeKey && prev.content === latest.value
          ? prev
          : { scopeKey: previewScopeKey, content: latest.value },
      );
    }
  }, [previewEnabled, previewScopeKey, changePreview?.path, changeWorkspaceId]);

  const { handleEditorChange } = useDebouncedFileEdit({
    relativePath: changePreview?.path,
    workspaceId: changeWorkspaceId,
    resolveWorkspacePath: () => {
      const state = useAppStore.getState();
      if (state.selectedChangePreviewWorkspacePath) {
        return state.selectedChangePreviewWorkspacePath;
      }
      const workspaceId =
        state.selectedChangePreviewWorkspaceId ?? state.appInfo?.currentWorkspace?.id;
      if (!workspaceId) {
        return state.appInfo?.currentWorkspace?.rootPath ?? state.appInfo?.currentWorkspace?.path;
      }
      const workspace = state.recentWorkspaces?.find((w) => w.id === workspaceId);
      return (
        workspace?.rootPath ??
        workspace?.path ??
        state.externalFileRoots?.[workspaceId] ??
        (workspaceId === state.appInfo?.currentWorkspace?.id
          ? (state.appInfo?.currentWorkspace?.rootPath ?? state.appInfo?.currentWorkspace?.path)
          : undefined)
      );
    },
    getBaselineContent: () => useAppStore.getState().changePreview?.currentContent,
    isStillActive: () => useAppStore.getState().changePreview?.path === changePreview?.path,
  });
  const handleDiffChange = useCallback(
    (value: string) => {
      latestEditedRef.current = {
        workspaceId: changeWorkspaceId,
        path: changePreview?.path ?? '',
        value,
      };
      handleEditorChange(value);
    },
    [changePreview?.path, changeWorkspaceId, handleEditorChange],
  );

  // 事项1：代价门先于任何差分/大纲计算（旧实现重型门排在计算之后，
  // 门只挡住渲染、没挡住主线程成本）。判档本身只由 diff-viewer 的
  // `shouldSkipChangeOutline` 提供，调用方不再组合 profile + tier。
  const skipHeavyWork = useMemo(
    () =>
      changePreview
        ? shouldSkipChangeOutline(changePreview.baseContent, changePreview.currentContent)
        : false,
    [changePreview],
  );

  const changePreviewLanguage = useMemo(() => {
    return detectEditorLanguage(changePreview?.path);
  }, [changePreview?.path]);

  const changePreviewTheme = useResolvedTheme();
  const changePreviewLocale = resolveAppLanguage(appInfo?.config.language);

  const changePreviewDiffRanges = useMemo(() => {
    if (!changePreview || skipHeavyWork) {
      return [];
    }
    return computePreviewDiffVisualRanges(changePreview.baseContent, changePreview.currentContent);
  }, [changePreview, skipHeavyWork]);

  const outline = useMemo(() => {
    if (!changePreview || skipHeavyWork) {
      return [];
    }
    return outlineForChangePreview(changePreview, false);
  }, [changePreview, skipHeavyWork]);

  const getStickySourceEditor = useCallback(() => {
    const ref = localEditorRef.current;
    if (!ref) {
      return null;
    }
    if ('getModifiedEditor' in ref) {
      return (ref as DiffEditorRef).getModifiedEditor();
    }
    return ref as EditorRef;
  }, []);

  const handleEditorMount = useCallback(
    (editor: DiffEditorRef | EditorRef) => {
      localEditorRef.current = editor;
      onDiffMount(editor);
      setEditorMountVersion((version) => version + 1);
    },
    [onDiffMount],
  );

  const stickyContextInput = useMemo(
    () => ({
      selectedFilePath: changePreview?.path,
      content: changePreviewContent,
      outline,
      wordWrapEnabled,
      diffSideBySide,
      editorSurfaceRef: localPreviewShellRef,
      stickyDiffRanges: changePreviewDiffRanges,
      getStickySourceEditor,
      editorMountVersion,
    }),
    [
      changePreview?.path,
      changePreviewContent,
      outline,
      wordWrapEnabled,
      diffSideBySide,
      localPreviewShellRef,
      changePreviewDiffRanges,
      getStickySourceEditor,
      editorMountVersion,
    ],
  );

  const stickyContextModel = useStickyContext(stickyContextInput);
  const markdownStickyModel = usePreviewStickyContext(
    markdownSurfaceRef,
    `${selectedChangePreviewWorkspaceId ?? ''}:${changePreview?.path ?? ''}:${
      previewEnabled ? 'preview' : 'edit'
    }:${markdownSurfaceVersion}`,
  );
  const mediaStickyModel = usePreviewStickyContext(
    mediaSurfaceRef,
    `${selectedChangePreviewWorkspaceId ?? ''}:${
      changePreview?.path ?? selectedChangePreviewPath ?? ''
    }:media:${mediaSurfaceVersion}`,
  );
  const diffExtensions = useMemo(() => [], []);

  // 变更面板 markdown 预览的链接点击：与文件面板同源（changePreview.path 为其
  // 所属工作区相对路径，用变更预览自身的工作区而非当前工作区，见事项 6）。
  // 工作区取 props（调用方已订阅），不 direct getState，保证 memo 依赖完备。
  const markdownLinkHandlers = useMemo(
    () => ({
      onOpenUrl: openUrlByMethod,
      onOpenFile: (href: string) => {
        void openMarkdownFileLink(selectedChangePreviewWorkspaceId, changePreview?.path, href);
      },
    }),
    [changePreview?.path, selectedChangePreviewWorkspaceId],
  );

  // 变更面板 markdown 预览的内嵌资源解析：与文件面板同源（当前变更文件所属工作区）。
  const resolveEmbedSrc = useMarkdownEmbedSrc(
    selectedChangePreviewWorkspaceId,
    changePreview?.path ?? selectedChangePreviewPath,
  );

  // 内容区无预览时直接留空（事项1）：不渲染"当前没有检测到文件变更"等空态文字。
  // 加载期给骨架反馈而非纯空白（事项4 感知优化）。
  // 事项4：媒体/办公变更没有 changePreview（来源走 changePreviewMedia），
  // 只有文本变更才要求 changePreview 存在。
  const previewPath = changePreview?.path ?? selectedChangePreviewPath;
  const previewCategory = previewPath ? categorizeFile(previewPath) : undefined;
  const isMediaPreview = previewCategory ? usesBinaryMediaChannel(previewCategory) : false;
  if (!changePreview && !isMediaPreview) {
    if (changePreviewLoading || changePreviewMediaLoading) {
      return <ChunkLoadingFallback />;
    }
    return null;
  }

  // 校验横幅（rev2 复审 N3）：媒体占位 early return 会跳过它，
  // 抽为变量使占位路径同样展示 applied/rolledBack 状态。
  // status 为固定枚举走 i18n 映射（收尾 M7），summary 为自由诊断文本保持原文。
  const validationStatusText =
    validation?.status === 'passed'
      ? (t.changesValidationPassed as string)
      : validation?.status === 'failed'
        ? (t.changesValidationFailed as string)
        : validation?.status === 'skipped'
          ? (t.changesValidationSkipped as string)
          : '';
  const validationBanner = validation ? (
    <div className="adl-banner adl-banner--info">
      <strong>{validationStatusText}</strong>
      <span>{validation.summary}</span>
      {latestPatchApplication?.rolledBack ? (
        <span className="adl-chip adl-chip--warning">{t.changesRolledBack}</span>
      ) : null}
      {latestPatchApplication?.patchSet.status === 'applied' ? (
        <span className="adl-chip adl-chip--success">{t.changesApplied}</span>
      ) : null}
    </div>
  ) : null;

  // 事项4：媒体/办公变更复用文件面板的渲染器（同一重型门、错误态、Office/媒体
  // 预览器），不做逐行对比；文本变更仍走下面的 diff 分支。
  const changePreviewCategory = previewCategory ?? 'text';
  if (isMediaPreview && previewPath) {
    const mediaFailed =
      !changePreviewMedia &&
      !changePreviewMediaLoading &&
      changePreviewMediaError?.path === previewPath;
    return (
      <>
        {validationBanner}
        <div
          ref={setPreviewShellRef}
          className="adl-tool-editor adl-tool-editor--changes"
          data-testid="changes-preview-shell"
        >
          {mediaFailed ? (
            <div className="adl-tool-editor__surface adl-tool-editor__surface--preview">
              <div className="adl-unsupported-preview" role="alert">
                <span className="adl-unsupported-preview__text">
                  {t.changesPreviewMediaFailed as string}
                </span>
                <span className="adl-unsupported-preview__hint" title={previewPath}>
                  {changePreviewMediaError?.message ?? previewPath}
                </span>
                <button
                  type="button"
                  className="adl-unsupported-preview__action"
                  onClick={() => {
                    // 重试必须落在预览所属工作区：当前工作区入口会读错目录。
                    const state = useAppStore.getState();
                    const owner = resolvePreviewOwner(selectedChangePreviewWorkspaceId);
                    if (owner) {
                      void state.openChangePreviewForWorkspace(owner.root, previewPath);
                      return;
                    }
                    // 无 workspaceId（mock/未归属）才回退当前工作区入口。
                    if (selectedChangePreviewWorkspaceId === undefined) {
                      onOpenChangePreview(previewPath);
                    }
                  }}
                >
                  {t.fileOpenErrorRetry as string}
                </button>
              </div>
            </div>
          ) : (
            <FilePreviewRenderers
              key={previewPath}
              editorSurfaceRef={setMediaSurfaceRef}
              fileCategory={changePreviewCategory}
              fileContent={null}
              fileMedia={changePreviewMedia ?? null}
              fileMediaLoading={changePreviewMediaLoading}
              filePath={previewPath}
              workspaceId={selectedChangePreviewWorkspaceId}
              theme={changePreviewTheme}
              stickyContextModel={mediaStickyModel}
            />
          )}
        </div>
      </>
    );
  }

  if (!changePreview) {
    return null;
  }

  // 重型确认门与 plain 双栏由 DiffViewer 自己拥有（features/diff-viewer）；
  // 调用方只给内容与身份，不再各自判档或拼重型渲染。

  // 重型 plain 双栏由 DiffViewer 渲染（确认门之后），调用方不再拼 pane。

  return (
    <>
      {validationBanner}
      <div
        ref={setPreviewShellRef}
        className="adl-tool-editor adl-tool-editor--changes"
        data-testid="changes-preview-shell"
      >
        {changePreviewCategory === 'markdown' && previewEnabled ? (
          <div
            ref={setMarkdownSurfaceRef}
            className="adl-tool-editor__surface adl-tool-editor__surface--preview"
          >
            {markdownStickyModel ? (
              <StickyContext
                data-testid="changes-preview-sticky-context"
                model={markdownStickyModel}
              />
            ) : null}
            <LazyMarkdownPreviewWrapper
              content={previewContent}
              linkHandlers={markdownLinkHandlers}
              resolveEmbedSrc={resolveEmbedSrc}
            />
            {/* 不渲染落点高亮覆盖层：变更面板无检索模式，大纲导航按设计只定位不闪烁 */}
          </div>
        ) : previewEnabled ? (
          <div className="adl-tool-editor__surface">
            {stickyContextModel ? (
              <StickyContext
                data-testid="changes-preview-sticky-context"
                model={stickyContextModel}
              />
            ) : null}
            <Suspense fallback={<ChunkLoadingFallback />}>
              <CodeEditor
                value={previewContent}
                language={changePreviewLanguage}
                theme={changePreviewTheme}
                readOnly={true}
                lineNumbers={lineNumbersEnabled}
                wordWrap={wordWrapEnabled}
                onMount={handleEditorMount}
              />
            </Suspense>
          </div>
        ) : (
          <div className="adl-tool-editor__surface">
            {stickyContextModel ? (
              <StickyContext data-testid="changes-sticky-context" model={stickyContextModel} />
            ) : null}
            <Suspense fallback={<ChunkLoadingFallback />}>
              <DiffViewer
                original={changePreview.baseContent}
                modified={editedContent}
                language={changePreviewLanguage}
                theme={changePreviewTheme}
                locale={changePreviewLocale}
                sideBySide={diffSideBySide}
                collapseUnchanged={collapseUnchanged}
                readOnly={deletedChange}
                lineNumbers={lineNumbersEnabled}
                wordWrap={wordWrapEnabled}
                fileKey={changePreview.path}
                workspaceId={selectedChangePreviewWorkspaceId}
                onMount={handleEditorMount}
                onChange={handleDiffChange}
                extensions={diffExtensions}
              />
            </Suspense>
          </div>
        )}
      </div>
    </>
  );
});

export { DiffEditorSection };
