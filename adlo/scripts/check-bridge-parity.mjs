/**
 * Bridge four-end parity ratchet.
 *
 * Catches drift like: a shared/ipc bridge interface method signature changes
 * (e.g. adds a parameter) but one of the four implementations (tauri / mock /
 * http / preview) is not updated. TS allows implementations to ignore extra
 * params, so this compiles but breaks behavior or silently drops data.
 *
 * Strategy (diff-ratchet, low false-positive):
 * - Look at added/removed lines in shared/ipc/*.ts (excluding digital-life.ts)
 *   that touch Bridge interface method signatures.
 * - For each changed bridge domain, require corresponding implementation files
 *   to also be touched in the same diff. Mapping is best-effort by filename;
 *   httpBridge.ts is required for changed domain interfaces because it is the
 *   HTTP base implementation.
 *
 * This is intentionally a ratchet (diff-only), not a full structural parity
 * checker, to avoid false positives from spreads/composition. It catches the
 * exact class seen in retro: interface signature changed, mock/http impl not.
 *
 * Usage: node scripts/check-bridge-parity.mjs [--base <ref>]
 */
import { execFileSync } from "node:child_process";
import fs from "node:fs";
import path from "node:path";
import process from "node:process";
import { fileURLToPath } from "node:url";

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..", "..");
const IPC_DIR = "adlo/frontend/src/shared/ipc";
const HTTP_BRIDGE = "adlo/frontend/src/httpBridge.ts";

// shared/ipc stem -> implementation files to require when a signature changes.
// Paths relative to adlo/frontend/src. Best-effort: only list files that contain
// actual method implementations for the domain (avoid spread/delegate-only files
// to reduce false positives). httpBridge.ts is added by the caller for each changed domain.
const IMPL_MAP = {
  app: {
    mock: ["mock/mock-app.ts"],
    tauri: ["tauri-bridge/tauri-app.ts"],
    preview: ["preview-bridge/index.ts"],
  },
  browser: {
    mock: ["mock/mock-browser.ts"],
    tauri: ["tauri-bridge/tauri-browser.ts"],
    // 预览端的 BrowserBridge 成员都在 index.ts（createForTab 是 no-op）；audio monitor
    // 是它内部使用的 iframe 监听器，不是桥接实现，别把它算进来。
    preview: ["preview-bridge/index.ts"],
  },
  clipboard: { mock: ["mock/mock-clipboard.ts"], tauri: [], preview: ["preview-bridge/index.ts"] },
  dsh: { mock: ["mock/mock-dsh.ts"], tauri: ["tauri-bridge/tauri-dsh.ts"], preview: [] },
  durable: { mock: ["mock/mock-durable.ts"], tauri: [], preview: [] },
  env: { mock: ["mock/mock-env.ts"], tauri: ["tauri-bridge/tauri-env.ts"], preview: [] },
  fileSave: {
    mock: ["mock/mock-file-save.ts"],
    tauri: ["tauri-bridge/tauri-file-save.ts"],
    preview: ["preview-bridge/preview-file-save.ts"],
  },
  github: { mock: ["mock/mock-ci.ts"], tauri: [], preview: ["preview-bridge/preview-git.ts"] },
  mediaSession: {
    mock: ["mock/mock-media-session.ts"],
    tauri: ["tauri-bridge/tauri-media-session.ts"],
    preview: [],
  },
  opencode: {
    mock: ["mock/mock-opencode.ts"],
    tauri: ["tauri-bridge/tauri-opencode.ts"],
    preview: [],
  },
  patch: { mock: ["mock/mock-patch.ts"], tauri: [], preview: ["preview-bridge/preview-patch.ts"] },
  plugin: {
    mock: ["mock/mock-plugin.ts"],
    tauri: ["tauri-bridge/index.ts"],
    preview: ["preview-bridge/index.ts"],
  },
  pty: {
    mock: ["mock/mock-terminal.ts", "mock/mock-shared-pty.ts"],
    tauri: ["tauri-bridge/index.ts"],
    preview: ["preview-bridge/preview-pty-bridge.ts"],
  },
  reference: { mock: ["mock/mock-reference.ts"], tauri: [], preview: [] },
  reserved: {
    mock: ["mock/mock-reserved.ts"],
    tauri: ["tauri-bridge/tauri-reserved.ts"],
    preview: [],
  },
  retrieval: { mock: ["mock/mock-retrieval.ts"], tauri: [], preview: [] },
  snapshot: { mock: ["mock/mock-snapshot.ts"], tauri: [], preview: [] },
  storage: {
    mock: ["mock/mock-storage.ts"],
    tauri: ["tauri-bridge/index.ts"],
    preview: ["preview-bridge/preview-storage.ts"],
  },
  system_monitor: { mock: ["mock/mock-system-monitor.ts"], tauri: [], preview: [] },
  update: { mock: ["mock/mock-update.ts"], tauri: ["tauri-bridge/tauri-update.ts"], preview: [] },
  window: {
    mock: ["mock/mock-window.ts"],
    tauri: ["tauri-bridge/tauri-window.ts"],
    preview: ["preview-bridge/preview-window.ts"],
  },
  workspace: {
    mock: ["mock/mock-workspace.ts", "mock/mock-shared-workspace.ts"],
    tauri: ["tauri-bridge/tauri-workspace.ts"],
    preview: ["preview-bridge/preview-workspace.ts"],
  },
};

function parseArgs(argv) {
  let base = null;
  for (let i = 0; i < argv.length; i += 1) {
    const arg = argv[i];
    if (arg === "--base") {
      base = argv[i + 1] ?? null;
      i += 1;
      if (!base) throw new Error("missing value for --base");
    } else {
      throw new Error(`unknown argument: ${arg}`);
    }
  }
  return { base };
}

function gitDiff(base) {
  const args = base
    ? ["-C", ROOT, "diff", base, "-U0", "--"]
    : ["-C", ROOT, "diff", "--cached", "-U0", "--"];
  try {
    return execFileSync("git", args, { encoding: "utf8", maxBuffer: 64 * 1024 * 1024 });
  } catch (error) {
    console.error(`[check-bridge-parity] failed to read diff: ${String(error)}`);
    process.exit(1);
  }
}

function changedFiles(diffText) {
  const files = new Set();
  for (const line of diffText.split(/\r?\n/)) {
    if (line.startsWith("+++ b/")) files.add(line.slice("+++ b/".length));
  }
  return files;
}

function normalize(p) {
  return p.split(path.sep).join("/");
}

function isBridgeMethodSignatureLine(line) {
  // Heuristic: a line inside an interface that looks like a method signature.
  // Matches: `  check: (...) => ...;` or `  check(...): ...;` or `  readonly x: ...`
  // We only care about function-typed members (signature changes), not plain properties.
  const trimmed = line.trim();
  if (!trimmed || trimmed.startsWith("//") || trimmed.startsWith("*") || trimmed.startsWith("/*"))
    return false;
  // method signature: name(...): ...
  if (/^[A-Za-z_$][\w$]*\s*(<[^>]*>)?\s*\(.*\)\s*:/.test(trimmed)) return true;
  // property with function type: name: (...) => ... or name?: (...) => ...
  if (/^[A-Za-z_$][\w$]*\??\s*:\s*(<[^>]*>)?\s*\(.*\)\s*=>/.test(trimmed)) return true;
  return false;
}

export function scanBridgeSignatureChanges(diffText) {
  const changed = []; // { file, stem, line }
  let currentFile = null;
  let inBridgeInterface = false;
  let braceDepth = 0;
  for (const raw of diffText.split(/\r?\n/)) {
    if (raw.startsWith("+++ b/")) {
      currentFile = normalize(raw.slice("+++ b/".length));
      inBridgeInterface = false;
      braceDepth = 0;
      continue;
    }
    if (!currentFile || !currentFile.startsWith(IPC_DIR + "/") || !currentFile.endsWith(".ts"))
      continue;
    if (currentFile.endsWith("digital-life.ts")) continue;

    const isAdd = raw.startsWith("+") && !raw.startsWith("+++");
    const isDel = raw.startsWith("-") && !raw.startsWith("---");
    const line = isAdd || isDel ? raw.slice(1) : raw;

    // Track interface blocks roughly
    if (/export\s+interface\s+\w+Bridge\b/.test(line)) {
      inBridgeInterface = true;
      braceDepth = 0;
    }
    if (inBridgeInterface) {
      for (const ch of line) {
        if (ch === "{") braceDepth += 1;
        if (ch === "}") braceDepth -= 1;
      }
      if (braceDepth <= 0 && line.includes("}")) {
        // end of interface - but still process this line if it's a change
        const wasIn = inBridgeInterface;
        inBridgeInterface = /export\s+interface\s+\w+Bridge\b/.test(line);
        if (!wasIn) continue;
      }
    }

    if (!inBridgeInterface) continue;
    if (!isAdd && !isDel) continue;
    if (isBridgeMethodSignatureLine(line)) {
      const stem = path.basename(currentFile, ".ts");
      changed.push({ file: currentFile, stem, line: line.trim().slice(0, 160) });
    }
  }
  return changed;
}

function implFilesForStem(stem) {
  const map = IMPL_MAP[stem];
  const files = new Set([HTTP_BRIDGE]);
  if (!map) return files;
  for (const rel of [...(map.mock ?? []), ...(map.tauri ?? []), ...(map.preview ?? [])]) {
    files.add(`adlo/frontend/src/${rel}`);
  }
  // tauri-bridge/index.ts and mock-bridge.ts often wire domain - include as soft requirement? No, too noisy.
  return files;
}

export function checkBridgeParityDiff(diffText) {
  const changes = scanBridgeSignatureChanges(diffText);
  if (changes.length === 0) return [];

  const touched = changedFiles(diffText);
  const violations = [];
  const seen = new Set();

  for (const change of changes) {
    const impls = implFilesForStem(change.stem);
    for (const impl of impls) {
      if (touched.has(impl)) continue;
      const key = `${change.stem}::${impl}`;
      if (seen.has(key)) continue;
      seen.add(key);
      violations.push({
        stem: change.stem,
        interfaceFile: change.file,
        missingImpl: impl,
        sample: change.line,
      });
    }
  }
  return violations;
}

function main() {
  let options;
  try {
    options = parseArgs(process.argv.slice(2));
  } catch (error) {
    console.error(`[check-bridge-parity] ${String(error)}`);
    console.error("usage: node scripts/check-bridge-parity.mjs [--base <ref>]");
    process.exit(1);
  }
  const diff = gitDiff(options.base);
  const violations = checkBridgeParityDiff(diff);
  if (violations.length === 0) {
    console.log(
      options.base
        ? `[check-bridge-parity] OK (bridge interface signature changes have matching 4-end impl changes vs ${options.base})`
        : "[check-bridge-parity] OK (bridge interface signature changes have matching 4-end impl changes in staged diff)",
    );
    return;
  }
  console.error(`[check-bridge-parity] ${violations.length} bridge parity drift(s):`);
  for (const v of violations) {
    console.error(
      `  ${v.interfaceFile} (${v.stem}) changed signature but missing impl change: ${v.missingImpl}`,
    );
    console.error(`    sample: ${v.sample}`);
  }
  console.error(
    "[check-bridge-parity] Update all four bridge implementations (tauri/mock/http/preview) when changing a shared/ipc bridge interface. See .agents/rules/bridge-four-implementation-pattern.md.",
  );
  process.exit(1);
}

const isMain =
  Boolean(process.argv[1]) &&
  path.resolve(process.argv[1]).toLowerCase() === fileURLToPath(import.meta.url).toLowerCase();

if (isMain) {
  main();
}
