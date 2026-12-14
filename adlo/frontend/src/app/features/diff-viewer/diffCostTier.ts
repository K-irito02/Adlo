/**
 * 差异代价分档与重型差异的形状（单一真源）。
 *
 * 为什么住在 features/diff-viewer：分档决定「渲染哪种差异」，是查看器自己的
 * 策略；两个 viewer 与三个调用点都从这里取，不再各自实现或反向依赖
 * regions/right-panel。字符阈值同时被文件预览的大文本门复用。
 */

/** 差异代价画像：体积与行数（DP 单元格成本由 changePreviewDiffRanges 自己负责）。 */
export interface DiffCostProfile {
  baseChars: number;
  currentChars: number;
  baseLines: number;
  currentLines: number;
}

/**
 * 文本直接渲染阈值（字符数，按 JS string.length 即 UTF-16 码元计）：
 * txt/md/代码超 1MB 时先提示、确认后才渲染（编辑器高亮 + 大纲解析是大文本卡顿主因；
 * 文件读取上限由既有读取链路决定）。单位说明：ASCII 1 字符≈1 字节，CJK 约 3 字节，emoji 占 2 码元——
 * 阈值偏保守。
 */
export const TEXT_HEAVY_PREVIEW_CHARS = 1024 * 1024;

function countLines(text: string): number {
  if (text.length === 0) {
    return 0;
  }
  let lines = 1;
  let index = text.indexOf('\n');
  while (index !== -1) {
    lines += 1;
    index = text.indexOf('\n', index + 1);
  }
  return lines;
}

export function profileDiffCost(base: string, current: string): DiffCostProfile {
  return {
    baseChars: base.length,
    currentChars: current.length,
    baseLines: countLines(base),
    currentLines: countLines(current),
  };
}

/**
 * 变更预览的体积显示值（字符数）：取 base/current 两侧较大者，仅用于
 * 确认门卡片的体积文案；是否进门由 `classifyDiffTier` 决定。
 * 删除型 base 巨大、current 为空时取 base；只看 current 会让巨型删除直渲染。
 */
export function heavyChangePreviewLength(baseContent: string, currentContent: string): number {
  return Math.max(baseContent.length, currentContent.length);
}

/**
 * 差异代价分档：单一体积门不足以覆盖"体积不大但行数极多"的文件
 * （实测 4000 行 / 约 1000 变更块的文件打开后被折叠标记轮询拖住数秒）。
 * 分档只使用字符数与行数（行×行的 DP 代价属于 changePreviewDiffRanges 自己的
 * 分解上限，不是 MergeView 的成本，不参与 viewer 降级）。
 * light 全功能；degraded 关变更高亮与折叠轮询（语法仍解析）；heavy 走确认门 + plain 双栏。
 */
export type DiffCostTier = 'light' | 'degraded' | 'heavy';

const LIGHT_MAX_CHARS = 256 * 1024;
const LIGHT_MAX_LINES = 3000;
const HEAVY_MAX_LINES = 10_000;

export function classifyDiffTier(profile: DiffCostProfile): DiffCostTier {
  const maxChars = Math.max(profile.baseChars, profile.currentChars);
  const maxLines = Math.max(profile.baseLines, profile.currentLines);
  if (maxChars > TEXT_HEAVY_PREVIEW_CHARS || maxLines > HEAVY_MAX_LINES) {
    return 'heavy';
  }
  if (maxChars > LIGHT_MAX_CHARS || maxLines > LIGHT_MAX_LINES) {
    return 'degraded';
  }
  return 'light';
}

/** 侧栏大纲跳过谓词：与面板 `costTier` 同源（同一对纯函数、同一输入）。 */
export function shouldSkipChangeOutline(baseContent: string, currentContent: string): boolean {
  return classifyDiffTier(profileDiffCost(baseContent, currentContent)) === 'heavy';
}

/**
 * 重型确认后的 plain 展示分 pane。
 * 日志实证：MergeView 挂载 5.6MB original 即占 1.3~1.5s（11.5k 行非虚拟化
 * widget DOM），plain CodeEditor 只挂可视行。删除型展 base、新增型展 current、
 * 双侧重型双 pane 独立滚动；双侧都空返回 [] 由调用端回退原有渲染。
 */
export type HeavyPreviewPane = 'base' | 'current';

export function getHeavyPreviewPanes(
  baseContent: string,
  currentContent: string,
): HeavyPreviewPane[] {
  const panes: HeavyPreviewPane[] = [];
  if (baseContent.length > 0) {
    panes.push('base');
  }
  if (currentContent.length > 0) {
    panes.push('current');
  }
  return panes;
}
