/* eslint-disable react-refresh/only-export-components */
// 本文件必须同时导出 `PluginLogo`（组件）与 `fallbackVariant`（纯函数）：变体派生
// 就是这个组件的私有规则，拆成独立模块只会让「改图标规则要开两个文件」，
// 而测试要直接断言派生结果。同仓库 `charts/` 等处沿用同样的 file-level 关闭。
import React from 'react';
import type { PluginSummary } from '@shared/ipc/plugin';
import {
  IconCpu,
  IconDatabase,
  IconPlug,
  IconShield,
  IconSparkles,
  IconWand,
  type IconComponent,
} from '@icons';

const LOGO_SIZE = 14;

/**
 * 兜底图标用两个独立维度相乘来区分插件：字形（`glyph`）× 色相（`hue`）。
 *
 * 色相在 `var(--accent)` 上旋转：亮 / 暗两套主题里它分别是 `#2563eb` / `#60a5fa`
 * 的饱和蓝，`hue-rotate` 才有可旋转的彩度。上一版把 `filter: hue-rotate` 直接
 * 加在继承 `--text-secondary` 的灰色图标上，灰色不带色相，36 档渲染结果相同；
 * 本版先给容器指定 `color: var(--accent)`，再旋转。
 *
 * 组合空间：6 个字形 × 36 档色相 = 216 种。
 */
const HUE_STEPS = 36;
const HUE_STEP_DEG = 360 / HUE_STEPS;

/**
 * 插件兜底图标字形族（插件不分区，全部共用同一族）。
 *
 * 只挑 `@icons` 里的中性图标，不采用品牌 logo（`IconProfilePowerShell` /
 * `IconProfileBash` / `IconProfileCmd` / `IconDeepSeek`）——把品牌图标当成通用
 * 插件兜底，会让人误以为插件就是那个产品。
 */
export const PLUGIN_GLYPHS: readonly IconComponent[] = [
  IconPlug,
  IconWand,
  IconSparkles,
  IconCpu,
  IconDatabase,
  IconShield,
];

/**
 * 由插件 id 稳定派生兜底图标的外观。
 *
 * 用 FNV-1a 而不是 `Math.random`：同一插件每次渲染必须一致，否则列表滚动、
 * 面板重挂载时图标会跳变。id 决定族内字形下标与色相。
 */
export function fallbackVariant(pluginId: string): { glyph: number; hue: number } {
  let hash = 2166136261;
  for (let i = 0; i < pluginId.length; i += 1) {
    hash ^= pluginId.charCodeAt(i);
    hash = Math.imul(hash, 16777619) >>> 0;
  }
  const glyph = hash % PLUGIN_GLYPHS.length;
  // 取高位而不是与字形同源的低位，避免字形相同的 id 在色相上也成组。
  const hue = ((hash >>> 8) % HUE_STEPS) * HUE_STEP_DEG;
  return { glyph, hue };
}

/**
 * 兜底图标：先给容器上饱和基色，再用 `filter: hue-rotate` 旋转到该 id 的色相。
 *
 * `hue === 0` 时省略 `filter`：`hue-rotate(0deg)` 是空操作，省掉让 DOM 干净一点。
 * 颜色只走 `var(--accent)`，没有任何字面色值。
 */
function GlyphFallback({ pluginId }: { pluginId: string }) {
  const { glyph, hue } = fallbackVariant(pluginId);
  const Icon = PLUGIN_GLYPHS[glyph] ?? PLUGIN_GLYPHS[0];
  const style: React.CSSProperties = { color: 'var(--accent)' };
  if (hue !== 0) {
    style.filter = `hue-rotate(${hue}deg)`;
  }
  return (
    <span aria-hidden="true" style={style}>
      <Icon size={LOGO_SIZE} decorative />
    </span>
  );
}

/**
 * 插件 logo：优先用清单声明的 `icon`，缺失或加载失败时回落到按插件 id 派生的兜底图标。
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
  /** 只需要 id 与图标字段：墓碑也复用同一组件，不必伪造完整 `PluginSummary`。 */
  plugin: Pick<PluginSummary, 'id' | 'icon'>;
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
        <GlyphFallback pluginId={plugin.id} />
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
