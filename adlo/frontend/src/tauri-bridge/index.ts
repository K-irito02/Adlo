import type { DigitalLifeBridge } from '../shared/ipc/digital-life';
import type { ActivationReport, InjectionReport } from '../shared/ipc/plugin';
import type {
  StorageApplyResult,
  StorageBridge,
  StorageForeignScan,
  StoragePathPatch,
  StoragePreflight,
  StorageStatus,
  TreeCacheOptions,
  TreeCacheStats,
} from '../shared/ipc/storage';
import { createHttpBridge, resolveAdlServerBaseUrl } from '../httpBridge';
import { createPtyWsClient } from '../shared/ipc/pty-ws';
import { createTauriAppBridge } from './tauri-app';
import { createTauriBrowserBridge } from './tauri-browser';
import { createTauriDshBridge } from './tauri-dsh';
import { createTauriOpencodeBridge } from './tauri-opencode';
import { createTauriEnvBridge } from './tauri-env';
import { createTauriReservedBridge } from './tauri-reserved';
import { createTauriWindowBridge } from './tauri-window';
import { createTauriWorkspaceBridge } from './tauri-workspace';
import { createTauriFileSaveBridge } from './tauri-file-save';
import { createTauriUpdateBridge } from './tauri-update';
import { createTauriMediaSessionBridge } from './tauri-media-session';
import { invokeIpc } from './tauri-shared';

/**
 * Compose the Tauri `DigitalLifeBridge` for the narrowed system shell (Task 10):
 * every business domain delegates to [`createHttpBridge`] against the spawned
 * `ad-server` (the desktop's base URL is discovered via `app_get_server_info`),
 * while the system/shell capabilities stay on Tauri invoke: `window`, `app`,
 * `browser`, `reserved`, `workspace.pickDirectory` / `revealInFileManager` /
 * `onFileChanged`. The stream subscriptions use the httpBridge
 * SSE `/event`
 * (the three v1-mapped `subscribe*` plus the raw `subscribeSessionPartEvents`
 * for the S2 PartStore) and the shared `/pty` WebSocket client — identical to
 * the browser preview.
 *
 * @param baseUrl ad-server base URL; when omitted, falls back to
 * `resolveAdlServerBaseUrl()` (used when the engine did not start, e.g. dev).
 */
export function createTauriBridge(baseUrl?: string): DigitalLifeBridge {
  const resolvedBaseUrl = baseUrl ?? resolveAdlServerBaseUrl();
  const http = createHttpBridge({ baseUrl: resolvedBaseUrl });
  const tauriWorkspace = createTauriWorkspaceBridge();
  const tauriFileSave = createTauriFileSaveBridge();
  // Shared `/pty` WebSocket client — both `pty` RPC and `subscribePtyOutput`
  // share one socket (matches the preview `createPtyBridge`).
  const ptyWs = createPtyWsClient(resolvedBaseUrl);
  return {
    ...http,

    // `workspace.pickDirectory` (native folder dialog), `workspace.revealInFileManager`
    // (OS file-manager reveal), `workspace.openInDefaultApp` (OS default player) and
    // `workspace.onFileChanged` (a Tauri channel subscription) are Tauri shell
    // capabilities with NO ad-server HTTP route.
    // 插件面板入口由 `plugin://` 协议提供（Windows → `http://plugin.localhost`），
    // 其余插件业务（含 `uninstall`）仍走 ad-server HTTP，经 `...http` 继承。
    plugin: {
      ...http.plugin,
      panelUrl: (pluginId: string, entry: string) =>
        `http://plugin.localhost/${encodeURIComponent(pluginId)}/${entry
          .split('/')
          .map(encodeURIComponent)
          .join('/')}`,
      // 内容脚本注入是桌面独有的 WebView 能力：判定仍在 ad-server，壳只执行 eval。
      injectContent: (pluginId: string, tabId: string) =>
        invokeIpc<InjectionReport>('plugin_inject_content', { pluginId, tabId }),
      // 标签页激活切换与配置推送同样是桌面独有的 WebView 能力，走原生命令。
      toggleActivation: (pluginId: string, tabId: string, active: boolean) =>
        invokeIpc<ActivationReport>('plugin_toggle_activation', { pluginId, tabId, active }),
      pushConfig: (pluginId: string, tabId: string) =>
        invokeIpc<void>('plugin_push_config', { pluginId, tabId }),
      activePluginsForTab: (tabId: string) =>
        invokeIpc<string[]>('plugin_active_for_tab', { tabId }),
      // 清空插件私有存储由 ad-server 负责（不经过宿主壳），继续走 http 路由；
      // 显式列出便于四端对照。
      clearStorage: (id: string) => http.plugin.clearStorage(id),
      // 桌面壳提供全部能力；覆盖 http 端「浏览器模式不可用」的判定。
      capabilityUnsupportedReason: () => null,
      // 规范正文编译期嵌入桌面壳，落盘到数据根后可被右侧文件面板直接打开。
      localSpecDoc: () => invokeIpc<string>('plugin_local_spec_doc'),
    },

    workspace: {
      ...http.workspace,
      pickDirectory: tauriWorkspace.pickDirectory,
      revealInFileManager: tauriWorkspace.revealInFileManager,
      openInDefaultApp: tauriWorkspace.openInDefaultApp,
      onFileChanged: tauriWorkspace.onFileChanged,
    },

    // `fileSave.saveToFile` (native "Save as…" dialog + write) is a Tauri shell
    // capability with NO ad-server HTTP route — the producing domain hands over
    // the bytes, the shell owns the destination.
    fileSave: tauriFileSave,

    // PTY goes over the shared `/pty` WebSocket client (Task 6 protocol); the
    // terminal panel drives `pty.*` and subscribes to `subscribePtyOutput` over
    // the same socket. No Tauri `pty_*` invoke commands remain (Task 10).
    pty: {
      create: (input) => ptyWs.pty.create(input),
      input: (sessionId, data) => ptyWs.pty.input(sessionId, data),
      resize: (sessionId, cols, rows) => ptyWs.pty.resize(sessionId, cols, rows),
      kill: (sessionId) => ptyWs.pty.kill(sessionId),
      list: () => ptyWs.pty.list(),
      sendKey: (input) => ptyWs.pty.sendKey(input),
      sendMouse: (input) => ptyWs.pty.sendMouse(input),
      sendFocus: (sessionId, gained) => ptyWs.pty.sendFocus(sessionId, gained),
      scroll: (request) => ptyWs.pty.scroll(request),
      search: (request) => ptyWs.pty.search(request),
      setTheme: (sessionId, theme) => ptyWs.pty.setTheme(sessionId, theme),
      paste: (sessionId, text, bracketed) => ptyWs.pty.paste(sessionId, text, bracketed),
      setVisibility: (sessionId, hidden) => ptyWs.pty.setVisibility(sessionId, hidden),
      subscribeFrames: (listener) => ptyWs.pty.subscribeFrames(listener),
      subscribeEvents: (listener) => ptyWs.pty.subscribeEvents(listener),
    },
    subscribePtyOutput: (listener) => ptyWs.subscribePtyOutput(listener),

    // dsh 无专属视图：进程拉起/终止走 ad-server HTTP `/dsh/*`，承载页是普通浏览器
    // 中心标签，其 WebView 归浏览器池所有（见 tauri-dsh.ts）。
    dsh: createTauriDshBridge(http.dsh),
    opencode: createTauriOpencodeBridge(http.opencode),

    // env 无专属视图：检测/安装走 ad-server HTTP `/env/*`，经 httpBridge 透传
    //（见 tauri-env.ts，与 dsh 域同模式）。
    env: createTauriEnvBridge(http.env),

    window: createTauriWindowBridge(),
    app: createTauriAppBridge(),
    browser: createTauriBrowserBridge(),
    reserved: createTauriReservedBridge(),
    update: createTauriUpdateBridge(),
    mediaSession: createTauriMediaSessionBridge(),

    // Storage path management stays on Tauri invoke (Plan C Task 1 commands):
    // the desktop owns the locator writes and the process restart. The
    // migration itself runs on the next launch; `app_restart` is only invoked
    // by the UI after `storage_set_paths` reports `restartRequired === true`.
    storage: {
      getStatus: () => invokeIpc<StorageStatus>('storage_get_status'),
      scanForeign: () => invokeIpc<StorageForeignScan[]>('storage_scan_foreign_cmd'),
      preflight: (patch: StoragePathPatch) =>
        invokeIpc<StoragePreflight>('storage_preflight_cmd', { patch }),
      setPaths: (patch: StoragePathPatch, applyNow: boolean) =>
        invokeIpc<StorageApplyResult>('storage_set_paths', { patch, applyNow }),
      cancelPending: () => invokeIpc<void>('storage_cancel_pending'),
      restartApp: () => invokeIpc<void>('app_restart'),
      // 工作区树缓存（Task 5 `StorageBridge` 三方法）：命令名取自 Task 5 `@command`
      // 注解；对应 `#[tauri::command]` 尚无 Rust 实现，落地前 invoke 报错透传。
      getTreeCacheStats: () => invokeIpc<TreeCacheStats>('storage_tree_cache_stats'),
      setTreeCacheOptions: (opts: TreeCacheOptions) =>
        invokeIpc<void>('storage_tree_cache_options', { opts }),
      clearTreeCache: () => invokeIpc<void>('storage_tree_cache_clear'),
    } satisfies StorageBridge,
  };
}

/**
 * Resolve the ad-server base URL for the desktop shell: invoke the new
 * `app_get_server_info` Tauri command (returns the spawned engine's URL), and
 * fall back to `resolveAdlServerBaseUrl()` when the engine is not running.
 */
export async function resolveTauriServerBaseUrl(): Promise<string> {
  try {
    const info = await invokeIpc<{ baseUrl?: string | null }>('app_get_server_info');
    if (info.ok && info.data?.baseUrl) {
      return info.data.baseUrl;
    }
  } catch {
    // fall through to the default
  }
  return resolveAdlServerBaseUrl();
}

export { isTauriShell } from './tauri-shared';
