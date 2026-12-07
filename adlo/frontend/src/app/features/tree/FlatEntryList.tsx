import React, { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react';

/**
 * 扁平列表的首屏渲染行数，滚动接近底部时按页追加。
 *
 * 「书签列表」会把目录内全部书签（以及历史）摊平；导入几百上千条时一次性挂载
 * 全部行 + 每行一个 favicon 订阅会阻塞主线程，切换模式要等很久（2026-11-15
 * 用户反馈）。窗口化后首屏固定成本，滚动再增量渲染。
 *
 * 插件列表复用同一实现，因此这条预算对两个面板同时生效。
 */
export const FLAT_LIST_PAGE_SIZE = 80;

/** 分隔行：只承载文案，不可点击（书签列表里的「子目录」分组）。 */
export interface FlatEntrySeparator<TSource> {
  kind: 'separator';
  key: string;
  label: string;
  source?: TSource;
}

/** 数据行。 */
export interface FlatEntryRow<TSource> {
  kind: 'row';
  key: string;
  icon: React.ReactNode;
  /** 图标之后、标签之前的附加内容（如播放中指示）。 */
  iconTrailing?: React.ReactNode;
  label: string;
  /** 无障碍名称；缺省用 `label`（需要补充状态 / 分类路径时传）。 */
  ariaLabel?: string;
  /** 行末常驻角标（如状态点），悬停或键盘聚焦时让位给 `actions`。 */
  trailing?: React.ReactNode;
  /** 悬停或键盘聚焦时显示的动作按钮。 */
  actions?: React.ReactNode;
  /** 整行 title（悬停提示）。 */
  title?: string;
  /** 额外的行 DOM 属性（如拖拽用的 `data-tab-index`）。 */
  data?: Record<string, string>;
  source: TSource;
}

export type FlatEntry<TSource> = FlatEntrySeparator<TSource> | FlatEntryRow<TSource>;

export interface FlatEntryListProps<TSource> {
  entries: readonly FlatEntry<TSource>[];
  /** 当前选中行的 key；`null` 表示无选中。 */
  selectedKey: string | null;
  onActivate: (entry: FlatEntryRow<TSource>) => void;
  onContextMenu: (entry: FlatEntryRow<TSource>, position: { x: number; y: number }) => void;
  /** 列表无障碍名称。 */
  ariaLabel: string;
  /**
   * 类名基名，决定根节点类名（`<base>`）与默认的派生类名。
   *
   * 书签列表传 `adl-browser-entry__flat`，插件列表传 `adl-plugin-flat`；
   * 分隔行 / 哨兵类名可用下面三个 prop 单独覆盖成字面量（静态扫描只认字面量）。
   */
  baseClassName?: string;
  /** 分隔行 `<li>` 的类名。 */
  separatorClassName?: string;
  /** 分隔行左侧细线的类名。 */
  sepLineLeftClassName?: string;
  /** 分隔行右侧细线的类名。 */
  sepLineRightClassName?: string;
  /** 分隔行文字的类名。 */
  sepTextClassName?: string;
  /** 分页哨兵的类名。 */
  sentinelClassName?: string;
  /** 追加在根节点上的类名。 */
  rootClassName?: string;
  /** 追加在 `<ul>` 上的类名。 */
  listClassName?: string;
  /** 选择器收窄用的额外行类名（如 `.adl-browser-entry__tree--flat` 需要行高 28px）。 */
  rowClassName?: string;
}

function isRow<TSource>(entry: FlatEntry<TSource>): entry is FlatEntryRow<TSource> {
  return entry.kind === 'row';
}

/**
 * 通用扁平列表行渲染（书签列表 / 插件列表共用）。
 *
 * 行结构固定为 `li.adl-filetree__item > div.adl-filetree__row`，与 `FileTree`
 * 的行保持同一套 CSS 契约（`tree-shared.css` / `file-tree-core.css` /
 * `browser-flat-list.css`），因此两个面板的观感由同一份样式决定，不再各自漂移。
 */
export function FlatEntryList<TSource>({
  entries,
  selectedKey,
  onActivate,
  onContextMenu,
  ariaLabel,
  baseClassName = 'adl-flat-list',
  rootClassName,
  listClassName,
  rowClassName,
  separatorClassName,
  sepLineLeftClassName,
  sepLineRightClassName,
  sepTextClassName,
  sentinelClassName,
}: FlatEntryListProps<TSource>) {
  const [visibleCount, setVisibleCount] = useState(FLAT_LIST_PAGE_SIZE);
  const sentinelRef = useRef<HTMLLIElement | null>(null);

  // 列表**身份**签名（不含节点对象身份）：树在站点元数据 / 标签更新时会整棵重建，
  // entries 数组身份随之变化，但目录 / 模式 / 搜索词未变时不该把窗口收回首屏。
  // 成员的增删 / 换序会重置窗口；同一成员的行内内容变化不重置。
  const listSignature = useMemo(() => entries.map((entry) => entry.key).join('\u0000'), [entries]);

  // 列表内容变化时回到首屏窗口。在 layout 阶段执行，避免先按旧的大窗口多画一帧。
  useLayoutEffect(() => {
    setVisibleCount(FLAT_LIST_PAGE_SIZE);
  }, [listSignature]);

  // 哨兵进入视口时追加下一页；无 IntersectionObserver（SSR / 老环境）时直接全量。
  useEffect(() => {
    if (visibleCount >= entries.length) {
      return;
    }
    const el = sentinelRef.current;
    if (!el || typeof IntersectionObserver === 'undefined') {
      setVisibleCount(entries.length);
      return;
    }
    const observer = new IntersectionObserver(
      (observed) => {
        if (observed.some((entry) => entry.isIntersecting)) {
          setVisibleCount((count) => Math.min(count + FLAT_LIST_PAGE_SIZE, entries.length));
        }
      },
      { rootMargin: '300px 0px' },
    );
    observer.observe(el);
    return () => observer.disconnect();
  }, [visibleCount, entries.length]);

  // 数据行及其位置：供窗口化选中项兜底与 a11y 计数。
  const rowEntries = useMemo(() => entries.filter(isRow), [entries]);
  const positionByKey = useMemo(
    () => new Map(rowEntries.map((entry, index) => [entry.key, index] as const)),
    [rowEntries],
  );
  // 选中项可能在第 80 行之后：窗口必须至少覆盖它，否则切到列表模式后看不到选中反馈。
  //
  // 必须用它在 `entries` 里的**真实下标**（含分隔行），不能拿「行内序号」——
  // 分组列表每组带一个分隔行，行序号 ≥ 80 时真实下标更大，按行序号截取会把
  // 选中的行切在窗口之外。
  const selectedEntryIndex =
    selectedKey === null ? -1 : entries.findIndex((entry) => entry.key === selectedKey);
  const effectiveVisibleCount =
    selectedEntryIndex < 0 ? visibleCount : Math.max(visibleCount, selectedEntryIndex + 1);
  const visibleEntries = useMemo(
    () => entries.slice(0, effectiveVisibleCount),
    [entries, effectiveVisibleCount],
  );

  const handleRowClick = useCallback(
    (entry: FlatEntryRow<TSource>) => () => onActivate(entry),
    [onActivate],
  );

  const handleRowContextMenu = useCallback(
    (entry: FlatEntryRow<TSource>) => (event: React.MouseEvent) => {
      event.preventDefault();
      event.stopPropagation();
      onContextMenu(entry, { x: event.clientX, y: event.clientY });
    },
    [onContextMenu],
  );

  const separatorClass = separatorClassName ?? `${baseClassName}-separator`;
  const sepLineLeftClass = sepLineLeftClassName ?? `${baseClassName}-sep-line--left`;
  const sepLineRightClass = sepLineRightClassName ?? `${baseClassName}-sep-line--right`;
  const sepTextClass = sepTextClassName ?? `${baseClassName}-sep-text`;
  const sentinelClass = sentinelClassName ?? `${baseClassName}-sentinel`;
  const rootClass = [baseClassName, rootClassName ?? ''].filter(Boolean).join(' ');
  const ulClass = ['adl-filetree', listClassName ?? ''].filter(Boolean).join(' ');
  const rowBaseClass = ['adl-filetree__row', rowClassName ?? ''].filter(Boolean).join(' ');

  return (
    <div className={rootClass}>
      <ul className={ulClass} role="tree" aria-label={ariaLabel}>
        {visibleEntries.map((entry) => {
          if (entry.kind === 'separator') {
            return (
              <li key={entry.key} className={separatorClass} role="separator">
                <span className={sepLineLeftClass} />
                <span className={sepTextClass}>{entry.label}</span>
                <span className={sepLineRightClass} />
              </li>
            );
          }
          const isSelected = selectedKey === entry.key;
          return (
            <li
              key={entry.key}
              className={`adl-filetree__item adl-filetree__node--file${isSelected ? ' is-selected' : ''}`}
              data-path={entry.key}
              role="treeitem"
              aria-selected={isSelected}
              aria-setsize={rowEntries.length}
              aria-posinset={(positionByKey.get(entry.key) ?? 0) + 1}
              {...entry.data}
            >
              <div
                className={rowBaseClass}
                onClick={handleRowClick(entry)}
                onContextMenu={handleRowContextMenu(entry)}
              >
                <span
                  className="adl-filetree__indent adl-filetree__indent--flat"
                  aria-hidden="true"
                />
                {entry.icon}
                {entry.iconTrailing}
                <button
                  type="button"
                  className="adl-filetree__label"
                  onClick={handleRowClick(entry)}
                  title={entry.title}
                  aria-label={entry.ariaLabel ?? entry.label}
                >
                  <span className="adl-filetree__label-content">
                    <span className="adl-filetree__label-text">{entry.label}</span>
                  </span>
                </button>
                <span className="adl-filetree__meta adl-tree-node__meta--inline">
                  {entry.trailing}
                  {entry.actions}
                </span>
              </div>
            </li>
          );
        })}
        {visibleEntries.length < entries.length ? (
          <li
            ref={sentinelRef}
            className={sentinelClass}
            aria-hidden="true"
            style={{ height: 1, listStyle: 'none' }}
          />
        ) : null}
      </ul>
    </div>
  );
}
