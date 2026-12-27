#!/usr/bin/env node
/**
 * Review-report HTML gate: render a generated architecture-review report with
 * headless Edge/Chrome and verify that
 *   1. every Mermaid block produced a real SVG,
 *   2. every diagram frame has the required zoom/pan/lightbox hooks and works
 *      (in-place wheel zoom + drag pan + double-click/button fit, open button or
 *      Enter -> lightbox, lightbox wheel zoom + drag pan + fit + close), and
 *   3. the toolbar open button shares the same styling as the fit button, and the
 *      lightbox header keeps its hint + close button right-aligned at the far
 *      right (so the title wrapper grows instead of leaving them mid-header).
 *
 * Usage (from the repo root):
 *   node adlo/scripts/check-review-html.mjs <report.html> [--screenshot <png>]
 *     [--browser <path>] [--budget-ms <ms>]
 *
 * The browser executable can also be overridden with ADL_PROBE_BROWSER.
 */
import { spawn, spawnSync } from "node:child_process";
import fs from "node:fs";
import net from "node:net";
import os from "node:os";
import path from "node:path";
import process from "node:process";
import { fileURLToPath, pathToFileURL } from "node:url";
import { resolveBrowserPath } from "./lib/browser-path.mjs";
import { connectCdp, evaluate } from "./lib/cdp-client.mjs";

const DEFAULT_BUDGET_MS = 30000;
const MAX_BUFFER = 64 * 1024 * 1024;

const USAGE = `usage: node scripts/check-review-html.mjs [<report.html> ...] [--all] [--screenshot <png>] [--browser <path>] [--budget-ms <ms>]
  --all: check the checked-in architecture-review.html reports in the architecture review archive`;

function delay(ms) {
  return new Promise((resolve) => {
    setTimeout(resolve, ms);
  });
}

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
    reports: [],
    all: false,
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
    } else if (arg === "--all") {
      options.all = true;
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
  options.reports = positional;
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

function escapeRegExp(value) {
  return String(value).replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
}

function stripNonMarkup(html) {
  return String(html)
    .replace(/<script\b[^>]*>[\s\S]*?<\/script>/gi, "")
    .replace(/<style\b[^>]*>[\s\S]*?<\/style>/gi, "");
}

function collectTags(markup) {
  return Array.from(markup.matchAll(/<[a-zA-Z][^>]*>/g), (match) => match[0]);
}

function countElementsWithAttr(tags, name) {
  const pattern = new RegExp(`\\s${escapeRegExp(name)}(?=[\\s=/>])`);
  return tags.filter((tag) => pattern.test(tag)).length;
}

function countElementsWithAttrValue(tags, name, value) {
  const pattern = new RegExp(`\\s${escapeRegExp(name)}\\s*=\\s*["']${escapeRegExp(value)}["']`);
  return tags.filter((tag) => pattern.test(tag)).length;
}

function analyzeInteractiveStructure(markup) {
  const tags = collectTags(markup);
  const diagramFrames = countElementsWithAttr(tags, "data-diagram-frame");
  const readyFrames = countElementsWithAttrValue(tags, "data-diagram-ready", "true");
  const diagramStages = countElementsWithAttr(tags, "data-diagram-stage");
  const diagramControls = countElementsWithAttr(tags, "data-diagram-controls");
  const diagramPct = countElementsWithAttr(tags, "data-diagram-pct");
  const diagramOpenButtons = countElementsWithAttr(tags, "data-diagram-open");
  const diagramZoomIn = countElementsWithAttrValue(tags, "data-diagram-action", "zoom-in");
  const diagramZoomOut = countElementsWithAttrValue(tags, "data-diagram-action", "zoom-out");
  const diagramFit = countElementsWithAttrValue(tags, "data-diagram-action", "fit");
  const lightboxElements = countElementsWithAttr(tags, "data-diagram-lightbox");
  const lightboxStages = countElementsWithAttr(tags, "data-lightbox-stage");
  const lightboxTitles = countElementsWithAttr(tags, "data-diagram-lightbox-title");
  const lightboxClose = countElementsWithAttr(tags, "data-diagram-close");
  const lightboxPct = countElementsWithAttr(tags, "data-lightbox-pct");
  const lightboxZoomIn = countElementsWithAttrValue(tags, "data-lightbox-action", "zoom-in");
  const lightboxZoomOut = countElementsWithAttrValue(tags, "data-lightbox-action", "zoom-out");
  const lightboxFit = countElementsWithAttrValue(tags, "data-lightbox-action", "fit");
  const hasLightbox = lightboxElements > 0;
  return {
    diagramFrames,
    readyFrames,
    diagramStages,
    diagramControls,
    diagramPct,
    diagramOpenButtons,
    diagramZoomIn,
    diagramZoomOut,
    diagramFit,
    hasLightbox,
    lightboxStages,
    lightboxTitles,
    lightboxClose,
    lightboxPct,
    lightboxZoomIn,
    lightboxZoomOut,
    lightboxFit,
  };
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

  const interactive = analyzeInteractiveStructure(stripNonMarkup(text));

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

  if (mermaidTotal > 0) {
    if (interactive.diagramFrames !== mermaidTotal) {
      problems.push(
        `interactive diagram frames ${interactive.diagramFrames}/${mermaidTotal} (wrap every mermaid block in data-diagram-frame)`,
      );
    }
    if (interactive.diagramStages !== mermaidTotal) {
      problems.push(`diagram stages ${interactive.diagramStages}/${mermaidTotal}`);
    }
    if (interactive.diagramControls !== mermaidTotal) {
      problems.push(`diagram controls ${interactive.diagramControls}/${mermaidTotal}`);
    }
    if (interactive.diagramPct < mermaidTotal) {
      problems.push(`diagram percent readouts ${interactive.diagramPct}/${mermaidTotal}`);
    }
    if (interactive.diagramOpenButtons < mermaidTotal) {
      problems.push(`diagram open buttons ${interactive.diagramOpenButtons}/${mermaidTotal}`);
    }
    if (
      interactive.diagramZoomIn < mermaidTotal ||
      interactive.diagramZoomOut < mermaidTotal ||
      interactive.diagramFit < mermaidTotal
    ) {
      problems.push(
        `diagram zoom/fit controls zoom-in=${interactive.diagramZoomIn} zoom-out=${interactive.diagramZoomOut} fit=${interactive.diagramFit}/${mermaidTotal}`,
      );
    }
    if (interactive.readyFrames !== mermaidTotal) {
      problems.push(`interactive diagrams ready ${interactive.readyFrames}/${mermaidTotal}`);
    }
    if (
      !interactive.hasLightbox ||
      interactive.lightboxStages !== 1 ||
      interactive.lightboxTitles < 1 ||
      interactive.lightboxClose < 1
    ) {
      problems.push(
        `lightbox missing or incomplete (lightbox=${interactive.hasLightbox ? 1 : 0} stage=${interactive.lightboxStages} title=${interactive.lightboxTitles} close=${interactive.lightboxClose})`,
      );
    }
    if (
      interactive.lightboxPct < 1 ||
      interactive.lightboxZoomIn < 1 ||
      interactive.lightboxZoomOut < 1 ||
      interactive.lightboxFit < 1
    ) {
      problems.push(
        `lightbox zoom/fit controls pct=${interactive.lightboxPct} zoom-in=${interactive.lightboxZoomIn} zoom-out=${interactive.lightboxZoomOut} fit=${interactive.lightboxFit}`,
      );
    }
  }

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
    ...interactive,
  };
  return { ...stats, ok: problems.length === 0, problems };
}

export function formatMetrics(result) {
  return (
    `[check-review-html] mermaidTotal=${result.mermaidTotal} processed=${result.processed} ` +
    `withSvg=${result.withSvg} withNodes=${result.withNodes} svgIds=${result.svgIds} ` +
    `duplicateIds=${result.duplicateIds} emptyNodes=${result.emptyNodes} ` +
    `syntaxError=${result.syntaxError} domBytes=${result.domBytes} ` +
    `frames=${result.diagramFrames} ready=${result.readyFrames} lightbox=${result.hasLightbox ? "yes" : "no"}`
  );
}

export function formatInteractiveMetrics(result) {
  const problems = result.problems.length;
  return `[check-review-html] interactive frames=${result.frames} status=${result.ok ? "OK" : "FAILED"}${problems ? ` problems=${problems}` : ""}`;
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

function getFreePort() {
  return new Promise((resolve, reject) => {
    const server = net.createServer();
    server.once("error", reject);
    server.listen(0, "127.0.0.1", () => {
      const address = server.address();
      const port = typeof address === "object" && address ? address.port : 0;
      server.close(() => {
        if (port > 0) resolve(port);
        else reject(new Error("could not allocate a local debugging port"));
      });
    });
  });
}

async function waitForPageTarget(port, timeoutMs) {
  const deadline = Date.now() + timeoutMs;
  let lastError = "";
  while (Date.now() < deadline) {
    try {
      const response = await fetch(`http://127.0.0.1:${port}/json/list`);
      const targets = await response.json();
      const page = targets.find((target) => target.type === "page");
      if (page && page.webSocketDebuggerUrl) return page;
    } catch (error) {
      lastError = error instanceof Error ? error.message : String(error);
    }
    await delay(150);
  }
  throw new Error(
    `browser debugging target not ready within ${timeoutMs}ms${lastError ? ` (${lastError})` : ""}`,
  );
}

async function waitForInteractiveReady(client, budgetMs) {
  const deadline = Date.now() + budgetMs;
  let lastError = "";
  while (Date.now() < deadline) {
    try {
      const state = await evaluate(
        client,
        `(() => ({
          readyState: document.readyState,
          frames: document.querySelectorAll("[data-diagram-frame]").length,
          readyFrames: document.querySelectorAll('[data-diagram-frame][data-diagram-ready="true"]').length,
          svgs: document.querySelectorAll("pre.mermaid svg").length,
        }))()`,
      );
      if (
        state &&
        state.readyState === "complete" &&
        state.frames > 0 &&
        state.readyFrames === state.frames &&
        state.svgs >= state.readyFrames
      ) {
        return state;
      }
    } catch (error) {
      lastError = error instanceof Error ? error.message : String(error);
    }
    await delay(150);
  }
  throw new Error(
    `page did not become interactive within ${budgetMs}ms${lastError ? ` (${lastError})` : ""}`,
  );
}

const INTERACTION_PROBE = `(async () => {
  const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
  const waitFor = async (predicate, ms = 900) => {
    const start = performance.now();
    while (performance.now() - start < ms) {
      if (predicate()) return true;
      await sleep(20);
    }
    return Boolean(predicate());
  };
  const problems = [];
  const frames = Array.from(document.querySelectorAll("[data-diagram-frame]"));
  const lightbox = document.querySelector("[data-diagram-lightbox]");
  const readMatrix = (el) => {
    const raw = getComputedStyle(el).transform;
    const matrix = new DOMMatrixReadOnly(raw && raw !== "none" ? raw : undefined);
    return { scale: matrix.a, tx: matrix.e, ty: matrix.f };
  };
  const near = (a, b, eps = 1) => Math.abs(a - b) <= eps;
  const firePointer = (target, type, x, y, buttons) => {
    target.dispatchEvent(
      new PointerEvent(type, {
        bubbles: true,
        cancelable: true,
        composed: true,
        pointerId: 7,
        pointerType: "mouse",
        isPrimary: true,
        button: 0,
        buttons,
        clientX: x,
        clientY: y,
      }),
    );
  };
  const drag = async (stage, dx, dy) => {
    const rect = stage.getBoundingClientRect();
    const x = rect.left + rect.width / 2;
    const y = rect.top + rect.height / 2;
    firePointer(stage, "pointerdown", x, y, 1);
    firePointer(stage, "pointermove", x + dx, y + dy, 1);
    firePointer(stage, "pointerup", x + dx, y + dy, 0);
    await sleep(25);
  };
  const fireWheel = (stage) => {
    const rect = stage.getBoundingClientRect();
    const x = rect.left + rect.width / 2;
    const y = rect.top + rect.height / 2;
    return stage.dispatchEvent(
      new WheelEvent("wheel", {
        bubbles: true,
        cancelable: true,
        clientX: x,
        clientY: y,
        deltaX: 0,
        deltaY: -120,
        deltaMode: 0,
      }),
    );
  };
  const pressEscape = () => {
    window.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", code: "Escape", bubbles: true, cancelable: true }));
  };
  if (!lightbox) problems.push("lightbox element missing");
  if (frames.length === 0) problems.push("no [data-diagram-frame] elements");
  let lightboxChecked = false;
  for (let index = 0; index < frames.length; index += 1) {
    const frame = frames[index];
    const stage = frame.querySelector("[data-diagram-stage]");
    const svg = stage && stage.querySelector("svg");
    const fitButton = frame.querySelector('[data-diagram-action="fit"]');
    const zoomInButton = frame.querySelector('[data-diagram-action="zoom-in"]');
    const zoomOutButton = frame.querySelector('[data-diagram-action="zoom-out"]');
    const openButton = frame.querySelector("[data-diagram-open]");
    const tag = "frame#" + (index + 1);
    if (!stage || !svg) {
      problems.push(tag + ": stage or rendered svg missing");
      continue;
    }
    if (!fitButton || !zoomInButton || !zoomOutButton || !openButton) {
      problems.push(tag + ": zoom/fit/open controls missing");
      continue;
    }
    if (frame.getAttribute("data-diagram-ready") !== "true") {
      problems.push(tag + ": not marked data-diagram-ready");
    }
    const openStyle = getComputedStyle(openButton);
    const fitStyle = getComputedStyle(fitButton);
    for (const prop of [
      "color",
      "backgroundColor",
      "borderTopColor",
      "borderRightColor",
      "borderBottomColor",
      "borderLeftColor",
      "borderTopWidth",
      "borderTopStyle",
      "borderRadius",
      "fontWeight",
    ]) {
      if (openStyle[prop] !== fitStyle[prop]) {
        problems.push(
          tag +
            ": open button style differs from fit (" +
            prop +
            ": " +
            openStyle[prop] +
            " vs " +
            fitStyle[prop] +
            ")",
        );
      }
    }
    const fit = readMatrix(svg);
    const wheelAccepted = fireWheel(stage);
    await sleep(25);
    const zoomed = readMatrix(svg);
    if (wheelAccepted) problems.push(tag + ": wheel over diagram did not preventDefault");
    if (!(zoomed.scale > fit.scale + 0.001)) {
      problems.push(
        tag + ": wheel did not zoom in (" + fit.scale.toFixed(3) + " -> " + zoomed.scale.toFixed(3) + ")",
      );
    }
    await drag(stage, 48, 28);
    const panned = readMatrix(svg);
    if (!(Math.abs(panned.tx - zoomed.tx) > 2 || Math.abs(panned.ty - zoomed.ty) > 2)) {
      problems.push(tag + ": drag did not pan");
    }
    if (!near(panned.scale, zoomed.scale, 0.01)) {
      problems.push(tag + ": drag changed scale unexpectedly");
    }
    stage.dispatchEvent(new MouseEvent("dblclick", { bubbles: true, cancelable: true }));
    await sleep(25);
    const resetByDoubleClick = readMatrix(svg);
    if (
      !near(resetByDoubleClick.scale, fit.scale, 0.01) ||
      !near(resetByDoubleClick.tx, fit.tx) ||
      !near(resetByDoubleClick.ty, fit.ty)
    ) {
      problems.push(tag + ": double-click did not restore initial view");
    }
    zoomInButton.click();
    await sleep(25);
    const zoomedIn = readMatrix(svg);
    if (!(zoomedIn.scale > resetByDoubleClick.scale + 0.001)) {
      problems.push(tag + ": zoom-in button did not zoom in");
    }
    zoomOutButton.click();
    await sleep(25);
    const zoomedOut = readMatrix(svg);
    if (!(zoomedOut.scale < zoomedIn.scale - 0.001)) {
      problems.push(tag + ": zoom-out button did not zoom out");
    }
    fitButton.click();
    await sleep(25);
    const refit = readMatrix(svg);
    if (!near(refit.scale, fit.scale, 0.01) || !near(refit.tx, fit.tx) || !near(refit.ty, fit.ty)) {
      problems.push(tag + ": fit button did not restore initial view");
    }

    openButton.click();
    const opened = await waitFor(
      () => lightbox && lightbox.hidden === false && lightbox.querySelector("[data-lightbox-stage] svg"),
    );
    const lbStage = lightbox && lightbox.querySelector("[data-lightbox-stage]");
    const lbSvg = lbStage && lbStage.querySelector("svg");
    if (!opened || !lbSvg) {
      problems.push(tag + ": open button did not open lightbox with svg");
      if (lightbox && lightbox.hidden === false) pressEscape();
      continue;
    }
    const ids = Array.from(document.querySelectorAll("[id]")).map((el) => el.id);
    const duplicates = ids.length - new Set(ids).size;
    if (duplicates > 0) {
      problems.push(tag + ": duplicate DOM ids after opening lightbox (" + duplicates + ")");
    }
    if (!frame.querySelector("[data-diagram-stage] svg")) {
      problems.push(tag + ": original svg moved out of its frame");
    }
    if (!lightboxChecked) {
      lightboxChecked = true;
      await waitFor(() => Boolean(lbSvg.style.transform));
      const header = lightbox.querySelector(".diagram-lightbox-head");
      const closeButton = lightbox.querySelector("[data-diagram-close]");
      const hint = lightbox.querySelector(".diagram-hint");
      if (!header || !closeButton) {
        problems.push("lightbox: header or close button missing");
      } else {
        const headerRect = header.getBoundingClientRect();
        const closeRect = closeButton.getBoundingClientRect();
        if (headerRect.width > 0 && headerRect.right - closeRect.right > 24) {
          problems.push("lightbox: close button is not right-aligned in header");
        }
        if (hint && hint.offsetParent !== null) {
          const hintRect = hint.getBoundingClientRect();
          if (hintRect.left <= 0 || closeRect.left - hintRect.right > 24) {
            problems.push("lightbox: hint is not right-aligned before the close button");
          }
          const titleWrap = lightbox.querySelector("[data-diagram-lightbox-title]")?.parentElement;
          if (titleWrap && titleWrap.getBoundingClientRect().right > hintRect.left + 2) {
            problems.push("lightbox header: title overlaps hint");
          }
        }
      }
      const lbFit = readMatrix(lbSvg);
      const lbWheelAccepted = fireWheel(lbStage);
      await sleep(25);
      const lbZoomed = readMatrix(lbSvg);
      if (lbWheelAccepted) problems.push("lightbox: wheel did not preventDefault");
      if (!(lbZoomed.scale > lbFit.scale + 0.001)) problems.push("lightbox: wheel did not zoom");
      await drag(lbStage, 40, -24);
      const lbPanned = readMatrix(lbSvg);
      if (!(Math.abs(lbPanned.tx - lbZoomed.tx) > 2 || Math.abs(lbPanned.ty - lbZoomed.ty) > 2)) {
        problems.push("lightbox: drag did not pan");
      }
      lbStage.dispatchEvent(new MouseEvent("dblclick", { bubbles: true, cancelable: true }));
      await sleep(25);
      const lbReset = readMatrix(lbSvg);
      if (
        !near(lbReset.scale, lbFit.scale, 0.01) ||
        !near(lbReset.tx, lbFit.tx) ||
        !near(lbReset.ty, lbFit.ty)
      ) {
        problems.push("lightbox: double-click did not restore initial view");
      }
      const lbWheelAgain = fireWheel(lbStage);
      await sleep(25);
      if (lbWheelAgain) problems.push("lightbox: second wheel did not preventDefault");
      const lbZoomAgain = readMatrix(lbSvg);
      if (!(lbZoomAgain.scale > lbFit.scale + 0.001)) {
        problems.push("lightbox: second wheel did not zoom");
      }
      const lbFitButton = lightbox.querySelector('[data-lightbox-action="fit"]');
      if (!lbFitButton) {
        problems.push("lightbox: fit button missing");
      } else {
        lbFitButton.click();
        await sleep(25);
        const lbRefit = readMatrix(lbSvg);
        if (
          !near(lbRefit.scale, lbFit.scale, 0.01) ||
          !near(lbRefit.tx, lbFit.tx) ||
          !near(lbRefit.ty, lbFit.ty)
        ) {
          problems.push("lightbox: fit button did not restore initial view");
        }
      }
      pressEscape();
      if (!(await waitFor(() => lightbox.hidden === true))) {
        problems.push("lightbox: Escape did not close lightbox");
        const closeBtn = lightbox.querySelector("[data-diagram-close]");
        if (closeBtn) closeBtn.click();
        await waitFor(() => lightbox.hidden === true);
      }
    } else {
      const closeButton = lightbox.querySelector("[data-diagram-close]");
      if (!closeButton) {
        problems.push("lightbox: close button missing");
        pressEscape();
      } else {
        closeButton.click();
      }
      if (!(await waitFor(() => lightbox.hidden === true))) {
        problems.push(tag + ": lightbox did not close via close button");
      }
    }
  }
  if (frames.length > 0 && lightbox) {
    const firstStage = frames[0].querySelector("[data-diagram-stage]");
    if (firstStage) {
      firstStage.dispatchEvent(
        new KeyboardEvent("keydown", { key: "Enter", code: "Enter", bubbles: true, cancelable: true }),
      );
      const opened = await waitFor(
        () => lightbox.hidden === false && lightbox.querySelector("[data-lightbox-stage] svg"),
      );
      if (!opened) {
        problems.push("Enter on diagram canvas did not open lightbox");
      } else {
        const closeButton = lightbox.querySelector("[data-diagram-close]");
        if (closeButton) closeButton.click();
        else pressEscape();
        if (!(await waitFor(() => lightbox.hidden === true))) {
          problems.push("lightbox did not close via close button");
        }
      }
    }
  }
  return { ok: problems.length === 0, frames: frames.length, problems };
})()`;

async function runInteractiveCheck(browser, reportPath, budgetMs) {
  const profileDir = fs.mkdtempSync(path.join(os.tmpdir(), "adl-review-interactive-"));
  let child = null;
  let client = null;
  try {
    const port = await getFreePort();
    const url = pathToFileURL(reportPath).href;
    child = spawn(
      browser,
      [
        "--headless=new",
        "--disable-gpu",
        "--no-first-run",
        "--disable-extensions",
        `--user-data-dir=${profileDir}`,
        `--remote-debugging-port=${port}`,
        "--window-size=1440,1000",
        url,
      ],
      { stdio: "ignore", windowsHide: true },
    );
    const target = await waitForPageTarget(port, budgetMs);
    client = await connectCdp(target.webSocketDebuggerUrl, {
      requestTimeout: Math.max(budgetMs, 30000),
    });
    await waitForInteractiveReady(client, budgetMs);
    const result = await evaluate(client, INTERACTION_PROBE);
    if (!result || typeof result !== "object") {
      throw new Error("interaction probe returned no result");
    }
    const problems = Array.isArray(result.problems) ? result.problems.map(String) : [];
    return {
      ok: result.ok === true && problems.length === 0,
      frames: Number(result.frames) || 0,
      problems,
    };
  } catch (error) {
    return {
      ok: false,
      frames: 0,
      problems: [
        `interactive check failed: ${error instanceof Error ? error.message : String(error)}`,
      ],
    };
  } finally {
    try {
      client?.close();
    } catch {
      // closing the socket is best-effort
    }
    if (child && child.exitCode === null) {
      try {
        child.kill();
      } catch {
        // best-effort cleanup
      }
      await Promise.race([
        new Promise((resolve) => {
          child.once("exit", resolve);
        }),
        delay(1500),
      ]);
    }
    try {
      fs.rmSync(profileDir, { recursive: true, force: true, maxRetries: 5, retryDelay: 100 });
    } catch {
      // Profile cleanup is best-effort; the OS temp directory reclaims leftovers.
    }
  }
}

function discoverReports() {
  const repoRoot = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "../..");
  const archived = path.join(repoRoot, "docs", "architecture", "reviews");
  const files = [];
  for (const entry of fs.readdirSync(archived, { withFileTypes: true })) {
    const candidate = path.join(archived, entry.name, "architecture-review.html");
    if (entry.isDirectory() && fs.existsSync(candidate)) files.push(candidate);
  }
  return files.sort();
}

async function main() {
  const options = parseArgs(process.argv.slice(2));
  if (options.help) {
    console.log(USAGE);
    return;
  }
  const inputs = options.reports.length ? options.reports : options.all ? discoverReports() : [];
  if (!inputs.length) {
    console.error(USAGE);
    process.exit(1);
  }
  if (options.screenshot && inputs.length !== 1) {
    throw new Error("--screenshot requires exactly one report");
  }
  const reportPaths = inputs.map((report) => path.resolve(report));
  for (const report of reportPaths) {
    if (!fs.existsSync(report) || !fs.statSync(report).isFile()) {
      throw new Error(`report not found: ${report}`);
    }
  }
  const browser = options.browser ? path.resolve(options.browser) : resolveBrowserPath();
  if (!browser || !fs.existsSync(browser)) {
    console.error(
      "[check-review-html] no Edge/Chrome found. Pass --browser <path> or set ADL_PROBE_BROWSER.",
    );
    process.exit(2);
  }
  let failures = 0;
  for (const reportPath of reportPaths) {
    console.log(`[check-review-html] ${path.relative(process.cwd(), reportPath)}`);
    const dom = renderDom(browser, reportPath, options.budgetMs);
    const result = analyzeReviewDom(dom);
    console.log(formatMetrics(result));
    let interactive = null;
    if (result.ok) {
      interactive = await runInteractiveCheck(browser, reportPath, options.budgetMs);
      console.log(formatInteractiveMetrics(interactive));
    }
    if (options.screenshot) {
      const screenshot = captureScreenshot(
        browser,
        reportPath,
        options.screenshot,
        options.budgetMs,
      );
      console.log(`[check-review-html] screenshot=${screenshot}`);
    }
    const problems = [...result.problems, ...(interactive ? interactive.problems : [])];
    if (!result.ok || (interactive && !interactive.ok)) {
      failures += 1;
      for (const problem of problems) console.error(`[check-review-html] - ${problem}`);
      console.error(`[check-review-html] FAILED (${problems.length} problem(s))`);
    }
  }
  if (failures) process.exit(1);
  console.log("[check-review-html] OK");
}

const isMain =
  process.argv[1] && path.resolve(process.argv[1]) === path.resolve(fileURLToPath(import.meta.url));
if (isMain) {
  main().catch((error) => {
    console.error(`[check-review-html] ${error instanceof Error ? error.message : String(error)}`);
    process.exit(1);
  });
}
