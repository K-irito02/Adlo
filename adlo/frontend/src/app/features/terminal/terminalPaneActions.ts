import { clampPaneLabel } from '@stores/slices/terminalSliceTypes';

/**
 * 窗格动作的纯逻辑：右面板与中心共用同一份，避免两处各写一遍
 * 「索引拼接」和「空标注写 undefined」的细节。
 */

/** 按索引移动窗格 id；越界或原地移动返回 null（调用方不写 store）。 */
export function reorderPaneIds(
  ids: readonly string[],
  fromIndex: number,
  toIndex: number,
): string[] | null {
  if (
    fromIndex < 0 ||
    fromIndex >= ids.length ||
    toIndex < 0 ||
    toIndex >= ids.length ||
    fromIndex === toIndex
  ) {
    return null;
  }
  const next = [...ids];
  const [moved] = next.splice(fromIndex, 1);
  next.splice(toIndex, 0, moved);
  return next;
}

/** 窗格标注补丁：钳到 1 码点；空串写 undefined（JSON 序列化时省略该键）。 */
export function paneLabelPatch(label: string): { label: string | undefined } {
  const clamped = clampPaneLabel(label);
  return { label: clamped === '' ? undefined : clamped };
}
