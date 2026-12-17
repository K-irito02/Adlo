import {
  categoryNodeKey,
  indexAfterRemoving,
  isKnownPluginCategory,
  pluginCategoryParentOf,
  pluginNodeKey,
  pluginParentOf,
  siblingKeysFor,
  validatePluginCategoryMove,
  type PluginCategoryMove,
  type PluginCategoryMoveState,
} from '@stores/slices/pluginCategoryOrder';

export interface PluginDragPayload {
  kind: 'category' | 'plugin';
  id: string;
}

type PluginDropZone = 'before' | 'middle' | 'after';

export interface PluginDropRect {
  top: number;
  left: number;
  width: number;
  height: number;
}

interface PluginDropPoint {
  x: number;
  y: number;
}

export interface PluginDropGeometry {
  /** 命中行（或缝隙最近行）的测量矩形；树内空白落点没有行矩形。 */
  rect?: PluginDropRect;
  /** 指针视口坐标；树内空白「恢复顶层」的插入线以它为原点。 */
  pointer?: PluginDropPoint;
}

export interface PluginTreeDndIndicator {
  kind: 'insert' | 'into' | 'invalid';
  top: number;
  left: number;
  width: number;
  height: number;
}

export interface PluginDropComputation {
  move?: PluginCategoryMove;
  indicator: PluginTreeDndIndicator;
}

export interface PluginGapRow {
  anchor: PluginDragPayload;
  rect: PluginDropRect;
}

interface PluginGapTarget {
  anchor: PluginDragPayload;
  rect: PluginDropRect;
  zone: 'before' | 'after';
}

const BLANK_INSERT_WIDTH = 80;
const INDICATOR_LINE_HEIGHT = 2;

/** 解析行元素 `data-plugin-dnd` 值：`category:<id>` | `plugin:<id>`。 */
export function parsePluginDndTarget(raw: string | null | undefined): PluginDragPayload | null {
  if (!raw) {
    return null;
  }
  const [kind, id] = raw.split(':');
  if ((kind === 'category' || kind === 'plugin') && id) {
    return { kind, id };
  }
  return null;
}

/**
 * 缝隙兜底：光标纵向落在行与行之间时选最近一行，并按行中线决定插到前/后。
 *
 * 光标在某行纵向范围内、没有候选、或距最近行超过一行高时返回 null。
 * 距离相等时保留文档顺序靠前的一行（与渲染顺序一致）。
 */
export function resolvePluginGapTarget(
  clientY: number,
  rows: readonly PluginGapRow[],
): PluginGapTarget | null {
  if (rows.some((row) => clientY >= row.rect.top && clientY <= row.rect.top + row.rect.height)) {
    return null;
  }
  const best = rows
    .map((row) => ({
      row,
      distance:
        clientY < row.rect.top
          ? row.rect.top - clientY
          : clientY - (row.rect.top + row.rect.height),
    }))
    .reduce<{ row: PluginGapRow; distance: number } | null>(
      (closest, candidate) =>
        closest === null || candidate.distance < closest.distance ? candidate : closest,
      null,
    );
  if (!best || best.distance > best.row.rect.height) {
    return null;
  }
  const midpoint = best.row.rect.top + best.row.rect.height / 2;
  return {
    anchor: best.row.anchor,
    rect: best.row.rect,
    zone: clientY > midpoint ? 'after' : 'before',
  };
}

function indicatorOnRect(
  kind: PluginTreeDndIndicator['kind'],
  rect: PluginDropRect,
): PluginTreeDndIndicator {
  return { kind, top: rect.top, left: rect.left, width: rect.width, height: rect.height };
}

function invalidOnRect(rect: PluginDropRect): PluginDropComputation {
  return { indicator: indicatorOnRect('invalid', rect) };
}

function insertLineOnRect(rect: PluginDropRect, after: boolean): PluginTreeDndIndicator {
  return {
    kind: 'insert',
    top: after ? rect.top + rect.height : rect.top,
    left: rect.left,
    width: rect.width,
    height: INDICATOR_LINE_HEIGHT,
  };
}

function anchorExists(state: PluginCategoryMoveState, anchor: PluginDragPayload): boolean {
  return anchor.kind === 'category'
    ? isKnownPluginCategory(state, anchor.id)
    : state.pluginIds.includes(anchor.id);
}

function validatedDrop(
  state: PluginCategoryMoveState,
  move: PluginCategoryMove,
  rect: PluginDropRect,
  after: boolean,
): PluginDropComputation {
  if (validatePluginCategoryMove(state, move)) {
    return invalidOnRect(rect);
  }
  return { move, indicator: insertLineOnRect(rect, after) };
}

function resolveBlankDrop(
  state: PluginCategoryMoveState,
  payload: PluginDragPayload,
  geometry: PluginDropGeometry,
): PluginDropComputation | null {
  if (payload.kind !== 'category' || !geometry.pointer) {
    return null;
  }
  const move: PluginCategoryMove = {
    kind: 'category',
    id: payload.id,
    target: {
      kind: 'new-root',
      index: state.pluginCategories.filter((category) => category.parent === null).length,
    },
  };
  if (validatePluginCategoryMove(state, move)) {
    return null;
  }
  return {
    move,
    indicator: {
      kind: 'insert',
      top: geometry.pointer.y,
      left: geometry.pointer.x,
      width: BLANK_INSERT_WIDTH,
      height: INDICATOR_LINE_HEIGHT,
    },
  };
}

function resolveIntoDrop(
  state: PluginCategoryMoveState,
  payload: PluginDragPayload,
  anchor: PluginDragPayload,
  rect: PluginDropRect,
): PluginDropComputation {
  if (anchor.kind !== 'category') {
    return invalidOnRect(rect);
  }
  const move: PluginCategoryMove =
    payload.kind === 'plugin'
      ? { kind: 'plugin', id: payload.id, target: { kind: 'into', categoryId: anchor.id } }
      : { kind: 'category', id: payload.id, target: { kind: 'into', categoryId: anchor.id } };
  if (validatePluginCategoryMove(state, move)) {
    return invalidOnRect(rect);
  }
  return { move, indicator: indicatorOnRect('into', rect) };
}

function resolveTopLevelInsert(
  state: PluginCategoryMoveState,
  payload: PluginDragPayload,
  anchor: PluginDragPayload,
  after: boolean,
  rect: PluginDropRect,
): PluginDropComputation {
  if (payload.kind === 'plugin') {
    const sequence = siblingKeysFor(state, anchor.id);
    const index = indexAfterRemoving(
      sequence,
      pluginNodeKey(payload.id),
      after ? sequence.length : 0,
    );
    return validatedDrop(
      state,
      {
        kind: 'plugin',
        id: payload.id,
        target: { kind: 'insert', categoryId: anchor.id, index },
      },
      rect,
      after,
    );
  }
  const siblingKeys = state.pluginCategories
    .filter((category) => category.parent === null)
    .map((category) => categoryNodeKey(category.id));
  const anchorIndex = siblingKeys.indexOf(categoryNodeKey(anchor.id));
  const baseIndex = (anchorIndex < 0 ? 0 : anchorIndex) + (after ? 1 : 0);
  const index = indexAfterRemoving(siblingKeys, categoryNodeKey(payload.id), baseIndex);
  return validatedDrop(
    state,
    {
      kind: 'category',
      id: payload.id,
      target: { kind: 'insert', parent: null, index },
    },
    rect,
    after,
  );
}

function resolveNestedInsert(
  state: PluginCategoryMoveState,
  payload: PluginDragPayload,
  anchor: PluginDragPayload,
  parentCategoryId: string,
  after: boolean,
  rect: PluginDropRect,
): PluginDropComputation {
  const anchorKey =
    anchor.kind === 'category' ? categoryNodeKey(anchor.id) : pluginNodeKey(anchor.id);
  const movingKey =
    payload.kind === 'category' ? categoryNodeKey(payload.id) : pluginNodeKey(payload.id);
  const sequence = siblingKeysFor(state, parentCategoryId);
  const anchorIndex = sequence.indexOf(anchorKey);
  const baseIndex = anchorIndex < 0 ? sequence.length : anchorIndex + (after ? 1 : 0);
  const index = indexAfterRemoving(sequence, movingKey, baseIndex);
  const move: PluginCategoryMove =
    payload.kind === 'category'
      ? {
          kind: 'category',
          id: payload.id,
          target: { kind: 'insert', parent: parentCategoryId, index },
        }
      : {
          kind: 'plugin',
          id: payload.id,
          target: { kind: 'insert', categoryId: parentCategoryId, index },
        };
  return validatedDrop(state, move, rect, after);
}

function resolveInsertDrop(
  state: PluginCategoryMoveState,
  payload: PluginDragPayload,
  anchor: PluginDragPayload,
  after: boolean,
  rect: PluginDropRect,
): PluginDropComputation {
  // 分类落到自己的行上下缘仍按既有口径判非法；store 验证只看父级，不覆盖锚点行本身。
  if (payload.kind === 'category' && anchor.kind === 'category' && anchor.id === payload.id) {
    return invalidOnRect(rect);
  }
  const parentCategoryId =
    anchor.kind === 'category'
      ? pluginCategoryParentOf(state, anchor.id)
      : pluginParentOf(state, anchor.id);
  return parentCategoryId === null
    ? resolveTopLevelInsert(state, payload, anchor, after, rect)
    : resolveNestedInsert(state, payload, anchor, parentCategoryId, after, rect);
}

/**
 * 插件目录树的纯落点判定：由 DOM adapter 量测几何后调用。
 *
 * `anchor === null` 表示树内空白落点（分类恢复为顶层，插件忽略）；
 * 锚点存在时按 `zone` 分三区；循环 / 自身 / 目标缺失由
 * `validatePluginCategoryMove` 判定，插入下标经 `indexAfterRemoving` 修正。
 * 非法锚点或缺少 `zone` 时返回 `indicator: 'invalid'` 的计算结果（不含 `move`），
 * 调用方据此保留禁止态；锚点缺少已量测 `rect` 时先返回 `null`，由调用方按
 * 无锚点回退缝隙 / 空白落点处理。
 */
export function resolvePluginDrop(
  state: PluginCategoryMoveState,
  payload: PluginDragPayload,
  anchor: PluginDragPayload | null,
  zone: PluginDropZone | null,
  geometry: PluginDropGeometry,
): PluginDropComputation | null {
  if (!anchor) {
    return resolveBlankDrop(state, payload, geometry);
  }
  const rect = geometry.rect;
  if (!rect) {
    return null;
  }
  if (!anchorExists(state, anchor) || !zone) {
    return invalidOnRect(rect);
  }
  if (zone === 'middle') {
    return resolveIntoDrop(state, payload, anchor, rect);
  }
  return resolveInsertDrop(state, payload, anchor, zone === 'after', rect);
}
