import { IconGlobe, IconTerminal, IconPlug } from '@icons';

/**
 * 插件域 → 兜底图标（清单 `icon` 尚未接入，见票 12 延后项）。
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
