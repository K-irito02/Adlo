import React from 'react';
import type { PluginSummary } from '@shared/ipc/plugin';
import { useAppStore } from '@stores/slicedStore';
import type { PluginBusHost } from '@shared/ipc/plugin-bus';
import { handlePluginBusRequest } from '@shared/ipc/plugin-bus';

interface PluginSandboxProps {
  plugin: PluginSummary;
  url: string;
}

/**
 * 插件面板沙箱：`sandbox="allow-scripts"`（不带 `allow-same-origin`）→ opaque origin，
 * 插件拿不到宿主 Cookie / localStorage / 全局对象。所有能力调用只经受控消息总线。
 *
 * 组件卸载即销毁 iframe；父组件只在「插件 tab 激活 + 选中已启用插件」时挂载它。
 */
export function PluginSandbox({ plugin, url }: PluginSandboxProps) {
  const frameRef = React.useRef<HTMLIFrameElement>(null);

  React.useEffect(() => {
    let cancelled = false;
    const handleMessage = (event: MessageEvent) => {
      const frame = frameRef.current;
      if (!frame || event.source !== frame.contentWindow) {
        return;
      }
      // sandbox 不带 allow-same-origin 时，插件文档的 origin 序列化为 "null"。
      if (event.origin !== 'null') {
        return;
      }
      const context = { pluginId: plugin.id, version: plugin.version, grants: plugin.grants };
      // 注入目标取「当前活动浏览器标签」：插件不知道标签 id，也不该由它指定。
      const host: PluginBusHost = {
        readStorage: (id, key) => window.digitalLife.plugin.readStorage(id, key),
        writeStorage: (id, key, value) => window.digitalLife.plugin.writeStorage(id, key, value),
        deleteStorage: (id, key) => window.digitalLife.plugin.deleteStorage(id, key),
        injectContent: (id) =>
          window.digitalLife.plugin.injectContent(
            id,
            useAppStore.getState().browserActiveTabId ?? '',
          ),
        // 翻译模型下载/卸载：面板据此让用户按需下载，不必去首启向导。
        translate: {
          status: () => window.digitalLife.translate.status(),
          install: (source, target) => window.digitalLife.translate.install(source, target),
          uninstall: (source, target) => window.digitalLife.translate.uninstall(source, target),
        },
      };
      void handlePluginBusRequest(context, event.data, host).then((response) => {
        // 异步返回时插件可能已切换/卸载：丢弃，避免把旧请求的应答投给新文档。
        if (!response || cancelled) {
          return;
        }
        frame.contentWindow?.postMessage(response, '*');
      });
    };

    window.addEventListener('message', handleMessage);
    return () => {
      cancelled = true;
      window.removeEventListener('message', handleMessage);
    };
  }, [plugin.id, plugin.version, plugin.grants, url]);

  return (
    <iframe
      ref={frameRef}
      title={plugin.name}
      src={url}
      sandbox="allow-scripts"
      referrerPolicy="no-referrer"
      style={{
        width: '100%',
        height: 320,
        border: 0,
        borderTop: '1px solid var(--adl-border-subtle, rgba(127, 127, 127, 0.24))',
        background: 'transparent',
      }}
    />
  );
}
