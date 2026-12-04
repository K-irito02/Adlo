import React from 'react';
import type { PluginSummary } from '@shared/ipc/plugin';
import { IconGlobe, IconTerminal, IconPlug } from '@icons';

const LOGO_SIZE = 14;

function DomainFallback({ domain }: { domain: string }) {
  if (domain === 'browser') {
    return <IconGlobe size={LOGO_SIZE} decorative />;
  }
  if (domain === 'terminal') {
    return <IconTerminal size={LOGO_SIZE} decorative />;
  }
  return <IconPlug size={LOGO_SIZE} decorative />;
}

/**
 * 插件 logo（票 12 延后项）：优先用清单声明的 `icon`，缺失或加载失败时回落域图标。
 *
 * `pluginUrl` 由调用方传入（`plugin.panelUrl(plugin.id, icon)`），保证桌面 `plugin://`
 * 与浏览器 `/plugin-asset` 两端口径一致；资源本身仍受内核的越界/体积校验。
 *
 * 用 `<img>` 而不是背景图：加载失败能触发 `onError` 回落，且不依赖宿主 CSS 变量。
 */
export function PluginLogo({
  plugin,
  pluginUrl,
  className,
}: {
  plugin: PluginSummary;
  /** 把副本内相对路径解析成可加载 URL；缺省用宿主桥接的 `panelUrl`。 */
  pluginUrl?: ((entry: string) => string) | null;
  className?: string;
}) {
  const [failed, setFailed] = React.useState(false);
  const icon = plugin.icon;
  const resolver =
    pluginUrl === undefined
      ? (entry: string) => window.digitalLife.plugin.panelUrl(plugin.id, entry)
      : pluginUrl;
  const src = icon && resolver && !failed ? resolver(icon) : null;
  if (!src) {
    return (
      <span className={className} aria-hidden="true">
        <DomainFallback domain={plugin.domain} />
      </span>
    );
  }
  return (
    <span className={className} aria-hidden="true">
      <img
        className="adl-plugin-logo__img"
        src={src}
        alt=""
        draggable={false}
        onError={() => setFailed(true)}
      />
    </span>
  );
}
