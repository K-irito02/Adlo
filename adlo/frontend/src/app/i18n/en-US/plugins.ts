export const pluginsEn = {
  pluginImport: 'Import Plugin',
  pluginRefresh: 'Refresh plugin list',
  pluginEmpty: 'No plugins yet. Import a folder that contains adlo-plugin.json.',
  pluginEmptyBrowser:
    'Browser mode cannot import plugins. Import on the desktop app, then come back here.',
  pluginLoading: 'Loading plugins…',
  pluginPendingConsent: 'Needs consent',
  pluginConsented: 'Granted',
  pluginStatusEnabled: 'Enabled',
  pluginStatusStopped: 'Stopped',
  pluginStatusDisabled: 'Disabled',
  pluginEnable: 'Enable',
  pluginDetailTitle: 'Plugin details',
  pluginRevokeHint:
    'Unchecking revokes it (injected scripts stop after a reload); re-granting asks again.',
  pluginGrantTitle: 'Confirm permissions again',
  pluginOriginsLabel: 'Content-script origins',
  pluginNoOrigins: 'No content-script origins declared',
  pluginConsentTitle: 'Confirm permissions before enabling',
  pluginConsentIntro:
    'This plugin will receive the capabilities below. Every plugin is treated as untrusted; grants can be revoked one by one.',
  pluginConfirmConsent: 'Confirm',
} as const;
