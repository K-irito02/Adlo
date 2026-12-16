import assert from "node:assert/strict";
import test from "node:test";
import { buildTrackedTargetIndex, describeMissingTarget } from "./check-docs-links.mjs";

test("buildTrackedTargetIndex includes tracked files and their directory prefixes", () => {
  const index = buildTrackedTargetIndex([
    "README.md",
    "docs/architecture/reviews/README.md",
    "docs/architecture/reviews/2026-12-14-deepening/architecture-review.html",
  ]);
  assert.equal(index.has("."), true);
  assert.equal(index.has("README.md"), true);
  assert.equal(index.has("docs"), true);
  assert.equal(index.has("docs/architecture/reviews/README.md"), true);
  assert.equal(index.has("docs/architecture/reviews/2026-12-14-deepening"), true);
  assert.equal(index.has("docs/missing.md"), false);
});

test("missing target message distinguishes untracked docs from truly missing links", () => {
  const untracked = buildTrackedTargetIndex(["docs/root-cause-to-close/2026-12/progress-new.md"]);
  assert.match(
    describeMissingTarget("docs/root-cause-to-close/2026-12/progress-new.md", untracked),
    /untracked; not tracked by git — stage it with: git add -- "docs\/root-cause-to-close\/2026-12\/progress-new\.md"/,
  );
  assert.match(
    describeMissingTarget("docs/root-cause-to-close/2026-12/missing.md", untracked),
    /not tracked by git; absent in clean checkout/,
  );
});
