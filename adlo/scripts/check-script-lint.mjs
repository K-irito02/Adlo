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

function lineInfo(code, index) {
  const before = code.slice(0, index);
  const line = before.split("\n").length;
  const column = index - before.lastIndexOf("\n");
  return { line, column };
}

function stripCommentsAndStrings(code) {
  let out = "";
  let index = 0;
  while (index < code.length) {
    const ch = code[index];
    const next = code[index + 1];
    if (ch === "/" && next === "/") {
      while (index < code.length && code[index] !== "\n") {
        out += " ";
        index += 1;
      }
      continue;
    }
    if (ch === "/" && next === "*") {
      out += "  ";
      index += 2;
      while (index < code.length && !(code[index] === "*" && code[index + 1] === "/")) {
        out += code[index] === "\n" ? "\n" : " ";
        index += 1;
      }
      out += "  ";
      index += 2;
      continue;
    }
    if (ch === '"' || ch === "'" || ch === "`") {
      const quote = ch;
      out += " ";
      index += 1;
      while (index < code.length) {
        const current = code[index];
        if (current === "\\") {
          out += "  ";
          index += 2;
          continue;
        }
        out += current === "\n" ? "\n" : " ";
        index += 1;
        if (current === quote) break;
      }
      continue;
    }
    out += ch;
    index += 1;
  }
  return out;
}

function stripComments(code) {
  return code
    .replace(/\/\*[\s\S]*?\*\//g, (text) => text.replace(/[^\n]/g, " "))
    .replace(/\/\/[^\n]*/g, "");
}

/** Run the syntax + duplicate-label checks on one source string. */
export function lintSource(code, filename = "inline.mjs") {
  const messages = [];
  const masked = stripCommentsAndStrings(code);
  const seenCases = new Map();
  for (const match of masked.matchAll(/(?:^|[\s;{}])case\s+([^:\n]+):/g)) {
    const caseStart = match.index + match[0].indexOf("case") + 4;
    const colon = code.indexOf(":", caseStart);
    const label = code.slice(caseStart, colon).trim().replace(/\s+/g, " ");
    if (!label) continue;
    const position = lineInfo(code, match.index + match[0].indexOf("case"));
    if (seenCases.has(label)) {
      messages.push({
        line: position.line,
        column: position.column,
        message: `Duplicate case label '${label}'.`,
        ruleId: "no-duplicate-case",
      });
    } else {
      seenCases.set(label, position);
    }
  }
  const lines = code.split(/\r?\n/);
  const keywords = new Set([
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
  ]);
  lines.forEach((line, index) => {
    const cleaned = stripCommentsAndStrings(line);
    const stack = [new Map()];
    const tokens = [];
    for (const match of cleaned.matchAll(/[{}]|(?<=[{,])\s*([A-Za-z_$][\w$]*)\s*:/g)) {
      tokens.push({ index: match.index, text: match[0], key: match[1] });
    }
    for (const token of tokens) {
      if (token.text === "{") {
        stack.push(new Map());
      } else if (token.text === "}") {
        if (stack.length > 1) stack.pop();
      } else if (token.key && !keywords.has(token.key)) {
        const scope = stack[stack.length - 1];
        if (scope.has(token.key)) {
          messages.push({
            line: index + 1,
            column: token.index + 1,
            message: `Duplicate key '${token.key}'.`,
            ruleId: "no-dupe-keys",
          });
        } else {
          scope.set(token.key, token.index);
        }
      }
    }
  });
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
  }

  if (failed === 0) {
    console.log(`[script-lint] OK (${files.length} file(s))`);
    return;
  }
  console.error(`[script-lint] FAILED: ${failed} problem(s)`);
  process.exit(1);
}

const isMain =
  process.argv[1] && path.resolve(process.argv[1]) === path.resolve(fileURLToPath(import.meta.url));
if (isMain) {
  main();
}
