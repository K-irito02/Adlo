/**
 * 自定义同级顺序的通用合并规则（文件树 / 浏览器书签 / 插件分类共用）。
 *
 * 用户拖拽后存的是一份完整 key 顺序表；之后新增的兄弟项不在表里。
 * 规则：
 * - 已列入顺序表的项保持表中的相对顺序；
 * - 未列入的新项按默认顺序（fallback 顺序）插入到同类项区域：
 *   同类项里找默认序更靠前的最后一项，插到它后面；没有更靠前的同类项时插到最前一个同类项前；
 * - 没有同类项时放到类型边界（更后类型的项之前）；存在更早类型项时，插入位置取该边界之后。
 */
interface MergeCustomOrderOptions<T> {
  /** 默认顺序（已按类型分组：目录/文件夹/子目录在前，文件/书签/插件在后）。 */
  fallback: readonly T[];
  /** 用户保存的顺序表（可能缺失或含失效 key）。 */
  storedKeys: readonly string[] | undefined;
  keyOf: (item: T) => string;
  /** 类型优先级：数值小者排前（如目录 0、文件 1）。 */
  kindRank: (item: T) => number;
}

export function mergeCustomOrder<T>({
  fallback,
  storedKeys,
  keyOf,
  kindRank,
}: MergeCustomOrderOptions<T>): T[] {
  if (!storedKeys || storedKeys.length === 0) {
    return [...fallback];
  }

  const byKey = new Map<string, { item: T; rank: number }>();
  fallback.forEach((item, rank) => {
    const key = keyOf(item);
    if (!byKey.has(key)) {
      byKey.set(key, { item, rank });
    }
  });

  const listedKeys = new Set<string>();
  const result: { item: T; rank: number }[] = [];
  for (const key of storedKeys) {
    if (listedKeys.has(key)) {
      continue;
    }
    const hit = byKey.get(key);
    if (!hit) {
      continue;
    }
    listedKeys.add(key);
    result.push(hit);
  }
  if (result.length === 0) {
    return [...fallback];
  }

  const unlisted = fallback
    .map((item, rank) => ({ item, rank }))
    .filter(({ item }) => !listedKeys.has(keyOf(item)));

  for (const next of unlisted) {
    const nextKind = kindRank(next.item);
    let lastLowerKindIndex = -1;
    const sameKindIndices: number[] = [];
    for (let index = 0; index < result.length; index += 1) {
      const kind = kindRank(result[index].item);
      if (kind < nextKind) {
        lastLowerKindIndex = index;
      } else if (kind === nextKind) {
        sameKindIndices.push(index);
      }
    }

    let insertAt: number;
    if (sameKindIndices.length > 0) {
      let anchorIndex = -1;
      for (const index of sameKindIndices) {
        if (result[index].rank < next.rank) {
          anchorIndex = index;
        }
      }
      insertAt = anchorIndex >= 0 ? anchorIndex + 1 : sameKindIndices[0];
    } else {
      insertAt = result.length;
      for (let index = 0; index < result.length; index += 1) {
        if (kindRank(result[index].item) > nextKind) {
          insertAt = index;
          break;
        }
      }
    }
    if (lastLowerKindIndex >= 0) {
      insertAt = Math.max(insertAt, lastLowerKindIndex + 1);
    }
    result.splice(insertAt, 0, next);
  }

  return result.map(({ item }) => item);
}
