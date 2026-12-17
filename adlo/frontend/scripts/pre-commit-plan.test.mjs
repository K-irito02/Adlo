import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import test from 'node:test';
import { fileURLToPath } from 'node:url';
import { planForChanged } from './changed-gate-plan.mjs';
import { formatPreCommitEnv, preCommitEnv } from './pre-commit-plan.mjs';

const SCRIPT_PATH = fileURLToPath(new URL('./pre-commit-plan.mjs', import.meta.url));

function parseEnvOutput(text) {
  const env = {};
  const assignment = /([A-Z_]+)='([\s\S]*?)'(?=\n[A-Z_]+='|\n?$)/g;
  let match;
  while ((match = assignment.exec(text))) {
    env[match[1]] = match[2].replaceAll("'\\''", "'");
  }
  return env;
}

const SAMPLES = {
  docsOnly: ['docs/architecture/core/x.md'],
  frontendTs: ['adlo/frontend/src/app/App.tsx'],
  nonFrontendTs: ['adlo/packages/plugin-sdk/src/manifest.ts', 'adlo/scripts/tool.ts'],
  css: ['adlo/frontend/src/styles/regions/x.css', 'adlo/packages/plugin-sdk/panel/style.css'],
  rustSource: ['adlo/crates/adl-env/src/lib.rs', 'adlo/src-tauri/src/main.rs'],
  cargoManifest: ['adlo/Cargo.toml', 'adlo/Cargo.lock'],
  mjs: ['adlo/frontend/scripts/pre-commit-plan.mjs', 'adlo/scripts/check-scripts.mjs'],
  mixed: [
    'docs/README.md',
    'adlo/frontend/src/app/App.tsx',
    'adlo/frontend/src/styles/a.css',
    'adlo/scripts/tool.mjs',
    '.husky/pre-commit',
  ],
};

test('preCommitEnv category flags match planForChanged categories', () => {
  for (const [name, paths] of Object.entries(SAMPLES)) {
    const env = preCommitEnv(paths);
    const categories = planForChanged({ changed: paths }).categories;
    assert.equal(env.HAS_TS.length > 0, categories.ts, `${name}: HAS_TS`);
    assert.equal(env.HAS_CSS.length > 0, categories.css, `${name}: HAS_CSS`);
    assert.equal(env.HAS_RUST.length > 0, categories.rust, `${name}: HAS_RUST`);
    assert.equal(env.HAS_DOCS.length > 0, categories.docs, `${name}: HAS_DOCS`);
    assert.equal(env.MJSFILES.length > 0, categories.mjs, `${name}: MJSFILES`);
    assert.equal(env.RUSTFILES, env.HAS_RUST, `${name}: RUSTFILES mirrors HAS_RUST`);
  }
});

test('preCommitEnv keeps repo-wide path sets and manifest/docs/wiring flags', () => {
  const env = preCommitEnv(SAMPLES.mixed);
  assert.match(env.HAS_TS, /adlo\/frontend\/src\/app\/App\.tsx/);
  assert.match(env.HAS_CSS, /adlo\/frontend\/src\/styles\/a\.css/);
  assert.match(env.HAS_DOCS, /docs\/README\.md/);
  assert.match(env.MJSFILES, /adlo\/scripts\/tool\.mjs/);
  assert.match(env.HAS_SCRIPTS, /\.husky\/pre-commit/);
  assert.match(env.HAS_SCRIPTS, /adlo\/scripts\/tool\.mjs/);
  assert.match(env.LINTABLE, /adlo\/frontend\/src\/app\/App\.tsx/);
  assert.match(env.FORMATTABLE, /adlo\/scripts\/tool\.mjs/);

  const cargo = preCommitEnv(SAMPLES.cargoManifest);
  assert.equal(cargo.HAS_RUST, '');
  assert.match(cargo.DEPS, /adlo\/Cargo\.toml/);
  assert.match(cargo.DEPS, /adlo\/Cargo\.lock/);

  const docs = preCommitEnv(SAMPLES.docsOnly);
  assert.equal(docs.HAS_TS, '');
  assert.equal(docs.HAS_CSS, '');
  assert.equal(docs.HAS_RUST, '');
  assert.match(docs.HAS_DOCS, /docs\/architecture\/core\/x\.md/);
  assert.equal(docs.MJSFILES, '');
});

test('CLI output round-trips staged paths with newlines and quotes', () => {
  const paths = [...SAMPLES.frontendTs, ...SAMPLES.docsOnly];
  const output = formatPreCommitEnv(preCommitEnv(paths));
  const parsed = parseEnvOutput(output);
  assert.equal(parsed.HAS_TS.trim(), 'adlo/frontend/src/app/App.tsx');
  assert.equal(parsed.HAS_DOCS.trim(), 'docs/architecture/core/x.md');

  const result = spawnSync(process.execPath, [SCRIPT_PATH], {
    input: `${paths.join('\n')}\n`,
    encoding: 'utf8',
  });
  assert.equal(result.status, 0, result.stderr);
  const cliParsed = parseEnvOutput(result.stdout);
  assert.deepEqual(cliParsed, parsed);
});

test('formatPreCommitEnv shell-quotes single quotes', () => {
  assert.equal(formatPreCommitEnv({ PATH_LIST: "a'b\nc" }), "PATH_LIST='a'\\''b\nc'");
});
