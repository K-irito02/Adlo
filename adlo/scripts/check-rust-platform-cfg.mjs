#!/usr/bin/env node
/**
 * Rust platform-cfg guard:
 * A top-level private `fn` whose only call sites live inside
 * `#[cfg(windows)]` / `#[cfg(test)]` (or equivalent cfg-gated) regions must
 * itself carry a matching `#[cfg(...)]`; otherwise non-Windows non-test builds
 * warn `dead_code` (or fail clippy -D warnings).
 *
 * Usage: node scripts/check-rust-platform-cfg.mjs
 */
import fs from "node:fs";
import path from "node:path";
import process from "node:process";
import { fileURLToPath } from "node:url";

const scriptDir = path.dirname(fileURLToPath(import.meta.url));
const ROOT = path.resolve(scriptDir, "../..");
const SCAN_DIRS = ["adlo/src-tauri/src", "adlo/crates"];

const TOP_LEVEL_FN_RE = /^(?:async\s+|unsafe\s+|const\s+)*fn\s+([A-Za-z_]\w*)/;
const PUBLIC_FN_RE = /^pub(?:\([^)]*\))?\s+/;

/** Mask comments and string literals while preserving line breaks and character positions. */
export function maskRust(text) {
  const out = text.split("");
  const n = out.length;
  const blank = (start, end) => {
    for (let i = start; i < end; i += 1) {
      if (out[i] !== "\n" && out[i] !== "\r") out[i] = " ";
    }
  };
  let i = 0;
  while (i < n) {
    if (out[i] === "/" && out[i + 1] === "/") {
      let j = i;
      while (j < n && out[j] !== "\n") j += 1;
      blank(i, j);
      i = j;
      continue;
    }
    if (out[i] === "/" && out[i + 1] === "*") {
      let j = i + 2;
      let depth = 1;
      while (j < n && depth > 0) {
        if (out[j] === "/" && out[j + 1] === "*") {
          depth += 1;
          j += 2;
        } else if (out[j] === "*" && out[j + 1] === "/") {
          depth -= 1;
          j += 2;
        } else {
          j += 1;
        }
      }
      blank(i, Math.min(j, n));
      i = j;
      continue;
    }
    if (out[i] === "r" && (out[i + 1] === '"' || out[i + 1] === "#")) {
      let k = i + 1;
      let hashes = 0;
      while (out[k] === "#") {
        hashes += 1;
        k += 1;
      }
      if (out[k] === '"') {
        let j = k + 1;
        let closed = false;
        while (j < n) {
          if (out[j] === '"') {
            let ok = true;
            for (let h = 1; h <= hashes; h += 1) {
              if (out[j + h] !== "#") ok = false;
            }
            if (ok) {
              j += 1 + hashes;
              closed = true;
              break;
            }
          }
          j += 1;
        }
        if (closed) {
          blank(i, j);
          i = j;
          continue;
        }
      }
    }
    if (out[i] === "'") {
      if (out[i + 1] === "\\") {
        let j = i + 2;
        while (j < n && out[j] !== "'") j += 1;
        if (j < n) j += 1;
        blank(i, j);
        i = j;
        continue;
      }
      if (out[i + 2] === "'") {
        blank(i, i + 3);
        i += 3;
        continue;
      }
    }
    if (out[i] === '"') {
      let j = i + 1;
      while (j < n) {
        if (out[j] === "\\") {
          j += 2;
          continue;
        }
        if (out[j] === '"') {
          j += 1;
          break;
        }
        j += 1;
      }
      blank(i, Math.min(j, n));
      i = j;
      continue;
    }
    i += 1;
  }
  return out.join("");
}

/** Evaluate a cfg expression for (windows=false, test=false): false means the item is compiled out. */
export function evaluatesOffOnNonWindowsNonTest(expr) {
  const env = { windows: false, test: false };
  return cfgValue(expr.trim(), env) === false;
}

function splitArgs(inner) {
  const args = [];
  let depth = 0;
  let start = 0;
  for (let i = 0; i < inner.length; i += 1) {
    const ch = inner[i];
    if (ch === "(") depth += 1;
    else if (ch === ")") depth -= 1;
    else if (ch === "," && depth === 0) {
      args.push(inner.slice(start, i));
      start = i + 1;
    }
  }
  args.push(inner.slice(start));
  return args.map((part) => part.trim()).filter(Boolean);
}

function cfgValue(expr, env) {
  const trimmed = expr.trim();
  if (trimmed === "windows") return env.windows;
  if (trimmed === "test") return env.test;
  if (trimmed === "unix") return true;
  if (/^not\s*\(/.test(trimmed) && trimmed.endsWith(")")) {
    return !cfgValue(trimmed.slice(trimmed.indexOf("(") + 1, -1), env);
  }
  if (/^any\s*\(/.test(trimmed) && trimmed.endsWith(")")) {
    const inner = trimmed.slice(trimmed.indexOf("(") + 1, -1);
    return splitArgs(inner).some((arg) => cfgValue(arg, env));
  }
  if (/^all\s*\(/.test(trimmed) && trimmed.endsWith(")")) {
    const inner = trimmed.slice(trimmed.indexOf("(") + 1, -1);
    return splitArgs(inner).every((arg) => cfgValue(arg, env));
  }
  const osMatch = /^target_os\s*=\s*"([^"]+)"$/.exec(trimmed);
  if (osMatch) {
    return osMatch[1] !== "windows";
  }
  const testMatch = /^target_(?:arch|env|family|pointer_width|vendor)\s*=\s*"[^"]+"$/.exec(trimmed);
  if (testMatch) return true;
  // Unknown cfg predicates: assume active on non-Windows non-test (avoid false positives).
  return true;
}

function findBraceBlock(lines, startLine) {
  let openLine = startLine;
  while (openLine < lines.length) {
    const line = lines[openLine];
    const brace = line.indexOf("{");
    const semicolon = line.indexOf(";");
    if (brace !== -1 && (semicolon === -1 || brace < semicolon)) break;
    if (semicolon !== -1) return null;
    openLine += 1;
  }
  if (openLine >= lines.length) return null;
  let depth = 0;
  for (let lineIndex = openLine; lineIndex < lines.length; lineIndex += 1) {
    const line = lines[lineIndex];
    let start = lineIndex === openLine ? line.indexOf("{") : 0;
    for (let i = start; i < line.length; i += 1) {
      if (line[i] === "{") depth += 1;
      else if (line[i] === "}") {
        depth -= 1;
        if (depth === 0) return { start: openLine, end: lineIndex };
      }
    }
  }
  return null;
}

const CFG_ATTR_LINE_RE = /^\s*#\[cfg\((.*)\)\]\s*$/;
const ITEM_DECL_START_RE =
  /^(?:pub(?:\([^)]*\))?\s+)?(?:async\s+|unsafe\s+|const\s+|extern\s+)*(?:fn|mod|impl|trait|struct|enum|union|macro_rules!)\b/;

/**
 * End line (0-based) of the item/statement governed by a cfg attribute.
 * Top-level declarations (`fn` / `mod` / `impl` …) may span multiple lines
 * before their `{`; fields and match arms end at a trailing comma and must not
 * swallow the enclosing block or the next item.
 */
function findCfgItemEnd(maskedLines, itemLine) {
  const first = maskedLines[itemLine];
  const trimmed = first.trim();
  if (trimmed.startsWith("{")) {
    const block = findBraceBlock(maskedLines, itemLine);
    return block ? block.end : itemLine;
  }
  const declaration = ITEM_DECL_START_RE.test(trimmed);
  let openLine = null;
  for (let line = itemLine; line < maskedLines.length && line < itemLine + 40; line += 1) {
    const text = maskedLines[line];
    const brace = text.indexOf("{");
    const semicolon = text.indexOf(";");
    if (brace !== -1 && (semicolon === -1 || brace < semicolon)) {
      openLine = line;
      break;
    }
    if (semicolon !== -1) {
      return line;
    }
    if (!declaration) {
      if (line === itemLine && /,\s*$/.test(text)) {
        return line;
      }
      if (line > itemLine && (/,\s*$/.test(text) || /^\s*}/.test(text))) {
        return itemLine;
      }
    }
    if (line > itemLine && /^\s*}/.test(text)) {
      return itemLine;
    }
  }
  if (openLine !== null) {
    const block = findBraceBlock(maskedLines, openLine);
    return block ? block.end : openLine;
  }
  return itemLine;
}

function collectCfgRegions(maskedLines) {
  const regions = [];
  for (let index = 0; index < maskedLines.length; index += 1) {
    // Nested cfg attributes (inside a function body or block) must be collected
    // too: a Windows-only helper may only be referenced from a cfg block nested
    // inside another function. Region bounds stay scoped to the governed item so
    // a field/statement cfg cannot span the enclosing impl or function.
    const match = CFG_ATTR_LINE_RE.exec(maskedLines[index]);
    if (!match) continue;
    let itemLine = index + 1;
    while (
      itemLine < maskedLines.length &&
      (maskedLines[itemLine].trim() === "" || /^\s*#\[/.test(maskedLines[itemLine]))
    ) {
      itemLine += 1;
    }
    if (itemLine >= maskedLines.length) continue;
    if (/^\s*}/.test(maskedLines[itemLine])) continue;
    const gate = evaluatesOffOnNonWindowsNonTest(match[1]);
    const end = findCfgItemEnd(maskedLines, itemLine);
    regions.push({ start: itemLine, end, gate });
  }
  return regions;
}

function hasCfgAttribute(originalLines, defLine) {
  let index = defLine - 1;
  while (index >= 0) {
    const trimmed = originalLines[index].trim();
    if (trimmed === "") break;
    if (trimmed.startsWith("///") || trimmed.startsWith("//!")) {
      index -= 1;
      continue;
    }
    if (trimmed.startsWith("#[")) {
      if (/^#\[cfg\(/.test(trimmed)) return true;
      index -= 1;
      continue;
    }
    break;
  }
  return false;
}

export function scanRustSource(relPath, text) {
  const file = relPath.replace(/\\/g, "/");
  const masked = maskRust(text);
  const maskedLines = masked.split(/\r?\n/);
  const originalLines = text.split(/\r?\n/);
  const regions = collectCfgRegions(maskedLines);
  const violations = [];

  for (let defLine = 0; defLine < maskedLines.length; defLine += 1) {
    const line = maskedLines[defLine];
    if (PUBLIC_FN_RE.test(line)) continue;
    const fnMatch = TOP_LEVEL_FN_RE.exec(line);
    if (!fnMatch) continue;
    const name = fnMatch[1];
    if (hasCfgAttribute(originalLines, defLine)) continue;
    const ownBlock = findBraceBlock(maskedLines, defLine);
    const ownEnd = ownBlock ? ownBlock.end : defLine;
    const refRe = new RegExp(`\\b${name}\\b`);
    const refLines = [];
    for (let lineIndex = 0; lineIndex < maskedLines.length; lineIndex += 1) {
      if (lineIndex >= defLine && lineIndex <= ownEnd) continue;
      if (refRe.test(maskedLines[lineIndex])) refLines.push(lineIndex + 1);
    }
    if (refLines.length === 0) continue;
    const allGated = refLines.every((lineNumber) =>
      regions.some(
        (region) => region.gate && lineNumber >= region.start + 1 && lineNumber <= region.end + 1,
      ),
    );
    if (allGated) {
      violations.push({ file, line: defLine + 1, name, refLines });
    }
  }
  return violations;
}

function walkRust(dir, out) {
  if (!fs.existsSync(dir)) return out;
  for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
    const absolute = path.join(dir, entry.name);
    if (entry.isDirectory()) {
      walkRust(absolute, out);
    } else if (entry.isFile() && entry.name.endsWith(".rs")) {
      out.push(absolute);
    }
  }
  return out;
}

export function scanRepository(root = ROOT) {
  const violations = [];
  for (const dir of SCAN_DIRS) {
    const files = walkRust(path.join(root, dir), []);
    for (const absolute of files) {
      const relPath = path.relative(root, absolute).replace(/\\/g, "/");
      const text = fs.readFileSync(absolute, "utf8");
      violations.push(...scanRustSource(relPath, text));
    }
  }
  return violations;
}

function main() {
  const violations = scanRepository(ROOT);
  if (violations.length > 0) {
    console.error(`[rust-platform-cfg] found ${violations.length} cfg-gating violation(s):`);
    for (const violation of violations) {
      console.error(
        `  - ${violation.file}:${violation.line} private fn \`${violation.name}\` is only called from cfg-gated regions (lines ${violation.refLines.join(", ")}); add matching #[cfg(any(windows, test))] / #[cfg(windows)] or move it inside the gated module`,
      );
    }
    process.exit(1);
  }
  console.log("[rust-platform-cfg] OK (platform-only private helpers are cfg-gated)");
}

const isMain =
  process.argv[1] && path.resolve(process.argv[1]) === path.resolve(fileURLToPath(import.meta.url));
if (isMain) {
  try {
    main();
  } catch (error) {
    console.error(`[rust-platform-cfg] ${error instanceof Error ? error.message : String(error)}`);
    process.exit(1);
  }
}
