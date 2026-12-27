import assert from "node:assert/strict";
import { test } from "node:test";
import {
  analyzeReviewDom,
  formatInteractiveMetrics,
  formatMetrics,
  parseArgs,
} from "./check-review-html.mjs";

function mermaidBlock(attrs, body) {
  return `<pre class="mermaid"${attrs}>${body}</pre>`;
}

function validSvg(id) {
  return `<svg id="${id}" viewBox="0 0 10 10"><g><rect /></g></svg>`;
}

const LIGHTBOX_MARKUP = `<div data-diagram-lightbox hidden>
  <h2 data-diagram-lightbox-title>—</h2>
  <button data-diagram-close>×</button>
  <div data-lightbox-stage></div>
  <button data-lightbox-action="zoom-out">−</button>
  <span data-lightbox-pct>100%</span>
  <button data-lightbox-action="zoom-in">+</button>
  <button data-lightbox-action="fit">适应</button>
  <button data-lightbox-action="actual">100%</button>
</div>`;

function interactiveFrame(inner, { ready = true, controls = true } = {}) {
  return `<div class="diagram-shell" data-diagram-frame${ready ? ' data-diagram-ready="true"' : ""}>
    <p><span class="diagram-title">before</span></p>
    <div class="diagram-viewport">
      <div class="diagram-stage" data-diagram-stage tabindex="0" role="group">${inner}</div>
      ${
        controls
          ? `<div class="diagram-controls" data-diagram-controls role="toolbar">
        <button data-diagram-action="zoom-out">−</button>
        <span data-diagram-pct>100%</span>
        <button data-diagram-action="zoom-in">+</button>
        <button data-diagram-action="fit">适应</button>
        <button data-diagram-open>放大</button>
      </div>`
          : ""
      }
    </div>
  </div>`;
}

function reviewDom(frames, { lightbox = true } = {}) {
  return `<html><body>${frames}${lightbox ? LIGHTBOX_MARKUP : ""}</body></html>`;
}

test("parseArgs reads the report path and optional flags", () => {
  assert.deepEqual(parseArgs(["report.html"]), {
    reportPath: "report.html",
    reports: ["report.html"],
    all: false,
    screenshot: "",
    browser: "",
    budgetMs: 30000,
    help: false,
  });
  assert.deepEqual(
    parseArgs([
      "report.html",
      "--screenshot",
      "shot.png",
      "--browser",
      "chrome.exe",
      "--budget-ms",
      "25000",
    ]),
    {
      reportPath: "report.html",
      reports: ["report.html"],
      all: false,
      screenshot: "shot.png",
      browser: "chrome.exe",
      budgetMs: 25000,
      help: false,
    },
  );
  assert.equal(parseArgs(["report.html", "--budget-ms=12000"]).budgetMs, 12000);
  assert.throws(() => parseArgs(["report.html", "--budget-ms", "0"]), /--budget-ms/);
  assert.throws(() => parseArgs(["report.html", "--unknown"]), /unknown argument/);
  assert.deepEqual(parseArgs(["a.html", "b.html"]).reports, ["a.html", "b.html"]);
  assert.equal(parseArgs(["--all"]).all, true);
});

test("analyzeReviewDom accepts rendered Mermaid blocks wrapped in interactive frames", () => {
  const dom = reviewDom(
    interactiveFrame(mermaidBlock(' data-processed="true"', validSvg("mermaid-1"))) +
      interactiveFrame(mermaidBlock(' data-processed="true"', validSvg("mermaid-2"))),
  );
  const result = analyzeReviewDom(dom);
  assert.equal(result.ok, true);
  assert.deepEqual(result.problems, []);
  assert.equal(result.mermaidTotal, 2);
  assert.equal(result.processed, 2);
  assert.equal(result.withSvg, 2);
  assert.equal(result.withNodes, 2);
  assert.equal(result.svgIds, 2);
  assert.equal(result.duplicateIds, 0);
  assert.equal(result.emptyNodes, 0);
  assert.equal(result.syntaxError, false);
  assert.equal(result.diagramFrames, 2);
  assert.equal(result.readyFrames, 2);
  assert.equal(result.diagramStages, 2);
  assert.equal(result.diagramControls, 2);
  assert.equal(result.diagramOpenButtons, 2);
  assert.equal(result.hasLightbox, true);
  assert.match(formatMetrics(result), /mermaidTotal=2 processed=2 withSvg=2 withNodes=2/);
  assert.match(formatMetrics(result), /frames=2 ready=2 lightbox=yes/);
});

test("analyzeReviewDom flags unprocessed blocks, missing SVG/viewBox, empty nodes and duplicates", () => {
  const dom = `<html><body>
    ${mermaidBlock("", '<svg id="mermaid-1"><g></g></svg>')}
    ${mermaidBlock(' data-processed="true"', '<svg id="mermaid-1" viewBox="0 0 10 10"><g></g></svg>')}
    Syntax error
  </body></html>`;
  const result = analyzeReviewDom(dom);
  assert.equal(result.ok, false);
  assert.equal(result.mermaidTotal, 2);
  assert.equal(result.processed, 1);
  assert.equal(result.withSvg, 1);
  assert.equal(result.withNodes, 0);
  assert.equal(result.duplicateIds, 1);
  assert.equal(result.emptyNodes, 2);
  assert.equal(result.syntaxError, true);
  assert.ok(result.problems.some((problem) => problem.includes("processed 1/2")));
  assert.ok(result.problems.some((problem) => problem.includes("svg/viewBox present in 1/2")));
  assert.ok(result.problems.some((problem) => problem.includes("non-empty node groups")));
  assert.ok(result.problems.some((problem) => problem.includes("duplicate mermaid svg ids")));
  assert.ok(result.problems.some((problem) => problem.includes("Syntax error")));
  assert.ok(!result.problems.some((problem) => problem.includes("empty <g></g>")));
});

test("analyzeReviewDom flags missing interactive diagram structure and lightbox", () => {
  const dom = reviewDom(mermaidBlock(' data-processed="true"', validSvg("mermaid-1")), {
    lightbox: false,
  });
  const result = analyzeReviewDom(dom);
  assert.equal(result.ok, false);
  assert.equal(result.diagramFrames, 0);
  assert.equal(result.readyFrames, 0);
  assert.equal(result.hasLightbox, false);
  assert.ok(result.problems.some((problem) => problem.includes("interactive diagram frames 0/1")));
  assert.ok(result.problems.some((problem) => problem.includes("diagram stages 0/1")));
  assert.ok(result.problems.some((problem) => problem.includes("lightbox missing")));
});

test("analyzeReviewDom flags frames that are not ready or missing controls/buttons", () => {
  const dom = reviewDom(
    interactiveFrame(mermaidBlock(' data-processed="true"', validSvg("mermaid-1")), {
      ready: false,
      controls: false,
    }),
  );
  const result = analyzeReviewDom(dom);
  assert.equal(result.ok, false);
  assert.equal(result.diagramFrames, 1);
  assert.equal(result.readyFrames, 0);
  assert.equal(result.diagramControls, 0);
  assert.equal(result.diagramOpenButtons, 0);
  assert.ok(result.problems.some((problem) => problem.includes("interactive diagrams ready 0/1")));
  assert.ok(result.problems.some((problem) => problem.includes("diagram controls 0/1")));
  assert.ok(result.problems.some((problem) => problem.includes("diagram open buttons 0/1")));
});

test("analyzeReviewDom ignores hook-like text inside scripts and styles", () => {
  const dom = `<html><head><style>[data-diagram-frame] { color: red; }</style></head><body>
    <script>const hooks = "data-diagram-frame data-diagram-stage data-diagram-open data-diagram-controls data-diagram-lightbox";</script>
    ${mermaidBlock(' data-processed="true"', validSvg("mermaid-1"))}
  </body></html>`;
  const result = analyzeReviewDom(dom);
  assert.equal(result.ok, false);
  assert.equal(result.diagramFrames, 0);
  assert.equal(result.diagramStages, 0);
  assert.equal(result.diagramOpenButtons, 0);
  assert.equal(result.hasLightbox, false);
});

test("analyzeReviewDom rejects a report without Mermaid blocks", () => {
  const result = analyzeReviewDom("<html><body>plain report</body></html>");
  assert.equal(result.ok, false);
  assert.equal(result.mermaidTotal, 0);
  assert.ok(result.problems.some((problem) => problem.includes("no <pre")));
});

test("formatInteractiveMetrics reports frames and pass/fail state", () => {
  assert.equal(
    formatInteractiveMetrics({ ok: true, frames: 3, problems: [] }),
    "[check-review-html] interactive frames=3 status=OK",
  );
  assert.equal(
    formatInteractiveMetrics({ ok: false, frames: 1, problems: ["lightbox: drag did not pan"] }),
    "[check-review-html] interactive frames=1 status=FAILED problems=1",
  );
});
