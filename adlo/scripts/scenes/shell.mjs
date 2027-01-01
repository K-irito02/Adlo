// Scene manifest for base/gallery/shell scenes.

export const scenes = [
  {
    name: 'base',
    domain: 'shell',
    golden: [
      { theme: 'light', width: 1280, height: 800 },
      { theme: 'dark', width: 1280, height: 800 },
    ],
    smoke: {
      keys: [
        'base-root',
        'titlebar',
        'leftbar',
        'center-pane',
        'rightpanel',
        'base-connection-status',
      ],
      validate({ tree, findA11y }) {
          const node = findA11y(tree.accessibility, 'base-connection-status');
          if (!node || node.name !== '已连接') return ['base connection status is not Connected'];
          return [];
        },
    },
  },
  {
    name: 'gallery',
    domain: 'shell',
    golden: [
      { theme: 'light', width: 1280, height: 1400 },
      { theme: 'dark', width: 1280, height: 1400 },
    ],
    smoke: {
      keys: [
        'gallery-root',
        'gallery-button',
        'gallery-icon-button',
        'gallery-input',
        'gallery-select',
        'gallery-checkbox',
        'gallery-radio',
        'gallery-switch',
        'gallery-badge',
        'gallery-card',
        'gallery-divider',
        'gallery-dialog',
        'gallery-menu',
        'gallery-tooltip',
        'gallery-toast',
        'gallery-tree',
        'gallery-table',
        'gallery-state-default',
        'gallery-state-hover',
        'gallery-state-press',
        'gallery-state-focus',
        'gallery-state-disabled',
      ],
      validate({ tree, elements, byKey, findA11y }) {
          const errors = [];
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
          return errors;
        },
    },
  },
  {
    name: 'shell',
    domain: 'shell',
    golden: [
      { theme: 'light', width: 1280, height: 800 },
      { theme: 'dark', width: 1280, height: 800 },
      { theme: 'light', width: 640, height: 480, name: 'shell-640x480-light.png' },
      { theme: 'dark', width: 640, height: 480, name: 'shell-640x480-dark.png' },
      { theme: 'light', width: 1280, height: 800, name: 'shell-overlay-light.png', script: 'scripts/r0-shell-overlay.json' },
      { theme: 'dark', width: 1280, height: 800, name: 'shell-overlay-dark.png', script: 'scripts/r0-shell-overlay.json' },
      { theme: 'light', width: 1280, height: 800, name: 'shell-menu-light.png', script: 'scripts/r0-shell-menu.json' },
      { theme: 'light', width: 1280, height: 800, name: 'shell-menu-view-light.png', script: 'scripts/r0-shell-menu-view.json' },
      { theme: 'light', width: 1280, height: 800, name: 'shell-tabs-light.png', script: 'scripts/r0-shell-tabs.json' },
    ],
    smoke: {
      keys: [
        'shell-root',
        'titlebar',
        'titlebar-menu',
        'center-tab-strip',
        'center-tab-center-1',
        'center-tab-add',
        'titlebar-add-workspace',
        'titlebar-notifications',
        'titlebar-toggle-both',
        'titlebar-toggle-left',
        'titlebar-toggle-right',
        'window-minimize',
        'window-maximize',
        'window-close',
        'leftbar',
        'leftbar-clipboard-header',
        'leftbar-clipboard-body',
        'leftbar-sysmon',
        'leftbar-resize',
        'center-pane',
        'center-entry-page',
        'launcher-entries',
        'entry-open-dsh',
        'entry-restart-dsh',
        'entry-open-browser',
        'entry-open-terminal',
        'center-entry-unavailable',
        'rightpanel',
        'rightpanel-nav',
        'rightpanel-resize',
        'tool-switcher-tabs',
        'tool-tab-files',
        'tool-tab-changes',
        'tool-tab-browser',
        'tool-tab-terminal',
        'tool-tab-plugins',
        'tool-tab-settings',
        'rightpanel-toolbar-toggle',
        'rightpanel-expand',
        'rightpanel-toolbar',
        'rightpanel-main',
      ],
      validate({ elements }) {
          if (elements.some((e) => e.key === 'leftbar-clipboard-empty' && e.text !== '暂无剪贴板历史')) {
            return ['clipboard empty placeholder text drifted'];
          }
          return [];
        },
    },
  },
];
