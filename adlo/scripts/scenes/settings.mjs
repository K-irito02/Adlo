// Scene manifest for settings/wizard scenes.

export const scenes = [
  {
    name: 'settings-general',
    domain: 'settings',
    golden: [
      { theme: 'light', width: 1280, height: 800 },
      { theme: 'dark', width: 1280, height: 800 },
    ],
    smoke: {
      keys: [
        'settings-general',
        'theme-system',
        'theme-light',
        'theme-dark',
        'language-zh-CN',
        'language-en-US',
        'settings-reset',
        'settings-nav-general',
        'settings-nav-workspace',
        'settings-nav-storage',
        'settings-nav-shortcuts',
        'settings-nav-terminal',
        'settings-nav-browser',
        'settings-nav-openMethod',
        'settings-nav-dsh',
        'settings-nav-opencode',
        'settings-nav-network',
        'settings-nav-environment',
        'settings-nav-about',
      ],
      validate({ elements }) {
          const nav = elements.filter((e) => /^settings-nav-(?!toggle$)/.test(e.key || ''));
          if (nav.length !== 12) return [`expected 12 settings nav groups, found ${nav.length}`];
          return [];
        },
    },
  },
  {
    name: 'settings-environment',
    domain: 'settings',
    golden: [
      { theme: 'light', width: 1280, height: 800 },
      { theme: 'dark', width: 1280, height: 800 },
    ],
    smoke: {
      keys: [
        'settings-environment',
        'env-recheck-all',
        'env-open-wizard',
        'env-row-node',
        'env-status-node',
        'env-source-node',
        'env-recheck-node',
        'env-install-node',
        'env-uninstall-node',
        'env-row-git',
        'env-status-git',
        'env-source-git',
        'env-recheck-git',
        'env-install-git',
        'env-uninstall-git',
        'env-row-bash',
        'env-status-bash',
        'env-source-bash',
        'env-recheck-bash',
        'env-install-bash',
        'env-uninstall-bash',
        'env-row-cef',
        'env-status-cef',
        'env-source-cef',
        'env-recheck-cef',
        'env-install-cef',
        'env-uninstall-cef',
        'env-row-dsh',
        'env-status-dsh',
        'env-source-dsh',
        'env-recheck-dsh',
        'env-install-dsh',
        'env-uninstall-dsh',
        'env-row-opencode',
        'env-status-opencode',
        'env-source-opencode',
        'env-recheck-opencode',
        'env-install-opencode',
        'env-uninstall-opencode',
      ],
      validate({ tree, elements, byKey }) {
          const errors = [];
          const rows = elements.filter((e) => /^env-row-/.test(e.key || '') && !/^env-row-(header|error)/.test(e.key));
          if (rows.length !== 6) errors.push(`expected six environment rows, found ${rows.length}`);
          if (JSON.stringify(tree).toLowerCase().includes(['web', 'view'].join(''))) errors.push('environment tree mentions a removed browser dependency');
          for (const key of ['env-dep-error-cef', 'env-custom-input-cef', 'env-progress-dsh', 'env-cancel-dsh']) {
            if (!byKey.has(key)) errors.push(`missing CEF/task evidence key ${key}`);
          }
          return errors;
        },
    },
  },
  {
    name: 'settings-terminal-wsl',
    domain: 'settings',
    golden: [
      { theme: 'light', width: 1280, height: 800 },
      { theme: 'dark', width: 1280, height: 800 },
    ],
    smoke: {
      keys: [
        'settings-terminal-wsl',
        'terminal-wsl-header',
        'terminal-wsl-reset',
        'terminal-wsl-title',
        'terminal-wsl-card',
        'terminal-wsl-detect-row',
        'terminal-wsl-detect-title',
        'terminal-wsl-detect-desc',
        'terminal-wsl-detect',
        'terminal-wsl-results-header',
        'terminal-wsl-table',
        'terminal-wsl-row-Ubuntu 24.04',
        'terminal-wsl-name-Ubuntu 24.04',
        'terminal-wsl-badge-version-Ubuntu 24.04',
        'terminal-wsl-badge-default-Ubuntu 24.04',
        'terminal-wsl-toggle-Ubuntu 24.04',
        'terminal-wsl-row-Ubuntu-22.04',
        'terminal-wsl-toggle-Ubuntu-22.04',
        'terminal-wsl-row-Legacy',
        'terminal-wsl-badge-duplicate-Legacy',
        'terminal-wsl-toggle-Legacy',
        'terminal-wsl-row-Debian',
        'terminal-wsl-badge-version-Debian',
        'terminal-wsl-badge-deleted-Debian',
        'terminal-wsl-remove-Debian',
      ],
      validate({ tree, elements, byKey, findA11y }) {
          const errors = [];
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
          return errors;
        },
    },
  },
  {
    name: 'settings-terminal-wsl-empty',
    domain: 'settings',
    golden: [
      { theme: 'light', width: 1280, height: 800 },
      { theme: 'dark', width: 1280, height: 800 },
    ],
    smoke: {
      keys: [
        'settings-terminal-wsl',
        'terminal-wsl-header',
        'terminal-wsl-title',
        'terminal-wsl-card',
        'terminal-wsl-detect-title',
        'terminal-wsl-detect-desc',
        'terminal-wsl-detect',
        'terminal-wsl-not-detected',
      ],
      validate({ elements, byKey }) {
          const errors = [];
          if (elements.some((e) => (/^terminal-wsl-row-/.test(e.key || '')) || e.key === 'terminal-wsl-table')) {
            errors.push('pre-detection scene fabricated WSL rows');
          }
          if (byKey.get('terminal-wsl-reset')?.focusable !== false) errors.push('empty reset is focusable');
          return errors;
        },
    },
  },
  {
    name: 'wizard',
    domain: 'settings',
    golden: [
      { theme: 'light', width: 1280, height: 800 },
      { theme: 'dark', width: 1280, height: 800 },
    ],
    smoke: {
      keys: [
        'wizard-root',
        'wizard-start',
        'wizard-close',
        'wizard-complete',
        'wizard-step-node',
        'wizard-status-node',
        'wizard-step-git',
        'wizard-status-git',
        'wizard-step-bash',
        'wizard-status-bash',
        'wizard-step-cef',
        'wizard-status-cef',
        'wizard-step-dsh',
        'wizard-status-dsh',
        'wizard-step-opencode',
        'wizard-status-opencode',
      ],
      validate({ elements, byKey }) {
          const errors = [];
          const steps = elements.filter((e) => (e.key || '').startsWith('wizard-step-'));
          if (steps.length !== 6) errors.push(`expected six wizard steps, found ${steps.length}`);
          if (!byKey.has('wizard-summary')) errors.push('wizard failure summary missing');
          return errors;
        },
    },
  },
];
