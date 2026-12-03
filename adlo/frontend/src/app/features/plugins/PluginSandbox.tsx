import React from 'react';
import type { PluginSummary } from '@shared/ipc/plugin';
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
      void handlePluginBusRequest(context, event.data, window.digitalLife.plugin).then(
        (response) => {
          // 异步返回时插件可能已切换/卸载：丢弃，避免把旧请求的应答投给新文档。
          if (!response || cancelled) {
            return;
          }
          frame.contentWindow?.postMessage(response, '*');
        },
      );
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
