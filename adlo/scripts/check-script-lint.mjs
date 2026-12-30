#!/usr/bin/env node
/**
 * Dev-tooling lint: `adlo/scripts/*.mjs` gets a syntax check plus lightweight
 * duplicate switch-case / object-key checks without requiring an external JS linter.
 *
 * Usage:
 *   node scripts/check-script-lint.mjs [files...]   # default: adlo/scripts/*.mjs
 */
import { spawnSync } from "node:child_process";
import fs from "node:fs";
import path from "node:path";
import process from "node:process";
import { fileURLToPath } from "node:url";

const scriptDir = path.dirname(fileURLToPath(import.meta.url));
const repoRoot = path.resolve(scriptDir, "../..");

const KEYWORDS = new Set([
  "case",
  "default",
  "break",
  "continue",
  "return",
  "else",
  "do",
  "try",
  "catch",
  "finally",
  "in",
  "of",
  "function",
  "if",
  "for",
  "while",
  "switch",
]);

function lineInfo(code, index) {
  const before = code.slice(0, index);
  const line = before.split("\n").length;
  const column = index - before.lastIndexOf("\n");
  return { line, column };
}

function readString(code, start) {
  const quote = code[start];
  let index = start + 1;
  let value = "";
  while (index < code.length) {
    const ch = code[index];
    if (ch === "\\") {
      const next = code[index + 1] ?? "";
      if (next === "n") value += "\n";
      else if (next === "r") value += "\r";
      else if (next === "t") value += "\t";
      else value += next;
      index += 2;
      continue;
    }
    if (ch === quote) {
      index += 1;
      break;
    }
    value += ch;
    index += 1;
  }
  return { value, end: index };
}

function tokenize(code) {
  const tokens = [];
  let index = 0;
  while (index < code.length) {
    const ch = code[index];
    const next = code[index + 1];
    if (/\s/.test(ch)) {
      index += 1;
      continue;
    }
    if (ch === "/" && next === "/") {
      while (index < code.length && code[index] !== "\n") index += 1;
      continue;
    }
    if (ch === "/" && next === "*") {
      index += 2;
      while (index < code.length && !(code[index] === "*" && code[index + 1] === "/")) {
        index += 1;
      }
      index += 2;
      continue;
    }
    if (ch === '"' || ch === "'" || ch === "`") {
      const { value, end } = readString(code, index);
      tokens.push({ kind: "string", value, raw: code.slice(index, end), index });
      index = end;
      continue;
    }
    if (/[A-Za-z_$]/.test(ch)) {
      let end = index + 1;
      while (end < code.length && /[A-Za-z0-9_$]/.test(code[end])) end += 1;
      tokens.push({ kind: "ident", value: code.slice(index, end), raw: code.slice(index, end), index });
      index = end;
      continue;
    }
    if (/[0-9]/.test(ch)) {
      let end = index + 1;
      while (end < code.length && /[0-9A-Za-z._]/.test(code[end])) end += 1;
      tokens.push({ kind: "number", value: code.slice(index, end), raw: code.slice(index, end), index });
      index = end;
      continue;
    }
    tokens.push({ kind: "punct", value: ch, raw: ch, index });
    index += 1;
  }
  return tokens;
}

/** Run the syntax + duplicate-label checks on one source string. */
export function lintSource(code, filename = "inline.mjs") {
  void filename;
  const messages = [];
  const tokens = tokenize(code);
  const objectScopes = [];
  const switchScopes = [];
  let pendingSwitch = false;
  let pendingDestructuring = false;

  for (let i = 0; i < tokens.length; i += 1) {
    const token = tokens[i];
    if (
      token.kind === "ident" &&
      (token.value === "const" || token.value === "let" || token.value === "var")
    ) {
      pendingDestructuring = true;
      continue;
    }
    if (token.kind === "ident" && token.value === "switch") {
      pendingSwitch = true;
      continue;
    }
    if (token.kind === "ident" && token.value === "case") {
      const labelTokens = [];
      let j = i + 1;
      while (j < tokens.length && !(tokens[j].kind === "punct" && tokens[j].value === ":")) {
        labelTokens.push(tokens[j]);
        j += 1;
      }
      const label = labelTokens.map((item) => item.raw).join(" ").replace(/\s+/g, " ").trim();
      const scope = switchScopes[switchScopes.length - 1];
      if (scope && label) {
        if (scope.seen.has(label)) {
          const position = lineInfo(code, token.index);
          messages.push({
            line: position.line,
            column: position.column,
            message: `Duplicate case label '${label}'.`,
            ruleId: "no-duplicate-case",
          });
        } else {
          scope.seen.set(label, token.index);
        }
      }
      i = j;
      continue;
    }
    if (token.kind === "punct" && token.value === "{") {
      objectScopes.push(pendingDestructuring ? null : new Map());
      pendingDestructuring = false;
      if (pendingSwitch) {
        switchScopes.push({ depth: objectScopes.length, seen: new Map() });
        pendingSwitch = false;
      }
      continue;
    }
    if (token.kind === "punct" && token.value === "}") {
      if (objectScopes.length > 0) objectScopes.pop();
      while (
        switchScopes.length > 0 &&
        switchScopes[switchScopes.length - 1].depth > objectScopes.length
      ) {
        switchScopes.pop();
      }
      continue;
    }
    if (token.kind === "ident") {
      pendingDestructuring = false;
    }
    if (token.kind === "punct" && token.value === ":") {
      continue;
    }
    // Object key: identifier or quoted string directly followed by `:` and preceded by `{` or `,`.
    const previous = tokens[i - 1];
    const following = tokens[i + 1];
    const keyLike =
      (token.kind === "ident" && !KEYWORDS.has(token.value)) ||
      (token.kind === "string" && token.value.length > 0);
    if (
      keyLike &&
      following?.kind === "punct" &&
      following.value === ":" &&
      previous?.kind === "punct" &&
      (previous.value === "{" || previous.value === ",") &&
      objectScopes.length > 0
    ) {
      const scope = objectScopes[objectScopes.length - 1];
      if (!scope) {
        continue;
      }
      const key = token.kind === "string" ? token.value : token.value;
      if (scope.has(key)) {
        const position = lineInfo(code, token.index);
        messages.push({
          line: position.line,
          column: position.column,
          message: `Duplicate key '${key}'.`,
          ruleId: "no-dupe-keys",
        });
      } else {
        scope.set(key, token.index);
      }
      i += 1;
    }
  }
  messages.sort((a, b) => a.line - b.line || a.column - b.column);
  return messages;
}

function defaultFiles() {
  const dir = path.join(repoRoot, "adlo/scripts");
  return fs
    .readdirSync(dir, { withFileTypes: true })
    .filter((entry) => entry.isFile() && entry.name.endsWith(".mjs"))
    .map((entry) => path.join(dir, entry.name))
    .sort();
}

function main() {
  const args = process.argv.slice(2).filter((arg) => arg !== "--");
  const files = args.length > 0 ? args.map((file) => path.resolve(file)) : defaultFiles();
  let failed = 0;

  for (const file of files) {
    if (!fs.existsSync(file)) {
      console.error(`[script-lint] missing file: ${file}`);
      failed += 1;
      continue;
    }
    const code = fs.readFileSync(file, "utf8");
    const syntax = spawnSync(process.execPath, ["--check", file], { encoding: "utf8" });
    if (syntax.status !== 0) {
      console.error(`[script-lint] ${path.relative(repoRoot, file)}: syntax error`);
      if (syntax.stderr) console.error(syntax.stderr.trim());
      failed += 1;
      continue;
    }
    const messages = lintSource(code, file);
    for (const message of messages) {
      console.error(
        `[script-lint] ${path.relative(repoRoot, file)}:${message.line}:${message.column} ${message.message} (${message.ruleId})`,
      );
      failed += 1;
    }
    if (messages.length === 0) {
      console.log(`[script-lint] ${path.relative(repoRoot, file)} OK`);
    }
  }

  if (failed > 0) {
    console.error(`[script-lint] ${failed} file(s) failed`);
    process.exit(1);
  }
  if (args.length > 0) {
    console.log(`[script-lint] OK (${files.length} file(s))`);
  }
}

const isMain =
  process.argv[1] && path.resolve(process.argv[1]) === path.resolve(fileURLToPath(import.meta.url));
if (isMain) {
  main();
}
