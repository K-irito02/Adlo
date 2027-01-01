#!/usr/bin/env node
// Headless scene accessibility/tree smoke checks. Uses fixtures (no server).

import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';

const SCRIPT_DIR = path.dirname(fileURLToPath(import.meta.url));
const ADLO_ROOT = path.resolve(SCRIPT_DIR, '..');
const DEFAULT_BIN = process.env.ADLO_BIN || path.join(ADLO_ROOT, 'target', 'debug', process.platform === 'win32' ? 'adlo.exe' : 'adlo');
const KEYS = ['node', 'git', 'bash', 'cef', 'dsh', 'opencode'];

const SCENES = {
  base: [
    'base-root', 'titlebar', 'leftbar', 'center-pane', 'rightpanel', 'base-connection-status',
  ],
  gallery: [
    'gallery-root', 'gallery-button', 'gallery-icon-button', 'gallery-input', 'gallery-select',
    'gallery-checkbox', 'gallery-radio', 'gallery-switch', 'gallery-badge', 'gallery-card',
    'gallery-divider', 'gallery-dialog', 'gallery-menu', 'gallery-tooltip', 'gallery-toast',
    'gallery-tree', 'gallery-table', 'gallery-state-default', 'gallery-state-hover',
    'gallery-state-press', 'gallery-state-focus', 'gallery-state-disabled',
  ],
  shell: [
    'shell-root', 'titlebar', 'titlebar-menu', 'center-tab-strip', 'center-tab-center-1',
    'center-tab-add', 'titlebar-add-workspace', 'titlebar-notifications', 'titlebar-toggle-both',
    'titlebar-toggle-left', 'titlebar-toggle-right', 'window-minimize', 'window-maximize',
    'window-close', 'leftbar', 'leftbar-clipboard-header', 'leftbar-clipboard-body',
    'leftbar-sysmon', 'leftbar-resize', 'center-pane', 'center-entry-page', 'launcher-entries',
    'entry-open-dsh', 'entry-restart-dsh', 'entry-open-browser', 'entry-open-terminal',
    'center-entry-unavailable', 'rightpanel', 'rightpanel-nav', 'rightpanel-resize',
    'tool-switcher-tabs', 'tool-tab-files', 'tool-tab-changes', 'tool-tab-browser',
    'tool-tab-terminal', 'tool-tab-plugins', 'tool-tab-settings', 'rightpanel-toolbar-toggle',
    'rightpanel-expand', 'rightpanel-toolbar', 'rightpanel-main',
  ],
  leftbar: [
    'shell-root', 'leftbar', 'leftbar-clipboard', 'leftbar-clipboard-header',
    'leftbar-clipboard-count', 'leftbar-clipboard-actions', 'leftbar-clipboard-search-toggle',
    'leftbar-clipboard-filter', 'leftbar-clipboard-body', 'clipboard-item-clip-1',
    'clipboard-item-clip-2', 'clipboard-item-clip-3', 'clipboard-item-clip-4',
    'leftbar-sysmon', 'leftbar-sysmon-toggle', 'leftbar-sysmon-mini', 'leftbar-cpu',
    'leftbar-memory',
  ],
  files: [
    'shell-root', 'rightpanel', 'rightpanel-nav', 'tool-tab-files', 'rightpanel-toolbar',
    'files-panel', 'files-nav-toggle', 'files-search-toggle', 'files-history-back',
    'files-history-forward', 'files-preview-toggle', 'files-navigator', 'files-navigator-header',
    'files-workspace-name', 'files-refresh', 'files-open-folder', 'file-tree',
    'file-node-src', 'file-node-tests', 'file-node-Cargo.toml', 'file-node-README.md',
    'files-actions', 'files-action-new-file', 'files-action-new-folder', 'files-action-rename',
    'files-action-move', 'files-action-duplicate', 'files-action-delete', 'files-action-outline',
    'files-primary', 'files-primary-empty', 'files-editor-footer',
  ],
  'files-search': [
    'files-search-input', 'files-search-mode-content', 'files-search-match-case',
    'files-search-whole-word', 'files-search-use-regex', 'files-search-results-scroll',
    'files-search-results-header', 'files-search-hit-0', 'files-search-hit-1',
    'files-navigator', 'files-primary', 'files-detail', 'files-editor-input',
  ],
  'files-preview': [
    'files-navigator', 'file-tree', 'files-primary', 'files-document-path', 'files-detail',
    'files-editor-input', 'files-editor-save', 'files-selection', 'files-editor-footer',
  ],
  'files-outline': [
    'files-navigator', 'files-primary', 'files-outline-header', 'files-outline',
    'files-outline-line-1', 'files-outline-line-8',
  ],
  'files-markdown-preview': [
    'files-navigator', 'files-primary', 'files-preview-markdown', 'files-preview-heading-1',
    'files-preview-heading-2', 'files-preview-table-9', 'files-preview-table-9-row-11',
    'files-preview-code-0', 'files-preview-toggle',
  ],
  'files-image-preview': [
    'files-navigator', 'files-primary', 'files-preview-image', 'files-preview-image-canvas',
    'file-node-logo.png',
  ],
  changes: [
    'shell-root', 'rightpanel', 'rightpanel-nav', 'tool-tab-changes', 'changes-panel',
    'changes-toolbar', 'changes-nav-toggle', 'changes-layout-inline',
    'changes-layout-side-by-side', 'changes-preview-toggle', 'changes-more',
    'changes-navigator', 'changes-structure-toggle', 'changes-navigator-title',
    'changes-count', 'changes-refresh', 'changes-mode-tree', 'changes-mode-list',
    'changes-mode-outline', 'changes-git-visualization', 'changes-filter-staged',
    'changes-filter-modified', 'changes-filter-untracked', 'changes-summary',
    'changes-workspace-header', 'changes-workspace-name', 'changes-branch-text',
    'changes-tree', 'change-node-src', 'change-node-src:main.rs',
    'change-node-notes:todo.md', 'change-node-Cargo.lock', 'change-badge-Cargo.lock',
    'changes-primary', 'changes-no-selection',
  ],
  'changes-diff': [
    'changes-panel', 'changes-navigator', 'changes-tree', 'change-node-README.md',
    'changes-primary', 'changes-detail-header', 'changes-detail-path', 'changes-detail-kind',
    'changes-diff-inline', 'change-diff-line-0', 'change-diff-old-0', 'change-diff-new-0',
    'changes-layout-inline', 'changes-layout-side-by-side', 'changes-preview-toggle',
    'changes-more',
  ],
  'changes-commit': [
    'changes-commit-layer', 'changes-commit-dialog', 'changes-commit-title',
    'changes-commit-input', 'changes-commit-stage-all', 'changes-commit-submit',
    'changes-commit-cancel', 'changes-commit-scrim',
  ],
  'changes-discard-file': [
    'changes-discard-file-layer', 'changes-discard-file-dialog',
    'changes-discard-file-path', 'changes-discard-file-message',
    'changes-discard-file-confirm', 'changes-discard-file-cancel',
    'changes-discard-file-scrim',
  ],
  terminal: [
    'shell-root', 'rightpanel', 'rightpanel-nav', 'tool-tab-terminal', 'terminal-panel',
    'terminal-toolbar', 'terminal-shell-pill', 'terminal-new', 'terminal-shell-toggle',
    'terminal-layout-toggle', 'terminal-layout-equal', 'terminal-layout-free',
    'terminal-auto-layout', 'terminal-add-pane', 'terminal-custom-layout', 'terminal-more',
    'terminal-navigator', 'terminal-navigator-title', 'terminal-navigator-count',
    'terminal-group-0', 'terminal-group-toggle-0', 'terminal-group-toggle-1',
    'terminal-group-new-0', 'terminal-group-new-1',
    'terminal-group-clear-0', 'terminal-group-clear-1',
    'terminal-group-name-0', 'terminal-group-name-1',
    'terminal-group-empty-0',
    'terminal-tabs', 'terminal-tab-0', 'terminal-tab-1', 'terminal-tab-close-0',
    'terminal-tab-center-0', 'terminal-tab-center-1',
    'terminal-clear-all', 'terminal-screen', 'terminal-line-0', 'terminal-region-actions',
    'terminal-maximize', 'terminal-kill', 'terminal-input', 'terminal-send',
  ],
  'terminal-profile-menu': [
    'shell-root', 'rightpanel', 'terminal-panel', 'terminal-toolbar',
    'terminal-shell-menu', 'terminal-shell-option-powershell',
    'terminal-shell-option-pwsh', 'terminal-shell-option-cmd',
    'terminal-shell-option-wsl:Ubuntu-26.04',
    'terminal-workspace-option-0', 'terminal-workspace-option-1',
  ],
  'terminal-search': [
    'shell-root', 'rightpanel', 'terminal-panel', 'terminal-toolbar',
    'terminal-screen', 'terminal-line-0', 'terminal-line-41', 'terminal-input',
    'terminal-search', 'terminal-search-input', 'terminal-search-count',
  ],
  'terminal-more-menu': [
    'shell-root', 'rightpanel', 'rightpanel-nav', 'tool-tab-terminal', 'terminal-panel',
    'terminal-toolbar', 'terminal-shell-pill', 'terminal-new', 'terminal-shell-toggle',
    'terminal-layout-toggle', 'terminal-layout-equal', 'terminal-layout-free',
    'terminal-auto-layout', 'terminal-add-pane', 'terminal-custom-layout', 'terminal-more',
    'terminal-navigator', 'terminal-group-0', 'terminal-tabs', 'terminal-tab-0',
    'terminal-tab-1', 'terminal-screen', 'terminal-line-0', 'terminal-region-actions',
    'terminal-kill', 'terminal-input', 'terminal-send', 'terminal-more-menu',
    'terminal-more-menu-scrim', 'terminal-more-pane-borders',
    'terminal-more-active-highlight', 'terminal-more-font-increase',
    'terminal-more-font-decrease', 'terminal-more-font-reset', 'terminal-more-kill',
  ],
  'terminal-scrollback': [
    'shell-root', 'rightpanel', 'tool-tab-terminal', 'terminal-panel', 'terminal-screen',
    'terminal-line-0', 'terminal-line-39', 'terminal-line-40', 'terminal-line-46',
    'terminal-line-71',
  ],
  'terminal-tab-menu': [
    'shell-root', 'rightpanel', 'terminal-panel', 'terminal-toolbar', 'terminal-navigator',
    'terminal-tabs', 'terminal-tab-0', 'terminal-tab-1', 'terminal-screen', 'terminal-input',
    'terminal-tab-menu', 'terminal-tab-menu-scrim', 'terminal-tab-menu-rename',
    'terminal-tab-menu-center', 'terminal-tab-menu-delete',
  ],
  'terminal-group-menu': [
    'shell-root', 'rightpanel', 'terminal-panel', 'terminal-toolbar', 'terminal-navigator',
    'terminal-group-1', 'terminal-group-more-0', 'terminal-group-more-1',
    'terminal-tabs', 'terminal-tab-0', 'terminal-tab-1', 'terminal-screen', 'terminal-input',
    'terminal-group-menu', 'terminal-group-menu-scrim', 'terminal-group-menu-remove',
    'terminal-group-menu-clear', 'terminal-group-menu-new', 'terminal-group-menu-default',
    'terminal-group-clear-1', 'terminal-tab-center-0',
    'terminal-group-menu-profiles', 'terminal-group-menu-profile-powershell',
    'terminal-group-menu-profile-pwsh', 'terminal-group-menu-profile-cmd',
    'terminal-group-menu-profile-wsl:Ubuntu-26.04',
  ],
  'workspace-remove-confirm': [
    'shell-root', 'rightpanel', 'terminal-panel', 'workspace-remove-layer',
    'workspace-remove-scrim', 'workspace-remove-dialog', 'workspace-remove-title',
    'workspace-remove-message', 'workspace-remove-cancel', 'workspace-remove-confirm',
  ],
  'terminal-rename': [
    'shell-root', 'rightpanel', 'terminal-panel', 'terminal-navigator',
    'terminal-tabs', 'terminal-tab-0', 'terminal-rename-input', 'terminal-tab-1',
    'terminal-tab-center-1',
  ],
  'center-terminal': [
    'center-pane', 'center-tab-center-terminal', 'center-tab-return-center-terminal',
    'center-terminal-panel',
    'center-terminal-toolbar', 'center-terminal-layout-toggle', 'center-terminal-layout-equal',
    'center-terminal-layout-free', 'center-terminal-auto-layout', 'center-terminal-add-pane',
    'center-terminal-custom-layout', 'center-terminal-more', 'center-terminal-screen',
    'center-terminal-region-actions', 'center-terminal-maximize', 'center-terminal-kill',
    'center-terminal-line-0', 'center-terminal-input', 'center-terminal-send',
  ],
  'center-terminal-chooser': [
    'center-pane', 'center-tab-center-terminal', 'center-terminal-panel',
    'center-terminal-chooser-card', 'center-terminal-return-entry',
    'center-terminal-type', 'center-terminal-workspace', 'center-terminal-create',
  ],
  'terminal-split': [
    'center-pane', 'center-tab-center-terminal', 'center-terminal-toolbar',
    'center-terminal-add-pane', 'center-terminal-split-body',
    'center-terminal-pane-term-center-fixture', 'center-terminal-pane-term-center-fixture-screen',
    'center-terminal-pane-term-center-fixture-line-0',
    'center-terminal-pane-term-center-fixture-maximize', 'center-terminal-pane-term-center-fixture-close',
    'center-terminal-pane-term-split-fixture-2', 'center-terminal-pane-term-split-fixture-2-screen',
    'center-terminal-pane-term-split-fixture-2-line-1', 'center-terminal-input', 'center-terminal-send',
  ],
  'terminal-split-free': [
    'center-pane', 'center-tab-center-terminal', 'center-terminal-toolbar',
    'center-terminal-add-pane', 'center-terminal-split-body',
    'center-terminal-pane-term-center-fixture', 'center-terminal-pane-term-center-fixture-screen',
    'center-terminal-pane-term-center-fixture-line-0',
    'center-terminal-pane-term-center-fixture-resize-n', 'center-terminal-pane-term-center-fixture-resize-nw',
    'center-terminal-pane-term-center-fixture-move-handle',
    'center-terminal-pane-term-split-fixture-2', 'center-terminal-pane-term-split-fixture-2-screen',
    'center-terminal-pane-term-split-fixture-2-line-1', 'center-terminal-pane-term-split-fixture-2-move-handle',
    'center-terminal-input', 'center-terminal-send',
  ],
  'terminal-layout-card': [
    'center-terminal-toolbar', 'center-terminal-custom-layout',
    'center-terminal-layout-card', 'center-terminal-layout-card-minimap',
    'center-terminal-layout-card-tile-term-center-fixture',
    'center-terminal-layout-card-tile-term-split-fixture-2',
    'center-terminal-layout-card-swap', 'center-terminal-layout-card-close',
    'center-terminal-pane-term-center-fixture', 'center-terminal-pane-term-split-fixture-2',
    'center-terminal-input', 'center-terminal-send',
  ],
  'terminal-layout-card-swap': [
    'center-terminal-layout-card', 'center-terminal-layout-card-minimap',
    'center-terminal-layout-card-tile-term-center-fixture',
    'center-terminal-layout-card-tile-term-split-fixture-2',
    'center-terminal-layout-card-actions', 'center-terminal-layout-card-confirm',
    'center-terminal-layout-card-revert', 'center-terminal-layout-card-cancel',
    'center-terminal-layout-card-close',
  ],
  'terminal-add-pane-menu': [
    'center-terminal-toolbar', 'center-terminal-add-pane', 'center-terminal-add-pane-menu',
    'center-terminal-add-pane-up', 'center-terminal-add-pane-down',
    'center-terminal-add-pane-left', 'center-terminal-add-pane-right',
    'center-terminal-split-body', 'center-terminal-input', 'center-terminal-send',
  ],
  'terminal-add-pane-tooltip': [
    'center-terminal-toolbar', 'center-terminal-add-pane', 'center-terminal-add-pane-tooltip',
    'center-terminal-body', 'center-terminal-screen', 'center-terminal-input', 'center-terminal-send',
  ],
  'settings-general': [
    'settings-general', 'theme-system', 'theme-light', 'theme-dark', 'language-zh-CN',
    'language-en-US', 'settings-reset', ...['general', 'workspace', 'storage', 'shortcuts', 'terminal',
      'browser', 'openMethod', 'dsh', 'opencode', 'network', 'environment', 'about'].map((g) => `settings-nav-${g}`),
  ],
  'settings-environment': [
    'settings-environment', 'env-recheck-all', 'env-open-wizard',
    ...KEYS.flatMap((dep) => ['env-row-', 'env-status-', 'env-source-', 'env-recheck-', 'env-install-', 'env-uninstall-'].map((p) => `${p}${dep}`)),
  ],
  'settings-terminal-wsl': [
    'settings-terminal-wsl', 'terminal-wsl-header', 'terminal-wsl-reset',
    'terminal-wsl-title', 'terminal-wsl-card', 'terminal-wsl-detect-row',
    'terminal-wsl-detect-title', 'terminal-wsl-detect-desc', 'terminal-wsl-detect',
    'terminal-wsl-results-header', 'terminal-wsl-table',
    'terminal-wsl-row-Ubuntu 24.04', 'terminal-wsl-name-Ubuntu 24.04',
    'terminal-wsl-badge-version-Ubuntu 24.04', 'terminal-wsl-badge-default-Ubuntu 24.04',
    'terminal-wsl-toggle-Ubuntu 24.04',
    'terminal-wsl-row-Ubuntu-22.04', 'terminal-wsl-toggle-Ubuntu-22.04',
    'terminal-wsl-row-Legacy', 'terminal-wsl-badge-duplicate-Legacy',
    'terminal-wsl-toggle-Legacy',
    'terminal-wsl-row-Debian', 'terminal-wsl-badge-version-Debian',
    'terminal-wsl-badge-deleted-Debian', 'terminal-wsl-remove-Debian',
  ],
  'settings-terminal-wsl-empty': [
    'settings-terminal-wsl', 'terminal-wsl-header', 'terminal-wsl-title',
    'terminal-wsl-card', 'terminal-wsl-detect-title', 'terminal-wsl-detect-desc',
    'terminal-wsl-detect', 'terminal-wsl-not-detected',
  ],
  wizard: [
    'wizard-root', 'wizard-start', 'wizard-close', 'wizard-complete',
    ...KEYS.flatMap((dep) => [`wizard-step-${dep}`, `wizard-status-${dep}`]),
  ],
};

function findA11y(node, key) {
  if (!node || typeof node !== 'object') return null;
  if (node.key === key) return node;
  for (const child of node.children || []) {
    const found = findA11y(child, key);
    if (found) return found;
  }
  return null;
}

export function validateScene(scene, tree) {
  const errors = [];
  const elements = tree.elements || [];
  const byKey = new Map(elements.filter((e) => e.key).map((e) => [e.key, e]));
  for (const key of SCENES[scene]) {
    if (!byKey.has(key)) errors.push(`missing element key ${key}`);
  }
  if (scene === 'base') {
    const node = findA11y(tree.accessibility, 'base-connection-status');
    if (!node || node.name !== '已连接') errors.push('base connection status is not Connected');
  }
  if (scene === 'gallery') {
    for (const action of ['gallery-button', 'gallery-icon-button', 'gallery-select']) {
      if (byKey.get(action)?.focusable !== true) errors.push(`${action} is not focusable`);
    }
    if (byKey.get('gallery-button-disabled')?.focusable !== false) errors.push('disabled button is focusable');
    for (const control of ['gallery-checkbox', 'gallery-radio', 'gallery-switch']) {
      const entry = byKey.get(control);
      if (!entry || entry.focusable !== true) errors.push(`${control} is not focusable`);
      const node = findA11y(tree.accessibility, control);
      if (!node || !(node.states || []).includes('checked')) errors.push(`${control} is not checked`);
      if (!node || !node.name) errors.push(`${control} has no label`);
    }
    for (const role of ['button', 'textbox', 'combobox', 'checkbox', 'switch']) {
      if (!elements.some((e) => e.role === role)) errors.push(`gallery lacks role ${role}`);
    }
  }
  if (scene === 'shell') {
    if (elements.some((e) => e.key === 'leftbar-clipboard-empty' && e.text !== '暂无剪贴板历史')) {
      errors.push('clipboard empty placeholder text drifted');
    }
  }
  if (scene === 'settings-general') {
    const nav = elements.filter((e) => /^settings-nav-(?!toggle$)/.test(e.key || ''));
    if (nav.length !== 12) errors.push(`expected 12 settings nav groups, found ${nav.length}`);
  }
  if (scene === 'settings-environment') {
    const rows = elements.filter((e) => /^env-row-/.test(e.key || '') && !/^env-row-(header|error)/.test(e.key));
    if (rows.length !== 6) errors.push(`expected six environment rows, found ${rows.length}`);
    if (JSON.stringify(tree).toLowerCase().includes(['web', 'view'].join(''))) errors.push('environment tree mentions a removed browser dependency');
    for (const key of ['env-dep-error-cef', 'env-custom-input-cef', 'env-progress-dsh', 'env-cancel-dsh']) {
      if (!byKey.has(key)) errors.push(`missing CEF/task evidence key ${key}`);
    }
  }
  if (scene === 'settings-terminal-wsl') {
    const rows = elements.filter((e) => /^terminal-wsl-row-/.test(e.key || ''));
    if (rows.length !== 4) errors.push(`expected four WSL rows, found ${rows.length}`);
    for (const name of ['Ubuntu 24.04', 'Ubuntu-22.04', 'Legacy']) {
      const toggle = findA11y(tree.accessibility, `terminal-wsl-toggle-${name}`);
      if (!toggle || toggle.role !== 'switch') errors.push(`${name} toggle lacks switch semantics`);
      const wantChecked = name === 'Ubuntu 24.04';
      if (Boolean((toggle?.states || []).includes('checked')) !== wantChecked) {
        errors.push(`${name} toggle checked state drifted`);
      }
    }
    if (!byKey.has('terminal-wsl-remove-Debian')) errors.push('stale WSL remove action missing');
    if (!byKey.has('terminal-wsl-badge-deleted-Debian')) errors.push('stale WSL badge missing');
  }
  if (scene === 'settings-terminal-wsl-empty') {
    if (elements.some((e) => (/^terminal-wsl-row-/.test(e.key || '')) || e.key === 'terminal-wsl-table')) {
      errors.push('pre-detection scene fabricated WSL rows');
    }
    if (byKey.get('terminal-wsl-reset')?.focusable !== false) errors.push('empty reset is focusable');
  }
  if (scene === 'wizard') {
    const steps = elements.filter((e) => (e.key || '').startsWith('wizard-step-'));
    if (steps.length !== 6) errors.push(`expected six wizard steps, found ${steps.length}`);
    if (!byKey.has('wizard-summary')) errors.push('wizard failure summary missing');
  }
  return errors;
}

export function main(argv = process.argv.slice(2)) {
  let bin = DEFAULT_BIN;
  for (let i = 0; i < argv.length; i += 1) {
    if (argv[i] === '--adlo') bin = path.resolve(argv[++i] || '');
    else {
      console.error(`scene-smoke: unknown argument ${argv[i]}`);
      return 2;
    }
  }
  if (!fs.existsSync(bin)) {
    console.error(`scene-smoke: adlo binary not found: ${bin}`);
    return 2;
  }
  const temp = fs.mkdtempSync(path.join(os.tmpdir(), 'adlo-smoke-'));
  let failed = 0;
  try {
    for (const scene of Object.keys(SCENES)) {
      const treePath = path.join(temp, `${scene}.json`);
      const result = spawnSync(bin, ['--scene', scene, '--tree', treePath], { encoding: 'utf8', timeout: 120000 });
      if (result.status !== 0 || !fs.existsSync(treePath)) {
        failed += 1;
        console.error(`FAIL ${scene}: process failed (${result.status}): ${(result.stderr || result.stdout || '').trim().slice(0, 300)}`);
        continue;
      }
      const tree = JSON.parse(fs.readFileSync(treePath, 'utf8'));
      const errors = validateScene(scene, tree);
      if (errors.length) {
        failed += 1;
        console.error(`FAIL ${scene}: ${errors.join('; ')}`);
      } else {
        console.log(`ok ${scene}: ${tree.elements.length} elements`);
      }
    }
  } finally {
    fs.rmSync(temp, { recursive: true, force: true });
  }
  return failed > 0 ? 1 : 0;
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  process.exitCode = main();
}
