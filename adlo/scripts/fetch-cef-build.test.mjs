import test from "node:test";
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import {
  CEF_VERSION_TAG,
  CEF_WINDOWS_X64_ARCHIVE,
  CEF_WINDOWS_X64_SHA256,
  archiveUrl,
  fetchCefBuild,
  verifyArchive,
} from "./fetch-cef-build.mjs";

test("CEF build pins match the 158.1.0 / 158.0.7 release contract", () => {
  assert.match(CEF_VERSION_TAG, /^158\.0\.7\+/);
  assert.equal(CEF_WINDOWS_X64_ARCHIVE, `cef_binary_${CEF_VERSION_TAG}_windows64_minimal.tar.bz2`);
  assert.equal(
    archiveUrl(),
    `https://github.com/anomalyco/cef-builds/releases/download/${CEF_VERSION_TAG}/cef_binary_${CEF_VERSION_TAG}_windows64_minimal.tar.bz2`,
  );
  assert.match(CEF_WINDOWS_X64_SHA256, /^[0-9a-f]{64}$/);
});

test("verifyArchive rejects a mismatched file and accepts the expected digest", async () => {
  const dir = mkdtempSync(path.join(os.tmpdir(), "adl-cef-fetch-"));
  try {
    const file = path.join(dir, "cef.tar.bz2");
    writeFileSync(file, "not-cef");
    const actual = createHash("sha256").update("not-cef").digest("hex");
    await assert.rejects(() => verifyArchive(file, CEF_WINDOWS_X64_SHA256), /checksum mismatch/);
    assert.equal(await verifyArchive(file, actual), actual);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("check-only fails clearly when the archive is not cached", async () => {
  const dir = mkdtempSync(path.join(os.tmpdir(), "adl-cef-fetch2-"));
  try {
    await assert.rejects(() => fetchCefBuild({ outDir: dir, checkOnly: true }), /not cached/);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});
