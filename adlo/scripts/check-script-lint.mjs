#!/usr/bin/env node
/**
 * Dev-tooling lint: `adlo/scripts/*.mjs` gets a syntax check plus AST-based
 * duplicate switch-case / object-key checks.
 *
 * Usage:
 *   node scripts/check-script-lint.mjs [files...]   # default: adlo/scripts/*.mjs
 */
import { spawnSync } from "node:child_process";
import fs from "node:fs";
import path from "node:path";
import process from "node:process";
import { fileURLToPath } from "node:url";

import { parse } from "acorn";

const scriptDir = path.dirname(fileURLToPath(import.meta.url));
const repoRoot = path.resolve(scriptDir, "../..");

function lineInfo(code, index) {
  const before = code.slice(0, index);
  const line = before.split("\n").length;
  const column = index - before.lastIndexOf("\n");
  return { line, column };
}

function propertyKeyName(property) {
  if (property.computed) return null;
  if (property.key?.type === "Identifier") return property.key.name;
  if (property.key?.type === "Literal") return String(property.key.value);
  return null;
}

function duplicateKeyMessages(code, objectNode, messages) {
  const seen = new Map();
  for (const property of objectNode.properties) {
    if (property.type !== "Property") continue;
    const key = propertyKeyName(property);
    if (key === null) continue;
    const previousKinds = seen.get(key) ?? [];
    const complementaryAccessor =
      (property.kind === "get" && previousKinds.includes("set")) ||
      (property.kind === "set" && previousKinds.includes("get"));
    if (previousKinds.length > 0 && !complementaryAccessor) {
      const position = lineInfo(code, property.key.start);
      messages.push({
        line: position.line,
        column: position.column,
        message: `Duplicate key '${key}'.`,
        ruleId: "no-dupe-keys",
      });
    }
    previousKinds.push(property.kind);
    seen.set(key, previousKinds);
  }
}

function duplicateCaseMessages(code, switchNode, messages) {
  const seen = new Set();
  for (const switchCase of switchNode.cases) {
    if (!switchCase.test) continue;
    const label = code
      .slice(switchCase.test.start, switchCase.test.end)
      .replace(/\s+/g, " ")
      .trim();
    if (!label) continue;
    if (seen.has(label)) {
      const position = lineInfo(code, switchCase.start);
      messages.push({
        line: position.line,
        column: position.column,
        message: `Duplicate case label '${label}'.`,
        ruleId: "no-duplicate-case",
      });
    } else {
      seen.add(label);
    }
  }
}

/** Run the AST duplicate-label/key checks on one source string. */
export function lintSource(code) {
  const messages = [];
  const ast = parse(code, {
    ecmaVersion: "latest",
    sourceType: "module",
    allowHashBang: true,
  });
  const stack = [ast];
  while (stack.length > 0) {
    const node = stack.pop();
    if (!node || typeof node !== "object") continue;
    if (node.type === "ObjectExpression") duplicateKeyMessages(code, node, messages);
    if (node.type === "SwitchStatement") duplicateCaseMessages(code, node, messages);
    for (const [key, value] of Object.entries(node)) {
      if (key === "start" || key === "end" || key === "loc" || key === "range") continue;
      if (Array.isArray(value)) {
        for (const item of value) {
          if (item && typeof item === "object") stack.push(item);
        }
      } else if (value && typeof value === "object") {
        stack.push(value);
      }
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
    const messages = lintSource(code);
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
