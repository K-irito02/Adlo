import { useCallback } from 'react';
import { useAppStore } from '@stores/slicedStore';
import { resolveMarkdownEmbedSrc } from './markdownEmbed';
import type { MarkdownEmbedSrcResolver } from './markdownPreviewUtils';

/**
 * 工作区感知的 Markdown 内嵌资源解析器：文件面板 / 变更面板共用。
 * 解析发生在图片/音视频/PDF 实际渲染时（按 `data-adl-md-src` 逐项），
 * 不触发整篇 Markdown 的重新渲染。
 */
export function useMarkdownEmbedSrc(
  workspaceId: string | undefined,
  currentRelPath: string | undefined,
): MarkdownEmbedSrcResolver {
  return useCallback(
    (rawSrc: string) =>
      resolveMarkdownEmbedSrc(useAppStore.getState(), workspaceId, currentRelPath, rawSrc),
    [workspaceId, currentRelPath],
  );
}
