import React, { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import type { WorkspaceTreeNode } from '@adlo/kernel';
import { FileIcon } from '@shared/file-icon';
import {
  IconAlertCircle,
  IconCheck,
  IconChevronDown,
  IconChevronRight,
  IconFoldVertical,
  IconRefreshCw,
  IconUnfoldVertical,
} from '@icons';
import { Spinner } from '@components/Spinner';
import { TooltipSimple } from '@components/Tooltip';
import { CustomScrollArea } from '@features/file-tree/CustomScrollArea';
import { useDelayedLoadingVisible } from '@features/preview/useDelayedLoadingVisible';
import {
  ignoreCheckStateOf,
  toggleIgnoredPath,
  type IgnoreCheckState,
} from '../../../shared/ipc/searchIgnore';

interface SearchIgnoreTreeProps {
  // 注：无 workspaceId prop——调用方按工作区 `key` 重挂载（state/滚动全重置），
  // 组件内部不再跟踪工作区身份（事项 F14）。
  nodes: WorkspaceTreeNode[];
  /** 该工作区的手动忽略名单（store 快照） */
  ignoredPaths: string[];
  onChange: (next: string[]) => void;
  expandLabel: string;
  collapseLabel: string;
  rowExpandLabel?: string;
  rowCollapseLabel?: string;
  checkLabel: (name: string) => string;
  emptyHint: string;
  /** 工具栏右侧扩展（调用方传入：检索设置里放 gitignore 开关 + 说明入口） */
  toolbarExtra?: React.ReactNode;
  /**
   * 已加载直接子项的目录集合（根目录不算节点）。
   * 缺省视为全部目录均已加载（静态调用/测试）；传入后展开未加载目录才触发 onLoadDir。
   */
  loadedDirs?: Readonly<Record<string, true>>;
  /** 正在加载直接子项的目录集合（行内 Spinner）。 */
  loadingDirs?: Readonly<Record<string, boolean | undefined>>;
  /** 目录加载错误映射（行内错误标记 + 重试）。 */
  errorDirs?: Readonly<Record<string, string | undefined>>;
  /** 按需加载目录直接子项（展开未加载目录 / 展开全部第一层 / 重试时调用）。 */
  onLoadDir?: (path: string) => void;
  /** 根目录尚未加载（打开设置时首次请求）。 */
  rootLoading?: boolean;
  rootError?: string;
  onRetryRoot?: () => void;
  loadingLabel?: string;
  retryLabel?: string;
}

type CheckState = IgnoreCheckState;

/** 与文件树同层级缩进：每层 14px（文件树 `--adl-tree-indent: (depth-1)*14`，此处 depth 从 0 起）。 */
const INDENT_PER_LEVEL = 14;
/**
 * 虚拟化行高（固定值）：行内容单行不换行（勾选 14px / chevron 18px / 图标 16px
 * 均 ≤ 24px 内容区）+ 上下 padding 各 2px = 28px。改行样式时必须同步改这里，
 * 否则虚拟占位与真实行错位。
 */
const ROW_HEIGHT = 28;
/** 可视窗口上下各多渲染的行数（快速滚动不露白） */
const OVERSCAN_ROWS = 12;

/** 在树中找到某路径的节点（含其子树）。 */
function findNode(nodes: WorkspaceTreeNode[], path: string): WorkspaceTreeNode | undefined {
  for (const node of nodes) {
    if (node.path === path) {
      return node;
    }
    const found = findNode(node.children, path);
    if (found) {
      return found;
    }
  }
  return undefined;
}

/**
 * 取消勾选"仅被祖先覆盖"的路径：把最近的显式祖先条目展开为兄弟条目，
 * 唯独留下目标路径不被忽略（其余兄弟仍保持忽略）。例如忽略名单为 ['a']，
 * 取消勾选 a/b/c.md 后，a 被替换为 a 下除 b 链之外的兄弟 + b 下除 c 链之外的兄弟……
 * 递归到底，目标文件最终处于未忽略态。
 */
function expandAncestorForUncheck(
  roots: WorkspaceTreeNode[],
  target: string,
  ignored: string[],
): string[] {
  const normalizedTarget = target.replace(/\\/g, '/');
  // 条目归一化后再比较（store 写入时已归一，但防御性统一处理尾斜杠/`\`，
  // 否则最近祖先判定失效会回退到追加冗余条目，事项 F8）。
  const normalizedIgnored = ignored.map((ig) => ig.replace(/\\/g, '/').replace(/\/+$/, ''));
  // 最近的显式祖先（含自身精确条目时调用方不会走到这里）。
  let ancestor: string | undefined;
  for (const ig of normalizedIgnored) {
    if (!ig) {
      continue;
    }
    if (normalizedTarget === ig || normalizedTarget.startsWith(`${ig}/`)) {
      if (ancestor === undefined || ig.length > ancestor.length) {
        ancestor = ig;
      }
    }
  }
  if (ancestor === undefined) {
    return toggleIgnoredPath(target, ignored);
  }
  const ancestorNode = findNode(roots, ancestor);
  if (!ancestorNode) {
    return toggleIgnoredPath(target, ignored);
  }
  const rest = ignored.filter((ig) => {
    const n = ig.replace(/\\/g, '/').replace(/\/+$/, '');
    return n !== ancestor && !n.startsWith(`${ancestor}/`);
  });
  const expanded: string[] = [];
  const walk = (dir: WorkspaceTreeNode) => {
    for (const child of dir.children) {
      if (normalizedTarget === child.path) {
        continue;
      }
      if (normalizedTarget.startsWith(`${child.path}/`)) {
        if (child.kind === 'directory') {
          walk(child);
        }
        continue;
      }
      expanded.push(child.path);
    }
  };
  walk(ancestorNode);
  return [...rest, ...expanded];
}

interface IgnoreCheckProps {
  state: CheckState;
  label: string;
  onToggle: () => void;
}

/**
 * 最左侧独立列的勾选框（需求：统一在最左侧成一列，不跟在节点名前）。
 * `role=checkbox` 承载——点击 stopPropagation 不触发行的展开/打开，
 * 键盘（Enter/Space）同样可达；`aria-checked="mixed"` 对应半选小圆点。
 */
const IgnoreCheck = React.memo(function IgnoreCheck({ state, label, onToggle }: IgnoreCheckProps) {
  const checkClass = state === 'checked' ? ' is-checked' : state === 'partial' ? ' is-partial' : '';
  return (
    <span
      className={`adl-search-ignore__check${checkClass}`}
      role="checkbox"
      aria-checked={state === 'partial' ? 'mixed' : state === 'checked' ? 'true' : 'false'}
      aria-label={label}
      tabIndex={0}
      onClick={(event) => {
        event.stopPropagation();
        onToggle();
      }}
      onKeyDown={(event) => {
        if (event.key === ' ' || event.key === 'Enter') {
          event.preventDefault();
          event.stopPropagation();
          onToggle();
        }
      }}
    >
      {state === 'checked' ? <IconCheck size={12} decorative /> : null}
    </span>
  );
});

interface IgnoreTreeNodeProps {
  node: WorkspaceTreeNode;
  depth: number;
  state: CheckState;
  expanded: boolean;
  expandLabel: string;
  collapseLabel: string;
  checkAriaLabel: string;
  loading: boolean;
  loadError: string | undefined;
  retryLabel: string;
  onToggleDir: (path: string) => void;
  onRetryLoad: (path: string) => void;
  onToggleCheck: (path: string) => void;
  /** 该行 chevron 是否高亮（悬停祖先链传递，见 `hoveredPath`） */
  toggleHighlighted: boolean;
  onHover: (path: string | null) => void;
  /** 平铺后的兄弟序号（虚拟化后层级改由 aria-level/setsize/posinset 表达） */
  posInSet: number;
  setSize: number;
}

/**
 * 自定义行（不用 TreeNodeRow）：文件树的行类是 full-bleed 设计
 * （`width: calc(100% + offset)` + 负 margin，专为无边框面板准备），
 * 在弹窗边框容器里会左右溢出；且 TreeNodeRow 的 DOM 顺序固定 chevron 在前，
 * 勾选框做不到"最左侧独立列"。此处视觉 token 与文件树对齐
 * （24px 行高、hover 色、12px chevron、16px FileIcon），布局自有。
 */
const IgnoreTreeNode = React.memo(function IgnoreTreeNode({
  node,
  depth,
  state,
  expanded,
  expandLabel,
  collapseLabel,
  checkAriaLabel,
  loading,
  loadError,
  retryLabel,
  onToggleDir,
  onRetryLoad,
  onToggleCheck,
  toggleHighlighted,
  onHover,
  posInSet,
  setSize,
}: IgnoreTreeNodeProps) {
  const isDir = node.kind === 'directory';
  // 与文件树一致：加载指示延迟 150ms 显现、显示后至少停留 300ms，避免快目录闪烁。
  const showLoading = useDelayedLoadingVisible(isDir && loading);
  const visibleLoadError = showLoading ? undefined : loadError;
  const handleToggleDir = useCallback(() => onToggleDir(node.path), [onToggleDir, node.path]);
  const handleToggleCheck = useCallback(() => onToggleCheck(node.path), [onToggleCheck, node.path]);
  const handleRetryLoad = useCallback(
    (event: React.MouseEvent) => {
      event.stopPropagation();
      onRetryLoad(node.path);
    },
    [onRetryLoad, node.path],
  );
  // 目录行点击 = 展开/折叠（与文件树同行为），勾选走行首 checkbox；
  // 文件行点击 = 勾选切换。
  const handleActivate = useCallback(() => {
    if (isDir) {
      onToggleDir(node.path);
    } else {
      onToggleCheck(node.path);
    }
  }, [isDir, onToggleDir, onToggleCheck, node.path]);

  const handleMouseEnter = useCallback(() => onHover(node.path), [onHover, node.path]);
  const handleMouseLeave = useCallback(() => onHover(null), [onHover]);

  return (
    <li
      className="adl-search-ignore__item"
      role="treeitem"
      aria-level={depth + 1}
      aria-setsize={setSize}
      aria-posinset={posInSet}
      aria-expanded={isDir ? (expanded ? 'true' : 'false') : undefined}
      data-path={node.path}
    >
      <div
        className="adl-search-ignore__row"
        onMouseEnter={handleMouseEnter}
        onMouseLeave={handleMouseLeave}
      >
        <IgnoreCheck state={state} label={checkAriaLabel} onToggle={handleToggleCheck} />
        {/* 勾选框是固定 gutter（不随深度缩进，纵向成一列）；
            只有树内容按深度缩进 */}
        <div
          className="adl-search-ignore__row-body"
          style={{ paddingLeft: depth * INDENT_PER_LEVEL }}
        >
          {isDir ? (
            <button
              type="button"
              className={`adl-search-ignore__toggle${toggleHighlighted ? ' is-highlighted' : ''}`}
              onClick={handleToggleDir}
              aria-label={expandLabel}
              title={expanded ? collapseLabel : expandLabel}
              aria-expanded={expanded ? 'true' : 'false'}
              aria-busy={showLoading || undefined}
              tabIndex={-1}
            >
              {showLoading ? (
                <Spinner size="sm" speed="fast" />
              ) : expanded ? (
                <IconChevronDown size={12} decorative />
              ) : (
                <IconChevronRight size={12} decorative />
              )}
            </button>
          ) : (
            <span className="adl-search-ignore__toggle" aria-hidden="true" />
          )}
          <button
            type="button"
            className="adl-search-ignore__label"
            title={node.path}
            onClick={handleActivate}
          >
            {isDir ? null : (
              <span className="adl-search-ignore__file-icon" aria-hidden="true">
                <FileIcon fileName={node.name} size={16} />
              </span>
            )}
            <span className="adl-search-ignore__label-text">{node.name}</span>
          </button>
          {visibleLoadError ? (
            <button
              type="button"
              className="adl-search-ignore__retry"
              title={visibleLoadError}
              aria-label={retryLabel}
              onClick={handleRetryLoad}
            >
              <IconAlertCircle size={12} decorative />
            </button>
          ) : null}
        </div>
      </div>
    </li>
  );
});

interface FlatRow {
  node: WorkspaceTreeNode;
  depth: number;
  posInSet: number;
  setSize: number;
}

const SearchIgnoreTree = React.memo(function SearchIgnoreTree({
  nodes,
  ignoredPaths,
  onChange,
  expandLabel,
  collapseLabel,
  rowExpandLabel,
  rowCollapseLabel,
  checkLabel,
  emptyHint,
  toolbarExtra,
  loadedDirs,
  loadingDirs,
  errorDirs,
  onLoadDir,
  rootLoading = false,
  rootError,
  onRetryRoot,
  loadingLabel = 'Loading',
  retryLabel = 'Retry',
}: SearchIgnoreTreeProps) {
  // 白名单式展开：默认全部折叠。调用方按工作区 `key` 重挂载（state 全重置），
  // 故此处无需工作区切换 effect（事项 F14 去冗余；滚动复位由重挂载天然完成）。
  const [expanded, setExpanded] = useState<Set<string>>(() => new Set());
  // 当前悬停的行：其自身 + 所有后代行的 chevron 同步高亮（高亮传递）。
  const [hoveredPath, setHoveredPath] = useState<string | null>(null);
  const scrollElRef = useRef<HTMLDivElement | null>(null);
  const scrollRafRef = useRef(0);
  // 虚拟化视口（可视区 scrollTop + 高度），滚动/resize 时经 rAF 节流更新。
  const [viewport, setViewport] = useState({ top: 0, height: 360 });

  // 容器尺寸变化（弹窗/面板 resize）即刷新视口高度，否则窗口行数算少。
  useEffect(() => {
    const el = scrollElRef.current;
    if (!el || typeof ResizeObserver === 'undefined') {
      return;
    }
    const update = () =>
      setViewport((prev) =>
        prev.height === el.clientHeight && prev.top === el.scrollTop
          ? prev
          : { top: el.scrollTop, height: el.clientHeight },
      );
    update();
    const observer = new ResizeObserver(update);
    observer.observe(el);
    return () => observer.disconnect();
  }, []);

  const handleScroll = useCallback(() => {
    const el = scrollElRef.current;
    if (!el) {
      return;
    }
    window.cancelAnimationFrame(scrollRafRef.current);
    scrollRafRef.current = window.requestAnimationFrame(() => {
      setViewport((prev) =>
        prev.top === el.scrollTop && prev.height === el.clientHeight
          ? prev
          : { top: el.scrollTop, height: el.clientHeight },
      );
    });
  }, []);

  useEffect(() => () => window.cancelAnimationFrame(scrollRafRef.current), []);

  // 懒加载语义：只展开第一层目录（根的直接目录子节点）；展开全部仅加载这些
  // 顶层目录的直接子项，不递归加载/展开更深的层级。
  const topDirPaths = useMemo(
    () => nodes.filter((node) => node.kind === 'directory').map((node) => node.path),
    [nodes],
  );
  const isDirLoaded = useCallback(
    (path: string) => (loadedDirs === undefined ? true : loadedDirs[path] === true),
    [loadedDirs],
  );
  // 空树或顶层无目录时禁用切换按钮。
  const allExpanded = useMemo(
    () => topDirPaths.length > 0 && topDirPaths.every((p) => expanded.has(p)),
    [topDirPaths, expanded],
  );

  const handleToggleDir = useCallback(
    (path: string) => {
      const willExpand = !expanded.has(path);
      setExpanded((prev) => {
        const next = new Set(prev);
        if (next.has(path)) {
          next.delete(path);
        } else {
          next.add(path);
        }
        return next;
      });
      if (willExpand && !isDirLoaded(path)) {
        onLoadDir?.(path);
      }
    },
    [expanded, isDirLoaded, onLoadDir],
  );

  const handleRetryLoad = useCallback(
    (path: string) => {
      onLoadDir?.(path);
    },
    [onLoadDir],
  );

  const handleExpandAll = useCallback(() => {
    setExpanded((prev) => {
      const next = new Set(prev);
      for (const path of topDirPaths) {
        next.add(path);
      }
      return next;
    });
    // 仅请求已展开的顶层目录中尚未加载的（加载中由调用方去重）。
    for (const path of topDirPaths) {
      if (!isDirLoaded(path) && loadingDirs?.[path] !== true) {
        onLoadDir?.(path);
      }
    }
  }, [topDirPaths, isDirLoaded, loadingDirs, onLoadDir]);
  const handleCollapseAll = useCallback(() => {
    setExpanded(new Set());
  }, []);

  const handleHover = useCallback((path: string | null) => {
    setHoveredPath(path);
  }, []);

  const handleToggleCheck = useCallback(
    (path: string) => {
      const explicit = ignoredPaths.includes(path);
      const state = ignoreCheckStateOf(path, ignoredPaths);
      if (!explicit && state === 'checked') {
        // 仅被祖先覆盖：展开祖先为兄弟条目，唯独放行目标路径。
        onChange(expandAncestorForUncheck(nodes, path, [...ignoredPaths]));
      } else {
        onChange(toggleIgnoredPath(path, ignoredPaths));
      }
    },
    [ignoredPaths, nodes, onChange],
  );

  // 可见行平铺（只走数据、不建 React 元素：3 万行也只要几毫秒）。
  // 渲染只取视口窗口 + 上下 overscan，展开全部不再一次性建几万个 DOM。
  const flatRows = useMemo(() => {
    const out: FlatRow[] = [];
    const walk = (list: WorkspaceTreeNode[], depth: number) => {
      list.forEach((node, index) => {
        out.push({ node, depth, posInSet: index + 1, setSize: list.length });
        if (node.kind === 'directory' && expanded.has(node.path)) {
          walk(node.children, depth + 1);
        }
      });
    };
    walk(nodes, 0);
    return out;
  }, [nodes, expanded]);

  const windowStart = Math.max(0, Math.floor(viewport.top / ROW_HEIGHT) - OVERSCAN_ROWS);
  const windowEnd = Math.min(
    flatRows.length,
    Math.ceil((viewport.top + viewport.height) / ROW_HEIGHT) + OVERSCAN_ROWS,
  );

  const isEmpty = nodes.length === 0;
  // 根目录首次加载同样采用延迟显现 + 最短展示，避免快加载时 Spinner 一闪而过。
  const showRootLoading = useDelayedLoadingVisible(rootLoading);

  if (showRootLoading) {
    return (
      <div className="adl-search-ignore">
        <div className="adl-search-ignore__state" role="status">
          <Spinner size="sm" speed="normal" />
          <span>{loadingLabel}</span>
        </div>
      </div>
    );
  }
  // 宽限期内加载尚未完成：保持空白，不提前闪空态文案。
  if (isEmpty && rootLoading) {
    return <div className="adl-search-ignore" />;
  }
  // 根目录加载失败：显示错误与可重试入口。
  if (isEmpty && rootError) {
    return (
      <div className="adl-search-ignore">
        <div className="adl-search-ignore__state adl-search-ignore__state--error" role="alert">
          <IconAlertCircle size={14} decorative />
          <span className="adl-search-ignore__state-text" title={rootError}>
            {rootError}
          </span>
          <button
            type="button"
            className="adl-search-ignore__retry"
            title={retryLabel}
            aria-label={retryLabel}
            onClick={() => onRetryRoot?.()}
          >
            <IconRefreshCw size={12} decorative />
          </button>
        </div>
      </div>
    );
  }

  return (
    <div className="adl-search-ignore">
      {isEmpty ? (
        // 空工作区只显示提示文案：gitignore 开关与展开/折叠按钮在无树时无意义，
        // 显示只会造成视觉混乱与误触（事项 3-C）。
        <p className="adl-empty-hint">{emptyHint}</p>
      ) : (
        <>
          {/* 左侧=调用方扩展（检索设置里放 gitignore 开关），右侧=展开/折叠全部 */}
          <div className="adl-search-ignore__toolbar">
            {toolbarExtra ? (
              <div className="adl-search-ignore__toolbar-group">{toolbarExtra}</div>
            ) : null}
            <div className="adl-search-ignore__toolbar-group">
              <TooltipSimple content={allExpanded ? collapseLabel : expandLabel} placement="top">
                <button
                  type="button"
                  className="adl-tool-context__iconbtn adl-tool-navigator__context-btn"
                  onClick={allExpanded ? handleCollapseAll : handleExpandAll}
                  aria-label={(allExpanded ? collapseLabel : expandLabel) as string}
                  disabled={topDirPaths.length === 0}
                >
                  {allExpanded ? (
                    <IconFoldVertical size={14} decorative />
                  ) : (
                    <IconUnfoldVertical size={14} decorative />
                  )}
                </button>
              </TooltipSimple>
            </div>
          </div>
          <CustomScrollArea
            shellClassName="adl-search-ignore__scroll"
            scrollClassName="adl-search-ignore__scroll-area"
            scrollbarClassName="adl-multitree-scrollbar"
            thumbClassName="adl-multitree-scrollbar__thumb"
            onScroll={handleScroll}
            scrollRef={scrollElRef}
          >
            <ul className="adl-search-ignore__tree" role="tree">
              {windowStart > 0 ? (
                <li
                  className="adl-search-ignore__spacer"
                  style={{ height: windowStart * ROW_HEIGHT }}
                  aria-hidden="true"
                />
              ) : null}
              {flatRows.slice(windowStart, windowEnd).map(({ node, depth, posInSet, setSize }) => {
                const isDir = node.kind === 'directory';
                return (
                  <IgnoreTreeNode
                    key={node.path}
                    node={node}
                    depth={depth}
                    state={ignoreCheckStateOf(node.path, ignoredPaths)}
                    expanded={isDir && expanded.has(node.path)}
                    expandLabel={rowExpandLabel ?? expandLabel}
                    collapseLabel={rowCollapseLabel ?? collapseLabel}
                    checkAriaLabel={checkLabel(node.name)}
                    loading={isDir && loadingDirs?.[node.path] === true}
                    loadError={isDir ? errorDirs?.[node.path] : undefined}
                    retryLabel={retryLabel}
                    onToggleDir={handleToggleDir}
                    onRetryLoad={handleRetryLoad}
                    onToggleCheck={handleToggleCheck}
                    toggleHighlighted={
                      hoveredPath !== null &&
                      (node.path === hoveredPath || node.path.startsWith(`${hoveredPath}/`))
                    }
                    onHover={handleHover}
                    posInSet={posInSet}
                    setSize={setSize}
                  />
                );
              })}
              {windowEnd < flatRows.length ? (
                <li
                  className="adl-search-ignore__spacer"
                  style={{ height: (flatRows.length - windowEnd) * ROW_HEIGHT }}
                  aria-hidden="true"
                />
              ) : null}
            </ul>
          </CustomScrollArea>
        </>
      )}
    </div>
  );
});

export { SearchIgnoreTree, ROW_HEIGHT };
export type { SearchIgnoreTreeProps, CheckState };
