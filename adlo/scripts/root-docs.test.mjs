import { describe, it } from "node:test";
import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

import {
  ADLO_DOC_FILES,
  GOVERNANCE_DOC_FILES,
  GOVERNANCE_DOC_PATTERN,
  ROOT_DOC_FILES,
} from "./root-docs.mjs";

const here = path.dirname(fileURLToPath(import.meta.url));
const repoRoot = path.resolve(here, "..", "..");
const pattern = new RegExp(GOVERNANCE_DOC_PATTERN);

describe("root-docs", () => {
  it("lists only documents that actually exist at the repo root", () => {
    for (const file of ROOT_DOC_FILES) {
      assert.ok(fs.existsSync(path.join(repoRoot, file)), `missing root doc: ${file}`);
    }
  });

  it("lists only adlo-side documents that actually exist", () => {
    for (const file of ADLO_DOC_FILES) {
      assert.ok(fs.existsSync(path.join(repoRoot, file)), `missing adlo doc: ${file}`);
    }
  });

  it("has no duplicates across the two lists", () => {
    const all = GOVERNANCE_DOC_FILES;
    assert.equal(new Set(all).size, all.length);
  });

  it("matches docs, mirror directories, and exact governance docs only", () => {
    const matching = [
      "docs/README.md",
      "docs/roadmap/FUTURE-ROADMAP.md",
      ".agents/rules/dev-rules.md",
      ".opencode/skills/x/SKILL.md",
      ".trae/rules/a.md",
      ...ROOT_DOC_FILES,
      ...ADLO_DOC_FILES,
    ];
    for (const file of matching) {
      assert.ok(pattern.test(file), `should match: ${file}`);
    }

    const notMatching = [
      "adlo/frontend/src/App.tsx",
      "adlo/frontend/src/AGENTS.md",
      "adlo/scripts/root-docs.mjs",
      "package.json",
      "LICENSE",
    ];
    for (const file of notMatching) {
      assert.equal(pattern.test(file), false, `should not match: ${file}`);
    }
  });

  it("keeps every governance doc out of the frontend source tree", () => {
    for (const file of GOVERNANCE_DOC_FILES) {
      assert.equal(
        file.startsWith("adlo/frontend/"),
        false,
        `governance doc should not live in frontend sources: ${file}`,
      );
    }
  });
});
