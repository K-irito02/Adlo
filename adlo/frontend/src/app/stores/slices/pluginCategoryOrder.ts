import type { PluginCategory } from './pluginCategorySlice';
import { DEFAULT_PLUGIN_CATEGORY } from './pluginCategorySlice';
import { mergeCustomOrder } from '@shared/customOrder';

/**
 * 插件目录树的重排模型（票 11）。
 *
 * 分类与插件仍由 `pluginCategories` / `pluginCategoryByPlugin` 持有；这里只做
 * 「同级顺序 / 插件归属」的纯函数变换与合法性校验，供 UI 拖拽与未来的智能体
 * mutation 共用。
 *
 * **同级顺序是混合的**：一个分类的子孙里既有子目录也有插件，两者共用同一条
 * 顺序表（`pluginCategoryOrder[categoryId]`，元素是节点键 `category:<id>` /
 * `plugin:<id>`）。这样一次「插入」拖拽才能把插件放到子目录之上，也能把子目录
 * 放到插件之间——与文件面板 / 浏览器书签树的同级拖拽一致。
 *
 * 没有顺序表时按默认顺序渲染：**子目录在前、插件在后**（与文件面板后端
 * `kind.cmp` 的目录优先一致）。用户拖过一次之后，顺序表即成为该级的渲染依据。
 */

/** 节点键前缀：分类。仅本模块与删除流程拼接混合键时使用。 */
export const CATEGORY_NODE_KEY_PREFIX = 'category:';
/** 节点键前缀：插件。 */
export const PLUGIN_NODE_KEY_PREFIX = 'plugin:';

export function categoryNodeKey(categoryId: string): string {
  return `${CATEGORY_NODE_KEY_PREFIX}${categoryId}`;
}

export function pluginNodeKey(pluginId: string): string {
  return `${PLUGIN_NODE_KEY_PREFIX}${pluginId}`;
}

export type PluginCategoryMove =
  | {
      /** 插件：拖入某分类（改归属）或在某分类的同级序列里插入。 */
      kind: 'plugin';
      id: string;
      target:
        | { kind: 'into'; categoryId: string }
        /** `index` 是该分类同级混合序列（子目录 + 插件）里的目标位置。 */
        | { kind: 'insert'; categoryId: string; index: number };
    }
  | {
      /** 分类：嵌套到另一分类、移动到某级序列里，或拖回顶层。 */
      kind: 'category';
      id: string;
      target:
        | { kind: 'into'; categoryId: string }
        /** `index` 是 `parent` 同级混合序列里的目标位置。 */
        | { kind: 'insert'; parent: string | null; index: number }
        | { kind: 'new-root'; index?: number };
    };

export type PluginCategoryMoveError =
  | 'plugin-not-found'
  | 'category-not-found'
  | 'category-into-self'
  | 'category-into-descendant'
  | 'target-missing';

export interface PluginCategoryMoveState {
  pluginCategories: PluginCategory[];
  pluginCategoryByPlugin: Record<string, string>;
  pluginCategoryOrder: Record<string, string[]>;
  /** 已知插件 id；用于校验插件是否存在（拖拽源来自登记表镜像）。 */
  pluginIds: readonly string[];
}

type PluginCategoryMoveResult =
  | { ok: true; state: PluginCategoryMoveState }
  | { ok: false; error: PluginCategoryMoveError };

/** 生效的分类集合：默认分类固定在最前。 */
function effectiveCategories(categories: PluginCategory[]): PluginCategory[] {
  return [
    { id: DEFAULT_PLUGIN_CATEGORY, name: 'default', parent: null },
    ...categories.filter((category) => category.id !== DEFAULT_PLUGIN_CATEGORY),
  ];
}

/** 分类 id 是否属于生效分类集合（含始终存在的默认分类）。 */
export function isKnownPluginCategory(state: PluginCategoryMoveState, categoryId: string): boolean {
  return effectiveCategories(state.pluginCategories).some((category) => category.id === categoryId);
}

/** 分类的父分类 id；顶层分类与默认分类为 `null`。 */
export function pluginCategoryParentOf(
  state: PluginCategoryMoveState,
  categoryId: string,
): string | null {
  return state.pluginCategories.find((category) => category.id === categoryId)?.parent ?? null;
}

/** `id` 是否为 `ancestorId` 的子孙分类（用于阻止把父目录拖进自己的后代）。 */
export function isDescendant(
  categories: PluginCategory[],
  id: string,
  ancestorId: string,
): boolean {
  let cursor = categories.find((category) => category.id === id)?.parent ?? null;
  const guard = new Set<string>();
  while (cursor !== null) {
    if (guard.has(cursor)) {
      return false;
    }
    guard.add(cursor);
    if (cursor === ancestorId) {
      return true;
    }
    cursor = categories.find((category) => category.id === cursor)?.parent ?? null;
  }
  return false;
}

/**
 * 把「移动前序列里算出的落点下标」换算成移除被拖项之后的列表下标：
 * 被拖项原本位于目标位置之前时需要前移一位，与 `reinsert` 的去重后插入口径一致。
 */
export function indexAfterRemoving(
  sequence: readonly string[],
  movingKey: string,
  index: number,
): number {
  const movingIndex = sequence.indexOf(movingKey);
  return movingIndex >= 0 && movingIndex < index ? index - 1 : index;
}

/**
 * 把「某种前顺序 + 新位置」表述为「去掉 id 后在某下标插入」。下标按去重后的列表计算。
 * 找不到 id 时按末尾插入处理。
 */
function reinsert(list: string[], id: string, index: number): string[] {
  const without = list.filter((entry) => entry !== id);
  const clamped = Math.max(0, Math.min(index, without.length));
  without.splice(clamped, 0, id);
  return without;
}

/** 插件当前生效的分类归属；未归属或归属悬空（分类已不存在）时回落到默认分类。 */
export function pluginParentOf(state: PluginCategoryMoveState, pluginId: string): string {
  const assigned = state.pluginCategoryByPlugin[pluginId] ?? DEFAULT_PLUGIN_CATEGORY;
  return isKnownPluginCategory(state, assigned) ? assigned : DEFAULT_PLUGIN_CATEGORY;
}

/** 某分类下「没有用户自定义顺序时」的同级序列：子目录在前、插件在后。 */
function defaultSiblingKeys(state: PluginCategoryMoveState, categoryId: string): string[] {
  const directories = state.pluginCategories
    .filter((category) => category.parent === categoryId)
    .map((category) => categoryNodeKey(category.id));
  const plugins = state.pluginIds
    .filter((pluginId) => pluginParentOf(state, pluginId) === categoryId)
    .map((pluginId) => pluginNodeKey(pluginId));
  return [...directories, ...plugins];
}

/**
 * 某分类当前生效的同级序列。
 *
 * 存过顺序表就以它为准，但会剔除**已经失效**的键（分类被删 / 插件换了归属）；
 * 新增成员按默认顺序以同类项为锚点插入（未拖拽混合顺序时默认在插件之前；已拖拽的
 * 混合顺序保持不变，因此新子目录可能落在被手工拖到前面的插件之后），避免顺序表陈旧
 * 导致节点凭空消失或新建项追加到末尾。
 */
export function siblingKeysFor(state: PluginCategoryMoveState, categoryId: string): string[] {
  const fallback = defaultSiblingKeys(state, categoryId);
  return mergeCustomOrder({
    fallback,
    storedKeys: state.pluginCategoryOrder[categoryId],
    keyOf: (key) => key,
    kindRank: (key) => (key.startsWith(CATEGORY_NODE_KEY_PREFIX) ? 0 : 1),
  });
}

/** 从所有分类的同级序列里移除某个节点键。 */
function withoutKeyEverywhere(
  order: Record<string, string[]>,
  key: string,
): Record<string, string[]> {
  const next: Record<string, string[]> = {};
  for (const [categoryId, list] of Object.entries(order)) {
    next[categoryId] = list.filter((entry) => entry !== key);
  }
  return next;
}

/** 校验一次移动是否合法；不合法给出稳定错误码。 */
export function validatePluginCategoryMove(
  state: PluginCategoryMoveState,
  move: PluginCategoryMove,
): PluginCategoryMoveError | null {
  if (move.kind === 'plugin') {
    if (!state.pluginIds.includes(move.id)) {
      return 'plugin-not-found';
    }
    const targetCategory = move.target.categoryId;
    if (!isKnownPluginCategory(state, targetCategory)) {
      return 'target-missing';
    }
    return null;
  }

  const categories = state.pluginCategories;
  const moving = categories.find((category) => category.id === move.id);
  if (!moving) {
    return 'category-not-found';
  }
  // 目标父分类：into 取目标分类本身；insert/new-root 取 parent（可能为 null）。
  const nextParent =
    move.target.kind === 'into'
      ? move.target.categoryId
      : move.target.kind === 'insert'
        ? move.target.parent
        : null;
  // 任何形式的分类移动都不能把分类放到自己或自己的后代之下（否则形成环）。
  if (nextParent === move.id) {
    return 'category-into-self';
  }
  if (nextParent !== null) {
    if (!isKnownPluginCategory(state, nextParent)) {
      return 'target-missing';
    }
    if (isDescendant(categories, nextParent, move.id)) {
      return 'category-into-descendant';
    }
  }
  return null;
}

/**
 * 应用一次移动，返回新状态；不合法时返回错误码（不改动原状态）。
 *
 * - 插件 into：改归属，并把该插件追加到目标分类同级序列末尾。
 * - 插件 insert：改归属并按 `index` 在该分类同级序列中插入。
 * - 分类 into：把分类的 parent 改为目标分类（成为嵌套子目录），追加在末尾。
 * - 分类 insert：在 `parent` 同级序列中按 `index` 重排；`parent=null` 为顶层。
 * - 分类 new-root：拖回顶层，按 `index` 放到顶层顺序。
 */
export function applyPluginCategoryMove(
  state: PluginCategoryMoveState,
  move: PluginCategoryMove,
): PluginCategoryMoveResult {
  const error = validatePluginCategoryMove(state, move);
  if (error) {
    return { ok: false, error };
  }

  if (move.kind === 'plugin') {
    const categoryId = move.target.categoryId;
    const key = pluginNodeKey(move.id);
    // 先按「移动前」的同级序列算出落点（此时目标分类可能还没有顺序表）。
    const targetList = siblingKeysFor(state, categoryId);
    const index = move.target.kind === 'into' ? targetList.length : move.target.index;
    const nextOrder = withoutKeyEverywhere(state.pluginCategoryOrder, key);
    nextOrder[categoryId] = reinsert(targetList, key, index);
    return {
      ok: true,
      state: {
        ...state,
        pluginCategoryByPlugin: { ...state.pluginCategoryByPlugin, [move.id]: categoryId },
        pluginCategoryOrder: nextOrder,
      },
    };
  }

  // 分类移动：改 parent（into）或重排。
  const nextParent =
    move.target.kind === 'into'
      ? move.target.categoryId
      : move.target.kind === 'insert'
        ? move.target.parent
        : null;
  const moved = state.pluginCategories.find((category) => category.id === move.id);
  if (!moved) {
    return { ok: false, error: 'category-not-found' };
  }
  const key = categoryNodeKey(move.id);

  // 顶层没有插件，顺序仍以 `pluginCategories` 数组为准；嵌套层用同级序列。
  if (nextParent === null) {
    const withParent: PluginCategory = { ...moved, parent: null };
    const rest = state.pluginCategories.filter((category) => category.id !== move.id);
    const siblingIds = rest
      .filter((category) => category.parent === null)
      .map((category) => category.id);
    const index =
      move.target.kind === 'insert'
        ? move.target.index
        : move.target.kind === 'new-root'
          ? (move.target.index ?? siblingIds.length)
          : siblingIds.length;
    const orderedSiblings = reinsert(siblingIds, move.id, index);
    const byId = new Map<string, PluginCategory>(rest.map((category) => [category.id, category]));
    byId.set(move.id, withParent);
    const siblingSet = new Set(orderedSiblings);
    const others = rest.filter((category) => !siblingSet.has(category.id));
    const orderedGroup = orderedSiblings.map((id) => byId.get(id) as PluginCategory);
    return {
      ok: true,
      state: {
        ...state,
        pluginCategories: [...others, ...orderedGroup],
        // 离开原来的父级后，同级序列里也不能留着它。
        pluginCategoryOrder: withoutKeyEverywhere(state.pluginCategoryOrder, key),
      },
    };
  }

  const nextOrder = withoutKeyEverywhere(state.pluginCategoryOrder, key);
  const targetList = siblingKeysFor(state, nextParent);
  const index = move.target.kind === 'insert' ? move.target.index : targetList.length;
  nextOrder[nextParent] = reinsert(targetList, key, index);
  return {
    ok: true,
    state: {
      ...state,
      pluginCategories: state.pluginCategories.map((category) =>
        category.id === move.id ? { ...category, parent: nextParent } : category,
      ),
      pluginCategoryOrder: nextOrder,
    },
  };
}
