import { IconGlobe, IconTerminal, IconPlug } from '@icons';

/**
 * 插件域 → 兜底图标：清单未声明 `icon`、或 `PluginLogo` 加载失败时使用。
 *
 * 树、列表与详情摘要共用同一套映射，避免三处各写一条 if 链后漂移。
 */
export function PluginDomainIcon({ domain }: { domain: string }) {
  if (domain === 'browser') {
    return <IconGlobe size={14} decorative />;
  }
  if (domain === 'terminal') {
    return <IconTerminal size={14} decorative />;
  }
  return <IconPlug size={14} decorative />;
}
