import type {
  BrowserBridge,
  BrowserMediaCommand,
  BrowserMediaStatePayload,
  BrowserNewTabRequest,
} from '../shared/ipc/browser';
import type { AgentSiteOverride, AgentSiteRule } from '../shared/ipc-types.generated';

/**
 * Desktop WebView2 browser bridge is removed (ADR-0071 / slice 1): the desktop
 * browser will be rebuilt on the CEF OSR sidecar (ADR-0072). Until then the
 * desktop bridge keeps the BrowserBridge shape without invoking WebView2
 * commands: lifecycle calls are no-ops, user actions reject with an explicit
 * reason, and browser event subscriptions are inert.
 */
const BROWSER_REMOVED = 'desktop WebView2 browser removed; CEF browser engine pending';

function removedAction(): Promise<never> {
  return Promise.reject(new Error(BROWSER_REMOVED));
}

export function createTauriBrowserBridge(): BrowserBridge {
  return {
    createForTab: () => Promise.resolve(null),
    activateTab: () => Promise.resolve(),
    destroyTab: () => Promise.resolve(),
    navigateTab: () => Promise.resolve(),
    setTabBounds: () => Promise.resolve(),
    memoryPressure: () => Promise.resolve(false),
    goBackTab: () => Promise.resolve(false),
    goForwardTab: () => Promise.resolve(false),
    canGoBackTab: () => Promise.resolve(false),
    canGoForwardTab: () => Promise.resolve(false),
    reloadTab: () => Promise.resolve(),
    onUrlChanged: () => () => {},
    onMetaChanged: () => () => {},
    muteTab: () => Promise.resolve(),
    onPageReady: () => () => {},
    onOpenNewTab: () => () => {},
    onAgentLink: () => () => {},
    setAgentIntercept: () => Promise.resolve(),
    onAudioStateChanged: () => () => {},
    onMediaStateChanged: () => () => {},
    mediaControlTab: () => Promise.resolve(),
    setBrowserColorScheme: () => Promise.resolve(),
    setZoom: () => removedAction(),
    hardReloadTab: () => removedAction(),
    openDevtools: () => removedAction(),
    clearSiteCookies: () => removedAction(),
    clearCookies: () => removedAction(),
    clearCache: () => removedAction(),
    clearSiteCache: () => removedAction(),
  };
}

export type {
  BrowserMediaCommand,
  BrowserMediaStatePayload,
  BrowserNewTabRequest,
  AgentSiteOverride,
  AgentSiteRule,
};
