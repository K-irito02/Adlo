import test from "node:test";
import assert from "node:assert/strict";
import { scanRemovedRefs } from "./check-removed-refs.mjs";

test("scanRemovedRefs reports removed paths and old commands", () => {
  const violations = scanRemovedRefs(
    [
      "// see adlo/src-tauri/src/commands/storage.rs",
      "run pnpm dev:tauri",
      "// check:changed used to run this",
    ].join("\n"),
    "sample.rs",
  );
  assert.deepEqual(
    violations.map((item) => [item.line, item.term]),
    [
      [1, "adlo/src-tauri"],
      [1, "src-tauri/src"],
      [2, "dev:tauri"],
      [3, "check:changed"],
    ],
  );
});

test("scanRemovedRefs honors explicit history markers and ignores clean text", () => {
  assert.deepEqual(
    scanRemovedRefs(
      [
        "// migrated from src-tauri/src/legacy.rs removed-ref-allow",
        "// run pnpm --dir adlo run check:fast",
      ].join("\n"),
      "sample.rs",
    ),
    [],
  );
});
