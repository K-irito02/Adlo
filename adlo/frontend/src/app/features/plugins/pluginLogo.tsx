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
  IconHash,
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
 *
 * 注意：`hue` 现在只作为**调色板选择器**使用（见 `PALETTE_STEP_DEG`），
 * 不再用于 `filter: hue-rotate`——36 档保留是为了让 `glyph:hue` 派生值高度分散。
 */
const HUE_STEPS = 36;
const HUE_STEP_DEG = 360 / HUE_STEPS;

/**
 * 兜底图标的调色板：全部来自主题 token，亮暗两套都有同语义的对应值。
 *
 * 选色依据「肉眼可分辨」而不是色相环距离：
 * - `--accent` 蓝、`--success` 绿、`--warning` 琥珀、`--accent-violet` 紫、
 *   `--text-secondary` 中性灰（保留原来的默认观感）。
 * - 刻意避开 `--info`：暗色主题里它与 `--accent` 同为 `#60a5fa`，两个槽位会重色。
 */
const VARIANT_COLORS = [
  'var(--accent)',
  'var(--success)',
  'var(--warning)',
  'var(--accent-violet)',
  'var(--text-secondary)',
] as const;

/** 每个调色板槽位覆盖的色相宽度（5 槽 × 72° = 360°）。 */
const PALETTE_STEP_DEG = 360 / VARIANT_COLORS.length;

/**
 * 字形族：域只决定「像什么」，同域内的区分交给 `glyph` 下标，`hue` 兜余下差异。
 *
 * 列表长度不足 4 时按下标取模循环（某些域在图标库里确实凑不出 4 个合规字形，
 * 此时宁可重复字形也不硬造语义不符的图标）。
 */
const DOMAIN_GLYPHS: Record<string, readonly IconComponent[]> = {
  // 浏览器域：4 个 Globe 变体，语义一致且轮廓差异明显。
  browser: [IconGlobe, IconGlobeSearch, IconGlobeSettings, IconGlobePlus],
  // 终端域：3 个中性字形——终端窗、终端目录、`#`（shell 提示符）。
  // 图标库没有更多非品牌终端字形（PowerShell / Bash / Cmd 是品牌 logo，用给通用插件会误导）。
  terminal: [IconTerminal, IconTerminalDirectory, IconHash],
};

/** 未登记域（含 app 等）的通用字形族。 */
const DEFAULT_GLYPHS: readonly IconComponent[] = [IconPlug, IconWand, IconSparkles];

/**
 * 由插件 id 稳定派生兜底图标的外观。
 *
 * 用 FNV-1a 而不是 `Math.random`：同一插件每次渲染必须一致，否则列表滚动、
 * 面板重挂载时图标会跳变。域只决定字形族（Globe / Terminal / Plug…），
 * id 决定同域内的区分度。
 *
 * `hue` 保留 `{ glyph, hue }` 的公开形状（测试按它断言分布），但它现在只是
 * **调色板选择器的中间量**：`variantColorIndex` 把 360° 均分成调色板槽位。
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
 * 兜底图标的调色板下标（`0..VARIANT_COLORS.length-1`），由 id 稳定派生。
 *
 * 只暴露下标而不是颜色字符串，调用方再做 `VARIANT_COLORS[idx]`，这样测试能断言
 * 「下标确定且在范围内」，而不必去解析 CSS 变量名。
 */
export function variantColorIndex(pluginId: string, domain: string): number {
  const { hue } = fallbackVariant(pluginId, domain);
  return Math.floor(hue / PALETTE_STEP_DEG) % VARIANT_COLORS.length;
}

/**
 * 兜底图标：字形 + 调色板双信号区分同域插件。
 *
 * **为什么不再用 `filter: hue-rotate`**：图标是内联 SVG 并继承 `currentColor`，
 * 而容器 CSS（`.adl-plugin-list__logo`）把它设成 `--text-secondary`——一个无彩度
 * 的灰色。灰色没有可度量的色相，`hue-rotate` 作用其上是不产生任何像素变化的
 * 数学空操作（36 档「色相」在屏幕上完全一样）。因此改为直接给容器指定
 * `color: var(--…)`：从主题调色板里挑一个槽位，保持「颜色必须走 CSS 变量」的约束，
 * 同时在亮 / 暗两套主题下都真实可见。
 */
function DomainFallback({ pluginId, domain }: { pluginId: string; domain: string }) {
  const { glyph } = fallbackVariant(pluginId, domain);
  const glyphs = DOMAIN_GLYPHS[domain] ?? DEFAULT_GLYPHS;
  const Icon = glyphs[glyph % glyphs.length];
  return (
    <span aria-hidden="true" style={{ color: VARIANT_COLORS[variantColorIndex(pluginId, domain)] }}>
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
