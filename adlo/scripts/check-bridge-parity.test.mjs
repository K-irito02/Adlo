import { describe, it } from "node:test";
import assert from "node:assert/strict";
import {
  checkBridgeParityDiff,
  isDirectAliasImplementation,
  loadBridgeDomains,
  scanBridgeSignatureChanges,
  validateBridgeDomains,
} from "./check-bridge-parity.mjs";

const diff = (file, ...lines) =>
  [`diff --git a/${file} b/${file}`, `--- a/${file}`, `+++ b/${file}`, ...lines].join("\n");

describe("check-bridge-parity", () => {
  it("flags missing impl when bridge method signature changes", () => {
    const d = diff(
      "adlo/frontend/src/shared/ipc/update.ts",
      "@@ -40,1 +40,1 @@ export interface UpdateBridge {",
      "-  check: () => Promise<IpcResult<AppUpdateCheckResult>>;",
      "+  check: (language: AppUpdateNotesLanguage) => Promise<IpcResult<AppUpdateCheckResult>>;",
    );
    const violations = checkBridgeParityDiff(d);
    const missing = violations.map((v) => v.missingImpl).sort();
    assert.deepEqual(missing, [
      "adlo/frontend/src/httpBridge.ts",
      "adlo/frontend/src/mock/mock-update.ts",
      "adlo/frontend/src/tauri-bridge/tauri-update.ts",
    ]);
  });

  it("passes when all mapped impls are touched", () => {
    const d = [
      diff(
        "adlo/frontend/src/shared/ipc/update.ts",
        "@@ -40,1 +40,1 @@ export interface UpdateBridge {",
        "-  check: () => Promise<IpcResult<AppUpdateCheckResult>>;",
        "+  check: (language: AppUpdateNotesLanguage) => Promise<IpcResult<AppUpdateCheckResult>>;",
      ),
      diff("adlo/frontend/src/httpBridge.ts", "@@ -1,1 +1,1 @@", "-old", "+new"),
      diff("adlo/frontend/src/mock/mock-update.ts", "@@ -1,1 +1,1 @@", "-old", "+new"),
      diff("adlo/frontend/src/tauri-bridge/tauri-update.ts", "@@ -1,1 +1,1 @@", "-old", "+new"),
    ].join("\n");
    assert.deepEqual(checkBridgeParityDiff(d), []);
  });

  it("ignores non-bridge files", () => {
    const d = diff(
      "adlo/frontend/src/app/stores/slices/appUpdateSlice.ts",
      "@@ -1,1 +1,1 @@",
      "-  check: () => foo(),",
      "+  check: (x: string) => foo(x),",
    );
    assert.deepEqual(checkBridgeParityDiff(d), []);
  });

  it("accepts an untouched direct alias implementation such as pty: ptyWs.pty", () => {
    assert.equal(isDirectAliasImplementation("    pty: ptyWs.pty,\n", "pty"), true);
    assert.equal(isDirectAliasImplementation("    pty: { resize: () => true },\n", "pty"), false);
    const d = diff(
      "adlo/frontend/src/shared/ipc/pty.ts",
      "@@ -170,1 +170,1 @@ export interface PtyBridge {",
      "-  resize: (sessionId: string, cols: number, rows: number) => Promise<IpcResult<boolean>>;",
      "+  resize: (sessionId: string, cols: number, rows: number, cellWidth?: number) => Promise<IpcResult<boolean>>;",
    );
    const domains = {
      pty: {
        shared: "pty.ts",
        http: true,
        tauri: ["tauri-bridge/index.ts"],
        mock: [],
        preview: [],
      },
    };
    const readImpl = (rel) =>
      rel.endsWith("tauri-bridge/index.ts") ? "    pty: ptyWs.pty,\n" : "export const x = 1;\n";
    const violations = checkBridgeParityDiff(d, domains, { readImpl });
    assert.deepEqual(
      violations.map((v) => v.missingImpl),
      ["adlo/frontend/src/httpBridge.ts"],
    );
  });

  it("ignores digital-life.ts aggregator", () => {
    const d = diff(
      "adlo/frontend/src/shared/ipc/digital-life.ts",
      "@@ -1,1 +1,1 @@ export interface DigitalLifeBridge {",
      "-  subscribeModelStream: () => void;",
      "+  subscribeModelStream: (x: string) => void;",
    );
    assert.deepEqual(checkBridgeParityDiff(d), []);
  });

  it("ignores comment-only changes", () => {
    const d = diff(
      "adlo/frontend/src/shared/ipc/update.ts",
      "@@ -40,1 +40,1 @@ export interface UpdateBridge {",
      "-  // check: () => void;",
      "+  // check: (x: string) => void;",
    );
    assert.deepEqual(scanBridgeSignatureChanges(d), []);
  });

  it("reports which domain changed", () => {
    const d = diff(
      "adlo/frontend/src/shared/ipc/window.ts",
      "@@ -10,1 +10,1 @@ export interface WindowBridge {",
      "-  setTitle: (title: string) => Promise<IpcResult<void>>;",
      "+  setTitle: (title: string, subtitle?: string) => Promise<IpcResult<void>>;",
    );
    const violations = checkBridgeParityDiff(d);
    assert.ok(violations.length > 0);
    assert.ok(violations.every((v) => v.stem === "window"));
    assert.ok(violations.some((v) => v.missingImpl.endsWith("mock/mock-window.ts")));
  });
});

describe("bridge domain descriptor", () => {
  it("covers every shared Bridge interface and resolves every listed impl file", () => {
    assert.deepEqual(validateBridgeDomains(loadBridgeDomains()), []);
  });

  it("flags a Bridge interface that has no descriptor entry", () => {
    const descriptor = loadBridgeDomains();
    delete descriptor.domains.translate;
    const problems = validateBridgeDomains(descriptor);
    assert.ok(problems.some((p) => p.includes("translate") && p.includes("no descriptor entry")));
  });

  it("flags an end file that no longer exists", () => {
    const descriptor = loadBridgeDomains();
    descriptor.domains.storage.preview = ["preview-bridge/preview-gone.ts"];
    const problems = validateBridgeDomains(descriptor);
    assert.ok(problems.some((p) => p.includes("storage") && p.includes("preview-gone.ts")));
  });

  it("flags a domain whose shared interface name drifted", () => {
    const descriptor = loadBridgeDomains();
    descriptor.domains.env.shared = "clipboard.ts";
    const problems = validateBridgeDomains(descriptor);
    assert.ok(problems.some((p) => p.includes("env") && p.includes("matching envBridge")));
  });

  it("requires each domain to declare all three non-http ends explicitly", () => {
    const descriptor = loadBridgeDomains();
    delete descriptor.domains.snapshot.tauri;
    const problems = validateBridgeDomains(descriptor);
    assert.ok(problems.some((p) => p.includes("snapshot") && p.includes("missing tauri end list")));
  });

  it("flags a router prefix that no domain owns", () => {
    const descriptor = loadBridgeDomains();
    descriptor.domains.workspace.httpPrefixes = [];
    const problems = validateBridgeDomains(descriptor);
    assert.ok(problems.some((p) => p.includes("/workspace") && p.includes("not owned")));
  });

  it("flags a declared http prefix with no route in router.rs", () => {
    const descriptor = loadBridgeDomains();
    descriptor.domains.app.httpPrefixes.push("/nope");
    const problems = validateBridgeDomains(descriptor);
    assert.ok(problems.some((p) => p.includes("/nope") && p.includes("no matching route")));
  });

  it("flags a declared tauri module with no command and an unowned command module", () => {
    const descriptor = loadBridgeDomains();
    descriptor.domains.app.tauriModules.push("nope");
    delete descriptor.tauriModulesWithoutBridge.download_commands;
    const problems = validateBridgeDomains(descriptor);
    assert.ok(problems.some((p) => p.includes("nope") && p.includes("no command")));
    assert.ok(problems.some((p) => p.includes("download_commands") && p.includes("not owned")));
  });
});
