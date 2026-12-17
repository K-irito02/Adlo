import type { StoreApi } from 'zustand';
import type { StoreState } from '../StoreState';
import type { TabLocation } from '../slices/tabLocation';

export interface OpenBrowserUrlRequest {
  url?: string;
  title?: string;
  workspaceId?: string;
  folderId?: string;
  location?: TabLocation;
}

/**
 * 浏览器 URL 入口路由：新建标签后按 location 落到中心或右侧浏览器面板。
 * - center：把新标签插入中心标签条（不改面板活动标签，也不切换右侧工具）。
 * - panel（缺省，与 browserOpenTab 默认一致）：新标签留在右侧面板并切到浏览器面板。
 * 返回新建标签 id；browserOpenTab 未返回 id（空串）时原样返回，中心不入标签条。
 */
export function createBrowserOpenActions(
  _set: StoreApi<StoreState>['setState'],
  get: () => StoreState,
) {
  return {
    openBrowserUrl: (request: OpenBrowserUrlRequest): string => {
      const location = request.location ?? 'panel';
      const tabId = get().browserOpenTab(
        request.url,
        request.title,
        request.workspaceId,
        request.folderId,
        location,
      );
      if (location === 'center') {
        if (tabId) {
          get().centerShowBrowserTab(tabId);
        }
        return tabId;
      }
      get().navigateRightTool('browser');
      return tabId;
    },
  };
}
