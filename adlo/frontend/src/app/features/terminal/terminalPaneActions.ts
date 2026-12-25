import { clampPaneLabel } from '@stores/slices/terminalSliceTypes';

/**
 * 窗格动作的纯逻辑：右面板与中心共用同一份，避免两处各写一遍
 * 标注裁剪与空值归一化细节。
 */

/** 窗格标注补丁：钳到 1 码点；空串写 undefined（JSON 序列化时省略该键）。 */
export function paneLabelPatch(label: string): { label: string | undefined } {
  const clamped = clampPaneLabel(label);
  return { label: clamped === '' ? undefined : clamped };
}
