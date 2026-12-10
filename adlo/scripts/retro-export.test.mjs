import test from "node:test";
import assert from "node:assert/strict";
import os from "node:os";
import path from "node:path";
import { exportPath, parseArgs } from "./retro-export.mjs";

test("parseArgs reads the session id, --out and ignores the pnpm -- separator", () => {
  const options = parseArgs(["--", "ses_abc", "--out", "tmp/x.json"]);
  assert.equal(options.sessionId, "ses_abc");
  assert.equal(options.out, "tmp/x.json");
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
