import assert from 'node:assert/strict';
import test from 'node:test';
import { planChangedGates } from './changed-gate-plan.mjs';

test('docs-only changes run no category-scoped scans', () => {
  const plan = planChangedGates({ changed: [], rustChanged: false });
  for (const [key, value] of Object.entries(plan)) {
    assert.equal(value, false, `${key} should be skipped for docs-only changes`);
  }
});

test('TypeScript changes gate TS checks and not CSS or Rust scans', () => {
  const plan = planChangedGates({ changed: ['src/app/App.tsx'], rustChanged: false });
  assert.equal(plan.deadCode, true);
  assert.equal(plan.testSelectors, true);
  assert.equal(plan.sourceAssertions, true);
  assert.equal(plan.cssGuardTests, true);
  assert.equal(plan.noCjkSource, true);
  assert.equal(plan.cssArchitecture, false);
  assert.equal(plan.cssGlobals, false);
  assert.equal(plan.cssCascade, false);
  assert.equal(plan.cssVars, false);
  assert.equal(plan.uiEvidence, false);
  assert.equal(plan.rustPlatformCfg, false);
  assert.equal(plan.unsafeSafety, false);
});

test('CSS changes gate CSS scans and CSS guard tests only', () => {
  const plan = planChangedGates({ changed: ['src/styles/regions/x.css'], rustChanged: false });
  assert.equal(plan.cssArchitecture, true);
  assert.equal(plan.cssGlobals, true);
  assert.equal(plan.cssCascade, true);
  assert.equal(plan.cssVars, true);
  assert.equal(plan.uiEvidence, true);
  assert.equal(plan.cssGuardTests, true);
  assert.equal(plan.deadCode, false);
  assert.equal(plan.testSelectors, false);
  assert.equal(plan.sourceAssertions, false);
  assert.equal(plan.noCjkSource, false);
  assert.equal(plan.rustPlatformCfg, false);
});

test('Rust changes gate Rust-only scans; dev CSS does not trigger UI evidence', () => {
  const rustPlan = planChangedGates({ changed: [], rustChanged: true });
  assert.equal(rustPlan.rustPlatformCfg, true);
  assert.equal(rustPlan.unsafeSafety, true);
  assert.equal(rustPlan.cssVars, false);
  const devCss = planChangedGates({ changed: ['dev/preview.css'], rustChanged: false });
  assert.equal(devCss.cssVars, true);
  assert.equal(devCss.uiEvidence, false);
});
