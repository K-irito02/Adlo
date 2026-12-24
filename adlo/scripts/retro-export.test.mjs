import test from "node:test";
import assert from "node:assert/strict";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import { assertExportTargetAvailable, exportPath, parseArgs } from "./retro-export.mjs";

test("parseArgs reads the session id, --out, --force and ignores the pnpm -- separator", () => {
  const options = parseArgs(["--", "ses_abc", "--out", "tmp/x.json"]);
  assert.equal(options.sessionId, "ses_abc");
  assert.equal(options.out, "tmp/x.json");
  assert.equal(options.force, false);
  assert.equal(parseArgs(["--force", "--", "ses_abc"]).force, true);
});

test("parseArgs rejects unknown flags", () => {
  assert.throws(() => parseArgs(["--nope"]), /unknown argument/);
});

test("exportPath honours --out and otherwise lands under the temp opencode dir", () => {
  assert.equal(exportPath("ses_abc", "custom.json"), path.resolve("custom.json"));
  assert.equal(
    exportPath("ses_abc", null),
    path.join(os.tmpdir(), "opencode", "retro-session-ses_abc.json"),
  );
  assert.match(exportPath("", null), /retro-session-current\.json$/);
});

test("assertExportTargetAvailable rejects another session and malformed files without --force", () => {
  const dir = mkdtempSync(path.join(os.tmpdir(), "adl-retro-export-"));
  try {
    const target = path.join(dir, "export.json");
    assert.doesNotThrow(() => assertExportTargetAvailable(target, "ses_abc"));

    writeFileSync(target, JSON.stringify({ info: { id: "ses_other" } }), "utf8");
    assert.throws(
      () => assertExportTargetAvailable(target, "ses_abc"),
      /refusing to overwrite .*session ses_other/,
    );
    assert.doesNotThrow(() => assertExportTargetAvailable(target, "ses_other"));
    assert.doesNotThrow(() => assertExportTargetAvailable(target, "ses_abc", { force: true }));

    writeFileSync(target, "not a session export", "utf8");
    assert.throws(() => assertExportTargetAvailable(target, "ses_abc"), /unrecognized file/);
    assert.doesNotThrow(() => assertExportTargetAvailable(target, "ses_abc", { force: true }));
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});
