import { memo, useCallback, useEffect, useMemo, useRef, useState } from 'react';
import type { Extension } from '@codemirror/state';
import { EditorView, lineNumbers } from '@codemirror/view';
import { MergeView, uncollapseUnchanged } from '@codemirror/merge';
import { forceParsing } from '@codemirror/language';
import { createFoldGutterExtension } from '../editor/cmFoldGutter';
import { FoldTooltipOverlay } from '../editor/FoldTooltipOverlay';
import { useFoldMarkerAutoHide } from '../editor/useFoldMarkerAutoHide';
import { formatT } from '@app/i18n/formatT';
import { createDiffEditorRef } from '../editor/editorAdapters';
import type { DiffEditorRef, EditorRef } from '@stores/types';
import type { PreviewDiffCollapsedRange } from './changePreviewDiffRanges';
import {
  getLanguageExtension,
  getLanguageExtensionSync,
  languageSupportsFolding,
} from '../editor/cmLanguages';
import { profileDiffCost, classifyDiffTier } from './diffCostTier';
import {
  buildSharedExtensions,
  lineNumbersCompartment,
  wordWrapCompartment,
  foldGutterCompartment,
  COLLAPSE_UNCHANGED_CONFIG,
} from './sharedExtensions';
import { buildCollapsedUnchangedRanges, getMergeChunks } from './diffViewerUtils';
import { normalizeEditorDocText } from './editorDocSync';
import { createScrollSync } from './scrollSync';
import { setupDiffResizer } from './useDiffResizer';
import { useTCopy } from '@app/i18n/useTCopy';
import { cn } from '@/lib/utils';

export const SideBySideDiffViewer = memo(function SideBySideDiffViewer({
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
  // 重型差异降级（方案A）：任一侧超限即重型（与确认门同阈值），双 pane 双倍成本。
  // 事项1：分档同时覆盖"体积不大但行数极多"的降级场景。
  const costTier = useMemo(
    () => classifyDiffTier(profileDiffCost(original, modified)),
    [original, modified],
  );
  const isHeavy = costTier === 'heavy';
  const isDegraded = costTier === 'degraded';
  const containerRef = useRef<HTMLDivElement | null>(null);
  const mergeViewRef = useRef<MergeView | null>(null);
  const [editorViewA, setEditorViewA] = useState<EditorView | null>(null);
  const [editorViewB, setEditorViewB] = useState<EditorView | null>(null);
  const expandedCollapsedLinesRef = useRef<Set<number>>(new Set());
  const wrapperRef = useRef<HTMLDivElement | null>(null);
  const foldMarkerState = useFoldMarkerAutoHide(
    wrapperRef,
    fileKey ?? original + modified,
    editorViewA || editorViewB,
    // 事项1 根因：plaintext / 无语法加载器的语言无法产生折叠标记，
    // 重型与降级档也不值得为折叠标记轮询；跳过 forceParsing 轮询风暴。
    isHeavy || isDegraded || !languageSupportsFolding(language),
    foldTitles,
  );
  const [langExtensions, setLangExtensions] = useState<Extension[]>(() =>
    isHeavy ? [] : getLanguageExtensionSync(language),
  );
  const [editorReady, setEditorReady] = useState(false);

  const onMountRef = useRef(onMount);
  onMountRef.current = onMount;
  const onChangeRef = useRef(onChange);
  onChangeRef.current = onChange;
  const onCollapsedRef = useRef(onCollapsedUnchangedRangesChange);
  onCollapsedRef.current = onCollapsedUnchangedRangesChange;
  const modifiedRef = useRef(modified);
  modifiedRef.current = modified;
  const programmaticSyncRef = useRef(false);

  // 先加载语言扩展，完成后才允许创建编辑器；重型直接 plaintext，不解析巨型文档。
  useEffect(() => {
    if (isHeavy) {
      setLangExtensions([]);
      setEditorReady(true);
      return;
    }
    let cancelled = false;
    getLanguageExtension(language)
      .then((exts) => {
        if (!cancelled) {
          setLangExtensions(exts);
          setEditorReady(true);
        }
      })
      .catch((_err) => {
        /* language load failed */
        setEditorReady(true);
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

  // 扩展配置 - 语言扩展直接包含在内；重型传空（plaintext，见上）。
  // 原稿（左/旧）恒只读；修改稿（右/新）跟随 readOnly，编辑模式下可改当前文件。
  const sharedExtsOriginal = useMemo(
    () =>
      buildSharedExtensions(
        language,
        theme,
        true,
        lineNumbersEnabled,
        wordWrap,
        cmPhrases,
        isHeavy ? [] : langExtensions,
        foldTitles,
      ),
    [language, theme, lineNumbersEnabled, wordWrap, cmPhrases, foldTitles, isHeavy, langExtensions],
  );
  const sharedExtsModified = useMemo(
    () =>
      buildSharedExtensions(
        language,
        theme,
        readOnly,
        lineNumbersEnabled,
        wordWrap,
        cmPhrases,
        isHeavy ? [] : langExtensions,
        foldTitles,
      ),
    [
      language,
      theme,
      readOnly,
      lineNumbersEnabled,
      wordWrap,
      cmPhrases,
      foldTitles,
      isHeavy,
      langExtensions,
    ],
  );

  const emitCollapsedUnchangedRanges = useCallback(
    (view: EditorView) => {
      if (!onCollapsedUnchangedRangesChange) {
        return;
      }
      if (!collapseUnchanged) {
        onCollapsedUnchangedRangesChange([]);
        return;
      }
      const ranges = buildCollapsedUnchangedRanges({
        chunks: getMergeChunks(view.state),
        doc: view.state.doc,
        expandedLines: expandedCollapsedLinesRef.current,
      });
      onCollapsedUnchangedRangesChange(ranges);
    },
    [collapseUnchanged, onCollapsedUnchangedRangesChange],
  );

  // 只有在语言加载完成后才创建编辑器
  useEffect(() => {
    if (!editorReady || !containerRef.current) {
      return;
    }

    if (mergeViewRef.current) {
      mergeViewRef.current.destroy();
      mergeViewRef.current = null;
    }

    expandedCollapsedLinesRef.current = new Set();

    const aExts: Extension[] = [...sharedExtsOriginal];
    const bExts: Extension[] = [
      ...sharedExtsModified,
      ...extraExtensions,
      EditorView.updateListener.of((update) => {
        if (update.docChanged && !programmaticSyncRef.current) {
          onChangeRef.current?.(update.state.doc.toString());
        }
        const expandedLines = update.transactions
          .flatMap((transaction) => transaction.effects)
          .filter((effect) => effect.is(uncollapseUnchanged))
          .map((effect) => update.state.doc.lineAt(effect.value).number);
        if (expandedLines.length > 0) {
          expandedLines.forEach((line) => expandedCollapsedLinesRef.current.add(line));
        }
        if (expandedLines.length > 0 || update.docChanged) {
          emitCollapsedUnchangedRanges(update.view);
        }
      }),
    ];

    const mv = new MergeView({
      a: { doc: original, extensions: aExts },
      b: { doc: modifiedRef.current, extensions: bExts },
      parent: containerRef.current,
      collapseUnchanged: collapseUnchanged ? COLLAPSE_UNCHANGED_CONFIG : undefined,
      // 关闭「行号」时 merge 变更条 gutter 也必须一并消失（见 cm-overrides.css 同名注释）。
      gutter: !isHeavy && lineNumbersEnabled,
      highlightChanges: !isHeavy && !isDegraded,
    });

    const scrollSync = createScrollSync(mv.a.scrollDOM, mv.b.scrollDOM);
    scrollSync.attach();

    const resizerCleanup = setupDiffResizer(mv);

    mergeViewRef.current = mv;
    setEditorViewA(mv.a);
    setEditorViewB(mv.b);
    emitCollapsedUnchangedRanges(mv.b);

    if (onMountRef.current) {
      onMountRef.current(createDiffEditorRef(mv));
    }

    return () => {
      scrollSync.detach();
      resizerCleanup();
      if (mergeViewRef.current) {
        mergeViewRef.current.destroy();
        mergeViewRef.current = null;
      }
      setEditorViewA(null);
      setEditorViewB(null);
      onCollapsedRef.current?.([]);
    };
  }, [
    editorReady,
    language,
    original,
    sharedExtsOriginal,
    sharedExtsModified,
    extraExtensions,
    collapseUnchanged,
    emitCollapsedUnchangedRanges,
    // isHeavy 经 sharedExts 间接覆盖，此处显式声明以满足 exhaustive-deps
    // （重型↔普通切换必须重建 MergeView，否则新旧选项混用）。
    isHeavy,
    isDegraded,
    // merge gutter 是构造期选项：行号开关切换必须重建 MergeView。
    lineNumbersEnabled,
  ]);

  // 同一文件的外部正文更新优先原位同步进修改侧；切换文件仍按原稿/扩展变化重建视图。
  useEffect(() => {
    const mv = mergeViewRef.current;
    if (!mv) {
      return;
    }
    const normalized = normalizeEditorDocText(modified);
    if (mv.b.state.doc.toString() === normalized) {
      return;
    }
    programmaticSyncRef.current = true;
    try {
      mv.b.dispatch({
        changes: { from: 0, to: mv.b.state.doc.length, insert: normalized },
      });
    } finally {
      programmaticSyncRef.current = false;
    }
  }, [modified]);

  useEffect(() => {
    const mv = mergeViewRef.current;
    if (!mv) {
      return;
    }
    const reconfigure = (view: EditorView | null) => {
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
    };
    reconfigure(mv.a);
    reconfigure(mv.b);
    mv.a.requestMeasure();
    mv.b.requestMeasure();
  }, [lineNumbersEnabled, wordWrap, foldTitles]);

  // Also force-parse syntax tree and reconfigure fold gutter for the right panel (view B).
  // (view A is handled by useFoldMarkerAutoHide's internal poll loop.)
  // 重型与降级档跳过：plaintext 下无解析器，且整篇 forceParsing（2000ms 预算）本身即主线程块。
  useEffect(() => {
    if (!editorViewB || isHeavy || isDegraded) {
      return;
    }
    let cancelled = false;
    const duration = editorViewB.state.doc.length;
    Promise.resolve(forceParsing(editorViewB, duration, 2000)).then(() => {
      if (cancelled) {
        return;
      }
      editorViewB.dispatch({
        effects: [
          foldGutterCompartment.reconfigure(
            lineNumbersEnabled ? createFoldGutterExtension(foldTitles) : [],
          ),
        ],
      });
      editorViewB.requestMeasure();
    });
    return () => {
      cancelled = true;
    };
  }, [editorViewB, lineNumbersEnabled, isHeavy, isDegraded, foldTitles]);

  // 容器尺寸变化（窗口最大化/还原、面板拖拽）后重测量（方案A，同 inline 理由）。
  // rAF 节流：拖拽中 RO 高频触发，逐帧重测会把缩放拖成幻灯片。
  const measureRafRef = useRef(0);
  useEffect(() => {
    const el = wrapperRef.current;
    if (!el || typeof ResizeObserver === 'undefined') {
      return;
    }
    const observer = new ResizeObserver(() => {
      if (typeof requestAnimationFrame === 'undefined') {
        mergeViewRef.current?.a.requestMeasure();
        mergeViewRef.current?.b.requestMeasure();
        return;
      }
      cancelAnimationFrame(measureRafRef.current);
      measureRafRef.current = requestAnimationFrame(() => {
        mergeViewRef.current?.a.requestMeasure();
        mergeViewRef.current?.b.requestMeasure();
      });
    });
    observer.observe(el);
    return () => {
      observer.disconnect();
      if (typeof cancelAnimationFrame !== 'undefined') {
        cancelAnimationFrame(measureRafRef.current);
      }
    };
  }, [editorViewA, editorViewB]);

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
        className="adl-cm-diff-viewer adl-cm-diff-viewer--side-by-side"
        data-dl-lang={language}
        data-dl-exts={langExtensions.length}
      />
      <FoldTooltipOverlay view={editorViewA} nativeTitles />
      <FoldTooltipOverlay view={editorViewB} nativeTitles />
    </div>
  );
});
