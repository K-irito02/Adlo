import assert from 'node:assert/strict';
import test from 'node:test';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import {
  classifyChangedPaths,
  planForChanged,
  resolveCssStyleLockTargets,
  resolveFrontendInvocation,
} from './changed-gate-plan.mjs';

const GATE_KEYS = [
  'notices',
  'cssArchitecture',
  'cssGlobals',
  'cssCascade',
  'cssVars',
  'deadCode',
  'testSelectors',
  'sourceAssertions',
  'cssGuardTests',
  'rustPlatformCfg',
  'unsafeSafety',
  'uiEvidence',
  'noCjkSource',
];

test('docs-only changes skip category-scoped scans but request docs checks', () => {
  const plan = planForChanged({ changed: ['docs/architecture/x.md'] });
  for (const key of GATE_KEYS) {
    assert.equal(plan.gates[key], false, `${key} should be skipped for docs-only changes`);
  }
  assert.equal(plan.categories.docs, true);
  assert.equal(plan.docs, true);
  assert.equal(plan.categories.ts, false);
  assert.equal(plan.mjs, false);
  assert.deepEqual(plan.testPlan, { srcChanges: [], cssChanges: [] });
});

test('frontend invocation derives workdir and prefix from the script URL', () => {
  const scriptUrl = new URL('./check-changed.mjs', import.meta.url).href;
  const expectedDir = resolve(dirname(fileURLToPath(import.meta.url)), '..');
  const repoRoot = resolve(expectedDir, '../..');
  const invocation = resolveFrontendInvocation(scriptUrl, repoRoot);
  assert.equal(invocation.cwd, expectedDir);
  assert.equal(invocation.prefix, 'adlo/frontend/');
});

test('TypeScript changes gate TS checks and not CSS or Rust scans', () => {
  const plan = planForChanged({ changed: ['adlo/frontend/src/app/App.tsx'] });
  const g = plan.gates;
  assert.equal(g.notices, false);
  assert.equal(g.deadCode, true);
  assert.equal(g.testSelectors, true);
  assert.equal(g.sourceAssertions, true);
  assert.equal(g.cssGuardTests, true);
  assert.equal(g.noCjkSource, true);
  assert.equal(g.cssArchitecture, false);
  assert.equal(g.cssGlobals, false);
  assert.equal(g.cssCascade, false);
  assert.equal(g.cssVars, false);
  assert.equal(g.uiEvidence, false);
  assert.equal(g.rustPlatformCfg, false);
  assert.equal(g.unsafeSafety, false);
  assert.equal(plan.categories.ts, true);
  assert.equal(plan.steps.typecheck, true);
  assert.deepEqual(plan.testPlan.srcChanges, ['src/app/App.tsx']);
  assert.deepEqual(plan.testPlan.cssChanges, []);
});

test('non-frontend TypeScript still triggers TS category gates like pre-commit HAS_TS', () => {
  for (const file of [
    'adlo/packages/plugin-sdk/src/manifest.ts',
    'adlo/scripts/example.ts',
    'adlo/frontend/dev/tooling.ts',
  ]) {
    const plan = planForChanged({ changed: [file] });
    assert.equal(plan.categories.ts, true, file);
    assert.equal(plan.gates.deadCode, true, file);
    assert.equal(plan.gates.noCjkSource, true, file);
    assert.equal(plan.gates.cssArchitecture, false, file);
  }
  const packagePlan = planForChanged({ changed: ['adlo/packages/plugin-sdk/src/manifest.ts'] });
  assert.equal(packagePlan.steps.typecheck, false);
  assert.deepEqual(packagePlan.files.frontend, []);
  assert.deepEqual(packagePlan.testPlan, { srcChanges: [], cssChanges: [] });
});

test('CSS changes gate CSS scans and CSS guard tests only', () => {
  const plan = planForChanged({ changed: ['adlo/frontend/src/styles/regions/x.css'] });
  const g = plan.gates;
  assert.equal(g.cssArchitecture, true);
  assert.equal(g.cssGlobals, true);
  assert.equal(g.cssCascade, true);
  assert.equal(g.cssVars, true);
  assert.equal(g.uiEvidence, true);
  assert.equal(g.cssGuardTests, true);
  assert.equal(g.deadCode, false);
  assert.equal(g.testSelectors, false);
  assert.equal(g.sourceAssertions, false);
  assert.equal(g.noCjkSource, false);
  assert.equal(g.rustPlatformCfg, false);
  assert.deepEqual(plan.testPlan.srcChanges, []);
  assert.deepEqual(plan.testPlan.cssChanges, ['src/styles/regions/x.css']);
});

test('non-frontend CSS triggers CSS category gates without UI evidence', () => {
  const plan = planForChanged({ changed: ['adlo/packages/plugin-sdk/panel/style.css'] });
  assert.equal(plan.categories.css, true);
  assert.equal(plan.gates.cssArchitecture, true);
  assert.equal(plan.gates.cssVars, true);
  assert.equal(plan.gates.uiEvidence, false);
  assert.deepEqual(plan.testPlan.srcChanges, []);
  assert.deepEqual(plan.testPlan.cssChanges, []);
});

test('Rust source changes gate Rust-only scans', () => {
  for (const file of ['adlo/crates/adl-env/src/deps.rs', 'adlo/src-tauri/src/main.rs']) {
    const plan = planForChanged({ changed: [file] });
    assert.equal(plan.categories.rust, true, file);
    assert.equal(plan.categories.rustAffected, true, file);
    assert.equal(plan.gates.rustPlatformCfg, true, file);
    assert.equal(plan.gates.unsafeSafety, true, file);
    assert.equal(plan.steps.rustAffected, true, file);
    assert.equal(plan.gates.cssVars, false, file);
  }
});

test('Cargo manifests keep the Rust gate but not pre-commit HAS_RUST category scans', () => {
  for (const file of [
    'adlo/Cargo.toml',
    'adlo/Cargo.lock',
    'adlo/rustfmt.toml',
    'adlo/clippy.toml',
    'adlo/.cargo/config.toml',
  ]) {
    const plan = planForChanged({ changed: [file] });
    assert.equal(plan.categories.rust, false, `${file} should not match HAS_RUST`);
    assert.equal(plan.categories.rustAffected, true, `${file} should still run check-rust-changed`);
    assert.equal(plan.gates.rustPlatformCfg, false, file);
    assert.equal(plan.gates.unsafeSafety, false, file);
    assert.equal(plan.steps.rustAffected, true, file);
  }
  for (const file of [
    'adlo/Cargo.lock',
    'adlo/Cargo.toml',
    'adlo/package.json',
    'adlo/pnpm-lock.yaml',
    'adlo/pnpm-workspace.yaml',
    'adlo/frontend/package.json',
  ]) {
    assert.equal(planForChanged({ changed: [file] }).gates.notices, true, file);
  }
  assert.equal(
    planForChanged({ changed: ['adlo/crates/browser/src/lib.rs'] }).gates.notices,
    false,
  );
});

test('mjs and docs category flags and file lists are derived from the plan', () => {
  const mjsFrontend = planForChanged({ changed: ['adlo/frontend/scripts/foo.mjs'] });
  assert.equal(mjsFrontend.categories.mjs, true);
  assert.equal(mjsFrontend.mjs, true);
  assert.deepEqual(mjsFrontend.files.mjs, ['scripts/foo.mjs']);

  const mjsRepo = planForChanged({ changed: ['adlo/scripts/foo.mjs'] });
  assert.equal(mjsRepo.categories.mjs, true);
  assert.equal(mjsRepo.mjs, true);
  assert.deepEqual(mjsRepo.files.mjs, []);
  assert.deepEqual(Object.keys(mjsFrontend.steps).sort(), [
    'i18nScans',
    'rustAffected',
    'typecheck',
  ]);

  for (const file of [
    '.agents/rules/dev-rules.md',
    'README.en.md',
    'RELEASE-CHECKLIST.md',
    'adlo/AGENTS.md',
  ]) {
    assert.equal(planForChanged({ changed: [file] }).docs, true, file);
  }
  assert.equal(
    planForChanged({ changed: ['adlo/frontend/src/AGENTS.md'] }).docs,
    false,
    'frontend AGENTS.md is source, not a governance doc',
  );
});

test('resolveCssStyleLockTargets strips the frontend prefix and keeps only src css test locks', () => {
  const output = [
    'adlo/frontend/src/app/components/__tests__/StartupOverlay.css.test.ts',
    'adlo/frontend/src/styles/theme.css.test.ts',
    'adlo/frontend/src/app/App.tsx',
    'adlo/frontend/src/说明.css.test.ts',
    'adlo/frontend/dev/preview.css.test.ts',
    'adlo/scripts/check-changed.mjs',
    'adlo/frontend/src/app/components/__tests__/StartupOverlay.css.test.ts',
    'adlo/frontend/src/styles/下划线.css.test.ts',
  ].join('\n');
  assert.deepEqual(resolveCssStyleLockTargets(output, 'adlo/frontend/'), [
    'src/app/components/__tests__/StartupOverlay.css.test.ts',
    'src/styles/theme.css.test.ts',
    'src/说明.css.test.ts',
    'src/styles/下划线.css.test.ts',
  ]);
  assert.deepEqual(resolveCssStyleLockTargets('src/a/b.css.test.ts\r\nadlo/x.css.test.ts\n', ''), [
    'src/a/b.css.test.ts',
  ]);
  assert.deepEqual(resolveCssStyleLockTargets(null, 'adlo/frontend/'), []);
});

test('empty changes skip Rust-only scans; dev CSS does not trigger UI evidence', () => {
  const rustPlan = planForChanged({ changed: [], options: {} });
  assert.equal(rustPlan.gates.rustPlatformCfg, false);
  assert.equal(rustPlan.gates.cssVars, false);
  const devCss = planForChanged({ changed: ['adlo/frontend/dev/preview.css'] });
  assert.equal(devCss.gates.cssVars, true);
  assert.equal(devCss.gates.uiEvidence, false);
  assert.equal(classifyChangedPaths(['adlo/frontend/src/app/App.tsx']).ts, true);
});
