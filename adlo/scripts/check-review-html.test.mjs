import assert from "node:assert/strict";
import { test } from "node:test";
import { analyzeReviewDom, formatMetrics, parseArgs } from "./check-review-html.mjs";

function mermaidBlock(attrs, body) {
  return `<pre class="mermaid"${attrs}>${body}</pre>`;
}

function validSvg(id) {
  return `<svg id="${id}" viewBox="0 0 10 10"><g><rect /></g></svg>`;
}

test("parseArgs reads the report path and optional flags", () => {
  assert.deepEqual(parseArgs(["report.html"]), {
    reportPath: "report.html",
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
      screenshot: "shot.png",
      browser: "chrome.exe",
      budgetMs: 25000,
      help: false,
    },
  );
  assert.equal(parseArgs(["report.html", "--budget-ms=12000"]).budgetMs, 12000);
  assert.throws(() => parseArgs(["report.html", "--budget-ms", "0"]), /--budget-ms/);
  assert.throws(() => parseArgs(["report.html", "--unknown"]), /unknown argument/);
  assert.throws(() => parseArgs(["a.html", "b.html"]), /unexpected extra arguments/);
});

test("analyzeReviewDom accepts rendered Mermaid blocks", () => {
  const dom = `<html><body>${mermaidBlock(' data-processed="true"', validSvg("mermaid-1"))}${mermaidBlock(
    ' data-processed="true"',
    validSvg("mermaid-2"),
  )}</body></html>`;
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
  assert.match(formatMetrics(result), /mermaidTotal=2 processed=2 withSvg=2 withNodes=2/);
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

test("analyzeReviewDom rejects a report without Mermaid blocks", () => {
  const result = analyzeReviewDom("<html><body>plain report</body></html>");
  assert.equal(result.ok, false);
  assert.equal(result.mermaidTotal, 0);
  assert.ok(result.problems.some((problem) => problem.includes("no <pre")));
});
