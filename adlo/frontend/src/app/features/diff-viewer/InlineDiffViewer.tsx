import { memo, useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react';
import { EditorState, ChangeSet, Compartment } from '@codemirror/state';
import type { Extension } from '@codemirror/state';
import { EditorView, lineNumbers } from '@codemirror/view';
import {
  unifiedMergeView,
  uncollapseUnchanged,
  getOriginalDoc,
  originalDocChangeEffect,
} from '@codemirror/merge';
import { createFoldGutterExtension } from '../editor/cmFoldGutter';
import { FoldTooltipOverlay } from '../editor/FoldTooltipOverlay';
import { useFoldMarkerAutoHide } from '../editor/useFoldMarkerAutoHide';
import { formatT } from '@app/i18n/formatT';
import { createEditorRef } from '../editor/editorAdapters';
import type { DiffEditorRef, EditorRef } from '@stores/types';
import type { PreviewDiffCollapsedRange } from './changePreviewDiffRanges';
import {
  getLanguageExtension,
  getLanguageExtensionSync,
  languageSupportsFolding,
} from '../editor/cmLanguages';
import {
  buildSharedExtensions,
  lineNumbersCompartment,
  wordWrapCompartment,
  foldGutterCompartment,
  languageCompartment,
  readOnlyCompartment,
  COLLAPSE_UNCHANGED_CONFIG,
} from './sharedExtensions';
import { buildCollapsedUnchangedRanges, getMergeChunks } from './diffViewerUtils';
import { normalizeEditorDocText } from './editorDocSync';
import { profileDiffCost, classifyDiffTier } from './diffCostTier';
import { useTCopy } from '@app/i18n/useTCopy';
import { cn } from '@/lib/utils';

// 差异合并配置（高亮 / 变更条 / 合并按钮 / 语法删除着色）可重配：切换文件跨
// light/degraded 档位时原位重配，不销毁重建编辑器。
const mergeViewCompartment = new Compartment();

function buildUnifiedMergeExtension({
  original,
  isHeavy,
  isDegraded,
  lineNumbersEnabled,
  readOnly,
  collapseUnchanged,
}: {
  original: string;
  isHeavy: boolean;
  isDegraded: boolean;
  lineNumbersEnabled: boolean;
  readOnly: boolean;
  collapseUnchanged: boolean;
}): Extension {
  return unifiedMergeView({
    original,
    highlightChanges: !isHeavy && !isDegraded,
    gutter: !isHeavy && lineNumbersEnabled,
    mergeControls: isHeavy && readOnly ? false : true,
    syntaxHighlightDeletions: !isHeavy,
    collapseUnchanged: collapseUnchanged ? COLLAPSE_UNCHANGED_CONFIG : undefined,
  });
}

export const InlineDiffViewer = memo(function InlineDiffViewer({
  original,
  modified,
  language,
  theme,
  locale: _locale,
  readOnly,
  lineNumbersEnabled,
  wordWrap,
  fileKey,
  collapseUnchanged,
  onMount,
  onChange,
  extraExtensions,
  onCollapsedUnchangedRangesChange,
}: {
  original: string;
  modified: string;
  language: string;
  theme: 'light' | 'dark';
  locale: string;
  readOnly: boolean;
  lineNumbersEnabled: boolean;
  wordWrap: boolean;
  fileKey?: string;
  collapseUnchanged: boolean;
  onMount?: (editor: DiffEditorRef | EditorRef) => void;
  onChange?: (value: string) => void;
  extraExtensions: Extension[];
  onCollapsedUnchangedRangesChange?: (ranges: PreviewDiffCollapsedRange[]) => void;
}) {
  const { t } = useTCopy();
  // 变更面板要求折叠箭头与 `…` 占位符使用浏览器原生 title；文案仍走 i18n。
  const foldTitles = useMemo(
    () => ({
      fold: (line: number) => formatT(t, 'changesCollapseToLine', { line }),
      unfold: (line: number) => formatT(t, 'changesExpandToLine', { line }),
    }),
    [t],
  );
  // 重型差异降级（方案A）：任一侧超限即重型（与确认门同阈值），挂载时关高开销选项。
  // 只读预览里 chunk 合并按钮（接受/拒绝）落不了盘，纯摆设，重型下一并关闭。
  const costTier = useMemo(
    () => classifyDiffTier(profileDiffCost(original, modified)),
    [original, modified],
  );
  const isHeavy = costTier === 'heavy';
  const isDegraded = costTier === 'degraded';
  const containerRef = useRef<HTMLDivElement | null>(null);
  const viewRef = useRef<EditorView | null>(null);
  const [editorView, setEditorView] = useState<EditorView | null>(null);
  const [loadedLangCache, setLoadedLangCache] = useState<{
    language: string;
    extensions: Extension[];
  } | null>(null);
  const activeLangExtensions = useMemo<Extension[]>(() => {
    if (isHeavy) {
      return [];
    }
    const cached = getLanguageExtensionSync(language);
    if (cached.length > 0) {
      return cached;
    }
    return loadedLangCache?.language === language ? loadedLangCache.extensions : [];
  }, [isHeavy, language, loadedLangCache]);
  const [editorReady, setEditorReady] = useState(false);
  const expandedCollapsedLinesRef = useRef<Set<number>>(new Set());
  const wrapperRef = useRef<HTMLDivElement | null>(null);
  const foldMarkerState = useFoldMarkerAutoHide(
    wrapperRef,
    fileKey ?? original + modified,
    editorView,
    // 事项1 根因：无语法加载器的语言（plaintext 等）无法产生折叠标记，
    // 重型/降级档也不值得轮询；跳过 forceParsing 轮询风暴。
    isHeavy || isDegraded || !languageSupportsFolding(language),
    foldTitles,
  );

  const onMountRef = useRef(onMount);
  onMountRef.current = onMount;
  const onChangeRef = useRef(onChange);
  onChangeRef.current = onChange;
  const onCollapsedRef = useRef(onCollapsedUnchangedRangesChange);
  onCollapsedRef.current = onCollapsedUnchangedRangesChange;
  const originalRef = useRef(original);
  originalRef.current = original;
  const fileKeyRef = useRef(fileKey);
  const readOnlyRef = useRef(readOnly);
  readOnlyRef.current = readOnly;
  const isHeavyRef = useRef(isHeavy);
  isHeavyRef.current = isHeavy;
  const isDegradedRef = useRef(isDegraded);
  isDegradedRef.current = isDegraded;
  const lineNumbersEnabledRef = useRef(lineNumbersEnabled);
  lineNumbersEnabledRef.current = lineNumbersEnabled;
  const wordWrapRef = useRef(wordWrap);
  wordWrapRef.current = wordWrap;
  const collapseUnchangedRef = useRef(collapseUnchanged);
  collapseUnchangedRef.current = collapseUnchanged;
  const languageRef = useRef(language);
  languageRef.current = language;
  const activeLangExtensionsRef = useRef(activeLangExtensions);
  activeLangExtensionsRef.current = activeLangExtensions;
  const appliedLanguageRef = useRef<string | null>(null);
  const appliedLangExtensionsRef = useRef<Extension[] | null>(null);
  const appliedReadOnlyRef = useRef<boolean | null>(null);
  const mergeConfigKey = `${isHeavy}|${isDegraded}|${lineNumbersEnabled}|${readOnly}|${collapseUnchanged}`;
  const appliedMergeConfigKeyRef = useRef<string | null>(null);
  const modifiedRef = useRef(modified);
  modifiedRef.current = modified;
  const programmaticSyncRef = useRef(false);

  // 先加载语言扩展，完成后才允许创建编辑器；重型直接 plaintext，不解析巨型文档。
  useEffect(() => {
    if (isHeavy) {
      setEditorReady(true);
      return;
    }
    let cancelled = false;
    getLanguageExtension(language)
      .then((exts) => {
        if (!cancelled) {
          setLoadedLangCache({ language, extensions: exts });
          setEditorReady(true);
        }
      })
      .catch((_err) => {
        /* language load failed: 不把失败语言写入缓存，回退到同步缓存/空扩展 */
        if (!cancelled) {
          setLoadedLangCache(null);
          setEditorReady(true);
        }
      });
    return () => {
      cancelled = true;
    };
  }, [language, isHeavy]);

  const cmPhrases = useMemo(
    () => ({
      unchangedLines: t.cmFoldNoChanges,
      restoreBlock: t.cmFoldRestore,
      accept: t.cmFoldAccept,
      reject: t.cmFoldReject,
      unfold: t.expand,
    }),
    [t],
  );

  // 扩展配置 - 语言 / 只读态 / 合并档位都走 compartment（切换文件或档位时原位重配，
  // 不重建视图）；原稿与修改稿文档也在挂载后原位同步，不把随文件变化的 prop 列为重建依赖。
  const staticExtensions = useMemo<Extension[]>(() => {
    const base = buildSharedExtensions(
      theme,
      false,
      lineNumbersEnabledRef.current,
      wordWrapRef.current,
      cmPhrases,
      [],
      foldTitles,
    );
    return [
      ...base,
      ...extraExtensions,
      EditorView.updateListener.of((update) => {
        if (update.docChanged && !programmaticSyncRef.current) {
          onChangeRef.current?.(update.state.doc.toString());
        }
        const onCollapsed = onCollapsedRef.current;
        if (!onCollapsed) {
          return;
        }
        const expandedLines = update.transactions
          .flatMap((transaction) => transaction.effects)
          .filter((effect) => effect.is(uncollapseUnchanged))
          .map((effect) => update.state.doc.lineAt(effect.value).number);
        if (expandedLines.length > 0) {
          expandedLines.forEach((line) => expandedCollapsedLinesRef.current.add(line));
        }
        if (!collapseUnchangedRef.current) {
          onCollapsed([]);
          return;
        }
        if (expandedLines.length > 0 || update.docChanged) {
          onCollapsed(
            buildCollapsedUnchangedRanges({
              chunks: getMergeChunks(update.state),
              doc: update.state.doc,
              expandedLines: expandedCollapsedLinesRef.current,
            }),
          );
        }
      }),
      mergeViewCompartment.of(
        buildUnifiedMergeExtension({
          original: normalizeEditorDocText(originalRef.current),
          isHeavy: isHeavyRef.current,
          isDegraded: isDegradedRef.current,
          lineNumbersEnabled: lineNumbersEnabledRef.current,
          readOnly: readOnlyRef.current,
          collapseUnchanged: collapseUnchangedRef.current,
        }),
      ),
    ];
  }, [theme, cmPhrases, foldTitles, extraExtensions]);

  // 只有在语言加载完成后才创建编辑器
  useEffect(() => {
    if (!editorReady || !containerRef.current) {
      return;
    }

    if (viewRef.current) {
      viewRef.current.destroy();
      viewRef.current = null;
    }

    containerRef.current.innerHTML = '';
    expandedCollapsedLinesRef.current = new Set();

    const state = EditorState.create({
      doc: normalizeEditorDocText(modifiedRef.current),
      extensions: staticExtensions,
    });

    const view = new EditorView({
      state,
      parent: containerRef.current,
    });
    const initialOriginal = normalizeEditorDocText(originalRef.current);
    const stateOriginal = getOriginalDoc(view.state).toString();
    if (stateOriginal !== initialOriginal) {
      view.dispatch({
        effects: originalDocChangeEffect(
          view.state,
          ChangeSet.of(
            { from: 0, to: stateOriginal.length, insert: initialOriginal },
            stateOriginal.length,
          ),
        ),
      });
    }
    const initialLangExtensions = activeLangExtensionsRef.current;
    view.dispatch({
      effects: [
        languageCompartment.reconfigure(initialLangExtensions),
        readOnlyCompartment.reconfigure(EditorState.readOnly.of(readOnlyRef.current)),
      ],
    });
    appliedLanguageRef.current = languageRef.current;
    appliedLangExtensionsRef.current = initialLangExtensions;
    appliedReadOnlyRef.current = readOnlyRef.current;
    appliedMergeConfigKeyRef.current = null;

    viewRef.current = view;
    setEditorView(view);

    if (onCollapsedRef.current) {
      onCollapsedRef.current(
        collapseUnchangedRef.current
          ? buildCollapsedUnchangedRanges({
              chunks: getMergeChunks(view.state),
              doc: view.state.doc,
            })
          : [],
      );
    }

    if (onMountRef.current) {
      onMountRef.current(createEditorRef(view));
    }

    return () => {
      if (viewRef.current) {
        viewRef.current.destroy();
        viewRef.current = null;
      }
      setEditorView(null);
      onCollapsedRef.current?.([]);
    };
  }, [editorReady, staticExtensions]);

  // 切换文件 / 外部正文更新 / 语言与只读态变化都在同一个 EditorView 上于布局阶段
  // 原位同步（绘制前提交）：不等异步语言包，先落新文档与当前可用语法扩展；语言包到达后
  // 再单独重配语法 compartment。避免旧文件内容在切换瞬间被绘出。
  useLayoutEffect(() => {
    const view = viewRef.current;
    if (!view) {
      return;
    }
    const nextOriginal = normalizeEditorDocText(original);
    const nextModified = normalizeEditorDocText(modified);
    const currentOriginal = getOriginalDoc(view.state).toString();
    const currentModified = view.state.doc.toString();
    const originalChanged = currentOriginal !== nextOriginal;
    const modifiedChanged = currentModified !== nextModified;
    const appliedExtensions = appliedLangExtensionsRef.current;
    const extensionsChanged =
      appliedExtensions === null ||
      appliedExtensions.length !== activeLangExtensions.length ||
      appliedExtensions.some((extension, index) => extension !== activeLangExtensions[index]);
    const languageChanged = appliedLanguageRef.current !== language || extensionsChanged;
    const readOnlyChanged = appliedReadOnlyRef.current !== readOnly;
    const mergeConfigChanged = appliedMergeConfigKeyRef.current !== mergeConfigKey;
    const fileChanged = fileKeyRef.current !== fileKey;
    const needsMergeReconfigure =
      mergeConfigChanged || originalChanged || modifiedChanged || fileChanged;
    if (fileChanged) {
      fileKeyRef.current = fileKey;
    }
    if (!needsMergeReconfigure && !languageChanged && !readOnlyChanged) {
      return;
    }
    if (needsMergeReconfigure) {
      expandedCollapsedLinesRef.current = new Set();
    }
    const effects = [];
    if (originalChanged) {
      effects.push(
        originalDocChangeEffect(
          view.state,
          ChangeSet.of(
            { from: 0, to: currentOriginal.length, insert: nextOriginal },
            currentOriginal.length,
          ),
        ),
      );
    }
    if (languageChanged) {
      effects.push(languageCompartment.reconfigure(activeLangExtensions));
    }
    if (readOnlyChanged) {
      effects.push(readOnlyCompartment.reconfigure(EditorState.readOnly.of(readOnly)));
    }
    if (modifiedChanged || effects.length > 0) {
      programmaticSyncRef.current = true;
      try {
        view.dispatch({
          ...(modifiedChanged
            ? { changes: { from: 0, to: currentModified.length, insert: nextModified } }
            : {}),
          effects,
        });
      } finally {
        programmaticSyncRef.current = false;
      }
    }
    if (needsMergeReconfigure) {
      // 文档与原稿更新完成后再重配 unifiedMergeView：此时 ChunkField 已是新 chunks，
      // CollapsedRanges 初始化可直接按新 chunks 重建折叠区，同时保持同一 EditorView。
      view.dispatch({
        effects: mergeViewCompartment.reconfigure(
          buildUnifiedMergeExtension({
            original: nextOriginal,
            isHeavy,
            isDegraded,
            lineNumbersEnabled,
            readOnly,
            collapseUnchanged,
          }),
        ),
      });
    }
    appliedLanguageRef.current = language;
    appliedLangExtensionsRef.current = activeLangExtensions;
    appliedReadOnlyRef.current = readOnly;
    appliedMergeConfigKeyRef.current = mergeConfigKey;
    if (fileChanged) {
      view.scrollDOM.scrollTop = 0;
    }
    if (onCollapsedRef.current) {
      onCollapsedRef.current(
        collapseUnchanged
          ? buildCollapsedUnchangedRanges({
              chunks: getMergeChunks(view.state),
              doc: view.state.doc,
              expandedLines: expandedCollapsedLinesRef.current,
            })
          : [],
      );
    }
  }, [
    original,
    modified,
    fileKey,
    language,
    activeLangExtensions,
    readOnly,
    collapseUnchanged,
    isHeavy,
    isDegraded,
    lineNumbersEnabled,
    mergeConfigKey,
    editorView,
  ]);

  useEffect(() => {
    const view = viewRef.current;
    if (!view) {
      return;
    }
    view.dispatch({
      effects: [
        lineNumbersCompartment.reconfigure(lineNumbersEnabled ? lineNumbers() : []),
        foldGutterCompartment.reconfigure(
          lineNumbersEnabled ? createFoldGutterExtension(foldTitles) : [],
        ),
        wordWrapCompartment.reconfigure(wordWrap ? EditorView.lineWrapping : []),
      ],
    });
    view.requestMeasure();
  }, [lineNumbersEnabled, wordWrap, foldTitles]);

  // 容器尺寸变化（窗口最大化/还原、面板拖拽）后重测量（方案A）：
  // 此前只在挂载与行号/换行切换时 requestMeasure，陈旧尺寸导致
  // "最大化仍按小尺寸渲染 / 还原被裁剪"，数秒后才被附带事务纠正。
  // rAF 节流：拖拽中 RO 高频触发，逐帧重测会把缩放拖成幻灯片。
  const measureRafRef = useRef(0);
  useEffect(() => {
    const el = wrapperRef.current;
    if (!el || typeof ResizeObserver === 'undefined') {
      return;
    }
    const observer = new ResizeObserver(() => {
      if (typeof requestAnimationFrame === 'undefined') {
        viewRef.current?.requestMeasure();
        return;
      }
      cancelAnimationFrame(measureRafRef.current);
      measureRafRef.current = requestAnimationFrame(() => {
        viewRef.current?.requestMeasure();
      });
    });
    observer.observe(el);
    return () => {
      observer.disconnect();
      if (typeof cancelAnimationFrame !== 'undefined') {
        cancelAnimationFrame(measureRafRef.current);
      }
    };
  }, [editorView]);

  return (
    <div
      ref={wrapperRef}
      className={cn(
        'adl-cm-diff-viewer-wrapper',
        wordWrap ? 'adl-cm-word-wrap' : 'adl-cm-no-word-wrap',
        !lineNumbersEnabled && 'adl-cm-no-gutters',
      )}
      data-fold-marker-state={foldMarkerState}
      style={{ position: 'relative', width: '100%', height: '100%' }}
    >
      <div
        ref={containerRef}
        className="adl-cm-diff-viewer adl-cm-diff-viewer--inline"
        data-dl-lang={language}
        data-dl-exts={activeLangExtensions.length}
      />
      <FoldTooltipOverlay view={editorView} nativeTitles />
    </div>
  );
});
