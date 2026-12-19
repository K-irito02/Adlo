import assert from "node:assert/strict";
import test from "node:test";
import {
  isDevServerUrl,
  rankCdpPageTargets,
  selectCdpPageTarget,
  selectPageTarget,
} from "./cdp-target.mjs";

const page = (url, extra = {}) => ({
  type: "page",
  url,
  webSocketDebuggerUrl: `ws-${url}`,
  ...extra,
});
const AUXILIARY_PATH = "/divider-strip.html"; // stale-term-allow: regression fixture for retired helper page

test("selectPageTarget prefers the exact root over an auxiliary subpath in either order", () => {
  const root = page("http://127.0.0.1:5174/");
  const strip = page(`http://127.0.0.1:5174${AUXILIARY_PATH}`);

  for (const pages of [
    [strip, root],
    [root, strip],
  ]) {
    assert.deepEqual(selectPageTarget(pages, "http://127.0.0.1:5174/"), {
      page: root,
      matched: true,
    });
    assert.deepEqual(selectPageTarget(pages, "http://127.0.0.1:5174"), {
      page: root,
      matched: true,
    });
  }
});

test("selectPageTarget attaches to the app root instead of a helper subpage", () => {
  const strip = page(`http://127.0.0.1:5174${AUXILIARY_PATH}`);
  const other = page("http://127.0.0.1:5175/");
  // Only the strip page is present on the requested origin: root request must not match it.
  // The fallback prefers a loopback root page (other) over the helper subpage, and
  // `matched: false` makes --attach keep waiting for the real root page.
  assert.deepEqual(selectPageTarget([strip, other], "http://127.0.0.1:5174/"), {
    page: other,
    matched: false,
  });
});

test("selectPageTarget keeps origin/path boundary and supports explicit non-root pages", () => {
  const pages = [
    page("devtools://devtools/bundled/inspector.html"),
    page("http://127.0.0.1:51745/"),
    page("http://127.0.0.1:5174/"),
    page("http://127.0.0.1:5200/prototype/seam-gap/index.html"),
  ];
  assert.deepEqual(selectPageTarget(pages, "http://127.0.0.1:5174"), {
    page: pages[2],
    matched: true,
  });
  assert.deepEqual(selectPageTarget(pages, "http://127.0.0.1:5174/"), {
    page: pages[2],
    matched: true,
  });
  assert.deepEqual(selectPageTarget(pages, "http://127.0.0.1:5200/prototype/seam-gap/index.html"), {
    page: pages[3],
    matched: true,
  });
  // Non-root preferred URL can still match a child path at a path segment boundary.
  assert.deepEqual(selectPageTarget(pages, "http://127.0.0.1:5200/prototype/seam-gap"), {
    page: pages[3],
    matched: true,
  });
  assert.deepEqual(selectPageTarget(pages, "http://127.0.0.1:9999"), {
    page: pages[1],
    matched: false,
  });
  assert.deepEqual(selectPageTarget(pages, ""), { page: pages[1], matched: false });
});

test("selectPageTarget without a preferred URL prefers a loopback root over a helper subpage", () => {
  const strip = page(`http://127.0.0.1:5174${AUXILIARY_PATH}`);
  const root = page("http://127.0.0.1:5174/");
  assert.deepEqual(selectPageTarget([strip, root], ""), { page: root, matched: false });
});

test("selectPageTarget returns null when no page target exists", () => {
  assert.deepEqual(selectPageTarget([], "http://127.0.0.1:5174"), {
    page: null,
    matched: false,
  });
  assert.deepEqual(selectCdpPageTarget([]), { page: null, warning: null });
});

test("selectCdpPageTarget picks the dev-server root over auxiliary subpaths in either order", () => {
  const root = page("http://127.0.0.1:9334/");
  const strip = page(`http://127.0.0.1:9334${AUXILIARY_PATH}`);
  const other = page("https://example.com/");

  for (const targets of [
    [strip, root, other],
    [root, strip, other],
  ]) {
    assert.deepEqual(selectCdpPageTarget(targets), { page: root, warning: null });
  }
});

test("selectCdpPageTarget falls back through dev-server subpage and non-dev page", () => {
  const strip = page(`http://127.0.0.1:9334${AUXILIARY_PATH}`);
  const other = page("https://example.com/");
  assert.deepEqual(selectCdpPageTarget([other, strip]), {
    page: strip,
    warning: null,
  });
  assert.deepEqual(selectCdpPageTarget([other]), {
    page: other,
    warning: 'no dev-server page found; falling back to "https://example.com/"',
  });
});

test("rankCdpPageTargets orders loopback roots before subpages and non-dev pages", () => {
  const strip = page(`http://127.0.0.1:9334${AUXILIARY_PATH}`);
  const root = page("http://127.0.0.1:9334/");
  const external = page("https://example.com/");
  const localSite = page("http://localhost:3000/");
  assert.deepEqual(rankCdpPageTargets([external, strip, root, localSite]), [
    root,
    localSite,
    strip,
    external,
  ]);
});

test("selectCdpPageTarget excludes extension and devtools targets", () => {
  const extension = page("chrome-extension://abc/page.html");
  const devtools = page("devtools://devtools/bundled/inspector.html");
  const webview = page("http://127.0.0.1:9334/panel");
  assert.deepEqual(selectCdpPageTarget([extension, devtools, webview]), {
    page: webview,
    warning: null,
  });
});

test("isDevServerUrl only accepts loopback http(s) URLs", () => {
  assert.equal(isDevServerUrl("http://127.0.0.1:5174/"), true);
  assert.equal(isDevServerUrl("https://localhost:5174/x"), true);
  assert.equal(isDevServerUrl("http://10.0.0.1:5174/"), false);
  assert.equal(isDevServerUrl("tauri://localhost/"), false);
  assert.equal(isDevServerUrl("not a url"), false);
});
