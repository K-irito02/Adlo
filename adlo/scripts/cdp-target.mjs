/**
 * Shared CDP `/json/list` target selection for `ui-probe.mjs` and `cdp-eval.mjs`.
 *
 * `/json/list` can expose several `type: "page"` targets on the same dev-server
 * origin: the main app at `/` plus auxiliary child WebViews with their own page
 * paths (for example a helper control surface). Picking "the first page whose
 * URL looks like a dev-server URL" lands on the auxiliary page in whichever
 * order Chromium reports targets, which makes every probe look at the wrong
 * document.
 *
 * Selection prefers, in order:
 * - the exact preferred URL (ui-probe `--url`) — exact origin + pathname + query;
 * - a child path of a non-root preferred URL (segment boundary `/`);
 * - for cdp-eval (no preferred URL), a loopback dev-server root page `/` before
 *   subpages, with a `#app .adl-shell` probe to separate another local site's
 *   root page from the main app when several candidates exist;
 * - any remaining dev-server page, then any non-devtools page.
 *
 * Root preferred URLs deliberately do NOT match arbitrary path prefixes: asking
 * for `http://127.0.0.1:5174/` is asking for the app root, not a helper subpage.
 */

/** Does this URL belong to a loopback HTTP dev server? */
export function isDevServerUrl(raw) {
  try {
    const parsed = new URL(raw);
    return (
      (parsed.protocol === "http:" || parsed.protocol === "https:") &&
      (parsed.hostname === "127.0.0.1" || parsed.hostname === "localhost")
    );
  } catch {
    return false;
  }
}

function normalizeUrl(raw) {
  try {
    const parsed = new URL(raw);
    parsed.hash = "";
    const pathname = parsed.pathname.replace(/\/+$/, "");
    const basePath = pathname === "/" ? "" : pathname;
    return {
      href: `${parsed.origin}${basePath}${parsed.search}`,
      pathname: basePath,
      search: parsed.search,
    };
  } catch {
    const href = String(raw ?? "")
      .replace(/#.*$/, "")
      .replace(/\/+$/, "");
    return { href, pathname: href, search: "" };
  }
}

function isPageCandidate(target) {
  return target?.type === "page" && Boolean(target.webSocketDebuggerUrl);
}

/**
 * Pick a page target for `ui-probe.mjs`.
 *
 * `preferredUrl` matches the exact origin + path (trailing slash / hash ignored)
 * before any child-path fallback. Returns `matched` so `--attach` can refuse a
 * silent fallback to a different page.
 */
export function selectPageTarget(pages, preferredUrl = "") {
  const candidates = (Array.isArray(pages) ? pages : []).filter(isPageCandidate);
  const preferred = preferredUrl ? normalizeUrl(preferredUrl) : null;
  if (preferred) {
    const exact = candidates.find((page) => normalizeUrl(page.url).href === preferred.href);
    if (exact) {
      return { page: exact, matched: true };
    }
    if (preferred.pathname) {
      const childPrefix = `${preferred.href}/`;
      const child = candidates.find((page) => normalizeUrl(page.url).href.startsWith(childPrefix));
      if (child) {
        return { page: child, matched: true };
      }
    }
    if (!preferred.search) {
      const query = candidates.find((page) =>
        normalizeUrl(page.url).href.startsWith(`${preferred.href}?`),
      );
      if (query) {
        return { page: query, matched: true };
      }
    }
  }
  const fallback =
    candidates.find((page) => isDevServerUrl(page.url) && normalizeUrl(page.url).pathname === "") ??
    candidates.find((page) => !page.url.startsWith("devtools://")) ??
    candidates[0];
  return { page: fallback ?? null, matched: false };
}

/**
 * Ordered page targets for `cdp-eval.mjs` (no preferred URL): non-extension
 * pages, loopback root pages first, then loopback subpages, then the rest.
 */
export function rankCdpPageTargets(targets) {
  const pages = (Array.isArray(targets) ? targets : []).filter(
    (target) =>
      target?.type === "page" &&
      Boolean(target.webSocketDebuggerUrl) &&
      !String(target.url).startsWith("chrome-extension:") &&
      !String(target.url).startsWith("devtools://"),
  );
  const devPages = pages.filter((target) => isDevServerUrl(target.url));
  const rootPages = devPages.filter((target) => normalizeUrl(target.url).pathname === "");
  const subPages = devPages.filter((target) => normalizeUrl(target.url).pathname !== "");
  const otherPages = pages.filter((target) => !isDevServerUrl(target.url));
  return [...rootPages, ...subPages, ...otherPages];
}

/**
 * Pick the main app page for `cdp-eval.mjs` (no preferred URL).
 *
 * Auxiliary child WebViews are still `type: "page"` and share the dev-server
 * origin, so prefer the root path `/` over subpaths. Falls back to the first
 * dev-server page, then to the first non-extension page with a warning.
 */
export function selectCdpPageTarget(targets) {
  const pages = rankCdpPageTargets(targets);
  if (pages.length === 0) {
    return { page: null, warning: null };
  }
  if (pages.some((target) => isDevServerUrl(target.url))) {
    return { page: pages[0], warning: null };
  }
  return {
    page: pages[0],
    warning: `no dev-server page found; falling back to "${pages[0].url}"`,
  };
}
