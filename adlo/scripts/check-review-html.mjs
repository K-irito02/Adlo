#!/usr/bin/env node
/**
 * Review-report HTML gate: render a generated architecture-review report with
 * headless Edge/Chrome and verify every Mermaid block produced a real SVG.
 *
 * Usage (from the repo root):
 *   node adlo/scripts/check-review-html.mjs <report.html> [--screenshot <png>]
 *     [--browser <path>] [--budget-ms <ms>]
 *
 * The browser executable can also be overridden with ADL_PROBE_BROWSER.
 */
import { spawnSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import process from "node:process";
import { fileURLToPath, pathToFileURL } from "node:url";
import { resolveBrowserPath } from "./lib/browser-path.mjs";

const DEFAULT_BUDGET_MS = 30000;
const MAX_BUFFER = 64 * 1024 * 1024;

const USAGE =
  "usage: node scripts/check-review-html.mjs <report.html> [--screenshot <png>] [--browser <path>] [--budget-ms <ms>]";

function readOptionValue(argv, index, flag) {
  const value = argv[index + 1];
  if (!value || value.startsWith("-")) {
    throw new Error(`${flag} requires a value`);
  }
  return value;
}

export function parseArgs(argv) {
  const options = {
    reportPath: "",
    screenshot: "",
    browser: "",
    budgetMs: DEFAULT_BUDGET_MS,
    help: false,
  };
  const positional = [];
  for (let i = 0; i < argv.length; i += 1) {
    const arg = argv[i];
    if (arg === "--") {
      continue;
    }
    if (arg === "--help" || arg === "-h") {
      options.help = true;
    } else if (arg === "--screenshot") {
      options.screenshot = readOptionValue(argv, i, arg);
      i += 1;
    } else if (arg === "--browser") {
      options.browser = readOptionValue(argv, i, arg);
      i += 1;
    } else if (arg === "--budget-ms") {
      const raw = readOptionValue(argv, i, arg);
      const value = Number(raw);
      if (!Number.isInteger(value) || value <= 0) {
        throw new Error("--budget-ms must be a positive integer");
      }
      options.budgetMs = value;
      i += 1;
    } else if (arg.startsWith("--screenshot=")) {
      options.screenshot = arg.slice("--screenshot=".length);
    } else if (arg.startsWith("--browser=")) {
      options.browser = arg.slice("--browser=".length);
    } else if (arg.startsWith("--budget-ms=")) {
      const raw = arg.slice("--budget-ms=".length);
      const value = Number(raw);
      if (!Number.isInteger(value) || value <= 0) {
        throw new Error("--budget-ms must be a positive integer");
      }
      options.budgetMs = value;
    } else if (arg.startsWith("-")) {
      throw new Error(`unknown argument: ${arg}`);
    } else {
      positional.push(arg);
    }
  }
  if (positional.length > 1) {
    throw new Error(`unexpected extra arguments: ${positional.slice(1).join(" ")}`);
  }
  options.reportPath = positional[0] ?? "";
  return options;
}

function hasClassToken(attrs, token) {
  const match = /\bclass\s*=\s*(?:"([^"]*)"|'([^']*)'|([^\s>]+))/i.exec(attrs);
  const value = match?.[1] ?? match?.[2] ?? match?.[3] ?? "";
  return value.split(/\s+/).includes(token);
}

function isProcessed(attrs) {
  return /\bdata-processed\s*=\s*(?:"true"|'true'|true)/i.test(attrs);
}

function hasSvgAndViewBox(body) {
  if (!/<svg\b[^>]*>/i.test(body)) return false;
  return /<svg\b[^>]*\bviewBox\s*=\s*(?:"[^"]+"|'[^']+'|[^\s>]+)[^>]*>/i.test(body);
}

function hasNonEmptyGroup(body) {
  for (const match of body.matchAll(/<g\b[^>]*>([\s\S]*?)<\/g>/gi)) {
    if (match[1].trim().length > 0) return true;
  }
  return false;
}

function collectMermaidSvgIds(dom) {
  const ids = [];
  for (const match of dom.matchAll(/<svg\b([^>]*)>/gi)) {
    const idMatch = /\bid\s*=\s*(?:"([^"]+)"|'([^']+)'|([^\s>]+))/i.exec(match[1]);
    const id = idMatch?.[1] ?? idMatch?.[2] ?? idMatch?.[3] ?? "";
    if (id.startsWith("mermaid-")) ids.push(id);
  }
  return ids;
}

export function analyzeReviewDom(dom) {
  const text = String(dom);
  let mermaidTotal = 0;
  let processed = 0;
  let withSvg = 0;
  let withNodes = 0;
  for (const match of text.matchAll(/<pre\b([^>]*)>([\s\S]*?)<\/pre>/gi)) {
    const attrs = match[1];
    if (!hasClassToken(attrs, "mermaid")) continue;
    const body = match[2];
    mermaidTotal += 1;
    if (isProcessed(attrs)) processed += 1;
    if (hasSvgAndViewBox(body)) withSvg += 1;
    if (hasNonEmptyGroup(body)) withNodes += 1;
  }
  const svgIds = collectMermaidSvgIds(text);
  const duplicateIds = svgIds.length - new Set(svgIds).size;
  const emptyNodes = [...text.matchAll(/<g\b[^>]*>\s*<\/g>/gi)].length;
  const syntaxError = /Syntax error/i.test(text);

  const problems = [];
  if (mermaidTotal === 0) problems.push('no <pre class="mermaid"> blocks found');
  if (processed !== mermaidTotal) {
    problems.push(`processed ${processed}/${mermaidTotal} mermaid blocks`);
  }
  if (withSvg !== mermaidTotal) {
    problems.push(`svg/viewBox present in ${withSvg}/${mermaidTotal} mermaid blocks`);
  }
  if (withNodes !== mermaidTotal) {
    problems.push(`non-empty node groups present in ${withNodes}/${mermaidTotal} mermaid blocks`);
  }
  if (duplicateIds > 0) problems.push(`duplicate mermaid svg ids: ${duplicateIds}`);
  if (syntaxError) problems.push('DOM contains "Syntax error"');

  const stats = {
    mermaidTotal,
    processed,
    withSvg,
    withNodes,
    svgIds: svgIds.length,
    duplicateIds,
    emptyNodes,
    syntaxError,
    domBytes: Buffer.byteLength(text),
  };
  return { ...stats, ok: problems.length === 0, problems };
}

export function formatMetrics(result) {
  return (
    `[check-review-html] mermaidTotal=${result.mermaidTotal} processed=${result.processed} ` +
    `withSvg=${result.withSvg} withNodes=${result.withNodes} svgIds=${result.svgIds} ` +
    `duplicateIds=${result.duplicateIds} emptyNodes=${result.emptyNodes} ` +
    `syntaxError=${result.syntaxError} domBytes=${result.domBytes}`
  );
}

function runHeadless(browser, extraArgs, timeoutMs) {
  const profileDir = fs.mkdtempSync(path.join(os.tmpdir(), "adl-review-html-"));
  try {
    const result = spawnSync(
      browser,
      [
        "--headless=new",
        "--disable-gpu",
        "--no-first-run",
        `--user-data-dir=${profileDir}`,
        ...extraArgs,
      ],
      { encoding: "utf8", maxBuffer: MAX_BUFFER, windowsHide: true, timeout: timeoutMs },
    );
    if (result.error) {
      throw new Error(`browser failed: ${result.error.message}`);
    }
    if (result.status !== 0) {
      const stderr = (result.stderr || "").trim().slice(0, 400);
      throw new Error(`browser exited ${result.status}${stderr ? `: ${stderr}` : ""}`);
    }
    return result.stdout || "";
  } finally {
    try {
      fs.rmSync(profileDir, { recursive: true, force: true });
    } catch {
      // Profile cleanup is best-effort; the OS temp directory reclaims leftovers.
    }
  }
}

function renderDom(browser, reportPath, budgetMs) {
  const url = pathToFileURL(reportPath).href;
  return runHeadless(
    browser,
    [`--virtual-time-budget=${budgetMs}`, "--dump-dom", url],
    budgetMs + 30000,
  );
}

function captureScreenshot(browser, reportPath, screenshotPath, budgetMs) {
  const target = path.resolve(screenshotPath);
  fs.mkdirSync(path.dirname(target), { recursive: true });
  const url = pathToFileURL(reportPath).href;
  runHeadless(
    browser,
    [`--virtual-time-budget=${budgetMs}`, "--window-size=1400,2200", `--screenshot=${target}`, url],
    budgetMs + 30000,
  );
  if (!fs.existsSync(target)) {
    throw new Error(`screenshot was not written: ${target}`);
  }
  return target;
}

function main() {
  const options = parseArgs(process.argv.slice(2));
  if (options.help) {
    console.log(USAGE);
    return;
  }
  if (!options.reportPath) {
    console.error(USAGE);
    process.exit(1);
  }
  const reportPath = path.resolve(options.reportPath);
  if (!fs.existsSync(reportPath) || !fs.statSync(reportPath).isFile()) {
    throw new Error(`report not found: ${reportPath}`);
  }
  const browser = options.browser ? path.resolve(options.browser) : resolveBrowserPath();
  if (!browser || !fs.existsSync(browser)) {
    console.error(
      "[check-review-html] no Edge/Chrome found. Pass --browser <path> or set ADL_PROBE_BROWSER.",
    );
    process.exit(2);
  }
  const dom = renderDom(browser, reportPath, options.budgetMs);
  const result = analyzeReviewDom(dom);
  console.log(formatMetrics(result));
  if (options.screenshot) {
    const screenshot = captureScreenshot(browser, reportPath, options.screenshot, options.budgetMs);
    console.log(`[check-review-html] screenshot=${screenshot}`);
  }
  if (!result.ok) {
    for (const problem of result.problems) {
      console.error(`[check-review-html] - ${problem}`);
    }
    console.error(`[check-review-html] FAILED (${result.problems.length} problem(s))`);
    process.exit(1);
  }
  console.log("[check-review-html] OK");
}

const isMain =
  process.argv[1] && path.resolve(process.argv[1]) === path.resolve(fileURLToPath(import.meta.url));
if (isMain) {
  try {
    main();
  } catch (error) {
    console.error(`[check-review-html] ${error instanceof Error ? error.message : String(error)}`);
    process.exit(1);
  }
}
