import { readJson } from '@stores/storageHelpers';
import { persist } from '@stores/persisted/persist';
import type { TerminalSplitDirection } from '@shared/terminalSplit';

/**
 * 按标签 id 持久化的多窗格终端布局模型与纯函数数学。
 *
 * 布局模型（2026-12-25 实测反馈后调整）：
 * - `tree`：切分拓扑树（叶子 = paneId 或 null 占位；分支 = row 左右 / column 上下 + ratio），
 *   两种模式都保留；它保存“窗格如何被切分”的结构，是均分布局与恢复自动布局的真源；
 * - `freeRects`：自由模式的归一化矩形（按 paneId）；进入自由模式时从 tree 派生初始化。
 * 渲染/卡片/边界线都由 `layoutRects` 与 `listTreeDividers` 从 tree/freeRects 派生。
 *
 * 旧版（v0.1.11）落盘格式为 `equal` 的 colFractions/rowFractions 网格 + `free` 的 rects；
 * 读盘时换算为网格切分树（末行空位保留为 null 占位叶）与 freeRects，不丢已有布局比例。
 */
const TERMINAL_PANE_LAYOUT_KEY = 'adl:terminal.paneLayout';

export type PaneLayoutMode = 'equal' | 'free';

export interface PaneRect {
  x: number;
  y: number;
  w: number;
  h: number;
}

type SplitOrientation = 'row' | 'column';

export interface SplitLeaf {
  kind: 'leaf';
  /** null = 旧网格末行空位占位叶（不渲染窗格，但保留空间） */
  paneId: string | null;
}

export interface SplitBranch {
  kind: 'split';
  /** row = 左右切分（first 在左）；column = 上下切分（first 在上） */
  orientation: SplitOrientation;
  /** first 占父区域的比例（0..1） */
  ratio: number;
  first: TerminalSplitNode;
  second: TerminalSplitNode;
}

export type TerminalSplitNode = SplitLeaf | SplitBranch;

export interface TerminalPaneLayout {
  mode: PaneLayoutMode;
  tree: TerminalSplitNode | null;
  freeRects: Record<string, PaneRect>;
  /** 旧版读盘迁移字段：仅存在于 normalizePaneLayoutMap → normalizePaneLayout 之间。 */
  legacyColFractions?: number[];
  legacyRowFractions?: number[];
}

export interface TreeDividerSegment {
  id: string;
  /** 树中分割节点路径：根为 'r'，子节点追加 '.0' / '.1' */
  path: string;
  orientation: 'vertical' | 'horizontal';
  /** vertical 为 x，horizontal 为 y（0..1） */
  position: number;
  start: number;
  end: number;
}

export const MIN_PANE_W = 200;
export const MIN_PANE_H = 120;
const MIN_SPLIT_W_FRAC = 0.14;
const MIN_SPLIT_H_FRAC = 0.12;

const EPS = 1e-9;
/** 分割节点 ratio 的边界余量：使合法 ratio 落在 (0,1)，round6 后仍避开 0 与 1。 */
const RATIO_MIN = 1e-4;

function isPlainRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null && !Array.isArray(value);
}

function isUnitNumber(value: unknown): value is number {
  return typeof value === 'number' && Number.isFinite(value) && value >= 0 && value <= 1;
}

function isLeaf(node: TerminalSplitNode): node is SplitLeaf {
  return node.kind === 'leaf';
}

/** 读取以运行时 paneId 为键的记录：只认自有属性，避免 constructor / __proto__ 命中原型链。 */
function ownGet<T>(record: Record<string, T>, key: string): T | undefined {
  return Object.hasOwn(record, key) ? record[key] : undefined;
}

/** 写入以运行时 paneId 为键的记录：defineProperty 避免 __proto__ 触发原型 setter。 */
function ownSet<T>(record: Record<string, T>, key: string, value: T): void {
  Object.defineProperty(record, key, {
    value,
    enumerable: true,
    configurable: true,
    writable: true,
  });
}

/** 网格行列数：行主序 cols×rows，不足最后一行留空。 */
export function computeGrid(n: number): { cols: number; rows: number } {
  const safe = Number.isFinite(n) && n > 0 ? Math.floor(n) : 1;
  const cols = Math.max(1, Math.ceil(Math.sqrt(safe)));
  const rows = Math.ceil(safe / cols);
  return { cols, rows };
}

/** 第 index 个窗格在自动网格中的归一化矩形（行主序，用于 free 缺项兜底）。 */
export function autoRectForIndex(index: number, n: number): PaneRect {
  const { cols, rows } = computeGrid(n);
  const safeIndex = Number.isFinite(index) && index >= 0 ? Math.floor(index) : 0;
  return {
    x: (safeIndex % cols) / cols,
    y: Math.floor(safeIndex / cols) / rows,
    w: 1 / cols,
    h: 1 / rows,
  };
}

function equalArray(count: number): number[] {
  const safe = Math.max(1, Math.floor(count));
  return Array.from({ length: safe }, () => 1 / safe);
}

/** 按权重把一组节点折成左深 row（左右）切分树。 */
function buildWeightedRow(nodes: TerminalSplitNode[], weights: number[]): TerminalSplitNode {
  let acc = nodes[nodes.length - 1];
  let restWeight = weights[weights.length - 1];
  for (let index = nodes.length - 2; index >= 0; index -= 1) {
    const weight = weights[index];
    const sum = weight + restWeight;
    acc = {
      kind: 'split',
      orientation: 'row',
      ratio: sum > EPS ? weight / sum : 0.5,
      first: nodes[index],
      second: acc,
    };
    restWeight = sum;
  }
  return acc;
}

/** 按权重把一组节点折成左深 column（上下）切分树。 */
function buildWeightedColumn(nodes: TerminalSplitNode[], weights: number[]): TerminalSplitNode {
  let acc = nodes[nodes.length - 1];
  let restWeight = weights[weights.length - 1];
  for (let index = nodes.length - 2; index >= 0; index -= 1) {
    const weight = weights[index];
    const sum = weight + restWeight;
    acc = {
      kind: 'split',
      orientation: 'column',
      ratio: sum > EPS ? weight / sum : 0.5,
      first: nodes[index],
      second: acc,
    };
    restWeight = sum;
  }
  return acc;
}

/**
 * 由旧式 cols×rows 网格与行列比例构建布局树；末行不足 cols 的位置放入 null 占位叶，
 * 以保留旧版自动网格“末行留空”的几何。
 */
function buildGridTree(
  paneIds: readonly string[],
  colFractions: readonly number[],
  rowFractions: readonly number[],
  cols: number,
  rows: number,
): TerminalSplitNode | null {
  if (paneIds.length === 0) {
    return null;
  }
  const totalCols = Math.max(1, cols);
  const totalRows = Math.max(1, rows);
  const colWeights = [...colFractions];
  const rowWeights = [...rowFractions];
  const rowNodes: TerminalSplitNode[] = [];
  for (let row = 0; row < totalRows; row += 1) {
    const leaves: TerminalSplitNode[] = [];
    for (let col = 0; col < totalCols; col += 1) {
      leaves.push({ kind: 'leaf', paneId: paneIds[row * totalCols + col] ?? null });
    }
    rowNodes.push(leaves.length === 1 ? leaves[0] : buildWeightedRow(leaves, colWeights));
  }
  return rowNodes.length === 1 ? rowNodes[0] : buildWeightedColumn(rowNodes, rowWeights);
}

function buildAutoGridTree(paneIds: readonly string[]): TerminalSplitNode | null {
  if (paneIds.length === 0) {
    return null;
  }
  const { cols, rows } = computeGrid(paneIds.length);
  return buildGridTree(paneIds, equalArray(cols), equalArray(rows), cols, rows);
}

/** 默认布局：equal + 自动网格树；freeRects 为空。 */
export function defaultPaneLayout(paneIds: readonly string[]): TerminalPaneLayout {
  return { mode: 'equal', tree: buildAutoGridTree(paneIds), freeRects: {} };
}

/* ==========================================================================
   Tree traversal / derived geometry
   ========================================================================== */

/** 布局树中按从左到右顺序收集真实窗格 id（跳过 null 占位叶）。 */
export function collectTreePaneIds(tree: TerminalSplitNode | null): string[] {
  if (!tree) {
    return [];
  }
  if (isLeaf(tree)) {
    return tree.paneId === null ? [] : [tree.paneId];
  }
  return [...collectTreePaneIds(tree.first), ...collectTreePaneIds(tree.second)];
}

function round6(value: number): number {
  return Math.round(value * 1e6) / 1e6;
}

/** 从布局树派生每个真实窗格的归一化矩形（坐标收敛到 6 位小数，避免 0.43999999999999995 这类尾差）。 */
export function deriveTreeRects(tree: TerminalSplitNode | null): Record<string, PaneRect> {
  const out: Record<string, PaneRect> = {};
  if (!tree) {
    return out;
  }
  const visit = (node: TerminalSplitNode, region: PaneRect): void => {
    if (isLeaf(node)) {
      if (node.paneId !== null) {
        ownSet(out, node.paneId, {
          x: round6(region.x),
          y: round6(region.y),
          w: round6(region.w),
          h: round6(region.h),
        });
      }
      return;
    }
    const ratio = Math.max(0, Math.min(1, node.ratio));
    if (node.orientation === 'row') {
      const firstW = region.w * ratio;
      visit(node.first, { x: region.x, y: region.y, w: firstW, h: region.h });
      visit(node.second, {
        x: region.x + firstW,
        y: region.y,
        w: region.w - firstW,
        h: region.h,
      });
      return;
    }
    const firstH = region.h * ratio;
    visit(node.first, { x: region.x, y: region.y, w: region.w, h: firstH });
    visit(node.second, {
      x: region.x,
      y: region.y + firstH,
      w: region.w,
      h: region.h - firstH,
    });
  };
  visit(tree, { x: 0, y: 0, w: 1, h: 1 });
  return out;
}

/**
 * 当前应渲染的窗格矩形：free 用 freeRects（缺项按旧网格兜底），equal 从 tree 派生。
 * paneIds 省略时：equal 取树中真实窗格；free 取 freeRects 的键。
 */
export function layoutRects(
  layout: TerminalPaneLayout,
  paneIds?: readonly string[],
): Record<string, PaneRect> {
  if (layout.mode === 'free') {
    const ids = paneIds ?? Object.keys(layout.freeRects);
    const rects: Record<string, PaneRect> = {};
    ids.forEach((id, index) => {
      ownSet(rects, id, ownGet(layout.freeRects, id) ?? autoRectForIndex(index, ids.length));
    });
    return rects;
  }
  const derived = deriveTreeRects(layout.tree);
  if (!paneIds) {
    return derived;
  }
  const rects: Record<string, PaneRect> = {};
  paneIds.forEach((id, index) => {
    ownSet(rects, id, ownGet(derived, id) ?? autoRectForIndex(index, paneIds.length));
  });
  return rects;
}

/**
 * 每个分割节点一条边界段（覆盖该节点的整个区域），几何由所在区域与 ratio 决定。
 * 分割节点路径（'r' / 'r.0' / 'r.1' …）作为稳定键供拖拽预览定位 DOM。
 */
export function listTreeDividers(tree: TerminalSplitNode | null): TreeDividerSegment[] {
  const out: TreeDividerSegment[] = [];
  if (!tree) {
    return out;
  }
  const visit = (node: TerminalSplitNode, region: PaneRect, path: string): void => {
    if (isLeaf(node)) {
      return;
    }
    const ratio = Math.max(0, Math.min(1, node.ratio));
    if (node.orientation === 'row') {
      const boundary = region.x + region.w * ratio;
      out.push({
        id: `d-${path}`,
        path,
        orientation: 'vertical',
        position: boundary,
        start: region.y,
        end: region.y + region.h,
      });
      visit(
        node.first,
        { x: region.x, y: region.y, w: region.w * ratio, h: region.h },
        `${path}.0`,
      );
      visit(
        node.second,
        {
          x: boundary,
          y: region.y,
          w: region.w * (1 - ratio),
          h: region.h,
        },
        `${path}.1`,
      );
      return;
    }
    const boundary = region.y + region.h * ratio;
    out.push({
      id: `d-${path}`,
      path,
      orientation: 'horizontal',
      position: boundary,
      start: region.x,
      end: region.x + region.w,
    });
    visit(node.first, { x: region.x, y: region.y, w: region.w, h: region.h * ratio }, `${path}.0`);
    visit(
      node.second,
      {
        x: region.x,
        y: boundary,
        w: region.w,
        h: region.h * (1 - ratio),
      },
      `${path}.1`,
    );
  };
  visit(tree, { x: 0, y: 0, w: 1, h: 1 }, 'r');
  return out;
}

/* ==========================================================================
   Tree transformations
   ========================================================================== */

/**
 * 四向切分：把活动窗格叶子替换为 split 分支（新窗格在指定方向，ratio 0.5）。
 * 找不到活动窗格返回 null。
 */
export function splitLeaf(
  tree: TerminalSplitNode | null,
  targetPaneId: string,
  newPaneId: string,
  direction: TerminalSplitDirection,
  ratio = 0.5,
): TerminalSplitNode | null {
  if (!tree || !newPaneId || newPaneId === targetPaneId) {
    return null;
  }
  const existingIds = collectTreePaneIds(tree);
  if (existingIds.includes(newPaneId) || !existingIds.includes(targetPaneId)) {
    return null;
  }
  const newLeaf: SplitLeaf = { kind: 'leaf', paneId: newPaneId };
  const orientation: SplitOrientation =
    direction === 'left' || direction === 'right' ? 'row' : 'column';
  const newFirst = direction === 'left' || direction === 'up';
  const visit = (node: TerminalSplitNode): TerminalSplitNode | null => {
    if (isLeaf(node)) {
      if (node.paneId !== targetPaneId) {
        return null;
      }
      return {
        kind: 'split',
        orientation,
        ratio,
        first: newFirst ? newLeaf : node,
        second: newFirst ? node : newLeaf,
      };
    }
    const first = visit(node.first);
    if (first) {
      return { ...node, first };
    }
    const second = visit(node.second);
    if (second) {
      return { ...node, second };
    }
    return null;
  };
  return visit(tree);
}

/** 删除若干窗格叶子；被删叶子的父分支折叠为兄弟节点。 */
export function removeLeaves(
  tree: TerminalSplitNode | null,
  paneIds: ReadonlySet<string>,
): TerminalSplitNode | null {
  if (!tree || paneIds.size === 0) {
    return tree;
  }
  const visit = (node: TerminalSplitNode): TerminalSplitNode | null => {
    if (isLeaf(node)) {
      return node.paneId !== null && paneIds.has(node.paneId) ? null : node;
    }
    const first = visit(node.first);
    const second = visit(node.second);
    if (!first && !second) {
      return null;
    }
    if (!first) {
      return second;
    }
    if (!second) {
      return first;
    }
    if (first === node.first && second === node.second) {
      return node;
    }
    return { ...node, first, second };
  };
  return visit(tree);
}

/** 交换两个窗格在树中的位置（交换叶子 paneId 身份）；任一不存在或同 id 返回原树。 */
export function swapTreeLeaves(
  tree: TerminalSplitNode | null,
  a: string,
  b: string,
): TerminalSplitNode | null {
  if (!tree || a === b) {
    return tree;
  }
  const ids = collectTreePaneIds(tree);
  if (!ids.includes(a) || !ids.includes(b)) {
    return tree;
  }
  const visit = (node: TerminalSplitNode): TerminalSplitNode => {
    if (isLeaf(node)) {
      if (node.paneId === a) {
        return { ...node, paneId: b };
      }
      if (node.paneId === b) {
        return { ...node, paneId: a };
      }
      return node;
    }
    return { ...node, first: visit(node.first), second: visit(node.second) };
  };
  return visit(tree);
}

/** 保持拓扑，把每个分割节点的 ratio 递归设为 0.5（同层均分）。 */
export function equalizeTree(tree: TerminalSplitNode | null): TerminalSplitNode | null {
  if (!tree) {
    return null;
  }
  if (isLeaf(tree)) {
    return tree;
  }
  return {
    ...tree,
    ratio: 0.5,
    first: equalizeTree(tree.first) as TerminalSplitNode,
    second: equalizeTree(tree.second) as TerminalSplitNode,
  };
}

function replaceFirstEmptyLeaf(node: TerminalSplitNode, paneId: string): TerminalSplitNode | null {
  if (isLeaf(node)) {
    return node.paneId === null ? { kind: 'leaf', paneId } : null;
  }
  const first = replaceFirstEmptyLeaf(node.first, paneId);
  if (first) {
    return { ...node, first };
  }
  const second = replaceFirstEmptyLeaf(node.second, paneId);
  if (second) {
    return { ...node, second };
  }
  return null;
}

/**
 * 让布局树与当前 paneIds 对齐：剪掉已删除窗格（分支折叠）；补入缺失窗格时优先填 null 占位叶，
 * 否则在现有最左叶旁做一次右分屏。正常分屏流程会提前把新叶写入树，这里主要作加载修复。
 */
export function reconcileTreeWithPaneIds(
  tree: TerminalSplitNode | null,
  paneIds: readonly string[],
): TerminalSplitNode | null {
  const idSet = new Set(paneIds);
  let result = tree;
  if (result) {
    const removed = new Set(collectTreePaneIds(result).filter((id) => !idSet.has(id)));
    if (removed.size > 0) {
      result = removeLeaves(result, removed);
    }
  }
  const present = new Set(collectTreePaneIds(result));
  for (const id of paneIds) {
    if (present.has(id)) {
      continue;
    }
    if (!result) {
      result = { kind: 'leaf', paneId: id };
      present.add(id);
      continue;
    }
    const filled = replaceFirstEmptyLeaf(result, id);
    if (filled) {
      result = filled;
      present.add(id);
      continue;
    }
    const anchor = collectTreePaneIds(result)[0];
    const split = anchor ? splitLeaf(result, anchor, id, 'right', 0.5) : null;
    if (split) {
      result = split;
      present.add(id);
    }
  }
  return result;
}

/* ==========================================================================
   Divider dragging on the tree
   ========================================================================== */

function updateRatioAtPath(
  node: TerminalSplitNode,
  steps: readonly number[],
  ratio: number,
): TerminalSplitNode {
  if (isLeaf(node)) {
    return node;
  }
  if (steps.length === 0) {
    return { ...node, ratio };
  }
  if (steps[0] === 0) {
    return { ...node, first: updateRatioAtPath(node.first, steps.slice(1), ratio) };
  }
  return { ...node, second: updateRatioAtPath(node.second, steps.slice(1), ratio) };
}

function parseDividerPath(path: string): number[] | null {
  if (path === 'r') {
    return [];
  }
  if (!path.startsWith('r.')) {
    return null;
  }
  const parts = path.slice(2).split('.');
  if (parts.some((part) => part !== '0' && part !== '1')) {
    return null;
  }
  return parts.map((part) => (part === '0' ? 0 : 1));
}

/**
 * 拖动某分割节点的边界：只改该节点 ratio，按像素位移与节点区域尺寸换算；
 * 夹取保证节点两侧子树内每个真实窗格不小于最小归一化尺寸（已小于下限的窗格保持当前尺寸不再缩小）。
 * 返回新树与边界实际像素位移；节点不存在/无可行比例返回 null。
 */
export function dragTreeDivider(
  tree: TerminalSplitNode | null,
  path: string,
  deltaPx: number,
  gridWidth: number,
  gridHeight: number,
  minWFrac: number,
  minHFrac: number,
): { tree: TerminalSplitNode; deltaPx: number } | null {
  if (!tree || !Number.isFinite(deltaPx)) {
    return null;
  }
  const steps = parseDividerPath(path);
  if (!steps) {
    return null;
  }
  const allRects = deriveTreeRects(tree);
  let region: PaneRect = { x: 0, y: 0, w: 1, h: 1 };
  let node: TerminalSplitNode = tree;
  for (const step of steps) {
    if (isLeaf(node)) {
      return null;
    }
    const ratio = Math.max(0, Math.min(1, node.ratio));
    if (node.orientation === 'row') {
      const firstW = region.w * ratio;
      region =
        step === 0
          ? { x: region.x, y: region.y, w: firstW, h: region.h }
          : { x: region.x + firstW, y: region.y, w: region.w - firstW, h: region.h };
    } else {
      const firstH = region.h * ratio;
      region =
        step === 0
          ? { x: region.x, y: region.y, w: region.w, h: firstH }
          : { x: region.x, y: region.y + firstH, w: region.w, h: region.h - firstH };
    }
    node = step === 0 ? node.first : node.second;
  }
  if (isLeaf(node)) {
    return null;
  }
  const vertical = node.orientation === 'row';
  const regionPx = vertical ? region.w * gridWidth : region.h * gridHeight;
  if (!(regionPx > 0)) {
    return null;
  }
  const minFrac = vertical ? minWFrac : minHFrac;
  const currentRatio = node.ratio;
  // ratio 限制在 (0,1)：一侧仅有 null 占位叶时也保留极小占比，使落盘的树仍能通过 readTree。
  let low = RATIO_MIN;
  let high = 1 - RATIO_MIN;
  for (const paneId of collectTreePaneIds(node.first)) {
    const rect = ownGet(allRects, paneId);
    if (!rect) {
      continue;
    }
    const currentSize = vertical ? rect.w : rect.h;
    if (currentRatio <= EPS) {
      continue;
    }
    const share = currentSize / currentRatio;
    if (share > EPS) {
      const floor = Math.min(minFrac, currentSize);
      low = Math.max(low, floor / share);
    }
  }
  for (const paneId of collectTreePaneIds(node.second)) {
    const rect = ownGet(allRects, paneId);
    if (!rect) {
      continue;
    }
    const currentSize = vertical ? rect.w : rect.h;
    if (1 - currentRatio <= EPS) {
      continue;
    }
    const share = currentSize / (1 - currentRatio);
    if (share > EPS) {
      const floor = Math.min(minFrac, currentSize);
      high = Math.min(high, 1 - floor / share);
    }
  }
  if (low > high + 1e-9) {
    return null;
  }
  const requested = currentRatio + deltaPx / regionPx;
  const nextRatio = round6(Math.min(high, Math.max(low, requested)));
  if (Math.abs(nextRatio - currentRatio) < 1e-9) {
    return { tree, deltaPx: 0 };
  }
  const nextTree = updateRatioAtPath(tree, steps, nextRatio);
  return { tree: nextTree, deltaPx: (nextRatio - currentRatio) * regionPx };
}

/* ==========================================================================
   Four-way split geometry helpers
   ========================================================================== */

/**
 * 把活动窗格矩形按方向切成两半；新半格低于阈值返回 null。
 * 用于均分/自由分屏前的最小尺寸检查与自由模式 freeRects 的切分。
 */
export function splitPaneRect(
  rect: PaneRect,
  direction: TerminalSplitDirection,
): { existing: PaneRect; added: PaneRect } | null {
  const horizontal = direction === 'left' || direction === 'right';
  if (horizontal && rect.w / 2 < MIN_SPLIT_W_FRAC - 1e-9) {
    return null;
  }
  if (!horizontal && rect.h / 2 < MIN_SPLIT_H_FRAC - 1e-9) {
    return null;
  }
  if (direction === 'right') {
    return {
      existing: { ...rect, w: rect.w / 2 },
      added: { ...rect, x: rect.x + rect.w / 2, w: rect.w / 2 },
    };
  }
  if (direction === 'left') {
    return {
      existing: { ...rect, x: rect.x + rect.w / 2, w: rect.w / 2 },
      added: { ...rect, x: rect.x, w: rect.w / 2 },
    };
  }
  if (direction === 'down') {
    return {
      existing: { ...rect, h: rect.h / 2 },
      added: { ...rect, y: rect.y + rect.h / 2, h: rect.h / 2 },
    };
  }
  return {
    existing: { ...rect, y: rect.y + rect.h / 2, h: rect.h / 2 },
    added: { ...rect, y: rect.y, h: rect.h / 2 },
  };
}

/* ==========================================================================
   Normalization / legacy migration
   ========================================================================== */

function readPaneRect(raw: unknown): PaneRect | undefined {
  if (!isPlainRecord(raw)) {
    return undefined;
  }
  const { x, y, w, h } = raw;
  if (isUnitNumber(x) && isUnitNumber(y) && isUnitNumber(w) && isUnitNumber(h)) {
    return { x, y, w, h };
  }
  return undefined;
}

function readRects(raw: unknown): Record<string, PaneRect> {
  if (!isPlainRecord(raw)) {
    return {};
  }
  const rects: Record<string, PaneRect> = {};
  for (const [paneId, value] of Object.entries(raw)) {
    const rect = readPaneRect(value);
    if (rect) {
      ownSet(rects, paneId, rect);
    }
  }
  return rects;
}

function readNonNegativeFractionArray(value: unknown): number[] | undefined {
  if (
    !Array.isArray(value) ||
    !value.every((entry) => typeof entry === 'number' && Number.isFinite(entry) && entry >= 0)
  ) {
    return undefined;
  }
  return [...value];
}

function isPositiveFractionArray(value: number[] | undefined, length: number): value is number[] {
  return Boolean(value && value.length === length && value.every((entry) => entry > 0));
}

function readTree(raw: unknown): TerminalSplitNode | null {
  if (!isPlainRecord(raw)) {
    return null;
  }
  if (raw.kind === 'leaf') {
    if (raw.paneId === null || typeof raw.paneId === 'string') {
      return { kind: 'leaf', paneId: raw.paneId };
    }
    return null;
  }
  if (raw.kind === 'split') {
    const orientation =
      raw.orientation === 'column' ? 'column' : raw.orientation === 'row' ? 'row' : null;
    const ratio = raw.ratio;
    if (
      !orientation ||
      typeof ratio !== 'number' ||
      !Number.isFinite(ratio) ||
      ratio <= 0 ||
      ratio >= 1
    ) {
      return null;
    }
    const first = readTree(raw.first);
    const second = readTree(raw.second);
    if (!first || !second) {
      return null;
    }
    return { kind: 'split', orientation, ratio, first, second };
  }
  return null;
}

/**
 * 归一化单个标签布局（拿到该标签当前 paneIds 后调用）：
 * - 旧版 col/row fractions 合法时按旧网格比例构建布局树（含末行空位占位叶）；
 * - 否则读新格式 tree；缺失/非法回退自动网格树；
 * - free 模式 freeRects 逐项校验并用旧网格兜底缺项；equal 模式 freeRects 清空。
 */
export function normalizePaneLayout(raw: unknown, paneIds: readonly string[]): TerminalPaneLayout {
  if (!isPlainRecord(raw) || paneIds.length === 0) {
    return defaultPaneLayout(paneIds);
  }
  const n = paneIds.length;
  const { cols, rows } = computeGrid(n);
  const mode: PaneLayoutMode = raw.mode === 'free' ? 'free' : 'equal';
  const legacyCols = readNonNegativeFractionArray(raw.legacyColFractions ?? raw.colFractions);
  const legacyRows = readNonNegativeFractionArray(raw.legacyRowFractions ?? raw.rowFractions);
  let tree: TerminalSplitNode | null;
  if (isPositiveFractionArray(legacyCols, cols) && isPositiveFractionArray(legacyRows, rows)) {
    tree = buildGridTree(paneIds, legacyCols, legacyRows, cols, rows);
  } else {
    tree = readTree(raw.tree) ?? buildAutoGridTree(paneIds);
  }
  if (mode === 'equal') {
    return { mode: 'equal', tree, freeRects: {} };
  }
  const source = readRects(raw.freeRects);
  const freeRects: Record<string, PaneRect> = {};
  paneIds.forEach((id, index) => {
    ownSet(freeRects, id, ownGet(source, id) ?? autoRectForIndex(index, n));
  });
  return { mode: 'free', tree, freeRects };
}

/**
 * 归一化整张标签布局映射（水合读侧，拿不到各标签 paneIds）：
 * - 旧版条目（含 colFractions/rowFractions 键）要求两者均为非负有限数数组，否则整项丢弃；
 * - 新格式条目接受 tree + freeRects（缺失 freeRects 视为空对象）。
 */
export function normalizePaneLayoutMap(
  raw: unknown,
): Record<string, TerminalPaneLayout> | undefined {
  if (!isPlainRecord(raw)) {
    return undefined;
  }
  const map: Record<string, TerminalPaneLayout> = {};
  for (const [tabId, value] of Object.entries(raw)) {
    if (!isPlainRecord(value)) {
      continue;
    }
    const mode: PaneLayoutMode = value.mode === 'free' ? 'free' : 'equal';
    const hasLegacyKey = 'colFractions' in value || 'rowFractions' in value;
    if (hasLegacyKey) {
      const colFractions = readNonNegativeFractionArray(value.colFractions);
      const rowFractions = readNonNegativeFractionArray(value.rowFractions);
      if (!colFractions || !rowFractions) {
        continue;
      }
      ownSet(map, tabId, {
        mode,
        tree: null,
        freeRects: mode === 'free' ? readRects(value.rects) : {},
        legacyColFractions: colFractions,
        legacyRowFractions: rowFractions,
      });
      continue;
    }
    if ('tree' in value || 'freeRects' in value) {
      ownSet(map, tabId, {
        mode,
        tree: readTree(value.tree),
        freeRects: readRects(value.freeRects),
      });
      continue;
    }
  }
  return map;
}

// 模块级缓存：构造期水合（persisted/registry 的 apply 汇聚器）填值，之后 loadAll 直接返回缓存。
// cacheSet 防御：构造期 apply 未运行（测试路径 / 提前调用）时，按需读一次存储避免返回错误空值。
let cache: Record<string, TerminalPaneLayout> = {};
let cacheSet = false;

function readAll(): Record<string, TerminalPaneLayout> {
  if (!cacheSet) {
    cache = readJson<Record<string, TerminalPaneLayout>>(TERMINAL_PANE_LAYOUT_KEY, {});
    cacheSet = true;
  }
  return cache;
}

export const terminalPaneLayoutStore = {
  loadForTab(tabId: string | undefined): TerminalPaneLayout | undefined {
    if (!tabId) {
      return undefined;
    }
    return ownGet(readAll(), tabId);
  },
  saveForTab(tabId: string, layout: TerminalPaneLayout): void {
    const next = { ...readAll(), [tabId]: layout };
    cache = next;
    cacheSet = true;
    persist(TERMINAL_PANE_LAYOUT_KEY, next);
  },
  loadAll(): Record<string, TerminalPaneLayout> {
    return readAll();
  },
  saveAll(map: Record<string, TerminalPaneLayout>): void {
    cache = map;
    cacheSet = true;
    persist(TERMINAL_PANE_LAYOUT_KEY, map);
  },
  /** 构造期水合：把校验后的值交回模块缓存 */
  apply(value: Record<string, TerminalPaneLayout>): void {
    cache = value;
    cacheSet = true;
  },
};
