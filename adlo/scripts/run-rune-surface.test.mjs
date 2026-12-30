import assert from "node:assert/strict";
import fs from "node:fs";
import http from "node:http";
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import test from "node:test";

import {
  buildDevEnv,
  buildServerArgs,
  cargoTargetDir,
  copyRuneWebAssets,
  expectedWasmBindgenVersion,
  parseArgs,
  resolveLogDir,
} from "./run-rune-surface.mjs";
import { injectPreviewConfig, startPreviewServer } from "./rune-web-preview.mjs";

test("run-rune-surface parses desktop/web/both and log options", () => {
  assert.deepEqual(parseArgs([]), {
    mode: "desktop",
    help: false,
    noBuild: false,
    open: false,
    serverPort: 0,
    webPort: 0,
    webDir: null,
    logLevel: null,
    logMode: null,
    terminalLogMode: null,
    debugLogMode: null,
    perfTelemetry: false,
    logDir: null,
    keepLogs: false,
  });
  assert.deepEqual(
    parseArgs([
      "--mode",
      "BOTH",
      "--server-port",
      "41000",
      "--web-port",
      "42000",
      "--web-dir",
      "dist-web",
      "--no-build",
      "--open",
      "--log-level",
      "TRACE",
      "--log-mode",
      "multi",
      "--terminal-log-mode",
      "append",
      "--debug-log-mode",
      "overwrite",
      "--perf-telemetry",
      "--log-dir",
      "logs/dev",
      "--keep-logs",
    ]),
    {
      mode: "both",
      help: false,
      noBuild: true,
      open: true,
      serverPort: 41000,
      webPort: 42000,
      webDir: "dist-web",
      logLevel: "trace",
      logMode: "multi",
      terminalLogMode: "append",
      debugLogMode: "overwrite",
      perfTelemetry: true,
      logDir: "logs/dev",
      keepLogs: true,
    },
  );
});

test("run-rune-surface rejects invalid modes, ports, log values and stray args", () => {
  assert.throws(() => parseArgs(["--mode", "tauri"]), /desktop, web or both/);
  assert.throws(() => parseArgs(["--server-port", "-1"]), /between 0 and 65535/);
  assert.throws(() => parseArgs(["--web-port", "70000"]), /between 0 and 65535/);
  assert.throws(() => parseArgs(["--web-port", "abc"]), /between 0 and 65535/);
  assert.throws(() => parseArgs(["--log-level", "verbose"]), /error, warn, info, debug or trace/);
  assert.throws(() => parseArgs(["--log-mode", "rotate"]), /overwrite, append or multi/);
  assert.throws(() => parseArgs(["--log-dir"]), /missing value/);
  assert.throws(() => parseArgs(["--log-dir", "--mode"]), /missing value/);
  assert.throws(() => parseArgs(["--unknown"]), /unknown argument/);
});

test("buildServerArgs forwards isolated port, data dir and log flags", () => {
  const options = parseArgs([
    "--server-port",
    "41001",
    "--log-level",
    "debug",
    "--log-mode",
    "multi",
    "--terminal-log-mode",
    "append",
    "--debug-log-mode",
    "overwrite",
    "--perf-telemetry",
  ]);
  assert.deepEqual(buildServerArgs({ options, dataDir: "C:/tmp/run" }), [
    "--port",
    "41001",
    "--data-dir",
    "C:/tmp/run",
    "--log-level",
    "debug",
    "--log-mode",
    "multi",
    "--terminal-log-mode",
    "append",
    "--debug-log-mode",
    "overwrite",
    "--perf-telemetry",
  ]);
  assert.deepEqual(buildServerArgs({ options: parseArgs([]), dataDir: "C:/tmp/run" }), [
    "--port",
    "0",
    "--data-dir",
    "C:/tmp/run",
  ]);
});

test("resolveLogDir keeps default logs under the run dir and honours --log-dir", () => {
  assert.equal(
    resolveLogDir({ runDir: "C:/tmp/run", logDir: null, cwd: "E:/tree" }),
    path.join("C:/tmp/run", "logs"),
  );
  assert.equal(
    resolveLogDir({ runDir: "C:/tmp/run", logDir: "logs/dev", cwd: "E:/tree" }),
    path.resolve("E:/tree", "logs/dev"),
  );
});

test("buildDevEnv isolates data, logs, instance id and server URL per worktree", () => {
  const slotRoot = path.resolve("E:/AI-DIGITAL-LIFE/SourceWorkspace-worktrees/slot-1/adlo");
  const otherSlotRoot = path.resolve("E:/AI-DIGITAL-LIFE/SourceWorkspace-worktrees/slot-2/adlo");
  const mainRoot = path.resolve("E:/AI-DIGITAL-LIFE/SourceWorkspace/adlo");
  const runDir = path.resolve("C:/tmp/adl-run-a");
  const logDir = path.join(runDir, "logs");

  const first = buildDevEnv({
    adloRoot: slotRoot,
    baseEnv: {},
    dataDir: runDir,
    logDir,
    serverUrl: "http://127.0.0.1:1111",
  });
  const second = buildDevEnv({
    adloRoot: otherSlotRoot,
    baseEnv: {},
    dataDir: path.resolve("C:/tmp/adl-run-b"),
    logDir: path.resolve("C:/tmp/adl-run-b/logs"),
  });
  assert.equal(first.env.ADL_STORAGE_LOCATOR_PATH, path.join(runDir, "storage-locator.json"));
  assert.equal(first.env.ADL_LOG_DIR, logDir);
  assert.equal(first.env.ADL_INSTANCE_ID, "slot-1");
  assert.equal(first.env.ADL_SERVER_URL, "http://127.0.0.1:1111");
  assert.equal(first.instance.identifier, "com.adlo.app.slot-1");
  assert.equal(second.env.ADL_INSTANCE_ID, "slot-2");
  assert.equal(second.env.ADL_SERVER_URL, undefined);
  assert.notEqual(first.env.ADL_INSTANCE_ID, second.env.ADL_INSTANCE_ID);
  assert.notEqual(first.env.ADL_STORAGE_LOCATOR_PATH, second.env.ADL_STORAGE_LOCATOR_PATH);

  const main = buildDevEnv({ adloRoot: mainRoot, baseEnv: {}, dataDir: runDir, logDir });
  assert.equal(main.env.ADL_INSTANCE_ID, undefined);
  assert.equal(main.instance.identifier, "com.adlo.app");
});

test("cargoTargetDir honours CARGO_TARGET_DIR and stays per worktree by default", () => {
  const root = path.resolve("E:/AI-DIGITAL-LIFE/SourceWorkspace-worktrees/slot-1/adlo");
  assert.equal(cargoTargetDir(root, {}), path.join(root, "target"));
  assert.equal(cargoTargetDir(root, { CARGO_TARGET_DIR: "custom-target" }), path.join(root, "custom-target"));
  assert.equal(
    cargoTargetDir(root, { CARGO_TARGET_DIR: "D:/cargo-shared" }),
    path.resolve("D:/cargo-shared"),
  );
});

test("expectedWasmBindgenVersion reads the wasm-bindgen package version", () => {
  const lock = [
    "[[package]]",
    'name = "serde"',
    'version = "1.0.0"',
    "",
    "[[package]]",
    'name = "wasm-bindgen"',
    'version = "0.2.126"',
    'source = "registry+https://github.com/rust-lang/crates.io-index"',
    "",
    "[[package]]",
    'name = "wasm-bindgen-shared"',
    'version = "0.2.126"',
  ].join("\n");
  assert.equal(expectedWasmBindgenVersion(lock), "0.2.126");
  assert.equal(expectedWasmBindgenVersion('name = "serde"\nversion = "1.0.0"'), null);
});

test("copyRuneWebAssets copies Inter faces, highlights and math assets when present", () => {
  const root = mkdtempSync(path.join(tmpdir(), "adl-web-assets-"));
  try {
    const fontsDir = path.join(root, "rune-text-fonts", "assets", "web");
    mkdirSync(fontsDir, { recursive: true });
    for (const face of ["Inter-Regular.ttf", "Inter-Medium.ttf", "Inter-SemiBold.ttf"]) {
      writeFileSync(path.join(fontsDir, face), face);
    }
    const highlightsDir = path.join(root, "rune-highlights", "vendor");
    mkdirSync(highlightsDir, { recursive: true });
    writeFileSync(path.join(highlightsDir, "highlights.wasm"), "wasm");
    const mathDir = path.join(root, "rune-kit-core", "assets", "math");
    mkdirSync(mathDir, { recursive: true });
    writeFileSync(path.join(mathDir, "ratex-math.wasm.deflate"), "ratex");
    writeFileSync(path.join(mathDir, "katex-fonts.pack.deflate"), "katex");
    const outDir = path.join(root, "out");
    mkdirSync(outDir);
    const copied = copyRuneWebAssets({
      outDir,
      metadata: {
        packages: [
          { name: "rune-text-fonts", manifest_path: path.join(root, "rune-text-fonts", "Cargo.toml") },
          { name: "rune-highlights", manifest_path: path.join(root, "rune-highlights", "Cargo.toml") },
          { name: "rune-kit-core", manifest_path: path.join(root, "rune-kit-core", "Cargo.toml") },
        ],
      },
    });
    assert.deepEqual(copied.sort(), [
      "Inter-Medium.ttf",
      "Inter-Regular.ttf",
      "Inter-SemiBold.ttf",
      "highlights.wasm",
      "math/katex-fonts.pack.deflate",
      "math/ratex-math.wasm.deflate",
    ]);
    assert.equal(fs.readFileSync(path.join(outDir, "Inter-Regular.ttf"), "utf8"), "Inter-Regular.ttf");
    assert.equal(fs.readFileSync(path.join(outDir, "math", "ratex-math.wasm.deflate"), "utf8"), "ratex");
    assert.deepEqual(copyRuneWebAssets({ outDir, metadata: { packages: [] } }), []);
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});

test("injectPreviewConfig injects before module scripts and escapes values", () => {
  const withHead = "<html><head><title>x</title></head><body></body></html>";
  const injected = injectPreviewConfig(withHead, {
    serverUrl: "http://127.0.0.1:41000",
    instanceId: "slot-1",
  });
  assert.match(injected, /<head><script>/);
  assert.match(injected, /window\.__ADL_SERVER_URL__ = "http:\/\/127\.0\.0\.1:41000";/);
  assert.match(injected, /window\.__ADL_INSTANCE_ID__ = "slot-1";/);
  assert.match(injected, /window\.__ADL_WEB_PREVIEW__ = true;/);
  const noHead = "<!doctype html><body>x</body>";
  assert.ok(
    injectPreviewConfig(noHead, { serverUrl: 'http://x/"</script>' }).startsWith(
      "<script>window.__ADL_WEB_PREVIEW__ = true;",
    ),
  );
});

function rawRequest(port, requestPath, method = "GET") {
  return new Promise((resolve, reject) => {
    const request = http.request(
      { host: "127.0.0.1", port, path: requestPath, method },
      (response) => {
        const chunks = [];
        response.on("data", (chunk) => chunks.push(chunk));
        response.on("end", () => {
          resolve({
            status: response.statusCode,
            headers: response.headers,
            body: Buffer.concat(chunks).toString("utf8"),
          });
        });
      },
    );
    request.on("error", reject);
    request.end();
  });
}

test("preview server serves wasm MIME and injects the run-scoped server URL", async () => {
  const dir = mkdtempSync(path.join(tmpdir(), "adl-web-preview-"));
  try {
    writeFileSync(path.join(dir, "index.html"), "<html><head></head><body>ok</body></html>", "utf8");
    writeFileSync(path.join(dir, "app.js"), "export default function init() {}\n", "utf8");
    writeFileSync(path.join(dir, "app_bg.wasm"), Buffer.from([0x00, 0x61, 0x73, 0x6d]));
    writeFileSync(path.join(dir, "secret.txt"), "outside", "utf8");
    const logs = [];
    const preview = await startPreviewServer({
      outDir: dir,
      serverUrl: "http://127.0.0.1:43210",
      instanceId: "slot-1",
      log: (chunk) => logs.push(chunk),
    });
    try {
      const index = await rawRequest(preview.port, "/");
      assert.equal(index.status, 200);
      assert.match(index.headers["content-type"], /^text\/html/);
      assert.equal(index.headers["cache-control"], "no-store");
      assert.match(index.body, /window\.__ADL_SERVER_URL__ = "http:\/\/127\.0\.0\.1:43210";/);
      assert.match(index.body, /<script>/);
      assert.match(index.body, /<head><script>/);

      const js = await rawRequest(preview.port, "/app.js");
      assert.equal(js.status, 200);
      assert.match(js.headers["content-type"], /^text\/javascript/);
      assert.match(js.body, /export default/);

      const wasm = await rawRequest(preview.port, "/app_bg.wasm");
      assert.equal(wasm.status, 200);
      assert.equal(wasm.headers["content-type"], "application/wasm");

      const head = await rawRequest(preview.port, "/app.js", "HEAD");
      assert.equal(head.status, 200);
      assert.equal(head.body, "");

      const missing = await rawRequest(preview.port, "/missing.js");
      assert.equal(missing.status, 404);

      const post = await rawRequest(preview.port, "/", "POST");
      assert.equal(post.status, 405);

      const traversal = await rawRequest(preview.port, "/%2e%2e%2fsecret.txt");
      assert.equal(traversal.status, 403);
      assert.ok(logs.join("").includes("[web-preview] listening"));
      assert.ok(logs.join("").includes("GET /index.html 200"));
      assert.ok(logs.join("").includes("GET /missing.js 404"));
    } finally {
      await preview.close();
    }
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});
