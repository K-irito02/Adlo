#!/usr/bin/env node
/**
 * 归档当前 scope 的最新 R1/R2 报告。根因归档可删快照；架构加深先在
 * docs/architecture/deepening/current/ 保留本轮，结算时连同进度和 scope
 * 一次放入 docs/architecture/reviews/<progress-stem>-deepening/。
 * 只复制，不覆盖既有文件；`--cleanup` 只处理通过新布局校验的轮次。
 */
import {
  copyFileSync,
  existsSync,
  mkdirSync,
  readdirSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import path from "node:path";
import process from "node:process";
import { fileURLToPath } from "node:url";
import {
  filterEntriesByManifestScopes,
  findLatestProgressFile,
  latestR1Reports,
  latestR2Reports,
} from "./check-review-gate.mjs";
import { validateReportFile } from "./review-report.mjs";
import { isDeepeningRoundProgress } from "./docs-index.mjs";

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..", "..");

function parseArgs(argv, root = ROOT) {
  const options = {
    root: path.resolve(root),
    dir: path.join(root, ".review-diffs"),
    progress: null,
    cleanup: false,
  };
  for (let i = 0; i < argv.length; i += 1) {
    const arg = argv[i];
    if (arg === "--repo") options.root = path.resolve(argv[++i] ?? "");
    else if (arg === "--dir") options.dir = path.resolve(argv[++i] ?? "");
    else if (arg === "--progress") options.progress = path.resolve(argv[++i] ?? "");
    else if (arg === "--cleanup") options.cleanup = true;
    else if (arg === "--help" || arg === "-h") {
      console.log(
        "usage: node scripts/archive-review-reports.mjs [--repo <directory>] [--dir .review-diffs] [--progress <file>] [--cleanup]",
      );
      process.exit(0);
    } else throw new Error(`unknown argument: ${arg}`);
  }
  return options;
}

function entriesFrom(dir) {
  if (!existsSync(dir)) return [];
  return readdirSync(dir)
    .filter((name) => /-r[12]-rev\d+-report\.md$/.test(name))
    .map((name) => ({ name, text: readFileSync(path.join(dir, name), "utf8") }))
    .sort((left, right) => left.name.localeCompare(right.name, "en"));
}

function main() {
  let options;
  try {
    options = parseArgs(process.argv.slice(2));
  } catch (error) {
    console.error(
      `[archive-reviews] ${String(error)}\nusage: node scripts/archive-review-reports.mjs [--repo <directory>] [--dir .review-diffs] [--progress <file>] [--cleanup]`,
    );
    process.exit(1);
  }
  const progress = options.progress ?? findLatestProgressFile(options.root);
  if (!progress || !existsSync(progress)) {
    console.error("[archive-reviews] progress file not found; pass --progress <file>.");
    process.exit(1);
  }
  if (!existsSync(options.dir)) {
    console.error(`[archive-reviews] review dir not found: ${options.dir}`);
    process.exit(1);
  }
  // Filter from the current manifest; stale snapshots from another scope are
  // not copied to the next round.
  const entries = filterEntriesByManifestScopes(entriesFrom(options.dir), options.dir);
  const reports = [...latestR1Reports(entries), ...latestR2Reports(entries)];
  if (!reports.length) {
    console.error(`[archive-reviews] no final R1/R2 reports found in ${options.dir}`);
    process.exit(1);
  }

  const progressDir = path.dirname(progress);
  const round = path.basename(progress, ".md");
  const repositoryRoot = options.root;
  const isDeepening = isDeepeningRoundProgress(progress, repositoryRoot);
  const allowed = isDeepening;
  const finalDir = allowed
    ? path.join(repositoryRoot, "docs", "architecture", "reviews", `${round}-deepening`)
    : null;
  const archiveDir = path.join(progressDir, "reviews", round);
  if (isDeepening && options.cleanup && existsSync(finalDir)) {
    console.error(
      "[archive-reviews] settlement directory already exists; refusing to overwrite it.",
    );
    process.exit(1);
  }
  if (isDeepening && !options.cleanup && existsSync(archiveDir)) {
    console.error(
      "[archive-reviews] destination already exists; refusing to overwrite earlier evidence.",
    );
    process.exit(1);
  }
  const invalid = reports.filter(
    (report) => !validateReportFile(path.join(options.dir, report.name)).ok,
  );
  if (invalid.length) {
    for (const report of invalid) console.error(`[archive-reviews] invalid report: ${report.name}`);
    process.exit(1);
  }
  const inputs = isDeepening
    ? readdirSync(progressDir, { withFileTypes: true }).filter((f) => f.isFile())
    : [];
  if (isDeepening) {
    for (const file of inputs.filter((entry) => entry.name.endsWith(".json"))) {
      try {
        const parsed = JSON.parse(readFileSync(path.join(progressDir, file.name), "utf8"));
        if (
          !Array.isArray(parsed.scopes) ||
          parsed.scopes.some((name) => typeof name !== "string")
        ) {
          throw new Error("scopes must be a string array");
        }
      } catch (error) {
        console.error(`[archive-reviews] invalid ${file.name}: ${error.message}`);
        process.exit(1);
      }
    }
  }
  const reportDir =
    isDeepening && options.cleanup ? path.join(finalDir, "reviews", round) : archiveDir;
  const metadataDir = isDeepening && options.cleanup ? finalDir : archiveDir;
  mkdirSync(reportDir, { recursive: true });
  mkdirSync(metadataDir, { recursive: true });
  const archived = [];
  for (const report of reports) {
    const source = readFileSync(path.join(options.dir, report.name));
    const dst = path.join(
      reportDir,
      isDeepening ? report.name.replace(/-report\.md$/, ".md") : report.name,
    );
    writeFileSync(dst, source, { flag: "wx" });
    if (!readFileSync(dst).equals(source)) {
      rmSync(finalDir, { recursive: true, force: true });
      console.error(`[archive-reviews] copy verification failed: ${report.name}`);
      process.exit(1);
    }
    archived.push(path.relative(metadataDir, dst));
  }
  const scopeFile = allowed ? "scope-manifest.json" : "scopes.json";
  writeFileSync(
    path.join(metadataDir, scopeFile),
    `${JSON.stringify({ scopes: [...new Set(reports.map((report) => report.scope))].sort() }, null, 2)}\n`,
    "utf8",
  );
  if (isDeepening && options.cleanup) {
    for (const file of inputs) {
      const dst = path.join(
        finalDir,
        file.name === "scopes.json" ? "scope-manifest.json" : file.name,
      );
      if (!existsSync(dst)) copyFileSync(path.join(progressDir, file.name), dst);
    }
    if (
      archived.some((file) => !existsSync(path.resolve(metadataDir, file))) ||
      !existsSync(progress)
    ) {
      rmSync(finalDir, { recursive: true, force: true });
      console.error(
        "[archive-reviews] incomplete settlement; the staging snapshot was not deleted.",
      );
      process.exit(1);
    }
  }
  console.log(
    `[archive-reviews] archived ${archived.length} reports to ${path.relative(ROOT, reportDir)}`,
  );
  for (const file of archived) console.log(`  ${file}`);
  if (options.cleanup) rmSync(options.dir, { recursive: true, force: true });
}

const isMain =
  Boolean(process.argv[1]) &&
  path.resolve(process.argv[1]).toLowerCase() === fileURLToPath(import.meta.url).toLowerCase();
if (isMain) main();
