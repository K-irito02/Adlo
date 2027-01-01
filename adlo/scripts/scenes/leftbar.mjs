// Scene manifest for leftbar scenes.

export const scenes = [
  {
    name: 'leftbar',
    domain: 'leftbar',
    golden: [
      { theme: 'light', width: 1280, height: 800, name: 'leftbar-light.png' },
      { theme: 'dark', width: 1280, height: 800, name: 'leftbar-dark.png' },
      { theme: 'light', width: 1280, height: 800, name: 'leftbar-sysmon-expanded-light.png', script: 'scripts/r1-leftbar-sysmon.json' },
      { theme: 'light', width: 1280, height: 800, name: 'leftbar-viewer-light.png', script: 'scripts/r1-leftbar-viewer.json' },
      { theme: 'light', width: 1280, height: 800, name: 'leftbar-image-viewer-light.png', script: 'scripts/r1-leftbar-image-viewer.json' },
    ],
    smoke: {
      keys: [
        'shell-root',
        'leftbar',
        'leftbar-clipboard',
        'leftbar-clipboard-header',
        'leftbar-clipboard-count',
        'leftbar-clipboard-actions',
        'leftbar-clipboard-search-toggle',
        'leftbar-clipboard-filter',
        'leftbar-clipboard-body',
        'clipboard-item-clip-1',
        'clipboard-item-clip-2',
        'clipboard-item-clip-3',
        'clipboard-item-clip-4',
        'leftbar-sysmon',
        'leftbar-sysmon-toggle',
        'leftbar-sysmon-mini',
        'leftbar-cpu',
        'leftbar-memory',
      ],
      validate: null,
    },
  },
];
