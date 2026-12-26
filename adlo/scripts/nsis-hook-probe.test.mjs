import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { probeSidecarImage } from "./nsis-hook-probe.mjs";

test("NSIS hook probe always uses an isolated sidecar image name", () => {
  const image = probeSidecarImage(4242);
  assert.equal(image, "adl-probe-sidecar-4242.exe");
  assert.equal(/^(?:adl-server|adlo|opencode)/i.test(image), false);
  const text = readFileSync(new URL("./nsis-hook-probe.mjs", import.meta.url), "utf8");
  assert.match(text, /\/DADL_SIDECAR_IMAGE=/);
  assert.match(text, /refusing unsafe ADL_SIDECAR_IMAGE/);
});
