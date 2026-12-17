import type { CopyDict } from '@i18n';
import { envDepDescriptorForRow } from '../../../shared/envDeps';

/** 依赖 slug 的本地化展示名（toast/确认框插值必须用它，绝不直接拼接 wire slug）。 */
type DepLabelCopy = Pick<CopyDict, 'environmentDepModel'>;

export function envDepLabel(t: DepLabelCopy, dep: string): string {
  if (dep === 'model') {
    return t.environmentDepModel;
  }
  const labelKey = envDepDescriptorForRow(dep)?.labelKey;
  if (labelKey === undefined) {
    return dep;
  }
  return (t as Record<string, string>)[labelKey] ?? dep;
}
