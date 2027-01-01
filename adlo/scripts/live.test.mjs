import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

import {
  ARTIFACTS,
  artifactFilenames,
  elementLabel,
  elementRect,
  evaluateArtifacts,
  evaluateAssertions,
  evaluateMarks,
  evaluateSessions,
  evaluateTree,
  evaluateUiState,
  extractEvents,
  findElement,
  getPathValue,
  markNames,
  normalizeArtifactName,
  normalizeSuffix,
  parseMarks,
  suffixForTheme,
  treeElements,
  validateSpec,
} from './lib/evidence.mjs';
import { parseArgs } from './live.mjs';

const SCRIPT_DIR = path.dirname(fileURLToPath(import.meta.url));

function fixtureTree() {
  return {
    t: 6.0,
    viewport: [1280.0, 800.0],
    elements: [
      {
        path: 'rune-frame/shell-root',
        role: 'group',
        rect: [0.0, 0.0, 1280.0, 800.0],
        key: 'shell-root',
        fill: '#141414ff',
      },
      {
        path: 'rune-frame/shell-root/center-terminal-input',
        role: 'textbox',
        rect: { x: 188, y: 765, width: 660, height: 30 },
        key: 'center-terminal-input',
        label: '输入命令，Enter 发送',
        focused: true,
      },
      {
        path: 'rune-frame/shell-root/terminal-group-1',
        role: 'group',
        rect: [903, 238, 180, 34],
        key: 'terminal-group-1',
        hover: 1,
      },
      {
        path: 'rune-frame/shell-root/terminal-group-name-1',
        role: 'button',
        rect: [931, 238, 152, 34],
        key: 'terminal-group-name-1',
        label: 'workspace',
        text: 'workspace',
        hover: 1,
        cursor: 'default',
      },
      {
        path: 'rune-frame/shell-root/legacy-no-key',
        role: 'button',
        rect: [1, 2, 3, 4],
        label: 'Legacy',
      },
    ],
  };
}

function fixtureUiState() {
  return {
    revision: 2,
    shell: {
      activeTool: 'terminal',
      centerTabs: [{ id: 'center-1', kind: 'terminal', refId: 'term-16772-1' }],
      terminal: {
        activeCenterRoot: 'term-16772-1798804599562282700-1',
        activePanelRoot: null,
        navigatorCollapsed: false,
        savedTabs: [{ location: 'panel' }],
      },
    },
  };
}

test('parseMarks extracts rune-mark lines with decimal times', () => {
  const log = [
    'rune: GPU "fake"',
    'rune-mark cursor 5',
    'rune-mark hover 2.3\r',
    '  rune-mark  spaced  0.25  ',
    'rune-mark missing-time',
    'rune-mark bad-op',
    '',
  ].join('\n');
  assert.deepEqual(parseMarks(log), [
    { name: 'cursor', t: 5 },
    { name: 'hover', t: 2.3 },
    { name: 'spaced', t: 0.25 },
  ]);
  assert.deepEqual(parseMarks(''), []);
  assert.deepEqual(parseMarks(null), []);
  assert.deepEqual(markNames(parseMarks(log)), ['cursor', 'hover', 'spaced']);
  assert.deepEqual(markNames([{ name: 'a' }, 'b']), ['a', 'b']);
});

test('theme suffix mapping and artifact filenames match live evidence names', () => {
  assert.equal(suffixForTheme('dark'), '-live');
  assert.equal(suffixForTheme('light'), '-light-live');
  assert.throws(() => suffixForTheme('neon'), /unsupported theme/);

  const dark = artifactFilenames('r4b-terminal-theme-cursor', '-live');
  assert.deepEqual(dark, {
    png: 'r4b-terminal-theme-cursor-live.png',
    tree: 'r4b-terminal-theme-cursor-live.tree.json',
    'ui-state': 'r4b-terminal-theme-cursor-live.ui-state.json',
    sessions: 'r4b-terminal-theme-cursor-live.sessions.json',
    workspaces: 'r4b-terminal-theme-cursor-live.workspaces.json',
    current: 'r4b-terminal-theme-cursor-live.current.json',
    log: 'r4b-terminal-theme-cursor-live.log',
  });
  const light = artifactFilenames('r4b-terminal-theme-cursor', '-light-live');
  assert.equal(light.png, 'r4b-terminal-theme-cursor-light-live.png');
  assert.equal(light.tree, 'r4b-terminal-theme-cursor-light-live.tree.json');

  for (const alias of ['png', '.png', 'tree', '.tree.json', 'uiState', 'ui-state.json', 'sessions', 'workspace', 'current', 'log']) {
    assert.ok(ARTIFACTS.includes(normalizeArtifactName(alias)), alias);
  }
  assert.throws(() => normalizeArtifactName('nope'), /unknown artifact/);
});

test('normalizeSuffix enforces leading hyphen and safe characters', () => {
  assert.equal(normalizeSuffix('-live'), '-live');
  assert.equal(normalizeSuffix('-light-live'), '-light-live');
  assert.equal(normalizeSuffix('-x.y_2'), '-x.y_2');
  assert.throws(() => normalizeSuffix('live'), /must start with "-"/);
  assert.throws(() => normalizeSuffix('-bad suffix'), /unsupported characters/);
  assert.throws(() => normalizeSuffix(''), /non-empty/);
  assert.throws(() => normalizeSuffix(null), /non-empty/);
});

test('validateSpec applies defaults and normalizes workspace/themes/assertions', () => {
  const minimal = validateSpec({ name: 'demo', prefix: 'demo-prefix' }, 'fallback');
  assert.equal(minimal.name, 'demo');
  assert.equal(minimal.prefix, 'demo-prefix');
  assert.equal(minimal.scene, 'shell');
  assert.equal(minimal.size, '1280x800');
  assert.equal(minimal.scale, 1);
  assert.deepEqual(minimal.variants, [{ theme: 'dark', suffix: '-live' }]);
  assert.deepEqual(minimal.workspaceFiles, {});
  assert.deepEqual(minimal.events, []);
  assert.deepEqual(minimal.artifacts, ARTIFACTS);
  assert.deepEqual(minimal.assertions, {});

  const fallback = validateSpec({ prefix: 'only-prefix' }, 'from-file');
  assert.equal(fallback.name, 'from-file');

  const full = validateSpec({
    name: 'full',
    prefix: 'r4b-terminal-theme-cursor',
    scene: null,
    size: '1024x768',
    scale: 1.5,
    themes: ['light', 'dark'],
    workspace: { files: { 'README.md': '# hi', 'src\\nested\\a.txt': 'a' } },
    events: [
      { t: 0.1, type: 'tap', key: 'wizard-close' },
      { t: 1.0, type: 'mark', name: 'end' },
    ],
    artifacts: ['tree', 'uiState', 'sessions'],
    assertions: {
      tree: { has: ['shell-root', { key: 'center-terminal-input', focused: true }], absent: ['x'], rects: [{ key: 'shell-root', minWidth: 100 }], label: { 'terminal-group-name-1': 'workspace' } },
      sessions: { count: 1, running: true, shell: 'powershell' },
      uiState: { pathEquals: { 'shell.terminal.activeCenterRoot': { $regex: '^term-' } } },
      marks: { required: ['end'] },
      artifacts: ['png'],
    },
  });
  assert.equal(full.scene, null);
  assert.equal(full.size, '1024x768');
  assert.equal(full.scale, 1.5);
  assert.deepEqual(full.variants, [
    { theme: 'light', suffix: '-light-live' },
    { theme: 'dark', suffix: '-live' },
  ]);
  assert.deepEqual(full.workspaceFiles, { 'README.md': '# hi', 'src/nested/a.txt': 'a' });
  assert.deepEqual(full.artifacts, ['tree', 'ui-state', 'sessions']);
  assert.deepEqual(full.assertions.artifacts, ['png']);

  const customVariants = validateSpec({
    name: 'custom',
    prefix: 'custom',
    variants: [{ theme: 'light', suffix: '-light-custom' }, { theme: 'dark' }],
  });
  assert.deepEqual(customVariants.variants, [
    { theme: 'light', suffix: '-light-custom' },
    { theme: 'dark', suffix: '-live' },
  ]);
});

test('validateSpec rejects malformed specs with clear errors', () => {
  assert.throws(() => validateSpec({ name: 'no-prefix' }), /prefix is required/);
  assert.throws(() => validateSpec({ name: 'bad name!', prefix: 'x' }), /name may only contain/);
  assert.throws(() => validateSpec({ name: 'a', prefix: 'x', size: '1280' }), /size must be WxH/);
  assert.throws(() => validateSpec({ name: 'a', prefix: 'x', scale: 0 }), /scale must be/);
  assert.throws(() => validateSpec({ name: 'a', prefix: 'x', themes: ['neon'] }), /theme must be/);
  assert.throws(() => validateSpec({ name: 'a', prefix: 'x', themes: [], variants: [] }), /either variants or themes/);
  assert.throws(() => validateSpec({ name: 'a', prefix: 'x', variants: [{ theme: 'dark', suffix: '-live' }, { theme: 'light', suffix: '-live' }] }), /duplicate variant suffix/);
  assert.throws(() => validateSpec({ name: 'a', prefix: 'x', variants: [{ suffix: 'live' }] }), /must start with "-"/);
  assert.throws(() => validateSpec({ name: 'a', prefix: 'x', workspace: { files: { '../evil': 'x' } } }), /unsafe segment/);
  assert.throws(() => validateSpec({ name: 'a', prefix: 'x', workspaceFiles: { a: 1 } }), /must be a string/);
  assert.throws(() => validateSpec({ name: 'a', prefix: 'x', files: {}, workspaceFiles: {} }), /ambiguous workspace seed files/);
  assert.throws(() => validateSpec({ name: 'a', prefix: 'x', artifacts: ['bogus'] }), /unknown artifact/);
  assert.throws(() => validateSpec({ name: 'a', prefix: 'x', assertions: { bogus: {} } }), /not supported/);
  assert.throws(() => validateSpec({ name: 'a', prefix: 'x', assertions: { sessions: { count: -1 } } }), /non-negative integer/);
  assert.throws(() => validateSpec({ name: 'a', prefix: 'x', assertions: { uiState: { pathEquals: [] } } }), /pathEquals must be an object/);
  assert.throws(() => validateSpec({ name: 'a', prefix: 'x', assertions: { marks: [{ bad: 1 }] } }), /non-empty mark name/);
  assert.throws(() => validateSpec({ name: 'a', prefix: 'x', events: [{ t: -1 }] }), /non-negative/);
  assert.throws(() => validateSpec({ name: 'a', prefix: 'x', events: [{ t: 0.1, type: 'mark' }] }), /name is required for mark events/);
  assert.throws(() => extractEvents({ events: [{ type: 'tap' }] }), /finite number/);
  assert.throws(() => extractEvents('nope'), /expected an events array/);
});

test('tree helpers tolerate array and object shapes and path fallbacks', () => {
  const tree = fixtureTree();
  assert.equal(treeElements(tree).length, 5);
  assert.equal(treeElements(tree.elements).length, 5);
  assert.equal(findElement(tree, 'shell-root').role, 'group');
  assert.equal(findElement(tree, 'legacy-no-key').label, 'Legacy');
  assert.equal(findElement(tree, 'rune-frame/shell-root').key, 'shell-root');
  assert.equal(findElement(tree, 'missing'), null);
  assert.equal(findElement(null, 'shell-root'), null);

  const input = findElement(tree, 'center-terminal-input');
  assert.equal(elementLabel(input), '输入命令，Enter 发送');
  assert.deepEqual(elementRect(input), { x: 188, y: 765, width: 660, height: 30 });
  assert.deepEqual(elementRect(findElement(tree, 'terminal-group-1')), { x: 903, y: 238, width: 180, height: 34 });
  assert.equal(elementRect({ key: 'x' }), null);

  const rawArray = [
    { path: 'a/b', text: 'Fallback', rect: [1, 2, 3, 4] },
    { path: 'a/c', rect: { left: 10, top: 20, right: 30, bottom: 50 } },
  ];
  assert.equal(evaluateTree(rawArray, {
    has: [{ key: 'b', label: 'Fallback' }],
    rects: [{ key: 'a/b', x: 1, y: 2, width: 3, height: 4 }, { key: 'c', rect: [10, 20, 20, 30] }],
  }).every((entry) => entry.ok), true);
});

test('evaluateTree checks has, absent, rects, labels, and focus/hover', () => {
  const tree = fixtureTree();
  const passing = evaluateTree(tree, {
    has: [
      'center-terminal-input',
      { key: 'center-terminal-input', role: 'textbox', label: '输入命令，Enter 发送', focused: true },
      { key: 'terminal-group-1', hover: true },
      { key: 'legacy-no-key', label: { $contains: 'Leg' } },
    ],
    absent: ['center-terminal-chooser-card', { key: 'not-there' }],
    rects: [
      { key: 'center-terminal-input', rect: [188, 765, 660, 30] },
      { key: 'terminal-group-1', x: 903, y: 238, width: 180, height: 34 },
      { key: 'shell-root', minWidth: 1200, maxWidth: 1280, tolerance: 0.1 },
      { key: 'center-terminal-input', x: 188.005, tolerance: 0.01 },
    ],
    labels: {
      'terminal-group-name-1': 'workspace',
      'center-terminal-input': { $startsWith: '输入命令' },
    },
  });
  assert.equal(passing.every((entry) => entry.ok), true, JSON.stringify(passing.filter((entry) => !entry.ok)));
  assert.equal(passing.length, 12);

  const failing = evaluateTree(tree, {
    has: ['missing', { key: 'center-terminal-input', role: 'button', focused: false }],
    absent: ['shell-root'],
    rects: [{ key: 'terminal-group-1', x: 900 }, { key: 'missing', x: 0 }],
    label: [{ key: 'terminal-group-name-1', label: 'wrong' }, { key: 'missing', label: 'x' }],
  });
  const failures = failing.filter((entry) => !entry.ok);
  assert.equal(failures.length, 7);
  assert.ok(failures.some((entry) => /missing element missing/.test(entry.message)));
  assert.ok(failures.some((entry) => /role "textbox" != "button"/.test(entry.message)));
  assert.ok(failures.some((entry) => /focused true != false/.test(entry.message)));
  assert.ok(failures.some((entry) => /element shell-root is present/.test(entry.message)));
  assert.ok(failures.some((entry) => /x 903 != 900/.test(entry.message)));
  assert.ok(failures.some((entry) => /expected "wrong"/.test(entry.message)));
});

test('evaluateSessions checks count, running, and shell', () => {
  const sessions = [
    { shell: 'powershell', running: true },
    { shell: 'powershell', running: false },
  ];
  assert.equal(evaluateSessions(sessions, { count: 2, shell: 'powershell' }).every((entry) => entry.ok), true);
  assert.equal(evaluateSessions(sessions, { running: 1 }).every((entry) => entry.ok), true);
  assert.equal(evaluateSessions(sessions, { running: true }).some((entry) => !entry.ok), true);
  assert.equal(evaluateSessions(sessions, { running: false }).some((entry) => !entry.ok), true);
  assert.equal(evaluateSessions([sessions[0]], { count: 1, running: true, shell: 'powershell' }).every((entry) => entry.ok), true);
  assert.equal(evaluateSessions([sessions[0]], { shell: ['bash', 'powershell'] }).every((entry) => entry.ok), true);
  assert.equal(evaluateSessions([], { count: 0 }).every((entry) => entry.ok), true);
  assert.equal(evaluateSessions([], { running: true }).some((entry) => !entry.ok), true);
  assert.equal(evaluateSessions(null, { count: 0 }).some((entry) => !entry.ok), true);
  assert.equal(evaluateSessions([{ shell: 'bash', running: true }], { shell: 'powershell' }).some((entry) => !entry.ok), true);
});

test('evaluateUiState resolves dot/bracket paths and value matchers', () => {
  const ui = fixtureUiState();
  assert.deepEqual(getPathValue(ui, 'shell.terminal.savedTabs[0].location'), { found: true, value: 'panel' });
  assert.deepEqual(getPathValue(ui, 'shell.terminal.missing'), { found: false, value: undefined });
  assert.deepEqual(getPathValue(ui, 'shell.centerTabs.0.id'), { found: true, value: 'center-1' });

  const passing = evaluateUiState(ui, {
    pathEquals: {
      'shell.activeTool': 'terminal',
      'shell.centerTabs.0.kind': 'terminal',
      'shell.centerTabs[0].id': 'center-1',
      'shell.terminal.activePanelRoot': null,
      'shell.terminal.savedTabs': [{ location: 'panel' }],
    },
  });
  assert.equal(passing.every((entry) => entry.ok), true, JSON.stringify(passing.filter((entry) => !entry.ok)));

  const matchers = evaluateUiState(ui, {
    pathEquals: {
      'shell.terminal.activeCenterRoot': { $startsWith: 'term-' },
      'shell.terminal.activePanelRoot': { $equals: null },
      'shell.terminal.missing': { $exists: false },
      'shell.terminal.navigatorCollapsed': { $notNull: true },
      'shell.activeTool': { $contains: 'term' },
    },
  });
  assert.equal(matchers.every((entry) => entry.ok), true, JSON.stringify(matchers.filter((entry) => !entry.ok)));
  assert.equal(evaluateUiState(ui, {
    pathEquals: {
      'shell.terminal.activeCenterRoot': { $regex: '^term-\\d+-\\d+-1$' },
      'shell.terminal.savedTabs': { $in: [[{ location: 'panel' }]] },
      'shell.activeTool': { $in: ['terminal', 'files'] },
    },
  }).every((entry) => entry.ok), true);

  const failing = evaluateUiState(ui, {
    pathEquals: {
      'shell.activeTool': 'files',
      'shell.terminal.missing': 'value',
      'shell.terminal.activeCenterRoot': { $startsWith: 'pty-' },
      'shell.terminal.navigatorCollapsed': { $exists: false },
    },
  }).filter((entry) => !entry.ok);
  assert.equal(failing.length, 4);
  assert.ok(failing.some((entry) => /missing path/.test(entry.message)));
  assert.ok(failing.some((entry) => /expected string starting with/.test(entry.message)));
});

test('evaluateMarks requires every named mark', () => {
  const marks = parseMarks('rune-mark cursor 5\nrune-mark hover 2.3\n');
  assert.equal(evaluateMarks(marks, ['cursor', 'hover']).every((entry) => entry.ok), true);
  assert.equal(evaluateMarks(marks, { required: ['hover'] }).every((entry) => entry.ok), true);
  const missing = evaluateMarks(marks, { required: ['cursor', 'nope'] }).filter((entry) => !entry.ok);
  assert.equal(missing.length, 1);
  assert.match(missing[0].message, /"nope" missing/);
});

test('evaluateArtifacts checks presence and non-empty sizes', () => {
  const availability = {
    png: { exists: true, size: 1234 },
    tree: { exists: true, size: 4321 },
    'ui-state': true,
    sessions: { size: 100 },
    workspaces: { size: 4 },
    current: { exists: true, size: 50 },
    log: { exists: true, size: 200 },
  };
  assert.equal(evaluateArtifacts(availability).every((entry) => entry.ok), true);
  assert.equal(evaluateArtifacts(availability, ['png', 'tree']).length, 2);
  assert.equal(evaluateArtifacts({ png: true }, ['png']).every((entry) => entry.ok), true);

  const missing = evaluateArtifacts({ png: { exists: false, size: 0 }, tree: { exists: true, size: 0 } }, ['png', 'tree', 'log']);
  assert.equal(missing.filter((entry) => !entry.ok).length, 3);
  assert.match(missing[0].message, /png missing or empty/);
});

test('evaluateAssertions combines tree, sessions, uiState, marks, and artifacts', () => {
  const assertions = {
    tree: { has: ['shell-root', 'center-terminal-input'], absent: ['center-terminal-chooser-card'] },
    sessions: { count: 1, running: true, shell: 'powershell' },
    uiState: { pathEquals: { 'shell.activeTool': 'terminal', 'shell.terminal.activeCenterRoot': { $regex: '^term-' } } },
    marks: ['hover'],
    artifacts: ['png', 'tree'],
  };
  const artifacts = {
    png: { exists: true, size: 10 },
    tree: { exists: true, size: 20 },
  };
  const good = evaluateAssertions({
    tree: fixtureTree(),
    sessions: [{ shell: 'powershell', running: true }],
    uiState: fixtureUiState(),
    marks: [{ name: 'hover', t: 2.3 }],
    assertions,
    artifacts,
  });
  assert.equal(good.ok, true, JSON.stringify(good.checks.filter((entry) => !entry.ok)));
  assert.ok(good.checks.length >= 9);

  const bad = evaluateAssertions({
    tree: fixtureTree(),
    sessions: [
      { shell: 'bash', running: false },
      { shell: 'bash', running: false },
    ],
    uiState: fixtureUiState(),
    marks: [],
    assertions,
    artifacts: { png: { exists: true, size: 10 } },
  });
  assert.equal(bad.ok, false);
  const failures = bad.checks.filter((entry) => !entry.ok).map((entry) => entry.message);
  assert.ok(failures.some((message) => /sessions.count/.test(message)));
  assert.ok(failures.some((message) => /sessions.running/.test(message)));
  assert.ok(failures.some((message) => /sessions.shell/.test(message)));
  assert.ok(failures.some((message) => /marks: required mark "hover" missing/.test(message)));
  assert.ok(failures.some((message) => /artifacts: tree missing or empty/.test(message)));
});

test('parseArgs supports legacy and declarative CLI options', () => {
  const defaults = parseArgs([]);
  assert.equal(defaults.timeout, 120);
  assert.equal(defaults.jobs, 1);
  assert.equal(defaults.keep, false);
  assert.equal(defaults.noBuild, false);

  const legacy = parseArgs([
    '--script', 'scripts/r4b-live-terminal-theme-cursor.json',
    '--prefix', 'r4b-terminal-theme-cursor',
    '--theme', 'dark', '--theme', 'light',
    '--out', 'docs/parity/evidence',
    '--keep', '--timeout', '45', '--no-build',
  ]);
  assert.equal(legacy.script, 'scripts/r4b-live-terminal-theme-cursor.json');
  assert.equal(legacy.prefix, 'r4b-terminal-theme-cursor');
  assert.deepEqual(legacy.themes, ['dark', 'light']);
  assert.equal(legacy.out, 'docs/parity/evidence');
  assert.equal(legacy.keep, true);
  assert.equal(legacy.timeout, 45);
  assert.equal(legacy.noBuild, true);

  const specs = parseArgs(['--spec', 'a,b', '--only', 'r4b-,x', '--jobs', '2']);
  assert.deepEqual(specs.specs, ['a', 'b']);
  assert.deepEqual(specs.only, ['r4b-', 'x']);
  assert.equal(specs.jobs, 2);
  assert.equal(parseArgs(['--theme', 'dark,light']).themes.length, 2);
  assert.equal(parseArgs(['--list']).list, true);

  assert.throws(() => parseArgs(['--timeout', '0']), /positive number/);
  assert.throws(() => parseArgs(['--jobs', '0']), /positive integer/);
  assert.throws(() => parseArgs(['--out']), /requires a value/);
  assert.throws(() => parseArgs(['--bogus']), /unknown argument/);
});

test('checked-in declarative specs validate', () => {
  const liveDir = path.join(SCRIPT_DIR, 'live');
  const files = fs.readdirSync(liveDir).filter((file) => file.endsWith('.json'));
  assert.ok(files.length >= 2, 'expected at least two example specs');
  for (const file of files) {
    const raw = JSON.parse(fs.readFileSync(path.join(liveDir, file), 'utf8'));
    const spec = validateSpec(raw, path.basename(file, '.json'));
    assert.ok(spec.prefix.length > 0);
    assert.ok(spec.variants.length > 0);
    assert.ok(spec.events.length > 0);
  }
});
