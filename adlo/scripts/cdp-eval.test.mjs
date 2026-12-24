import assert from "node:assert/strict";
import test from "node:test";
import { parseArgs } from "./cdp-eval.mjs";

test("cdp-eval parseArgs requires --port and defaults to rejecting foreign pages", () => {
  const options = parseArgs(["--port", "9334", "--expr", "document.title"]);
  assert.equal(options.port, 9334);
  assert.equal(options.allowForeign, false);
  assert.equal(parseArgs(["--port", "9334", "--expr", "1", "--allow-foreign"]).allowForeign, true);
  assert.throws(() => parseArgs(["--expr", "1"]), /--port is required/);
  assert.throws(() => parseArgs(["--port", "9334"]), /--file \/ --expr is required/);
});
