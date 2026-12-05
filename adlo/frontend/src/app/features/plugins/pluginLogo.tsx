/* eslint-disable react-refresh/only-export-components */
// 本文件必须同时导出 `PluginLogo`（组件）与 `fallbackVariant`（纯函数）：变体派生
// 就是这个组件的私有规则，拆成独立模块只会让「改图标规则要开两个文件」，
// 而测试要直接断言派生结果。同仓库 `charts/` 等处沿用同样的 file-level 关闭。
import React from 'react';
import type { PluginSummary } from '@shared/ipc/plugin';
import {
  IconGlobe,
  IconGlobePlus,
  IconGlobeSearch,
  IconGlobeSettings,
  IconPlug,
  IconSparkles,
  IconTerminal,
  IconTerminalDirectory,
  IconWand,
  type IconComponent,
} from '@icons';

const LOGO_SIZE = 14;

/** 每域 4 档字形，只有这 4 个取值（`glyph` 恒小于 4）。 */
const GLYPH_COUNT = 4;
/**
 * 色相档数：4 档字形 × 36 档色相 ⇒ 同域 144 种组合。
 *
 * 取 36 而不是更少的档数是实测结论：20 个同域 id 落进 4×8=32 格时，
 * 不同组合数的期望只有约 15（生日问题），「至少 18 个不同」会变成靠具体 id
 * 碰运气；扩大到 144 格后同一断言才有余量，对任意 id 都成立。
 */
const HUE_STEPS = 36;
const HUE_STEP_DEG = 360 / HUE_STEPS;

/**
 * 字形族：域只决定「像什么」，同域内的区分交给 `glyph` 下标，`hue` 兜余下差异。
 *
 * 列表长度不足 4 时按下标取模循环（某些域在图标库里确实凑不出 4 个合规字形，
 * 此时宁可重复字形也不硬造语义不符的图标）。
 */
const DOMAIN_GLYPHS: Record<string, readonly IconComponent[]> = {
  // 浏览器域：4 个 Globe 变体，语义一致且轮廓差异明显。
  browser: [IconGlobe, IconGlobeSearch, IconGlobeSettings, IconGlobePlus],
  // 终端域：图标库只有两个中性的终端字形（品牌 logo 不用于通用插件，避免误导）。
  terminal: [IconTerminal, IconTerminalDirectory],
};

/** 未登记域（含 app 等）的通用字形族。 */
const DEFAULT_GLYPHS: readonly IconComponent[] = [IconPlug, IconWand, IconSparkles];

/**
 * 由插件 id 稳定派生兜底图标的外观。
 *
 * 用 FNV-1a 而不是 `Math.random`：同一插件每次渲染必须一致，否则列表滚动、
 * 面板重挂载时图标会跳变。域只决定字形族（Globe / Terminal / Plug…），
 * id 决定同域内的区分度。
 */
export function fallbackVariant(pluginId: string, domain: string): { glyph: number; hue: number } {
  let hash = 2166136261;
  for (let i = 0; i < pluginId.length; i += 1) {
    hash ^= pluginId.charCodeAt(i);
    hash = Math.imul(hash, 16777619) >>> 0;
  }
  const domainSalt = domain.length * 31;
  const glyph = (hash + domainSalt) % GLYPH_COUNT;
  // 取高位而不是与字形同源的低位，避免字形相同的 id 在色相上也成组。
  const hue = (((hash >>> 8) + domainSalt) % HUE_STEPS) * HUE_STEP_DEG;
  return { glyph, hue };
}

/**
 * 兜底图标：字形随 id 变化，色相作为次级区分。
 *
 * 图标是内联 SVG 并继承 `currentColor`，所以这里不能内联色值（设计系统要求颜色走
 * CSS 变量），只能用 `filter: hue-rotate` 在保持主题色的前提下做轻微偏移。
 */
function DomainFallback({ pluginId, domain }: { pluginId: string; domain: string }) {
  const { glyph, hue } = fallbackVariant(pluginId, domain);
  const glyphs = DOMAIN_GLYPHS[domain] ?? DEFAULT_GLYPHS;
  const Icon = glyphs[glyph % glyphs.length];
  const style = hue === 0 ? undefined : { filter: `hue-rotate(${hue}deg)` };
  return (
    <span aria-hidden="true" style={style}>
      <Icon size={LOGO_SIZE} decorative />
    </span>
  );
}

/**
 * 插件 logo：优先用清单声明的 `icon`，缺失或加载失败时回落域图标。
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
        <DomainFallback pluginId={plugin.id} domain={plugin.domain} />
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
