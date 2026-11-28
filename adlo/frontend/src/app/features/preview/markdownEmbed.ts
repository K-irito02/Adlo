import type { StoreState } from '@stores/StoreState';
import { requestMediaSource, resolveWorkspaceRootForMedia } from '@stores/mediaSourceResolver';
import { resolveMarkdownAssetRelative } from './openByMethod';

/** 远程 / 内联资源：无需工作区解析，原样交给 `<img>` / `<video>`。 */
const PASSTHROUGH_RE = /^(?:https?:|data:|blob:)/i;

/**
 * Markdown 内嵌资源解析入口：把正文里的原始 `src` 换成当前工作区的
 * `/workspace/media` Range 来源。
 *
 * - 远程 / `data:` / `blob:` / 协议相对：原样返回，不探测；
 * - 相对当前 md 目录、`/` 工作区根、工作区内绝对路径与 `file://`：解析为工作区
 *   相对路径后走 `mediaSource`（HEAD 探测 + 带 mtime 的 URL）；
 * - 越界、路径未知、探测失败：返回 null，调用方保留原始 `src`。
 */
export async function resolveMarkdownEmbedSrc(
  state: StoreState,
  workspaceId: string | undefined,
  currentRelPath: string | undefined,
  rawSrc: string,
): Promise<string | null> {
  const raw = rawSrc.trim();
  if (!raw) {
    return null;
  }
  if (PASSTHROUGH_RE.test(raw) || raw.startsWith('//')) {
    return raw;
  }
  if (!workspaceId || !currentRelPath) {
    return null;
  }
  const workspacePath = resolveWorkspaceRootForMedia(state, workspaceId);
  if (!workspacePath) {
    return null;
  }
  const relativePath = resolveMarkdownAssetRelative(workspacePath, currentRelPath, raw);
  if (!relativePath) {
    return null;
  }
  const result = await requestMediaSource(state, workspaceId, relativePath);
  return result.ok ? result.data.url : null;
}
