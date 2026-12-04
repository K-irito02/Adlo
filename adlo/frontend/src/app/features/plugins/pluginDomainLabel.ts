import type { CopyDict } from '@i18n/types';

/** 域标签：已知域给本地化名，未知域原样回显（域是开放字符串）。 */
export function pluginDomainLabel(domain: string, t: CopyDict): string {
  if (domain === 'browser') {
    return t.pluginDomainBrowser;
  }
  if (domain === 'terminal') {
    return t.pluginDomainTerminal;
  }
  if (domain === 'app') {
    return t.pluginDomainApp;
  }
  return domain;
}
