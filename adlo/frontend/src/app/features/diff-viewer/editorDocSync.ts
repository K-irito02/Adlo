/** CodeMirror 文档以 LF 分行；比较外部内容前归一化 CRLF，避免误判为整篇替换。 */
export function normalizeEditorDocText(text: string): string {
  return text.replace(/\r\n?/g, '\n');
}

/**
 * 变更编辑模式下的预览回声保护：若仍有比当前预览内容更新的未落盘草稿
 * （保存在途 / 预览刷新滞后），忽略这次预览内容更新，避免整篇替换编辑器
 * 文档导致光标跳位或吞掉刚输入的文字。
 */
export function shouldIgnoreStalePreviewEcho(input: {
  pendingDraft: string | undefined;
  previewContent: string;
}): boolean {
  return input.pendingDraft !== undefined && input.pendingDraft !== input.previewContent;
}
