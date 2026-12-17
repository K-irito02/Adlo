import React from 'react';
import type { PluginSummary } from '@shared/ipc/plugin';
import { useAppStore } from '@stores/slicedStore';
import type { PluginBusHost } from '@shared/ipc/plugin-bus';
import { handlePluginBusRequest } from '@shared/ipc/plugin-bus';

interface PluginSandboxProps {
  plugin: PluginSummary;
  url: string;
}

/** 面板未报高度前的兜底高度（px）：足够显示「语言对 + 模型」两块而不留大片空白。 */
const DEFAULT_HEIGHT = 240;
/** 面板可用高度上限（px）：超过后由档案页滚动，避免一个面板把整页撑到不可用。 */
const MAX_HEIGHT = 900;
/** 宿主报告的尺寸变化消息（面板自适应高度协议）。 */
const PANEL_RESIZE_KIND = 'adl-panel-resize';

/**
 * 插件面板沙箱：`sandbox="allow-scripts"`（不带 `allow-same-origin`）→ opaque origin，
 * 插件拿不到宿主 Cookie / localStorage / 全局对象。所有能力调用只经受控消息总线。
 *
 * 高度：面板经 `adl-panel-resize` 上报内容高度，宿主按它撑开 iframe，让插件内容
 * 与档案页其余区块在同一层滚动。此前固定 320px 会形成内层滚动条（及其主题差异）。
 *
 * 组件卸载即销毁 iframe；父组件只在「插件 tab 激活 + 选中已启用插件」时挂载它。
 */
export function PluginSandbox({ plugin, url }: PluginSandboxProps) {
  const frameRef = React.useRef<HTMLIFrameElement>(null);
  // 监听器按帧身份（plugin.id + url）常驻，不随插件列表刷新重建；请求处理时
  // 从 ref 读最新 grants / version，避免授权或状态切换期间丢掉在途应答。
  const pluginRef = React.useRef<PluginSummary>(plugin);
  pluginRef.current = plugin;
  const [height, setHeight] = React.useState(DEFAULT_HEIGHT);

  // 语种或主题变化会重建 URL：高度重新量一次，避免上一份内容的高度残留。
  React.useEffect(() => {
    setHeight(DEFAULT_HEIGHT);
  }, [url]);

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
      const payload = event.data as { kind?: unknown; height?: unknown } | null;
      if (payload?.kind === PANEL_RESIZE_KIND) {
        const next = Number(payload.height);
        // 非法值忽略：面板可能报 0（首帧未布局）或字符串，不能因此塌成 0 高。
        if (Number.isFinite(next) && next > 0) {
          setHeight(Math.min(Math.ceil(next), MAX_HEIGHT));
        }
        return;
      }
      const currentPlugin = pluginRef.current;
      const context = {
        pluginId: currentPlugin.id,
        version: currentPlugin.version,
        grants: currentPlugin.grants,
      };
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
  }, [plugin.id, url]);

  return (
    <iframe
      ref={frameRef}
      title={plugin.name}
      src={url}
      sandbox="allow-scripts"
      referrerPolicy="no-referrer"
      style={{
        width: '100%',
        height,
        border: 0,
        display: 'block',
        background: 'transparent',
      }}
    />
  );
}
