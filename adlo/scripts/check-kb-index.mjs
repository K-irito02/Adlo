/**
 * 知识库索引可达性自检（2026-12-01 retro 收录）：
 *
 * 根 `AGENTS.md` 要求「排查具体功能前先读 `docs/knowledge-base/README.md` 下对应域」，
 * 这条规矩只在索引**完整**时成立。`check:kb-counts` 校验的是计数与链接可解析
 * ——数字对得上、行却可能缺；缺失的文件对按索引浏览的会话等于不存在。
 *
 * 规则：每篇非 README 的 `*.md` 必须在其**所属目录或任一上层目录**（到
 * `docs/knowledge-base/` 为止）的 `README.md` 里出现文件名。上层也算，是因为
 * `interaction/README.md` 会用 `./terminal/x.md` 形式索引子目录文件。
 *
 * Usage:
 *   node scripts/check-kb-index.mjs [--verbose]
 */
import fs from "node:fs";
import path from "node:path";
import process from "node:process";
import { fileURLToPath } from "node:url";

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..", "..");
const KB_DIR = path.join(ROOT, "docs", "knowledge-base");

/** 递归收集 KB 下所有非 README 的 markdown 文件 */
function collectDocs(dir, out = []) {
  for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
    const full = path.join(dir, entry.name);
    if (entry.isDirectory()) {
      collectDocs(full, out);
    } else if (/\.md$/i.test(entry.name) && entry.name !== "README.md") {
      out.push(full);
    }
  }
  return out;
}

/**
 * 某文件可用的索引 README 列表：所属目录 → 直到 KB 根。
 * 返回顺序由近及远，便于报告「最近的候选索引文件」。
 */
function indexReadmesFor(file) {
  const readmes = [];
  let dir = path.dirname(file);
  for (;;) {
    const candidate = path.join(dir, "README.md");
    if (fs.existsSync(candidate)) {
      readmes.push(candidate);
    }
    if (path.resolve(dir) === path.resolve(KB_DIR)) {
      break;
    }
    const parent = path.dirname(dir);
    if (path.resolve(parent) === path.resolve(dir)) {
      break;
    }
    dir = parent;
  }
  return readmes;
}

const docs = collectDocs(KB_DIR);
const readmeCache = new Map();
const missing = [];

for (const doc of docs) {
  const base = path.basename(doc);
  const readmes = indexReadmesFor(doc);
  const indexed = readmes.some((readme) => {
    if (!readmeCache.has(readme)) {
      readmeCache.set(readme, fs.readFileSync(readme, "utf8"));
    }
    return readmeCache.get(readme).includes(base);
  });
  if (!indexed) {
    missing.push({
      doc: path.relative(KB_DIR, doc).replace(/\\/g, "/"),
      nearest: readmes[0] ? path.relative(ROOT, readmes[0]).replace(/\\/g, "/") : "(无 README)",
    });
  }
}

if (missing.length > 0) {
  console.error("[check-kb-index] FAILED: 以下文档未出现在任何上层 README 索引里");
  for (const item of missing) {
    console.error(`  - ${item.doc}（应加进 ${item.nearest}）`);
  }
  process.exit(1);
}

console.log(`[check-kb-index] OK (${docs.length} docs reachable from README indexes)`);
