import assert from "node:assert/strict";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";
import { createDigestCache } from "./skills-digest-cache.mjs";

const fingerprint = { size: 5, mtimeMs: 1_000, ctimeMs: 500 };

test("persistent digest cache reuses a digest only for a matching size/mtime/ctime fingerprint", () => {
  const root = mkdtempSync(join(tmpdir(), "adl-skill-digest-cache-"));
  try {
    const cachePath = join(root, "cache.json");
    const target = join(root, "skill.md");
    const first = createDigestCache({ cachePath });
    assert.equal(first.lookup(target, fingerprint), null);
    first.remember(target, fingerprint, "digest-a");
    first.flush();

    const second = createDigestCache({ cachePath });
    assert.equal(second.lookup(target, fingerprint), "digest-a");
    assert.equal(second.lookup(target, { ...fingerprint, size: 6 }), null);
    assert.equal(second.lookup(target, { ...fingerprint, mtimeMs: 1_001 }), null);
    assert.equal(second.lookup(target, { ...fingerprint, ctimeMs: 501 }), null);
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});

test("flush keeps entries touched in this run and ignores a corrupt cache file", () => {
  const root = mkdtempSync(join(tmpdir(), "adl-skill-digest-cache-stale-"));
  try {
    const cachePath = join(root, "cache.json");
    const keep = join(root, "keep.md");
    const stale = join(root, "stale.md");
    const seed = createDigestCache({ cachePath });
    seed.remember(keep, fingerprint, "digest-keep");
    seed.remember(stale, fingerprint, "digest-stale");
    seed.flush();

    const next = createDigestCache({ cachePath });
    assert.equal(next.lookup(keep, fingerprint), "digest-keep");
    next.flush();
    const raw = JSON.parse(readFileSync(cachePath, "utf8"));
    assert.deepEqual(Object.keys(raw.entries), [keep]);

    writeFileSync(cachePath, "{not json", "utf8");
    const recovered = createDigestCache({ cachePath });
    assert.equal(recovered.lookup(keep, fingerprint), null);
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});
