/**
 * 终端切片类型定义与常量
 * 从 terminalSlice.ts 提取，避免循环依赖
 */
import { createUiId } from '../shared';
import type { WslDetectionResult } from '@shared/ipc/env';
import type { TerminalProfile } from '../types';
import type { TabLocation } from './tabLocation';

type TerminalPaneStatus = 'idle' | 'running' | 'terminated';

/**
 * 一个终端标签内的一个实时终端窗口，对应一个**独立 PTY 会话**。
 * `id` 稳定不变（`createUiId('pane')`）；`sessionId` 落盘但**重启忽略并重建**。
 */
export interface TerminalPane {
  id: string;
  sessionId?: string;
  profile: TerminalProfile;
  status: TerminalPaneStatus;
  label?: string;
  colorIndex: number;
}

export interface TerminalTabState {
  id: string;
  workspaceId: string;
  title: string;
  profile: TerminalProfile;
  panes: TerminalPane[];
  activePaneId?: string;
  sortOrder: number;
  location?: TabLocation;
}

// 注意：“命令历史（最近命令）”功能已彻底删除，不再保留 CommandHistoryEntry 与
// TERMINAL_COMMAND_HISTORY_KEY。旧版本 localStorage 中的孤儿键无需迁移，会自然废弃。

// 本地存储键已迁至 persisted/registry.ts（adl:terminal.* 命名空间，Task 10）。
// 此处不再导出任何 adl-ui:terminal-* / adl-terminal:* 遗留字面量，旧键由启动清理删除。

/** 已注入的 WSL 发行版条目（持久化在终端设置中）。 */
export type InjectedWslStatus = 'active' | 'deleted' | 'invalid';

export interface InjectedWslProfile {
  name: string;
  version: number | null;
  status: InjectedWslStatus;
  /**
   * 是否仍列在三处终端入口（工具栏 shell 选择器 / 侧栏默认终端二级菜单 / 新建终端选择器）。
   * 失效项首次被点选或用于打开终端后置 false，同步从三处移出；设置组仍保留该行由用户手动移出。
   */
  inMenus: boolean;
}

const WSL_PROFILE_PREFIX = 'wsl:' as const;

export function wslProfileId(name: string): TerminalProfile {
  return `${WSL_PROFILE_PREFIX}${name}`;
}

export function wslDistroNameFromProfile(profile: string): string | null {
  if (!profile.startsWith(WSL_PROFILE_PREFIX)) {
    return null;
  }
  const name = profile.slice(WSL_PROFILE_PREFIX.length);
  return name.length > 0 ? name : null;
}

export function isWslProfile(profile: string): profile is `wsl:${string}` {
  return wslDistroNameFromProfile(profile) !== null;
}

const TERMINAL_PROFILE_SET = new Set<string>(['powershell', 'bash', 'cmd']);

export function isTerminalProfile(value: unknown): value is TerminalProfile {
  return typeof value === 'string' && (TERMINAL_PROFILE_SET.has(value) || isWslProfile(value));
}

/** 终端类型展示文案：内置类型固定名；WSL profile 直接用发行版名称（不带 WSL 前缀）。 */
export function terminalProfileLabel(profile: TerminalProfile): string {
  if (profile === 'powershell') {
    return 'PowerShell';
  }
  if (profile === 'bash') {
    return 'Bash';
  }
  if (profile === 'cmd') {
    return 'CMD';
  }
  const distro = wslDistroNameFromProfile(profile);
  return distro ?? profile;
}

/** 三处终端入口同源的可选项：内置三型 + `inMenus` 的已注入 WSL（失效项也保留在菜单中直到首次点选）。 */
export function terminalProfileOptions(
  injected: readonly InjectedWslProfile[],
): { value: TerminalProfile; label: string }[] {
  const builtins: TerminalProfile[] = ['powershell', 'bash', 'cmd'];
  return [
    ...builtins.map((profile) => ({ value: profile, label: terminalProfileLabel(profile) })),
    ...injected
      .filter((entry) => entry.inMenus)
      .map((entry) => {
        const profile = wslProfileId(entry.name);
        return { value: profile, label: terminalProfileLabel(profile) };
      }),
  ];
}

/** 已注入 WSL 条目的读盘校验器：逐项校验，任一非法即整体拒绝。 */
export function readInjectedWslProfiles(raw: unknown): InjectedWslProfile[] | undefined {
  if (!Array.isArray(raw)) {
    return undefined;
  }
  const result: InjectedWslProfile[] = [];
  for (const item of raw) {
    if (typeof item !== 'object' || item === null || Array.isArray(item)) {
      return undefined;
    }
    const record = item as Record<string, unknown>;
    if (typeof record.name !== 'string' || record.name.length === 0) {
      return undefined;
    }
    if (
      record.version !== null &&
      (typeof record.version !== 'number' || !Number.isFinite(record.version))
    ) {
      return undefined;
    }
    if (record.status !== 'active' && record.status !== 'deleted' && record.status !== 'invalid') {
      return undefined;
    }
    if (typeof record.inMenus !== 'boolean') {
      return undefined;
    }
    result.push({
      name: record.name,
      version: record.version as number | null,
      status: record.status,
      inMenus: record.inMenus,
    });
  }
  return result;
}

/**
 * 最近一次手动检测结果快照的读盘校验器。
 * `null` 合法（未检测或已重置）；对象需满足 `{ supported, distros[] }` 完整形状，
 * 任一发行版字段非法即整体拒绝，回退存储层 fallback（`null`）。
 */
export function readWslDetectionResult(raw: unknown): WslDetectionResult | null | undefined {
  if (raw === null) {
    return null;
  }
  if (typeof raw !== 'object' || Array.isArray(raw)) {
    return undefined;
  }
  const record = raw as Record<string, unknown>;
  if (typeof record.supported !== 'boolean' || !Array.isArray(record.distros)) {
    return undefined;
  }
  const distros: WslDetectionResult['distros'] = [];
  for (const item of record.distros) {
    if (typeof item !== 'object' || item === null || Array.isArray(item)) {
      return undefined;
    }
    const entry = item as Record<string, unknown>;
    if (typeof entry.name !== 'string' || entry.name.length === 0) {
      return undefined;
    }
    if (typeof entry.version !== 'number' || !Number.isFinite(entry.version)) {
      return undefined;
    }
    if (typeof entry.isDefault !== 'boolean') {
      return undefined;
    }
    if (
      typeof entry.duplicateCount !== 'number' ||
      !Number.isInteger(entry.duplicateCount) ||
      entry.duplicateCount < 1
    ) {
      return undefined;
    }
    distros.push({
      name: entry.name,
      version: entry.version,
      isDefault: entry.isDefault,
      duplicateCount: entry.duplicateCount,
    });
  }
  return { supported: record.supported, distros };
}

/**
 * profile 白名单的**唯一**读盘校验器（Task 10 R2）。
 *
 * 登记表条目的 `read` 声明与 terminalComposite 的回退链都必须引用它 ——
 * 本应用对"合法 profile"只能有一份定义，否则某处弱化过的判定会绕过登记表
 * 的拒绝分支，把已判损坏的值重新写回 store。
 */
export function readTerminalProfile(raw: unknown): TerminalProfile | undefined {
  return isTerminalProfile(raw) ? raw : undefined;
}

const TERMINAL_PANE_STATUS_SET: Record<TerminalPaneStatus, true> = {
  idle: true,
  running: true,
  terminated: true,
};

/**
 * 由给定 profile 与颜色下标创建一个全新的空窗格（`status: 'idle'`，无会话）。
 * 可选的 `paneId` 供四向分屏预先分配 id（布局树需在写入 store 前按新 id 落位）。
 */
export function createTerminalPane(
  profile: TerminalProfile,
  colorIndex: number,
  paneId?: string,
): TerminalPane {
  return { id: paneId ?? createUiId('pane'), profile, status: 'idle', colorIndex };
}

/**
 * 标注限 1 个码点：按 Unicode 码点取首个，避免把代理对 / emoji 截半。
 * 卡片内联输入与两处 Hook 共用同一实现（输入框不设 `maxLength`，提交时统一在此收口）；
 * 空串表示清除标注。
 */
export function clampPaneLabel(value: string): string {
  return Array.from(value).slice(0, 1).join('');
}

/**
 * 单个窗格的读盘校验器：任一字段非法即返回 `undefined`（拒绝该项）。
 * 可选字段 `sessionId` / `label` 仅在存在时要求为 string（缺失合法）。
 */
export function readTerminalPane(raw: unknown): TerminalPane | undefined {
  if (typeof raw !== 'object' || raw === null || Array.isArray(raw)) {
    return undefined;
  }
  const record = raw as Record<string, unknown>;
  if (typeof record.id !== 'string') {
    return undefined;
  }
  if (!isTerminalProfile(record.profile)) {
    return undefined;
  }
  if (
    typeof record.status !== 'string' ||
    !(TERMINAL_PANE_STATUS_SET as Record<string, true>)[record.status]
  ) {
    return undefined;
  }
  if (typeof record.colorIndex !== 'number') {
    return undefined;
  }
  if (record.sessionId !== undefined && typeof record.sessionId !== 'string') {
    return undefined;
  }
  if (record.label !== undefined && typeof record.label !== 'string') {
    return undefined;
  }
  const pane: TerminalPane = {
    id: record.id,
    profile: record.profile,
    status: record.status as TerminalPaneStatus,
    colorIndex: record.colorIndex,
  };
  if (typeof record.sessionId === 'string') {
    pane.sessionId = record.sessionId;
  }
  if (typeof record.label === 'string') {
    pane.label = record.label;
  }
  return pane;
}

/**
 * 窗格数组读盘校验器：非数组 → `undefined`；数组内**逐项**校验，
 * 任一非法项即整体判为不合法（`undefined`）—— 与 `readObjectArray` 的
 * 「整项拒绝」一致，绝不逐项剔除畸形元素后继续（否则畸形窗格会被原样写回 store）。
 */
export function readTerminalPanes(raw: unknown): TerminalPane[] | undefined {
  if (!Array.isArray(raw)) {
    return undefined;
  }
  const panes: TerminalPane[] = [];
  for (const item of raw) {
    const pane = readTerminalPane(item);
    if (pane === undefined) {
      return undefined;
    }
    panes.push(pane);
  }
  return panes;
}

/** 活动窗格：优先匹配 `activePaneId`，否则回退首个窗格；无窗格时 `undefined`。 */
export function activePaneOf(tab: TerminalTabState): TerminalPane | undefined {
  return tab.panes.find((pane) => pane.id === tab.activePaneId) ?? tab.panes[0];
}

/** 返回 0..N 中第一个未被占用的颜色下标；0..N-1 全部占用时返回 `panes.length`。 */
export function nextPaneColorIndex(panes: TerminalPane[]): number {
  const used = new Set(panes.map((pane) => pane.colorIndex));
  let index = 0;
  while (used.has(index)) {
    index += 1;
  }
  return index;
}

/**
 * 由标签数组构建 id → 标签映射（`terminalTabsById`）。
 *
 * 放在叶子模块：终端的 setter（terminalSlice）与跨键水合（terminalComposite）
 * 需要**同一份**语义，同一段逻辑不允许在两处各写一遍。
 */
export function buildTabsById(tabs: TerminalTabState[]): Record<string, TerminalTabState> {
  const result: Record<string, TerminalTabState> = {};
  for (const tab of tabs) {
    result[tab.id] = tab;
  }
  return result;
}

// Constants
export const TERMINAL_NAVIGATOR_WIDTH_MIN = 180;
export const TERMINAL_NAVIGATOR_WIDTH_MAX = 300;
export const DEFAULT_TERMINAL_NAVIGATOR_WIDTH = TERMINAL_NAVIGATOR_WIDTH_MIN;

/** 终端字号：默认 13，可调 10–24（更多操作 → 增大/减小字号，持久化）。 */
export const TERMINAL_FONT_SIZE_DEFAULT = 13;
export const TERMINAL_FONT_SIZE_MIN = 10;
export const TERMINAL_FONT_SIZE_MAX = 24;

/** 字号钳制：非有限数（含 Infinity/NaN）一律回默认——视为脏输入而非越界，不钳 MAX。 */
export function clampTerminalFontSize(value: unknown): number {
  if (typeof value !== 'number' || !Number.isFinite(value)) {
    return TERMINAL_FONT_SIZE_DEFAULT;
  }
  return Math.max(TERMINAL_FONT_SIZE_MIN, Math.min(TERMINAL_FONT_SIZE_MAX, Math.round(value)));
}
