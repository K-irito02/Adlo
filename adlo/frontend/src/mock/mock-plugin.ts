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
};
