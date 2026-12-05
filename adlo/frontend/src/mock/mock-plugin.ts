import type { PluginBridge } from '../shared/ipc/plugin';

/**
 * 纯前端 mock：没有文件系统，`list` 返回空登记表，`importFolder` 明确回
 * `NOT_SUPPORTED`（不伪造导入成功）。
 *
 * 消息是给开发者看的诊断文本（界面按 `error.code` 决定文案），与 httpBridge 同用英文。
 */
export const mockPlugin: PluginBridge = {
  list: async () => ({ ok: true, data: [] }),
  // mock 没有内嵌目录：内置目录为空表，恢复只能落 NOT_SUPPORTED。
  listBuiltin: async () => ({ ok: true, data: [] }),
  restore: async () => notSupported(),
  importFolder: async () => ({
    ok: false,
    error: {
      code: 'NOT_SUPPORTED',
      message: '[mock] no plugin folder in the mock environment; import on the desktop app',
    },
  }),
  setStatus: async () => notSupported(),
  reconsent: async () => notSupported(),
  uninstall: async () => notSupported(),
  readStorage: async () => notSupported(),
  writeStorage: async () => notSupported(),
  deleteStorage: async () => notSupported(),
  clearStorage: async () => notSupported(),
  injectContent: async () => notSupported(),
  toggleActivation: async () => notSupported(),
  pushConfig: async () => notSupported(),
  activePluginsForTab: async () => ({ ok: true, data: [] }),
  recordConsent: async () => notSupported(),
  setGrants: async () => notSupported(),
  // 没有任何可加载的沙箱文档：返回空串，界面据此不挂载 iframe。
  panelUrl: () => '',
  // 没有宿主文件系统：与导入一致回 NOT_SUPPORTED，不伪造路径。
  // 专属文案：本能力连上 ad-server 也不会变可用，真因是没有宿主文件系统，
  // 不能复用「connect to ad-server」那条登记表诊断（会把排查引向无效路径）。
  localSpecDoc: async () => ({
    ok: false,
    error: {
      code: 'NOT_SUPPORTED',
      message: '[mock] no host filesystem in the mock environment; open the spec on the desktop app',
    },
  }),
  // mock 没有真实插件可展示；同步判定恒为「可用」（空表下不会被调用）。
  capabilityUnsupportedReason: () => null,
};

function notSupported() {
  return {
    ok: false as const,
    error: {
      code: 'NOT_SUPPORTED' as const,
      message: '[mock] no plugin registry in the mock environment; connect to ad-server',
    },
  };
}
