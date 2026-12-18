import { describe, it } from "node:test";
import assert from "node:assert/strict";
import {
  evaluateUiEvidence,
  hasAllowMarker,
  hasUiEvidence,
  isProgressFile,
  isUiCssFile,
} from "./check-ui-evidence.mjs";

describe("check-ui-evidence", () => {
  it("skips when no UI CSS changed", () => {
    const result = evaluateUiEvidence({ cssFiles: [], progressFiles: [] });
    assert.equal(result.ok, true);
    assert.equal(result.skipped, true);
  });

  it("identifies UI CSS and progress paths while excluding vendor CSS", () => {
    assert.equal(isUiCssFile("adlo/frontend/src/styles/themes.css"), true);
    assert.equal(isUiCssFile("adlo/frontend/src/app/features/browser/x.css"), true);
    assert.equal(isUiCssFile("adlo/frontend/src/styles/vendor/markdown-theme-vars.css"), false);
    assert.equal(isUiCssFile("adlo/frontend/src/styles/x.test.ts"), false);
    assert.equal(
      isProgressFile("docs/root-cause-to-close/2026-12/progress-2026-12-17-040000.md"),
      true,
    );
    assert.equal(
      isProgressFile("docs/architecture/deepening/2026-12/progress-2026-12-17-190412.md"),
      true,
    );
    assert.equal(isProgressFile("docs/architecture/deepening/2026-12/README.md"), false);
    assert.equal(isProgressFile("docs/adr/0053-default-browser-takeover.md"), false);
  });

  it("accepts ui-probe or getComputedStyle evidence in the changed progress file", () => {
    for (const line of [
      "- ui-probe: window 1416x808 ...",
      "- getComputedStyle(.foo) => color: rgb(0, 0, 0)",
    ]) {
      assert.equal(hasUiEvidence(line), true);
      const result = evaluateUiEvidence({
        cssFiles: ["adlo/frontend/src/styles/themes.css"],
        progressFiles: [{ file: "docs/root-cause-to-close/2026-12/progress-x.md", text: line }],
      });
      assert.equal(result.ok, true);
    }
  });

  it("accepts an explicit allow marker", () => {
    const text = "ui-evidence-allow: generated token rename only";
    assert.equal(hasAllowMarker(text), true);
    const result = evaluateUiEvidence({
      cssFiles: ["adlo/frontend/src/styles/themes.css"],
      progressFiles: [{ file: "docs/root-cause-to-close/2026-12/progress-x.md", text }],
    });
    assert.equal(result.ok, true);
  });

  it("fails when CSS changed without evidence or allow marker", () => {
    const result = evaluateUiEvidence({
      cssFiles: ["adlo/frontend/src/styles/themes.css"],
      progressFiles: [
        { file: "docs/root-cause-to-close/2026-12/progress-x.md", text: "no evidence" },
      ],
    });
    assert.equal(result.ok, false);
    const noProgress = evaluateUiEvidence({
      cssFiles: ["adlo/frontend/src/styles/themes.css"],
      progressFiles: [],
    });
    assert.equal(noProgress.ok, false);
  });
});
