#!/usr/bin/env node
/**
 * 把 `.review-diffs` 中每个 scope 的最终 R1/R2 报告归档到
 * `<progress 所在目录>/reviews/<progress-stem>/`（进度文件位于
 * `docs/root-cause-to-close/<YYYY-MM>/` 或 `docs/architecture/deepening/<YYYY-MM>/`）。
 *
 * 只复制报告，不复制 diff；同名覆盖，只保留最新 rev。P6 删除快照前运行，
 * 再由 `check-review-gate.mjs --phase p6` 校验归档完整。
 *
 * 用法：
 *   node adlo/scripts/archive-review-reports.mjs [--dir .review-diffs] [--progress <file>] [--cleanup]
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
  evaluateArchiveGate,
  filterEntriesByManifestScopes,
  findLatestProgressFile,
  latestR1Reports,
  latestR2Reports,
} from "./check-review-gate.mjs";
import { validateReportFile } from "./review-report.mjs";

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..", "..");

function parseArgs(argv) {
  const options = { dir: path.join(ROOT, ".review-diffs"), progress: null, cleanup: false };
  for (let i = 0; i < argv.length; i += 1) {
    const arg = argv[i];
    if (arg === "--dir") {
      options.dir = path.resolve(argv[i + 1] ?? "");
      i += 1;
    } else if (arg === "--progress") {
      options.progress = path.resolve(argv[i + 1] ?? "");
      i += 1;
    } else if (arg === "--cleanup") {
      options.cleanup = true;
    } else if (arg === "--help" || arg === "-h") {
      console.log(
        "usage: node scripts/archive-review-reports.mjs [--dir .review-diffs] [--progress <file>] [--cleanup]",
      );
      process.exit(0);
    } else {
      throw new Error(`unknown argument: ${arg}`);
    }
  }
  return options;
}

function readReportEntries(dir) {
  if (!existsSync(dir)) return [];
  return readdirSync(dir)
    .filter((name) => /-r[12]-rev\d+-report\.md$/.test(name))
    .map((name) => ({ name, text: readFileSync(path.join(dir, name), "utf8") }));
}

function main() {
  let options;
  try {
    options = parseArgs(process.argv.slice(2));
  } catch (error) {
    console.error(`[archive-reviews] ${String(error)}`);
    console.error(
      "usage: node scripts/archive-review-reports.mjs [--dir .review-diffs] [--progress <file>] [--cleanup]",
    );
    process.exit(1);
  }

  const progress = options.progress ?? findLatestProgressFile(ROOT);
  if (!progress || !existsSync(progress)) {
    console.error("[archive-reviews] progress file not found; pass --progress <file>.");
    process.exit(1);
  }
  if (!existsSync(options.dir)) {
    console.error(`[archive-reviews] review dir not found: ${options.dir}`);
    process.exit(1);
  }

  // 只归档当前 manifest 声明的 scope：`.review-diffs` 里可能残留上次会话的报告
  // （P6 前失败时目录不会被删），按目录全量归档会把别的会话报告混进本次记录。
  const entries = filterEntriesByManifestScopes(readReportEntries(options.dir), options.dir);
  const reports = [...latestR1Reports(entries), ...latestR2Reports(entries)];
  if (reports.length === 0) {
    console.error(`[archive-reviews] no final R1/R2 reports found in ${options.dir}`);
    process.exit(1);
  }

  const archiveDir = path.join(path.dirname(progress), "reviews", path.basename(progress, ".md"));

  // 先全量校验，再落盘：拷贝后才发现格式错误会留下半套归档，且被门控当成
  // 「已归档」放行（2026-12-09 实测）。
  const invalid = [];
  for (const report of reports) {
    const result = validateReportFile(path.join(options.dir, report.name));
    if (!result.ok) {
      invalid.push({ name: report.name, errors: result.errors });
    }
  }
  if (invalid.length > 0) {
    console.error("[archive-reviews] report structure invalid; nothing copied.");
    for (const { name, errors } of invalid) {
      console.error(`- ${name}`);
      for (const err of errors) console.error(`  ${err}`);
    }
    process.exit(1);
  }

  mkdirSync(archiveDir, { recursive: true });

  const archived = [];
  for (const report of reports) {
    const src = path.join(options.dir, report.name);
    const dst = path.join(archiveDir, report.name);
    copyFileSync(src, dst);
    archived.push({ name: report.name, dst });
  }

  // 归档目录的 scope 清单：快照删掉后 P6 门控靠它忽略历史残留报告。
  const archivedScopes = [...new Set(reports.map((report) => report.scope))].sort();
  writeFileSync(
    path.join(archiveDir, "scopes.json"),
    `${JSON.stringify({ scopes: archivedScopes }, null, 2)}\n`,
    "utf8",
  );

  const gate = evaluateArchiveGate(entries, readReportEntries(archiveDir));
  if (!gate.ok) {
    console.error("[archive-reviews] archive verification failed; snapshots NOT deleted.");
    for (const name of gate.missing) console.error(`  missing from archive: ${name}`);
    process.exit(1);
  }

  console.log(
    `[archive-reviews] archived ${archived.length} reports to ${path.relative(ROOT, archiveDir)}`,
  );
  for (const report of archived) {
    console.log(`  ${report.name}`);
  }

  if (options.cleanup) {
    rmSync(options.dir, { recursive: true, force: true });
    if (existsSync(options.dir)) {
      // Windows 偶发句柄延迟释放：重试一次，仍残留则显式失败而不是打印已清理。
      rmSync(options.dir, { recursive: true, force: true });
    }
    if (existsSync(options.dir)) {
      console.error(
        `[archive-reviews] failed to remove ${path.relative(ROOT, options.dir)}; residual files remain`,
      );
      process.exit(1);
    }
    console.log(
      `[archive-reviews] cleaned ${path.relative(ROOT, options.dir)} (directory removed)`,
    );
  } else {
    console.log(
      "[archive-reviews] snapshots kept; rerun with --cleanup after confirming archive, or delete .review-diffs manually.",
    );
  }
}

const isMain =
  Boolean(process.argv[1]) &&
  path.resolve(process.argv[1]).toLowerCase() === fileURLToPath(import.meta.url).toLowerCase();

if (isMain) {
  main();
}
