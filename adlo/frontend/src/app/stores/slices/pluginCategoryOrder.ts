import type { PluginCategory } from './pluginCategorySlice';
import { DEFAULT_PLUGIN_CATEGORY } from './pluginCategorySlice';

/**
 * 插件目录树的重排模型（票 11）。
 *
 * 分类与插件仍由 `pluginCategories` / `pluginCategoryByPlugin` 持有；这里只做
 * 「分类排序 / 插件归属 / 分类内插件顺序」的纯函数变换与合法性校验，供 UI 拖拽
 * 与未来的智能体 mutation 共用。
 */

export type PluginCategoryMove =
  | {
      /** 插件：拖入某分类（改归属）或在分类内插入/改顺序。 */
      kind: 'plugin';
      id: string;
      target:
        | { kind: 'into'; categoryId: string }
        | { kind: 'insert'; categoryId: string; index: number };
    }
  | {
      /** 分类：嵌套到另一分类、移动到顶层某位置，或拖回顶层空白处。 */
      kind: 'category';
      id: string;
      target:
        | { kind: 'into'; categoryId: string }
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

export type PluginCategoryMoveResult =
  | { ok: true; state: PluginCategoryMoveState }
  | { ok: false; error: PluginCategoryMoveError };

/** 生效的分类集合：默认分类固定在最前。 */
function effectiveCategories(categories: PluginCategory[]): PluginCategory[] {
  return [
    { id: DEFAULT_PLUGIN_CATEGORY, name: 'default', parent: null },
    ...categories.filter((category) => category.id !== DEFAULT_PLUGIN_CATEGORY),
  ];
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

function contains(list: string[], value: string): boolean {
  return list.includes(value);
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
    if (!effectiveCategories(state.pluginCategories).some((c) => c.id === targetCategory)) {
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
    if (!effectiveCategories(categories).some((category) => category.id === nextParent)) {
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
 * - 插件 into：改归属，并把该插件追加到目标分类顺序末尾。
 * - 插件 insert：改归属并按 index 在目标分类顺序中插入。
 * - 分类 into：把分类的 parent 改为目标分类（成为嵌套子目录）。
 * - 分类 insert：在指定 parent 下按 index 重排；`parent=null` 为顶层。
 * - 分类 new-root：拖回顶层空白处，按 index 放到顶层顺序。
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
    const nextOrder: Record<string, string[]> = { ...state.pluginCategoryOrder };
    // 从原分类顺序里摘除，再按目标位置插入。
    for (const [key, list] of Object.entries(nextOrder)) {
      if (contains(list, move.id)) {
        nextOrder[key] = list.filter((entry) => entry !== move.id);
      }
    }
    const targetList = nextOrder[categoryId] ?? [];
    const index = move.target.kind === 'into' ? targetList.length : move.target.index;
    nextOrder[categoryId] = reinsert(targetList, move.id, index);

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
  const withParent: PluginCategory = { ...moved, parent: nextParent };
  const rest = state.pluginCategories.filter((category) => category.id !== move.id);

  // 目标 parent 下的兄弟顺序（不含被移动项）。
  const siblingIds = rest
    .filter((category) => category.parent === nextParent)
    .map((category) => category.id);
  const index =
    move.target.kind === 'insert'
      ? move.target.index
      : move.target.kind === 'new-root'
        ? (move.target.index ?? siblingIds.length)
        : siblingIds.length;
  const orderedSiblings = reinsert(siblingIds, move.id, index);

  // 回写：目标 parent 的成员按 orderedSiblings 顺序放置，其余分类保持原相对顺序。
  const byId = new Map<string, PluginCategory>(rest.map((category) => [category.id, category]));
  byId.set(move.id, withParent);
  const siblingSet = new Set(orderedSiblings);
  const others = rest.filter((category) => !siblingSet.has(category.id));
  const orderedGroup = orderedSiblings.map((id) => byId.get(id) as PluginCategory);
  return {
    ok: true,
    state: { ...state, pluginCategories: [...others, ...orderedGroup] },
  };
}
