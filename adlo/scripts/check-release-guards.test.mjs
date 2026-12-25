import test from "node:test";
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { readdirSync, readFileSync } from "node:fs";
import { createRequire } from "node:module";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import {
  applyPerfTelemetryBuildEnv,
  PERF_TELEMETRY_BUILD_ENV,
  PERF_TELEMETRY_DEFAULT_ENV,
} from "./release/build-env.mjs";

const requireFromFrontend = createRequire(new URL("../frontend/package.json", import.meta.url));
const ts = requireFromFrontend("typescript");

/**
 * 发布边界守卫（构建期自动遥测能力 fail-closed + 桌面 E2E 隔离）。
 *
 * E2E 构建复用生产应用，自动遥测能力则按发布/本地测试通道区分；这些边界一旦回归
 * 只会在安装后静默生效，因此用廉价守卫在 pre-commit 拦截。具体契约见下方各 test。
 */

const appRoot = dirname(dirname(fileURLToPath(import.meta.url)));

function readJson(relativePath) {
  return JSON.parse(readFileSync(join(appRoot, relativePath), "utf8"));
}

function readText(relativePath) {
  return readFileSync(join(appRoot, relativePath), "utf8");
}

const productionConfig = readJson("src-tauri/tauri.conf.json");
const e2eConfig = readJson("e2e/tauri.e2e.conf.json");
const packageJson = readJson("package.json");
const cargoToml = readText("src-tauri/Cargo.toml");
const mainRs = readText("src-tauri/src/main.rs");
const mainTsx = readFileSync(join(appRoot, "frontend/src/main.tsx"), "utf8");
const releaseMjs = readText("scripts/release.mjs");
const appPerfMetricsTs = readText("frontend/src/app/utils/appPerfMetrics.ts");

/** Parse TS/X source for lightweight structural AST assertions. */
function parseTs(source) {
  return ts.createSourceFile("source.ts", source, ts.ScriptTarget.Latest, true, ts.ScriptKind.TS);
}

function isImmediatelyInvokedFunction(fn) {
  const parent = fn.parent;
  if (parent && ts.isCallExpression(parent) && parent.expression === fn) return true;
  return Boolean(
    parent &&
    ts.isParenthesizedExpression(parent) &&
    parent.expression === fn &&
    parent.parent &&
    ts.isCallExpression(parent.parent) &&
    parent.parent.expression === parent,
  );
}

function isInsideDeferredFunction(node) {
  for (let current = node.parent; current; current = current.parent) {
    const isFunctionLike =
      ts.isFunctionDeclaration(current) ||
      ts.isFunctionExpression(current) ||
      ts.isArrowFunction(current) ||
      ts.isMethodDeclaration(current) ||
      ts.isConstructorDeclaration(current) ||
      ts.isGetAccessorDeclaration(current) ||
      ts.isSetAccessorDeclaration(current);
    if (isFunctionLike && !isImmediatelyInvokedFunction(current)) return true;
  }
  return false;
}

/**
 * Structural check: `startPerfSampling()` calls are expected inside deferred function bodies;
 * calls in module-level executable code (top-level statements, top-level control blocks,
 * IIFEs, template expressions, object initializers) are reported.
 */
function topLevelStartPerfSamplingCalls(source) {
  const sf = parseTs(source);
  const calls = [];
  const visit = (node) => {
    if (
      ts.isCallExpression(node) &&
      ts.isIdentifier(node.expression) &&
      node.expression.text === "startPerfSampling" &&
      !isInsideDeferredFunction(node)
    ) {
      calls.push(node.getStart(sf));
    }
    ts.forEachChild(node, visit);
  };
  visit(sf);
  return calls;
}

/** Top-level `if (typeof window !== 'undefined')` guard, regardless of its position. */
function windowGuardThenTexts(source) {
  const sf = parseTs(source);
  return sf.statements
    .filter(
      (statement) =>
        ts.isIfStatement(statement) &&
        statement.expression.getText(sf).replace(/\s+/g, "").includes("typeofwindow!=='undefined'"),
    )
    .map((statement) => statement.thenStatement.getText(sf));
}

test("production Tauri config keeps withGlobalTauri disabled", () => {
  assert.equal(
    productionConfig.app.withGlobalTauri,
    false,
    "production tauri.conf.json must not enable withGlobalTauri",
  );
});

test("e2e Tauri config stays isolated from production", () => {
  assert.notEqual(
    e2eConfig.identifier,
    productionConfig.identifier,
    "e2e identifier must differ from production (data isolation)",
  );
  assert.equal(
    e2eConfig.app.withGlobalTauri,
    true,
    "e2e config needs withGlobalTauri for the WDIO guest plugin",
  );
  assert.match(
    e2eConfig.build?.beforeBuildCommand ?? "",
    /--mode e2e/,
    "e2e build must use the e2e frontend mode",
  );
});

test("the e2e cargo feature is opt-in and env-gated", () => {
  const defaultFeatures = cargoToml.match(/^default\s*=\s*\[([^\]]*)\]/m)?.[1] ?? "";
  assert.ok(defaultFeatures, "src-tauri/Cargo.toml is missing a default feature list");
  assert.doesNotMatch(
    defaultFeatures,
    /"e2e"/,
    "the e2e feature must never be part of default features",
  );
  assert.match(
    mainRs,
    /#\[cfg\(feature = "e2e"\)\][\s\S]{0,400}TAURI_WEBDRIVER_PORT/,
    "WDIO plugins must be compiled conditionally and registered only when TAURI_WEBDRIVER_PORT is set",
  );
});

test("the e2e frontend bridge is loaded only in e2e builds", () => {
  assert.match(
    mainTsx,
    /import\.meta\.env\.VITE_ADL_E2E/,
    "main.tsx must gate the WDIO guest plugin behind VITE_ADL_E2E",
  );
  assert.match(
    mainTsx,
    /import\(["']@wdio\/tauri-plugin["']\)/,
    "main.tsx must load @wdio/tauri-plugin dynamically so production builds tree-shake it",
  );
});

test("check:all never launches the desktop E2E suite", () => {
  const checkAll = packageJson.scripts?.["check:all"] ?? "";
  assert.ok(checkAll, "package.json is missing check:all");
  assert.doesNotMatch(
    checkAll,
    /(^|[\s&|])e2e([\s:&|]|$)/,
    "check:all must not include the GUI-launching e2e suite",
  );
});

test("official release builds disable auto perf telemetry while local test builds default-on", () => {
  const officialEnv = applyPerfTelemetryBuildEnv(
    { [PERF_TELEMETRY_BUILD_ENV]: "1", [PERF_TELEMETRY_DEFAULT_ENV]: "1" },
    false,
  );
  assert.equal(
    officialEnv[PERF_TELEMETRY_BUILD_ENV],
    "0",
    "official builds must force capability off even if the caller environment sets it",
  );
  assert.equal(
    officialEnv[PERF_TELEMETRY_DEFAULT_ENV],
    "0",
    "official builds must force local auto-default off even if the caller environment sets it",
  );
  const localEnv = applyPerfTelemetryBuildEnv(
    { [PERF_TELEMETRY_BUILD_ENV]: "0", [PERF_TELEMETRY_DEFAULT_ENV]: "0" },
    true,
  );
  assert.equal(
    localEnv[PERF_TELEMETRY_BUILD_ENV],
    "1",
    "local test packages allow auto perf telemetry",
  );
  assert.equal(
    localEnv[PERF_TELEMETRY_DEFAULT_ENV],
    "1",
    "local test packages must auto-start telemetry without a per-launch flag",
  );
  const capabilityCall = "applyPerfTelemetryBuildEnv(process.env, local);";
  const capabilityIndex = releaseMjs.indexOf(capabilityCall);
  const cargoBuildIndex = releaseMjs.indexOf('run("cargo", ["tauri", "build"');
  assert.ok(cargoBuildIndex >= 0, "release.mjs must invoke cargo tauri build");
  assert.ok(
    capabilityIndex >= 0 && capabilityIndex < cargoBuildIndex,
    "auto perf telemetry capability must be set before cargo tauri build starts",
  );
  assert.match(
    appPerfMetricsTs,
    /import\.meta\.env\.VITE_ADL_PERF_TELEMETRY_ALLOWED\s*===\s*'1'/,
    "appPerfMetrics must treat build-time capability as the release-boundary gate",
  );
  assert.match(
    appPerfMetricsTs,
    /import\.meta\.env\.VITE_ADL_PERF_TELEMETRY_DEFAULT\s*===\s*'1'/,
    "appPerfMetrics must read the local-test auto-default build switch",
  );
  assert.match(
    releaseMjs,
    /auto perf telemetry: disabled for official release/,
    "official release build log must keep reporting telemetry disabled",
  );
  assert.match(
    releaseMjs,
    /auto perf telemetry: local test build enabled by default/,
    "local test build log must report telemetry enabled by default",
  );
  const windowGuardBlocks = windowGuardThenTexts(appPerfMetricsTs);
  assert.ok(windowGuardBlocks.length > 0, "appPerfMetrics must have a top-level window guard");
  for (const block of windowGuardBlocks) {
    assert.match(
      block,
      /installGlobalPerfApi\(\);/,
      "appPerfMetrics must install the global manual API in the window guard",
    );
    assert.doesNotMatch(
      block,
      /startPerfSampling/,
      "appPerfMetrics must not auto-start sampling at module import; startup only via startAutoPerfTelemetry (local test default switch or dev/explicit request)",
    );
  }
  assert.deepEqual(
    topLevelStartPerfSamplingCalls(appPerfMetricsTs),
    [],
    "appPerfMetrics must not call startPerfSampling as a module-level executable statement",
  );
  const topCalls = (source) => topLevelStartPerfSamplingCalls(source).length;
  assert.equal(topCalls("if (!import.meta.env.TEST) {\n  startPerfSampling();\n}\n"), 1);
  assert.equal(topCalls("if (!import.meta.env.TEST) startPerfSampling(10000);\n"), 1);
  assert.equal(topCalls("const helper = () => startPerfSampling();\n"), 0);
  assert.equal(topCalls("function helper() {\n  startPerfSampling();\n}\n"), 0);
  assert.equal(topCalls("class Debug {\n  helper() {\n    startPerfSampling();\n  }\n}\n"), 0);
  assert.equal(topCalls("const functionMap = { x: startPerfSampling() };\n"), 1);
  assert.equal(topCalls("(() => {\n  startPerfSampling();\n})();\n"), 1);
  assert.equal(topCalls("const label = `${startPerfSampling()}`;\n"), 1);
  assert.match(
    appPerfMetricsTs,
    /export function startAutoPerfTelemetry/,
    "auto perf telemetry must be started through startAutoPerfTelemetry (local test default switch or dev/explicit request)",
  );
});

test("publish --prerelease is rejected before touching release assets or network", () => {
  const { version } = productionConfig;
  const result = spawnSync(
    process.execPath,
    ["scripts/release.mjs", "publish", "--tag", `v${version}`, "--prerelease"],
    { cwd: appRoot, encoding: "utf8" },
  );
  assert.notEqual(result.status, 0);
  assert.match(
    result.stderr ?? "",
    /--prerelease is not supported/,
    "stable-channel guard must reject --prerelease before stagedArtifacts/network work",
  );
});

test("release entry points keep the main-worktree guard and session auto-close wiring", () => {
  const releaseLocal = readText("scripts/release-local.mjs");
  const releasePipeline = readText("scripts/release.mjs");
  const preflight = readText("scripts/release-preflight.mjs");
  const preflightLib = readText("scripts/release/preflight.mjs");
  assert.match(
    releaseLocal,
    /assertMainWorktree\s*\(/,
    "release-local.mjs must reject non-main worktrees before building",
  );
  assert.match(
    releasePipeline,
    /assertMainWorktree\s*\(/,
    "release.mjs must reject non-main worktrees before bump/build/publish",
  );
  for (const command of ["release:bump", "release:build", "release:publish"]) {
    assert.match(
      releasePipeline,
      new RegExp(`requireMainWorktree\\("${command}"\\)`),
      `release.mjs must guard ${command}`,
    );
  }
  assert.match(preflight, /inspectMainWorktree\s*\(/);
  assert.match(preflight, /isMainWorktree/);
  assert.match(preflightLib, /git\.isMainWorktree === false/);

  const postCommit = readFileSync(join(appRoot, "..", ".husky", "post-commit"), "utf8");
  assert.match(postCommit, /worktree-session\.mjs"\s+auto-close/);
  assert.match(readText("scripts/worktree-align.mjs"), /closeActiveSessions\s*\(/);
  assert.match(readText("scripts/push-both.mjs"), /closeActiveSessions\s*\(/);
});

test("capability files do not use wildcard permissions", () => {
  const capabilityDir = join(appRoot, "src-tauri/capabilities");
  for (const file of readdirSync(capabilityDir).filter((name) => name.endsWith(".json"))) {
    const capability = readJson(join("src-tauri/capabilities", file));
    for (const permission of capability.permissions ?? []) {
      assert.notEqual(permission, "all", `${file}: wildcard permission "all"`);
      assert.doesNotMatch(permission, /\*\*/, `${file}: wildcard permission "${permission}"`);
      assert.doesNotMatch(permission, /:all$/, `${file}: wildcard permission "${permission}"`);
    }
  }
});
