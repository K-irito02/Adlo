import type { PluginBridge } from '../shared/ipc/plugin';

/**
 * 纯前端 mock：没有文件系统，`list` 返回空登记表，`importFolder` 明确回
 * `NOT_SUPPORTED`（不伪造导入成功）。
 */
export const mockPlugin: PluginBridge = {
  list: async () => ({ ok: true, data: [] }),
  importFolder: async () => ({
    ok: false,
    error: {
      code: 'NOT_SUPPORTED',
      message: 'mock 环境没有插件目录，请在桌面端导入插件',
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
  recordConsent: async () => notSupported(),
  setGrants: async () => notSupported(),
  // 没有任何可加载的沙箱文档：返回空串，界面据此不挂载 iframe。
  panelUrl: () => '',
  // mock 没有真实插件可展示；同步判定恒为「可用」（空表下不会被调用）。
  capabilityUnsupportedReason: () => null,
};

function notSupported() {
  return {
    ok: false as const,
    error: {
      code: 'NOT_SUPPORTED' as const,
      message: 'mock 环境没有插件登记表，请连接 ad-server',
    },
  };
}
