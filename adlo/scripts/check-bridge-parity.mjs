/**
 * Bridge four-end parity ratchet.
 *
 * Catches drift like: a shared/ipc bridge interface method signature changes
 * (e.g. adds a parameter) but one of the four implementations (tauri / mock /
 * http / preview) is not updated. TS allows implementations to ignore extra
 * params, so this compiles but breaks behavior or silently drops data.
 *
 * Strategy (descriptor + diff-ratchet, low false-positive):
 * - shared/ipc/bridge-domains.json is the single source for domain → end wiring.
 *   Every *Bridge interface must have an entry, and every listed impl file must
 *   exist; adding a domain without wiring it fails before the diff is even read.
 * - Look at added/removed lines in shared/ipc/*.ts (excluding digital-life.ts)
 *   that touch Bridge interface method signatures.
 * - For each changed bridge domain, require corresponding implementation files
 *   (from the descriptor) to be touched in the diff unless the end directly
 *   aliases a shared implementation (e.g. `pty: ptyWs.pty`); httpBridge.ts is
 *   required for every changed domain because it is the HTTP base implementation.
 * - Default base uses the shared merge-base policy (`--base` overrides), so
 *   pre-commit and check:changed evaluate the same branch scope.
 *
 * This stays a ratchet at the diff level (spreads/composition make a full
 * structural checker noisy), but the mapping itself is no longer hand-copied.
 *
 * Usage: node scripts/check-bridge-parity.mjs [--base <ref>]
 */
import fs from "node:fs";
import path from "node:path";
import process from "node:process";
import { fileURLToPath } from "node:url";
import { createGit, parseBaseArg, resolveBase, resolveRepoRoot } from "./lib/git-scope.mjs";

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..", "..");
const git = createGit(resolveRepoRoot(ROOT) ?? ROOT);
const IPC_DIR = "adlo/frontend/src/shared/ipc";
const HTTP_BRIDGE = "adlo/frontend/src/httpBridge.ts";
const DESCRIPTOR_REL = "adlo/frontend/src/shared/ipc/bridge-domains.json";
const DESCRIPTOR_ABS = path.join(ROOT, DESCRIPTOR_REL);
const FRONTEND_SRC = path.join(ROOT, "adlo/frontend/src");
const ROUTER_REL = "adlo/crates/server/src/router.rs";
const ROUTER_ABS = path.join(ROOT, ROUTER_REL);
const TAURI_MAIN_REL = "adlo/src-tauri/src/main.rs";
const TAURI_MAIN_ABS = path.join(ROOT, TAURI_MAIN_REL);
const EXPECTED_ENDS = ["http", "tauri", "mock", "preview"];

/**
 * 域接线清单（单一真源）：shared/ipc/bridge-domains.json。
 * 这里不再手写「哪个域对应哪些端文件」——新增 *Bridge 接口却忘了登记，
 * 或登记了不存在的文件，由 validateBridgeDomains 报错。
 */
export function loadBridgeDomains() {
  const raw = fs.readFileSync(DESCRIPTOR_ABS, "utf8");
  return JSON.parse(raw);
}

function relExists(rel) {
  return fs.existsSync(path.join(FRONTEND_SRC, rel));
}

/** `system_monitor` ↔ `SystemMonitorBridge`：按字母数字归一化后比较域名。 */
function sameDomain(stem, interfaceName) {
  const norm = (value) => value.replace(/[^a-z0-9]/gi, "").toLowerCase();
  return norm(stem) === norm(interfaceName.replace(/Bridge$/, ""));
}

function bridgeInterfaceStems() {
  const dir = path.join(FRONTEND_SRC, "shared/ipc");
  const stems = new Map();
  for (const name of fs.readdirSync(dir)) {
    if (!name.endsWith(".ts")) continue;
    if (name === "digital-life.ts") continue; // 聚合面由各域组合，不是域本身
    const text = fs.readFileSync(path.join(dir, name), "utf8");
    const match = text.match(/export\s+interface\s+(\w+)Bridge\b/);
    if (match) stems.set(path.basename(name, ".ts"), match[1]);
  }
  return stems;
}

/**
 * 反向校验 descriptor：接口 ↔ 条目双向覆盖、端文件存在、ends 集合固定。
 * 返回可读的违规清单（空数组表示对齐）。
 */
export function validateBridgeDomains(descriptor) {
  const violations = [];
  const ends = [...(descriptor.ends ?? [])].sort();
  if (ends.join(",") !== [...EXPECTED_ENDS].sort().join(",")) {
    violations.push(
      `${DESCRIPTOR_REL}: ends must be exactly ${EXPECTED_ENDS.join(", ")} (got ${ends.join(", ") || "none"})`,
    );
  }
  const domains = descriptor.domains ?? {};
  const declared = new Set(Object.keys(domains));
  const declaredPrefixes = [];
  const declaredTauriModules = [];
  for (const [stem, entry] of Object.entries(domains)) {
    const sharedRel = `shared/ipc/${entry.shared ?? ""}`;
    if (!entry.shared || !relExists(sharedRel)) {
      violations.push(`${stem}: shared interface file is missing (${sharedRel})`);
    } else {
      const text = fs.readFileSync(path.join(FRONTEND_SRC, sharedRel), "utf8");
      const match = text.match(/export\s+interface\s+(\w+)Bridge\b/);
      if (!match || !sameDomain(stem, match[1])) {
        violations.push(`${stem}: ${sharedRel} does not export a matching ${stem}Bridge interface`);
      }
    }
    if (entry.http !== true) {
      violations.push(`${stem}: http end must stay declared (httpBridge is the shared base impl)`);
    }
    const prefixes = entry.httpPrefixes ?? [];
    if (
      !Array.isArray(prefixes) ||
      prefixes.some((p) => typeof p !== "string" || !p.startsWith("/"))
    ) {
      violations.push(`${stem}: httpPrefixes must be an array of strings starting with /`);
    } else {
      declaredPrefixes.push(...prefixes.map((prefix) => ({ stem, prefix })));
    }
    const tauriModules = entry.tauriModules ?? [];
    if (!Array.isArray(tauriModules) || tauriModules.some((m) => typeof m !== "string")) {
      violations.push(`${stem}: tauriModules must be an array of module names`);
    } else {
      declaredTauriModules.push(...tauriModules.map((module) => ({ stem, module })));
    }
    for (const end of ["tauri", "mock", "preview"]) {
      const files = entry[end];
      if (!Array.isArray(files)) {
        violations.push(`${stem}: missing ${end} end list (use [] when intentionally unsupported)`);
        continue;
      }
      for (const rel of files) {
        if (!relExists(rel)) violations.push(`${stem}: ${end} impl file is missing (${rel})`);
      }
    }
  }
  for (const stem of bridgeInterfaceStems().keys()) {
    if (!declared.has(stem)) {
      violations.push(
        `${stem}: shared/ipc/${stem}.ts exports ${stem}Bridge but has no descriptor entry`,
      );
    }
  }

  // route 反向校验：router.rs 的每个顶层前缀都需要有域名声明，声明的前缀也需要真实存在。
  let routerText = "";
  try {
    routerText = fs.readFileSync(ROUTER_ABS, "utf8");
  } catch {
    violations.push(`${ROUTER_REL}: cannot be read for route validation`);
  }
  if (routerText) {
    const routes = [...routerText.matchAll(/\.route\("([^"]+)"/g)].map((match) => match[1]);
    const routePrefixes = new Set(routes.map((route) => `/` + route.split("/")[1]));
    for (const { stem, prefix } of declaredPrefixes) {
      const top = `/${prefix.split("/")[1]}`;
      if (!routePrefixes.has(top)) {
        violations.push(`${stem}: httpPrefix ${prefix} has no matching route in ${ROUTER_REL}`);
      }
    }
    const declaredTops = new Set(declaredPrefixes.map(({ prefix }) => `/${prefix.split("/")[1]}`));
    for (const top of routePrefixes) {
      if (!declaredTops.has(top)) {
        violations.push(`${ROUTER_REL}: route prefix ${top} is not owned by any descriptor domain`);
      }
    }
  }
  let tauriText = "";
  try {
    tauriText = fs.readFileSync(TAURI_MAIN_ABS, "utf8");
  } catch {
    violations.push(`${TAURI_MAIN_REL}: cannot be read for command validation`);
  }
  if (tauriText) {
    const block = tauriText.match(/generate_handler!\[([\s\S]*?)\]/)?.[1] ?? "";
    const commandModules = new Set(
      [...block.matchAll(/commands::(\w+)::/g)].map((match) => match[1]),
    );
    const unowned = descriptor.tauriModulesWithoutBridge ?? {};
    const declaredModules = new Map(declaredTauriModules.map(({ stem, module }) => [module, stem]));
    for (const { stem, module } of declaredTauriModules) {
      if (!commandModules.has(module)) {
        violations.push(`${stem}: tauriModules ${module} has no command in ${TAURI_MAIN_REL}`);
      }
    }
    for (const module of commandModules) {
      if (declaredModules.has(module)) continue;
      if (Object.hasOwn(unowned, module)) continue;
      violations.push(
        `${TAURI_MAIN_REL}: command module ${module} is not owned by any descriptor domain or tauriModulesWithoutBridge`,
      );
    }
    for (const module of Object.keys(unowned)) {
      if (!commandModules.has(module)) {
        violations.push(`tauriModulesWithoutBridge: ${module} has no command in ${TAURI_MAIN_REL}`);
      }
    }
  }
  return violations;
}

function implFilesForStem(stem, domains) {
  const files = new Set([HTTP_BRIDGE]);
  const map = domains?.[stem];
  if (!map) return files;
  for (const rel of [...(map.mock ?? []), ...(map.tauri ?? []), ...(map.preview ?? [])]) {
    files.add(`adlo/frontend/src/${rel}`);
  }
  return files;
}

function gitDiff(base) {
  return git(["diff", base, "-U0", "--"], { trim: false });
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

/** 端实现里该域直接指向共享对象（如 `pty: ptyWs.pty`）时不要求再改一层外壳。 */
export function isDirectAliasImplementation(text, stem) {
  const escaped = stem.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
  const pattern = new RegExp(
    `\\b${escaped}\\s*:\\s*[A-Za-z_$][\\w$]*(?:\\.[A-Za-z_$][\\w$]*)*\\s*(?:,|\\})`,
  );
  return pattern.test(String(text ?? ""));
}

export function checkBridgeParityDiff(
  diffText,
  domains = loadBridgeDomains().domains,
  { readImpl = null } = {},
) {
  const changes = scanBridgeSignatureChanges(diffText);
  if (changes.length === 0) return [];

  const touched = changedFiles(diffText);
  const violations = [];
  const seen = new Set();

  for (const change of changes) {
    const impls = implFilesForStem(change.stem, domains);
    for (const impl of impls) {
      if (touched.has(impl)) continue;
      if (readImpl && isDirectAliasImplementation(readImpl(impl), change.stem)) continue;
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
    options = { base: parseBaseArg(process.argv.slice(2)) };
  } catch (error) {
    console.error(`[check-bridge-parity] ${String(error)}`);
    console.error("usage: node scripts/check-bridge-parity.mjs [--base <ref>]");
    process.exit(1);
  }
  let domains;
  try {
    domains = loadBridgeDomains();
  } catch (error) {
    console.error(`[check-bridge-parity] cannot read ${DESCRIPTOR_REL}: ${String(error)}`);
    process.exit(1);
  }
  const descriptorViolations = validateBridgeDomains(domains);
  if (descriptorViolations.length > 0) {
    console.error(
      `[check-bridge-parity] ${descriptorViolations.length} bridge domain descriptor drift(s):`,
    );
    for (const line of descriptorViolations) console.error(`  ${line}`);
    console.error(
      `[check-bridge-parity] Fix ${DESCRIPTOR_REL}: every *Bridge interface needs an entry, and every listed impl file must exist.`,
    );
    process.exit(1);
  }
  let base;
  try {
    ({ base } = resolveBase(git, options.base));
  } catch (error) {
    console.error(`[check-bridge-parity] ${String(error)}`);
    process.exit(1);
  }
  const diff = gitDiff(base);
  const readImpl = (rel) => {
    try {
      return fs.readFileSync(path.join(ROOT, rel), "utf8");
    } catch {
      return "";
    }
  };
  const violations = checkBridgeParityDiff(diff, domains.domains, { readImpl });
  if (violations.length === 0) {
    console.log(
      `[check-bridge-parity] OK (bridge interface signature changes have matching 4-end impl changes vs ${base})`,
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
