import {
  DEFAULT_BROWSER_SUSPEND_MS,
  DEFAULT_BROWSER_SUSPEND_WHITELIST,
  DEFAULT_BROWSER_SUSPEND_WHITELIST_ENABLED,
  DEFAULT_DOWNLOAD_MODE,
} from '@shared/defaultPreferences';
import type { AgentSiteAllowEntry } from '@shared/ipc-types.generated';
import type { DownloadSettings } from '@shared/ipc/download';
import { isDownloadPathAtDefault } from '../storage-settings/downloadPathReset';

export function computeBrowserBlocksAtDefault(
  suspendMs: number | undefined,
  suspendWhitelistEnabled: boolean | undefined,
  suspendWhitelist: AgentSiteAllowEntry[] | undefined,
  shareProfile: boolean,
  downloadSettings: DownloadSettings,
  downloadSettingsLoaded: boolean,
  defaultOpenLocation: 'center' | 'panel',
): boolean | null {
  if (suspendMs === undefined || suspendWhitelistEnabled === undefined || !downloadSettingsLoaded) {
    return null;
  }
  return (
    suspendMs === DEFAULT_BROWSER_SUSPEND_MS &&
    suspendWhitelistEnabled === DEFAULT_BROWSER_SUSPEND_WHITELIST_ENABLED &&
    (suspendWhitelist ?? DEFAULT_BROWSER_SUSPEND_WHITELIST).length === 0 &&
    shareProfile === true &&
    defaultOpenLocation === 'center' &&
    downloadSettings.mode === DEFAULT_DOWNLOAD_MODE &&
    isDownloadPathAtDefault(downloadSettings, downloadSettingsLoaded)
  );
}
