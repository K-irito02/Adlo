import type { FileCategory } from './fileTypeRouter';

/**
 * 大文件直接渲染阈值（字节）：超过后先显示友好提示 + "仍然打开"，
 * 避免超大文件解码/渲染卡住界面。文本读取上限为 8MB；媒体走 Range 流式端点，
 * 不再有传输体积上限，这里的媒体阈值只是“先确认再渲染”的二次门禁；
 * Office/PDF 分支会把整份字节 fetch 给解析库，阈值同时限制这一步。
 * 未列出的品类（text/code/markdown/binary）无字节门：文本走字符门，
 * binary 无预览——索引得 undefined 即"不设门"，新增品类默认亦如此（有意为之）。
 *
 * 差异分档与文本字符阈值不在这里：它们属于 features/diff-viewer/diffCostTier。
 */
export const HEAVY_PREVIEW_BYTES: Partial<Record<FileCategory, number>> = {
  image: 20 * 1024 * 1024,
  audio: 20 * 1024 * 1024,
  video: 30 * 1024 * 1024,
  docx: 10 * 1024 * 1024,
  pdf: 15 * 1024 * 1024,
  spreadsheet: 10 * 1024 * 1024,
  presentation: 15 * 1024 * 1024,
};

export function isHeavyTextCategory(category: FileCategory): boolean {
  return category === 'text' || category === 'code' || category === 'markdown';
}
