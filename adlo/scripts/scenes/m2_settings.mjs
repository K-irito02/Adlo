export const settingsScenesM2 = [
  ['settings-workspace', { keys: ['settings-workspace', 'settings-reset'] }],
  ['settings-shortcuts', { keys: ['settings-shortcuts', 'settings-shortcuts-search', 'settings-shortcuts-toolbar'] }],
  ['settings-storage', { keys: ['settings-storage', 'settings-anchor-storage-title'] }],
  ['settings-browser', { keys: ['settings-browser', 'settings-browser-default-unsupported', 'settings-browser-open-target', 'settings-browser-download-dir-input'] }],
  ['settings-open-method', { keys: ['settings-open-method', 'settings-open-method-middle', 'settings-open-method-panel', 'settings-open-method-agent-intercept'] }],
  ['settings-dsh', { keys: ['settings-dsh', 'settings-dsh-header', 'settings-dsh-source-card', 'settings-dsh-source-summary-card', 'settings-dsh-update-row', 'settings-dsh-official-links'] }],
  ['settings-opencode', { keys: ['settings-opencode', 'settings-opencode-header', 'settings-opencode-source-card', 'settings-opencode-update-row', 'settings-opencode-isolated-db'] }],
  ['settings-network', { keys: ['settings-network', 'settings-reset'] }],
  ['settings-about', { keys: ['settings-about', 'settings-about-version', 'settings-about-runtime', 'settings-about-data-dir'] }],
  ['dsh-port-conflict', { keys: ['dsh-port-conflict-dialog', 'dsh-port-conflict-message', 'dsh-port-conflict-question'] }],
].map(([name, smoke]) => ({
  name,
  domain: 'settings',
  golden: [{ theme: 'light', width: 1280, height: 800 }, { theme: 'dark', width: 1280, height: 800 }],
  smoke,
}));

export const notificationScenes = [
  {
    name: 'notifications-center',
    domain: 'shell',
    golden: [{ theme: 'light', width: 1280, height: 800 }, { theme: 'dark', width: 1280, height: 800 }],
    smoke: {
      keys: [
        'notifications-panel',
        'notifications-header',
        'notification-notif-1',
        'notification-notif-2',
        'notification-notif-3',
        'titlebar-notifications-count',
      ],
    },
  },
];
