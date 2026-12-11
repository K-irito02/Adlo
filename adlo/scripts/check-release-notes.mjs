#!/usr/bin/env node
/**
 * 发布说明门禁：`release:publish` 上传前也会调用同一份规则。
 *
 * 用法：
 *   node scripts/check-release-notes.mjs .release/notes.md [--prerelease]
 */
import fs from "node:fs";
import path from "node:path";
import process from "node:process";
import { fileURLToPath } from "node:url";
import { NOTES_LIMITS, validateNotes } from "./release/notes.mjs";

// 发布说明固定落在仓库根的 .release/ 下（gitignored）；相对路径统一按仓库根解析，
// 这样 `pnpm --dir adlo run check:release-notes -- .release/notes.md` 也能用。
const HERE = path.dirname(fileURLToPath(import.meta.url));
const REPO_ROOT = path.resolve(HERE, "..", "..");

function main() {
  const args = process.argv.slice(2).filter((arg) => arg !== "--");
  const prerelease = args.includes("--prerelease");
  const file = args.find((arg) => !arg.startsWith("--"));
  if (!file) {
    console.error("Usage: node scripts/check-release-notes.mjs <notes.md> [--prerelease]");
    process.exit(2);
  }
  const target = path.resolve(REPO_ROOT, file);
  if (!fs.existsSync(target)) {
    console.error(`[release-notes] missing file: ${target}`);
    process.exit(1);
  }
  const result = validateNotes(fs.readFileSync(target, "utf8"), { prerelease });
  if (!result.ok) {
    console.error(`[release-notes] FAIL (${file}):`);
    for (const error of result.errors) {
      console.error(`  - ${error}`);
    }
    process.exit(1);
  }
  console.log(
    `[release-notes] OK (zh ${result.chars.zh} / en ${result.chars.en} chars, ` +
      `limit ${NOTES_LIMITS.perLanguage} per language)`,
  );
}

const isMain =
  process.argv[1] && path.resolve(process.argv[1]) === path.resolve(fileURLToPath(import.meta.url));
if (isMain) {
  main();
}
