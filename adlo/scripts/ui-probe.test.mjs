import assert from "node:assert/strict";
import net from "node:net";
import { test } from "node:test";
import { readFileSync } from "node:fs";
import {
  buildClickExpressions,
  buildProbeExpression,
  buildProbeResult,
  buildThemeApplyExpression,
  buildThemeRestoreExpression,
  formatEvaluationError,
  isPortAvailable,
  parseArgs,
  parseCdpCommand,
  parseForcePseudo,
  resolveProbePort,
  selectPageTarget,
} from "./ui-probe.mjs";
import { resolveBrowserPath } from "./lib/browser-path.mjs";

test("parseArgs collects repeatable selectors and prop lists", () => {
  const options = parseArgs([
    "--url",
    "http://127.0.0.1:5174",
    "--selector",
    ".a",
    "--selector",
    ".b",
    "--props",
    "width, position",
    "--timeout",
    "1200",
  ]);
  assert.equal(options.url, "http://127.0.0.1:5174");
  assert.deepEqual(options.selectors, [".a", ".b"]);
  assert.deepEqual(options.props, ["width", "position"]);
  assert.equal(options.timeout, 1200);
  assert.equal(options.headless, true);
  assert.equal(options.hover, "");
});

test("parseArgs accepts a hover selector", () => {
  const options = parseArgs(["--url", "http://x", "--selector", ".target", "--hover", ".trigger"]);
  assert.equal(options.hover, ".trigger");
});

test("parseArgs collects repeatable forced pseudo-class states", () => {
  const options = parseArgs([
    "--url",
    "http://x",
    "--selector",
    ".handle",
    "--force-pseudo",
    ".handle=hover,active",
    "--force-pseudo",
    '.row[data-key="a"]=focus-within',
  ]);
  assert.deepEqual(options.forcePseudos, [
    { selector: ".handle", states: ["hover", "active"] },
    { selector: '.row[data-key="a"]', states: ["focus-within"] },
  ]);
  assert.deepEqual(parseArgs(["--url", "http://x", "--selector", ".a"]).forcePseudos, []);
});

test("parseForcePseudo splits on the last equals and rejects unknown states", () => {
  // 属性选择器里含 `=`：必须从最后一个 `=` 切分。
  assert.deepEqual(parseForcePseudo('.handle[data-mode="drag"]=hover'), {
    selector: '.handle[data-mode="drag"]',
    states: ["hover"],
  });
  // 重复状态去重，保持声明顺序。
  assert.deepEqual(parseForcePseudo(".a=active,hover,active"), {
    selector: ".a",
    states: ["active", "hover"],
  });
  assert.throws(() => parseForcePseudo(".a"), /must be <selector>=<state,state>/);
  assert.throws(() => parseForcePseudo("=hover"), /must be <selector>=<state,state>/);
  assert.throws(() => parseForcePseudo(".a="), /must be <selector>=<state,state>/);
  assert.throws(() => parseForcePseudo(".a=hover,bogus"), /unknown state\(s\): bogus/);
});

test("parseArgs collects click steps and a prelude for panel-gated UI", () => {
  const options = parseArgs([
    "--url",
    "http://x",
    "--selector",
    ".adl-about__links",
    "--click",
    'button[aria-label="设置"]',
    "--click",
    ".adl-settings-nav__item",
    "--eval",
    "document.title",
    "--settle",
    "0",
  ]);
  assert.deepEqual(options.clicks, ['button[aria-label="设置"]', ".adl-settings-nav__item"]);
  assert.equal(options.prelude, "document.title");
  assert.equal(options.settle, 0);
  // 默认值：不点击、不执行前置脚本、点击后等 300ms 让 React 完成渲染。
  const defaults = parseArgs(["--url", "http://x", "--selector", ".a"]);
  assert.deepEqual(defaults.clicks, []);
  assert.equal(defaults.prelude, "");
  assert.equal(defaults.settle, 300);
});

test("parseArgs separates navigation-time and post-load evaluations", () => {
  const options = parseArgs([
    "--url",
    "http://x",
    "--selector",
    ".probe",
    "--eval",
    "window.__early = 1",
    "--eval-when",
    "#app > *",
    "--eval-after-load",
    "document.body.append(document.createElement('div'))",
  ]);
  assert.equal(options.prelude, "window.__early = 1");
  assert.equal(options.evalWhen, "#app > *");
  assert.equal(options.afterLoad, "document.body.append(document.createElement('div'))");
  // 默认不等待、不注入，保持原有 --eval 语义。
  const defaults = parseArgs(["--url", "http://x", "--selector", ".a"]);
  assert.equal(defaults.afterLoad, "");
  assert.equal(defaults.evalWhen, "");
});

test("parseArgs accepts theme, focus, viewport and reduced-motion overrides", () => {
  const options = parseArgs([
    "--url",
    "http://x",
    "--selector",
    ".a",
    "--theme",
    "light",
    "--focus",
    ".adl-clipboard__clear",
    "--viewport",
    "720x900",
    "--reduced-motion",
  ]);
  assert.equal(options.theme, "light");
  assert.equal(options.focus, ".adl-clipboard__clear");
  assert.equal(options.viewport, "720x900");
  assert.equal(options.reducedMotion, true);
  const defaults = parseArgs(["--url", "http://x", "--selector", ".a"]);
  assert.equal(defaults.theme, "");
  assert.equal(defaults.focus, "");
  assert.equal(defaults.viewport, "");
  assert.equal(defaults.reducedMotion, false);
});

test("parseArgs accepts attach, eval files and JSON eval", () => {
  const options = parseArgs([
    "--attach",
    "9334",
    "--selector",
    ".adl-empty-hint",
    "--eval-file",
    "inject.js",
    "--eval-after-load-file",
    "after.js",
    "--eval-json",
    "({ height: document.body.scrollHeight })",
  ]);
  assert.equal(options.attachPort, 9334);
  assert.equal(options.url, "");
  assert.equal(options.preludeFile, "inject.js");
  assert.equal(options.afterLoadFile, "after.js");
  assert.equal(options.jsonExpression, "({ height: document.body.scrollHeight })");
  assert.equal(options.allowForeign, false);
  // --attach 时不要求 --url；--eval-json 时可省略 --selector。
  assert.doesNotThrow(() => parseArgs(["--attach", "9334", "--eval-json", "document.title"]));
  assert.equal(
    parseArgs(["--attach", "9334", "--eval-json", "1", "--allow-foreign"]).allowForeign,
    true,
  );
});

test("parseArgs accepts a JSON expression file without a selector", () => {
  const options = parseArgs(["--attach", "9334", "--eval-json-file", "probe.js"]);
  assert.equal(options.jsonFile, "probe.js");
  assert.equal(options.jsonExpression, "");
  assert.doesNotThrow(() => parseArgs(["--attach", "9334", "--eval-json-file", "probe.js"]));
});

test("parseArgs treats --wait-for as the app-mount wait selector", () => {
  const options = parseArgs([
    "--url",
    "http://x",
    "--wait-for",
    "#app .adl-shell",
    "--eval-json",
    "document.title",
  ]);
  assert.equal(options.evalWhen, "#app .adl-shell");
});

test("parseArgs rejects invalid attach and missing selector without JSON eval", () => {
  assert.throws(
    () => parseArgs(["--attach", "0", "--selector", ".a"]),
    /--attach must be a TCP port/,
  );
  assert.throws(
    () => parseArgs(["--attach", "70000", "--selector", ".a"]),
    /--attach must be a TCP port/,
  );
  assert.throws(() => parseArgs(["--url", "http://x"]), /at least one --selector/);
});

test("formatEvaluationError prefers the exception description over Uncaught", () => {
  assert.equal(
    formatEvaluationError({
      text: "Uncaught",
      exception: { description: "TypeError: Cannot read properties of null" },
    }),
    "TypeError: Cannot read properties of null",
  );
  assert.equal(formatEvaluationError({ text: "Uncaught" }), "Uncaught");
  assert.equal(formatEvaluationError(null), "evaluation failed");
});

test("selectPageTarget prefers the URL with an origin/path boundary", () => {
  const pages = [
    {
      type: "page",
      url: "devtools://devtools/bundled/inspector.html",
      webSocketDebuggerUrl: "ws-dt",
    },
    { type: "page", url: "http://127.0.0.1:51745/", webSocketDebuggerUrl: "ws-51745" },
    { type: "page", url: "http://127.0.0.1:5174/", webSocketDebuggerUrl: "ws-5174" },
  ];
  assert.deepEqual(selectPageTarget(pages, "http://127.0.0.1:5174"), {
    page: pages[2],
    matched: true,
  });
  assert.deepEqual(selectPageTarget(pages, "http://127.0.0.1:5174/"), {
    page: pages[2],
    matched: true,
  });
  assert.deepEqual(selectPageTarget(pages, "http://127.0.0.1:9999"), {
    page: pages[1],
    matched: false,
  });
  assert.deepEqual(selectPageTarget(pages, ""), { page: pages[1], matched: false });
});

test("buildThemeApplyExpression sets the theme and waits for CSS transitions", () => {
  const expression = buildThemeApplyExpression("dark");
  assert.match(expression, /root\.dataset\.theme = "dark"/);
  assert.match(expression, /root\.style\.colorScheme = "dark"/);
  assert.match(expression, /CSSTransition/);
  assert.match(expression, /getAnimations/);
  assert.match(expression, /playState === "running"/);
  assert.doesNotThrow(() => new Function(`return ${expression}`));
});

test("main applies the theme through the transition-aware builder twice", () => {
  const source = readFileSync(new URL("./ui-probe.mjs", import.meta.url), "utf8");
  const calls = source.match(
    /await evaluate\(client, buildThemeApplyExpression\(options\.theme\)\)/g,
  );
  assert.equal(calls?.length, 2);
});

test("buildThemeRestoreExpression restores null and non-null themes", () => {
  const run = (expression) => {
    const calls = [];
    const root = {
      setAttribute: (name, value) => calls.push(["set", name, value]),
      removeAttribute: (name) => calls.push(["remove", name]),
      style: {},
      classList: { toggle: (name, value) => calls.push(["toggle", name, value]) },
    };
    new Function("document", `return ${expression}`)({ documentElement: root });
    return { calls, root };
  };

  const cleared = run(buildThemeRestoreExpression({ theme: null, colorScheme: "", dark: false }));
  assert.deepEqual(cleared.calls[0], ["remove", "data-theme"]);
  assert.equal(cleared.root.style.colorScheme, "");
  assert.deepEqual(cleared.calls[1], ["toggle", "dark", false]);

  const restored = run(
    buildThemeRestoreExpression({ theme: "light", colorScheme: "light", dark: true }),
  );
  assert.deepEqual(restored.calls[0], ["set", "data-theme", "light"]);
  assert.equal(restored.root.style.colorScheme, "light");
  assert.deepEqual(restored.calls[1], ["toggle", "dark", true]);
});

test("main calls the theme restore builder in its attach cleanup", () => {
  const source = readFileSync(new URL("./ui-probe.mjs", import.meta.url), "utf8");
  assert.match(source, /await evaluate\(client, buildThemeRestoreExpression\(originalTheme\)\)/);
});

test("main forces and clears pseudo-classes around the probe", () => {
  const source = readFileSync(new URL("./ui-probe.mjs", import.meta.url), "utf8");
  assert.match(
    source,
    /await client\.send\("CSS\.forcePseudoState", \{ nodeId, forcedPseudoClasses: states \}\)/,
  );
  assert.match(
    source,
    /await client\.send\("CSS\.forcePseudoState", \{ nodeId, forcedPseudoClasses: \[\] \}\)/,
  );
});

test("buildProbeResult keeps the json key when requested even for undefined", () => {
  assert.deepEqual(
    buildProbeResult({
      url: "http://x",
      theme: "",
      reducedMotion: false,
      viewport: { width: 1, height: 1 },
      results: [],
      jsonRequested: true,
      json: undefined,
    }).json,
    null,
  );
  assert.equal(
    "json" in
      buildProbeResult({
        url: "http://x",
        theme: "",
        reducedMotion: false,
        viewport: { width: 1, height: 1 },
        results: [],
      }),
    false,
  );
});

test("parseArgs accepts a reusable profile directory for sequential probes", () => {
  const options = parseArgs([
    "--url",
    "http://x",
    "--selector",
    ".a",
    "--profile-dir",
    "temp/opencode/ui-probe-profile",
  ]);
  assert.equal(options.profileDir, "temp/opencode/ui-probe-profile");
  assert.equal(parseArgs(["--url", "http://x", "--selector", ".a"]).profileDir, "");
});

test("parseArgs accepts touch, raw CDP commands and screenshots", () => {
  const options = parseArgs([
    "--attach",
    "9334",
    "--touch",
    "--cdp-json",
    '{"method":"Page.bringToFront"}',
    "--cdp-json",
    '{"method":"Runtime.evaluate"}',
    "--cdp-file",
    "cmds.json",
    "--screenshot",
    "shot.png",
    "--eval-json",
    "matchMedia('(hover: none)').matches",
  ]);
  assert.equal(options.touch, true);
  assert.deepEqual(options.cdpCommands, [
    '{"method":"Page.bringToFront"}',
    '{"method":"Runtime.evaluate"}',
  ]);
  assert.equal(options.cdpFile, "cmds.json");
  assert.equal(options.screenshot, "shot.png");
  // 仅截图也构成有效请求（无需 selector / eval-json）
  assert.doesNotThrow(() => parseArgs(["--attach", "9334", "--screenshot", "shot.png"]));

  assert.deepEqual(parseCdpCommand('{"method":"Page.bringToFront"}'), {
    method: "Page.bringToFront",
    params: {},
  });
  assert.throws(() => parseCdpCommand("not json"), /invalid CDP JSON/);
  assert.throws(() => parseCdpCommand('{"params":{}}'), /CDP command must be/);
  assert.throws(() => parseCdpCommand('{"method":"X","params":null}'), /params must be an object/);
});

test("buildProbeResult includes screenshot and CDP results only when used", () => {
  const base = buildProbeResult({
    url: "http://x",
    theme: "",
    reducedMotion: false,
    viewport: { width: 1, height: 1 },
    results: {},
  });
  assert.equal("screenshot" in base, false);
  assert.equal("cdp" in base, false);

  const full = buildProbeResult({
    url: "http://x",
    theme: "",
    reducedMotion: false,
    viewport: { width: 1, height: 1 },
    results: {},
    screenshot: "/tmp/shot.png",
    cdp: [{ method: "Page.bringToFront", result: {} }],
  });
  assert.equal(full.screenshot, "/tmp/shot.png");
  assert.equal(full.cdp.length, 1);
});

test("parseArgs validates theme and viewport values", () => {
  assert.throws(
    () => parseArgs(["--url", "http://x", "--selector", ".a", "--theme", "auto"]),
    /--theme/,
  );
  assert.throws(
    () => parseArgs(["--url", "http://x", "--selector", ".a", "--viewport", "720"]),
    /--viewport/,
  );
});

test("parseArgs rejects missing url / selectors / unknown flags", () => {
  assert.throws(() => parseArgs(["--selector", ".a"]), /--url is required/);
  assert.throws(() => parseArgs(["--url", "http://x"]), /at least one --selector/);
  assert.throws(() => parseArgs(["--url", "http://x", "--bogus"]), /unknown argument/);
});

test("buildClickExpressions supports CSS selectors and text= targets", () => {
  const css = buildClickExpressions('button[aria-label="设置"]');
  assert.match(css.exists, /document\.querySelector/);
  assert.match(css.click, /\.click\(\)/);
  assert.doesNotThrow(() => new Function(`return ${css.click}`));

  const text = buildClickExpressions("text=关于");
  assert.match(text.exists, /textContent/);
  assert.match(text.exists, /"关于"/);
  assert.doesNotThrow(() => new Function(`return ${text.click}`));
});

test("buildProbeExpression embeds selector, props and pseudo", () => {
  const expression = buildProbeExpression(["#box"], ["width"], "::after");
  assert.match(expression, /"#box"/);
  assert.match(expression, /getComputedStyle/);
  assert.match(expression, /"::after"/);
  assert.doesNotThrow(() => new Function(`return ${expression}`));
});

test("resolveBrowserPath honors ADL_PROBE_BROWSER when it exists", () => {
  const previous = process.env.ADL_PROBE_BROWSER;
  process.env.ADL_PROBE_BROWSER = process.execPath;
  try {
    assert.equal(resolveBrowserPath(), process.execPath);
  } finally {
    if (previous === undefined) delete process.env.ADL_PROBE_BROWSER;
    else process.env.ADL_PROBE_BROWSER = previous;
  }
});

test("parseArgs leaves spawned probe ports unset by default and validates explicit --port", () => {
  const defaults = parseArgs(["--url", "http://x", "--selector", ".a"]);
  assert.equal(defaults.port, null);
  assert.equal(parseArgs(["--url", "http://x", "--selector", ".a", "--port", "9400"]).port, 9400);
  assert.throws(
    () => parseArgs(["--url", "http://x", "--selector", ".a", "--port", "0"]),
    /--port must be a TCP port/,
  );
  assert.throws(
    () => parseArgs(["--url", "http://x", "--selector", ".a", "--port", "70000"]),
    /--port must be a TCP port/,
  );
});

test("resolveProbePort auto-picks a free port and rejects an occupied explicit spawn port", async () => {
  const busy = net.createServer();
  await new Promise((resolve) => busy.listen(0, "127.0.0.1", resolve));
  const busyPort = busy.address().port;
  try {
    assert.equal(await isPortAvailable(busyPort), false);
    await assert.rejects(
      () => resolveProbePort({ attachPort: null, port: busyPort }),
      new RegExp(`--port ${busyPort} is already in use.*--attach`),
    );
    assert.equal(await resolveProbePort({ attachPort: busyPort, port: null }), busyPort);

    const autoPort = await resolveProbePort({ attachPort: null, port: null });
    assert.equal(Number.isInteger(autoPort) && autoPort > 0 && autoPort <= 65535, true);
    assert.equal(await isPortAvailable(autoPort), true);
  } finally {
    await new Promise((resolve) => busy.close(resolve));
  }
});
