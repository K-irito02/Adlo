import assert from 'node:assert/strict';
import test from 'node:test';
import {
  collectExportedDeclarationNames,
  hasExternalReference,
  stripReExportBlocks,
} from './lib/export-names.mjs';

test('collectExportedDeclarationNames finds direct export declarations and ignores non-declarations', () => {
  const names = collectExportedDeclarationNames(
    [
      'export function foo() {}',
      'export async function bar() {}',
      'export const baz = 1;',
      'export type Qux = { x: number };',
      'export interface Contract { x: number }',
      'export default function ignored() {}',
      "export { renamed } from './other';",
      'const local = 1;',
    ].join('\n'),
  );
  assert.deepEqual([...names].sort(), ['Contract', 'Qux', 'bar', 'baz', 'foo']);
});

test('stripReExportBlocks removes barrel re-exports but keeps real code', () => {
  const text = [
    "export { foo } from './foo';",
    "export type { Bar } from './bar';",
    'function keep() {}',
    'const x = foo;',
  ].join('\n');
  const stripped = stripReExportBlocks(text);
  assert.doesNotMatch(stripped, /export \{ foo \}/);
  assert.doesNotMatch(stripped, /export type \{ Bar \}/);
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
