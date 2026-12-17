/**
 * 变更类别 → 受影响门禁的判定表（单一来源）。
 *
 * `check:changed` 用它决定每个类别作用域脚本是否上场；规则与
 * `.husky/pre-commit` 的 HAS_TS / HAS_CSS / HAS_RUST 谓词同口径。
 * 全仓零基线不变量仍由 `check:repo` 与 pre-commit 覆盖，不在这里判。
 */
export function planChangedGates({ changed = [], rustChanged = false } = {}) {
  const hasTs = changed.some((file) => /\.(ts|tsx)$/.test(file));
  const hasCss = changed.some((file) => /\.css$/.test(file));
  const hasUiCss = changed.some((file) => /^src\/.*\.css$/.test(file));
  return {
    cssArchitecture: hasCss,
    cssGlobals: hasCss,
    cssCascade: hasCss,
    cssVars: hasCss,
    deadCode: hasTs,
    testSelectors: hasTs,
    sourceAssertions: hasTs,
    cssGuardTests: hasTs || hasCss,
    rustPlatformCfg: rustChanged,
    unsafeSafety: rustChanged,
    uiEvidence: hasUiCss,
    noCjkSource: hasTs,
  };
}
