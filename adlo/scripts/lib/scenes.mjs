// Single scene manifest shared by golden.mjs and scene-smoke.mjs.
// Per-domain files under ../scenes/ own the scene entries; this module
// validates and flattens them, preserving the legacy golden output order.

import { scenes as shellScenes } from '../scenes/shell.mjs';
import { scenes as leftbarScenes } from '../scenes/leftbar.mjs';
import { scenes as filesScenes } from '../scenes/files.mjs';
import { scenes as changesScenes } from '../scenes/changes.mjs';
import { scenes as terminalScenes } from '../scenes/terminal.mjs';
import { scenes as settingsScenes } from '../scenes/settings.mjs';
import { scenes as browserPluginScenes } from '../scenes/browser_plugins.mjs';
import { notificationScenes, settingsScenesM2 } from '../scenes/m2_settings.mjs';

const normalized = (list) =>
  list.map((entry) => ({
    ...entry,
    smoke: { validate: null, ...entry.smoke },
  }));

export const DOMAINS = ['shell', 'leftbar', 'files', 'changes', 'terminal', 'settings', 'browser', 'plugins'];

// Scene order is the smoke manifest order.
export const scenes = [
  ...shellScenes,
  ...leftbarScenes,
  ...filesScenes,
  ...changesScenes,
  ...terminalScenes,
  ...settingsScenes,
  ...normalized(browserPluginScenes),
  ...normalized(settingsScenesM2),
  ...normalized(notificationScenes),
];

// Golden output order (independent of domain grouping) to keep CLI output stable.
const GOLDEN_CASE_ORDER = [
  'base-light.png',
  'base-dark.png',
  'gallery-light.png',
  'gallery-dark.png',
  'shell-light.png',
  'shell-dark.png',
  'shell-640x480-light.png',
  'shell-640x480-dark.png',
  'shell-overlay-light.png',
  'shell-overlay-dark.png',
  'shell-menu-light.png',
  'shell-menu-view-light.png',
  'shell-tabs-light.png',
  'leftbar-light.png',
  'leftbar-dark.png',
  'leftbar-sysmon-expanded-light.png',
  'leftbar-viewer-light.png',
  'leftbar-image-viewer-light.png',
  'files-light.png',
  'files-dark.png',
  'files-expanded-light.png',
  'files-search-light.png',
  'files-search-dark.png',
  'files-preview-light.png',
  'files-editor-dirty-light.png',
  'files-nav-collapsed-light.png',
  'files-preview-code-light.png',
  'files-markdown-preview-light.png',
  'files-image-preview-light.png',
  'files-outline-light.png',
  'files-operation-light.png',
  'changes-light.png',
  'changes-dark.png',
  'changes-diff-light.png',
  'changes-diff-dark.png',
  'changes-side-by-side-light.png',
  'changes-preview-light.png',
  'changes-commit-light.png',
  'changes-discard-file-light.png',
  'terminal-light.png',
  'terminal-dark.png',
  'terminal-groups-collapsed-light.png',
  'terminal-profile-menu-light.png',
  'terminal-profile-menu-dark.png',
  'terminal-more-menu-light.png',
  'terminal-more-menu-dark.png',
  'terminal-search-light.png',
  'terminal-search-dark.png',
  'terminal-tab-menu-light.png',
  'terminal-tab-menu-dark.png',
  'terminal-group-menu-light.png',
  'terminal-group-menu-dark.png',
  'workspace-remove-confirm-light.png',
  'workspace-remove-confirm-dark.png',
  'terminal-rename-light.png',
  'terminal-rename-dark.png',
  'center-terminal-light.png',
  'center-terminal-dark.png',
  'center-terminal-chooser-light.png',
  'center-terminal-chooser-dark.png',
  'terminal-split-light.png',
  'terminal-split-dark.png',
  'terminal-split-free-light.png',
  'terminal-split-free-dark.png',
  'terminal-layout-card-light.png',
  'terminal-layout-card-dark.png',
  'terminal-layout-card-swap-light.png',
  'terminal-layout-card-swap-dark.png',
  'terminal-add-pane-menu-light.png',
  'terminal-add-pane-menu-dark.png',
  'terminal-add-pane-tooltip-light.png',
  'terminal-add-pane-tooltip-dark.png',
  'settings-general-light.png',
  'settings-general-dark.png',
  'settings-environment-light.png',
  'settings-environment-dark.png',
  'settings-terminal-wsl-light.png',
  'settings-terminal-wsl-dark.png',
  'settings-terminal-wsl-empty-light.png',
  'settings-terminal-wsl-empty-dark.png',
  'wizard-light.png',
  'wizard-dark.png',
  'browser-landing-light.png',
  'browser-landing-dark.png',
  'browser-navigator-bookmarks-light.png',
  'browser-navigator-bookmarks-dark.png',
  'browser-history-light.png',
  'browser-history-dark.png',
  'browser-search-light.png',
  'browser-search-dark.png',
  'browser-downloads-light.png',
  'browser-downloads-dark.png',
  'browser-bookmark-dialog-light.png',
  'browser-bookmark-dialog-dark.png',
  'browser-delete-all-light.png',
  'browser-delete-all-dark.png',
  'plugins-navigator-light.png',
  'plugins-navigator-dark.png',
  'settings-workspace-light.png',
  'settings-workspace-dark.png',
  'settings-shortcuts-light.png',
  'settings-shortcuts-dark.png',
  'settings-storage-light.png',
  'settings-storage-dark.png',
  'settings-browser-light.png',
  'settings-browser-dark.png',
  'settings-open-method-light.png',
  'settings-open-method-dark.png',
  'settings-dsh-light.png',
  'settings-dsh-dark.png',
  'settings-opencode-light.png',
  'settings-opencode-dark.png',
  'settings-network-light.png',
  'settings-network-dark.png',
  'settings-about-light.png',
  'settings-about-dark.png',
  'dsh-port-conflict-light.png',
  'dsh-port-conflict-dark.png',
  'notifications-center-light.png',
  'notifications-center-dark.png',
];

export function goldenCaseName(testCase) {
  return testCase.name ?? `${testCase.scene}-${testCase.theme}.png`;
}

export function findA11y(node, key) {
  if (!node || typeof node !== 'object') return null;
  if (node.key === key) return node;
  for (const child of node.children || []) {
    const found = findA11y(child, key);
    if (found) return found;
  }
  return null;
}

const sceneNames = new Set();
const sceneByName = new Map();
const goldenByName = new Map();
for (const scene of scenes) {
  if (!DOMAINS.includes(scene.domain)) throw new Error(`scene ${scene.name}: unknown domain ${scene.domain}`);
  if (sceneNames.has(scene.name)) throw new Error(`duplicate scene: ${scene.name}`);
  sceneNames.add(scene.name);
  sceneByName.set(scene.name, scene);
  for (const testCase of scene.golden || []) {
    const full = {
      scene: scene.name,
      theme: testCase.theme,
      width: testCase.width,
      height: testCase.height,
      ...(testCase.name ? { name: testCase.name } : {}),
      ...(testCase.script ? { script: testCase.script } : {}),
    };
    const name = goldenCaseName(full);
    if (goldenByName.has(name)) throw new Error(`duplicate golden case: ${name}`);
    goldenByName.set(name, full);
  }
}

export const goldenCases = GOLDEN_CASE_ORDER.map((name) => {
  const testCase = goldenByName.get(name);
  if (!testCase) throw new Error(`golden case order references unknown case: ${name}`);
  return testCase;
});
if (goldenCases.length !== goldenByName.size) {
  const listed = new Set(GOLDEN_CASE_ORDER);
  const missing = [...goldenByName.keys()].filter((name) => !listed.has(name));
  throw new Error(`golden cases missing from order: ${missing.join(', ')}`);
}

export function sceneEntry(name) {
  return sceneByName.get(name) || null;
}

export function sceneDomain(name) {
  return sceneByName.get(name)?.domain ?? null;
}

export function parseOnlyPatterns(value) {
  if (!value) return [];
  return String(value)
    .split(',')
    .map((part) => part.trim())
    .filter(Boolean);
}

export function matchesOnly(patterns, values) {
  if (!patterns || patterns.length === 0) return true;
  return patterns.some((pattern) => values.some((value) => typeof value === 'string' && value.includes(pattern)));
}

export function assertDomain(domain) {
  if (domain !== null && domain !== undefined && !DOMAINS.includes(domain)) {
    throw new Error(`unknown domain: ${domain}`);
  }
  return domain;
}

export function selectScenes(entries, { only = null, domain = null } = {}) {
  const patterns = parseOnlyPatterns(only);
  assertDomain(domain);
  return entries.filter((entry) => {
    if (domain && entry.domain !== domain) return false;
    return matchesOnly(patterns, [entry.name]);
  });
}

export function selectGoldenCases(cases, { only = null, domain = null } = {}) {
  const patterns = parseOnlyPatterns(only);
  assertDomain(domain);
  return cases.filter((testCase) => {
    if (domain && sceneDomain(testCase.scene) !== domain) return false;
    return matchesOnly(patterns, [testCase.scene, goldenCaseName(testCase)]);
  });
}
