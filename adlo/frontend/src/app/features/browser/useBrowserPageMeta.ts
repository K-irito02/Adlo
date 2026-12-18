import { useEffect } from 'react';
import { useAppStore } from '@stores/slicedStore';
import { pageMetaClient } from '@utils/pageMetaClient';
import { applyBroadcastUpdate, getCachedTitle } from '@utils/siteMetaCache';
import type { PageMeta, PageMetaUpdatedPayload, MetaSource } from '@shared/ipc/browser';
import {
  historyDedupKey,
  isPlaceholderTitle,
  normalizedQueryForDedup,
} from '@utils/browserDisplayUtils';

export const titleSourceRef = new Map<string, MetaSource>();

/** 标签关闭后清掉其标题来源记录，避免 Map 随历史标签数增长。 */
function pruneTitleSources(liveTabIds: ReadonlySet<string>): void {
  for (const id of [...titleSourceRef.keys()]) {
    if (!liveTabIds.has(id)) {
      titleSourceRef.delete(id);
    }
  }
}

export function applyBroadcastTitle(
  tab: { title: string; id: string },
  url: string,
  broadcastTitle: string,
  source: MetaSource,
  currentSource?: MetaSource,
): boolean {
  if (!broadcastTitle) {
    return false;
  }
  if (broadcastTitle === tab.title) {
    return false;
  }
  if (isPlaceholderTitle(broadcastTitle, url)) {
    return false;
  } // 广播的是占位 → 不应用
  if (isPlaceholderTitle(tab.title, url)) {
    return true;
  } // 当前是占位 → 应用
  if (source === 'http' || source === 'iframe') {
    return true;
  }
  if (source === 'com') {
    // 首次获取元数据时 currentSource 是 undefined，允许更新
    // 后续更新时，只允许 'com' 或 'google' 来源覆盖
    return currentSource === undefined || currentSource === 'com' || currentSource === 'google';
  }
  return false;
}

/**
 * Normalize a URL for tab/URL identity comparison: strip hash + trailing
 * slash, and normalize the query string (tracking params dropped, remaining
 * sorted) so SPA URL variants collapse to the same key.
 */
function normalizeUrlForDedup(url: string): string {
  try {
    const u = new URL(url);
    const path = u.pathname.length > 1 ? u.pathname.replace(/\/+$/, '') : u.pathname;
    return `${u.protocol}//${u.hostname.toLowerCase()}${path}${normalizedQueryForDedup(u.search)}${u.hash}`;
  } catch {
    return url;
  }
}

function normalizeMetaUrl(url: string): string {
  try {
    const u = new URL(url);
    u.hash = '';
    if (u.pathname.length > 1 && u.pathname.endsWith('/')) {
      u.pathname = u.pathname.replace(/\/+$/, '');
    }
    return u.toString();
  } catch {
    const noHash = url.split('#')[0] || url;
    return noHash.length > 8 && noHash.endsWith('/') ? noHash.replace(/\/+$/, '') : noHash;
  }
}

/**
 * 把标题按来源门控落到一组标签上（广播与原生 meta 共用）。
 */
function applyTitleToTabs(
  tabs: { id: string; title: string }[],
  cleanUrl: string,
  title: string,
  source: MetaSource,
): void {
  const state = useAppStore.getState();
  for (const tab of tabs) {
    const applied = applyBroadcastTitle(tab, cleanUrl, title, source, titleSourceRef.get(tab.id));
    if (applied) {
      state.browserUpdateTab(tab.id, { title, titleResolved: true });
      titleSourceRef.set(tab.id, source);
    }
  }
}

/**
 * 广播（服务端 meta 缓存更新）→ 标签/历史标题。
 *
 * 模块级函数：广播处理器与原生 meta 接线共用 `applyTitleToTabs`；订阅只在
 * App 根挂载一次（`useGlobalBrowserMeta`）。函数只读写 store，不依赖 React 状态。
 */
export function applyMetaBroadcast(p: PageMetaUpdatedPayload): void {
  applyBroadcastUpdate(p); // 镜像更新（Task 7）
  const state = useAppStore.getState();
  pruneTitleSources(new Set(state.browserTabs.map((tab) => tab.id)));
  const cleanUrl = normalizeMetaUrl(p.url);
  const matchingTabs = state.browserTabs.filter(
    (t) => normalizeUrlForDedup(normalizeMetaUrl(t.url)) === normalizeUrlForDedup(cleanUrl),
  );
  applyTitleToTabs(matchingTabs, cleanUrl, p.title, p.source);
  if (
    matchingTabs.length > 0 ||
    state.browserHistory.some((h) => historyDedupKey(h.url) === historyDedupKey(cleanUrl))
  ) {
    state.browserUpdateHistoryTitle(cleanUrl, p.title || getCachedTitle(cleanUrl));
  }
}

export function handlePageMeta(meta: PageMeta, source: MetaSource = 'http'): void {
  const isFileMeta = /^file:\/\//i.test(meta.url);
  if (!/^https?:\/\//i.test(meta.url) && !isFileMeta) {
    return;
  }
  // 生效来源：服务端返回的 meta.source 优先（TTL 命中/缓存读取的真实 title_source），
  // 缺省时回退调用方来源（iframe/地址栏渲染期事件）——防止 com 权威条目被
  // 广播/上报为 http 而冻结后续合法 com 更新。
  const effectiveSource: MetaSource = (meta.source as MetaSource | undefined) ?? source;
  // 本地渲染期事件（iframe/地址栏）：先同步落地 store（保持即时性），再异步上报服务端合并
  applyBroadcastUpdate({
    url: meta.url,
    title: meta.title,
    faviconUrl: meta.favicon,
    faviconDataUri: meta.faviconDataUri || '',
    source: effectiveSource,
  });
  const state = useAppStore.getState();
  pruneTitleSources(new Set(state.browserTabs.map((tab) => tab.id)));
  const cleanUrl = normalizeMetaUrl(meta.url);
  const activeTab = state.browserTabs.find((t) => t.id === state.browserActiveTabId);
  const exact = state.browserTabs.find(
    (t) => normalizeUrlForDedup(normalizeMetaUrl(t.url)) === normalizeUrlForDedup(cleanUrl),
  );
  if (exact) {
    applyTitleToTabs(
      state.browserTabs.filter(
        (x) => normalizeUrlForDedup(normalizeMetaUrl(x.url)) === normalizeUrlForDedup(cleanUrl),
      ),
      cleanUrl,
      meta.title,
      effectiveSource,
    );
    state.browserUpdateHistoryTitle(cleanUrl, meta.title || getCachedTitle(cleanUrl));
  } else if (activeTab) {
    const urlChanged =
      normalizeUrlForDedup(normalizeMetaUrl(activeTab.url)) !== normalizeUrlForDedup(cleanUrl);
    const shouldTitle =
      !urlChanged &&
      applyBroadcastTitle(
        activeTab,
        cleanUrl,
        meta.title,
        effectiveSource,
        titleSourceRef.get(activeTab.id),
      );
    state.browserUpdateTab(activeTab.id, {
      url: cleanUrl,
      title: shouldTitle ? meta.title : activeTab.title,
      titleResolved: shouldTitle,
    });
    if (shouldTitle) {
      titleSourceRef.set(activeTab.id, effectiveSource);
    }
    state.browserUpdateHistoryTitle(cleanUrl, meta.title || getCachedTitle(cleanUrl));
  }
  if (!isFileMeta) {
    void pageMetaClient.report(
      { url: meta.url, title: meta.title, favicon: meta.favicon },
      effectiveSource,
    );
  }
}

/**
 * 订阅服务端 meta 广播（`page-meta-updated`）。App 根挂载一次即可：
 * 中心宿主标签、未挂载右侧浏览器面板时的面板标签都依赖它更新标题。
 */
export function useBrowserPageMeta(): { handlePageMeta: typeof handlePageMeta } {
  useEffect(() => pageMetaClient.subscribeUpdated(applyMetaBroadcast), []);
  useEffect(
    () =>
      useAppStore.subscribe((state, previous) => {
        if (state.browserTabs !== previous.browserTabs) {
          pruneTitleSources(new Set(state.browserTabs.map((tab) => tab.id)));
        }
      }),
    [],
  );
  return { handlePageMeta };
}
