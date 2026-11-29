import type { HarnessVersionCatalog, HarnessVersionStatus } from './harnessVersionBridge';

/** 「检查更新」最终要提示的单个通道。 */
export interface HarnessUpdateCandidate {
  channel: 'stable' | 'prerelease';
  version: string;
}

interface ParsedVersion {
  numbers: number[];
  prerelease: string[];
}

/** 解析 semver 主体（忽略 build 段）；格式不合法返回 null。 */
function parseVersion(version: string): ParsedVersion | null {
  const plus = version.indexOf('+');
  const core = plus === -1 ? version : version.slice(0, plus);
  const dash = core.indexOf('-');
  const main = dash === -1 ? core : core.slice(0, dash);
  const pre = dash === -1 ? [] : core.slice(dash + 1).split('.');
  const parts = main.split('.');
  if (parts.some((part) => part === '')) {
    return null;
  }
  const numbers = parts.map((part) => Number(part));
  if (numbers.length === 0 || numbers.some((n) => !Number.isInteger(n) || n < 0)) {
    return null;
  }
  return { numbers, prerelease: pre };
}

function compareNumeric(a: number, b: number): number {
  if (a === b) {
    return 0;
  }
  return a > b ? 1 : -1;
}

/**
 * 版本序比较（semver 全量，含预发布段）：a < b 返回负数，相等 0，a > b 正数。
 * 任一侧无法解析时返回 null，由调用方回退其它判据。
 */
export function compareHarnessVersions(a: string, b: string): number | null {
  const left = parseVersion(a);
  const right = parseVersion(b);
  if (!left || !right) {
    return null;
  }
  const length = Math.max(left.numbers.length, right.numbers.length);
  for (let i = 0; i < length; i += 1) {
    const diff = compareNumeric(left.numbers[i] ?? 0, right.numbers[i] ?? 0);
    if (diff !== 0) {
      return diff;
    }
  }
  // 正式版 > 同号预发布。
  if (left.prerelease.length === 0 || right.prerelease.length === 0) {
    return compareNumeric(right.prerelease.length, left.prerelease.length);
  }
  const preLength = Math.max(left.prerelease.length, right.prerelease.length);
  for (let i = 0; i < preLength; i += 1) {
    const l = left.prerelease[i];
    const r = right.prerelease[i];
    if (l === undefined || r === undefined) {
      return compareNumeric(right.prerelease.length, left.prerelease.length);
    }
    const lNum = /^\d+$/.test(l) ? Number(l) : null;
    const rNum = /^\d+$/.test(r) ? Number(r) : null;
    if (lNum !== null && rNum !== null) {
      const diff = compareNumeric(lNum, rNum);
      if (diff !== 0) {
        return diff;
      }
      continue;
    }
    // 数字标识符优先级低于字母标识符。
    if (lNum !== null) {
      return -1;
    }
    if (rNum !== null) {
      return 1;
    }
    if (l !== r) {
      return l > r ? 1 : -1;
    }
  }
  return 0;
}

function publishedAtOf(
  catalog: HarnessVersionCatalog | null,
  channel: 'stable' | 'prerelease',
  version: string,
): number | null {
  const entries = channel === 'stable' ? catalog?.stable : catalog?.prerelease;
  const hit = entries?.find((entry) => entry.version === version);
  if (!hit?.publishedAt) {
    return null;
  }
  const time = Date.parse(hit.publishedAt);
  return Number.isNaN(time) ? null : time;
}

/**
 * 检查更新提示的通道选择（提示一次只播报一个通道）。
 *
 * 候选先按「用户当前版本是否有更新」过滤（`hasUpdate` / `hasPrereleaseUpdate`
 * 已由后端按当前选中版本算好）。两个候选同时存在时按发布时间取较晚者
 * （用户确认口径）：正式版更新更晚就只提示正式版，反之只提示预发布。
 * 任一侧发布时间缺失时无法比较时间线，回退版本序，避免提示一个版本号更低的通道。
 */
export function pickHarnessUpdateCandidate(
  status: HarnessVersionStatus,
  catalog: HarnessVersionCatalog | null,
): HarnessUpdateCandidate | null {
  const stable: HarnessUpdateCandidate | null =
    status.hasUpdate && status.latestAvailable
      ? { channel: 'stable', version: status.latestAvailable }
      : null;
  const prerelease: HarnessUpdateCandidate | null =
    status.hasPrereleaseUpdate && status.prereleaseAvailable
      ? { channel: 'prerelease', version: status.prereleaseAvailable }
      : null;
  if (!stable) {
    return prerelease;
  }
  if (!prerelease) {
    return stable;
  }
  const stableAt = publishedAtOf(catalog, 'stable', stable.version);
  const prereleaseAt = publishedAtOf(catalog, 'prerelease', prerelease.version);
  if (stableAt !== null && prereleaseAt !== null) {
    return prereleaseAt > stableAt ? prerelease : stable;
  }
  const order = compareHarnessVersions(prerelease.version, stable.version);
  if (order === null) {
    return stable;
  }
  return order > 0 ? prerelease : stable;
}
