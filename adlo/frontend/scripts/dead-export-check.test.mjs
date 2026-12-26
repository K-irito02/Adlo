import assert from 'node:assert/strict';
import test from 'node:test';
import {
  collectExportedDeclarationNames,
  findDeadExportsForChangedFile,
  findNewlyDeadExports,
  hasExternalReference,
  stripReExportBlocks,
} from './lib/export-names.mjs';

test('collectExportedDeclarationNames finds direct exports and named export lists', () => {
  const names = collectExportedDeclarationNames(
    [
      'export function foo() {}',
      'export async function bar() {}',
      'export const baz = 1;',
      'export type Qux = { x: number };',
      'export interface Contract { x: number }',
      'export default function ignored() {}',
      'const local = 1;',
      "export { local, local as renamed, type Qux as QuxAlias } from './other';",
      'export type { External as ReExported } from "./types";',
      'export { kept };',
    ].join('\n'),
  );
  assert.deepEqual([...names].sort(), [
    'Contract',
    'Qux',
    'QuxAlias',
    'ReExported',
    'bar',
    'baz',
    'foo',
    'kept',
    'local',
    'renamed',
  ]);
});

test('stripReExportBlocks removes named re-exports but keeps real code', () => {
  const text = [
    "export { foo } from './foo';",
    "export type { Bar } from './bar';",
    'export { local };',
    'function keep() {}',
    'const x = foo;',
  ].join('\n');
  const stripped = stripReExportBlocks(text);
  assert.doesNotMatch(stripped, /export \{ foo \}/);
  assert.doesNotMatch(stripped, /export type \{ Bar \}/);
  assert.doesNotMatch(stripped, /export \{ local \}/);
  assert.match(stripped, /function keep/);
  assert.match(stripped, /const x = foo/);
});

test('hasExternalReference matches word-boundary references and rejects prefixes', () => {
  assert.equal(
    hasExternalReference('isViewportCollapsed', ['if (isViewportCollapsed()) {}']),
    true,
  );
  assert.equal(hasExternalReference('isViewportCollapsed', ['isViewportCollapsedExtra()']), false);
  assert.equal(hasExternalReference('isViewportCollapsed', ['const other = 1;']), false);
});

test('findNewlyDeadExports reports new and became-dead exports but ignores pre-existing dead debt', () => {
  const current = [
    'export function oldStillUsed() {}',
    'export function lostConsumer() {}',
    'export function brandNew() {}',
    'export function alreadyDead() {}',
    'export type { ReExported } from "./types";',
  ].join('\n');
  const base = [
    'export function oldStillUsed() {}',
    'export function lostConsumer() {}',
    'export function alreadyDead() {}',
  ].join('\n');
  const otherCurrent = ['oldStillUsed()'];
  const otherBase = ['oldStillUsed()', 'lostConsumer()'];
  assert.deepEqual(
    findNewlyDeadExports({
      currentText: current,
      baseText: base,
      otherCurrentTexts: otherCurrent,
      otherBaseTexts: otherBase,
    }),
    [
      { name: 'lostConsumer', kind: 'became-dead' },
      { name: 'brandNew', kind: 'new' },
      { name: 'ReExported', kind: 'new' },
    ],
  );
  assert.deepEqual(
    findNewlyDeadExports({
      currentText: current,
      baseText: base,
      otherCurrentTexts: otherCurrent,
      otherBaseTexts: otherBase,
      includeExistingDead: true,
    }),
    [
      { name: 'lostConsumer', kind: 'became-dead' },
      { name: 'brandNew', kind: 'new' },
      { name: 'alreadyDead', kind: 'existing' },
      { name: 'ReExported', kind: 'new' },
    ],
  );
});

test('findDeadExportsForChangedFile hides historical dead exports on comment-only edits', () => {
  const base = [
    'export function alreadyDead() {}',
    'export function lostConsumer() {}',
    'const localOnly = 1;',
  ].join('\n');
  const current = [
    'export function alreadyDead() {}',
    'export function lostConsumer() {}',
    'const localOnly = 2;',
  ].join('\n');
  const othersCurrent = ['// consumer removed'];
  const othersBase = ['// consumer removed', 'lostConsumer();'];

  const commentOnly = findDeadExportsForChangedFile({
    currentText: current,
    baseText: base,
    otherCurrentTexts: othersCurrent,
    otherBaseTexts: othersBase,
    addedText: 'const localOnly = 2;',
  });
  assert.deepEqual(commentOnly, [{ name: 'lostConsumer', kind: 'became-dead' }]);

  const touchedExport = findDeadExportsForChangedFile({
    currentText: current,
    baseText: base,
    otherCurrentTexts: othersCurrent,
    otherBaseTexts: othersBase,
    addedText: 'export function alreadyDead() { /* touched */ }',
  });
  assert.deepEqual(touchedExport, [
    { name: 'alreadyDead', kind: 'existing' },
    { name: 'lostConsumer', kind: 'became-dead' },
  ]);
});
