import assert from "node:assert/strict";
import test from "node:test";

import {
  parseArgs,
  parseDuration,
  purgeAgeMs,
  selectPurgeCandidates,
} from "./worktree-sessions.mjs";

test("parseDuration accepts days and hours", () => {
  assert.equal(parseDuration("3d"), 3 * 24 * 60 * 60 * 1000);
  assert.equal(parseDuration("48h"), 48 * 60 * 60 * 1000);
  assert.throws(() => parseDuration("3w"), /invalid duration/);
  assert.throws(() => parseDuration(""), /invalid duration/);
});

test("parseArgs defaults to a 3-day listing without reaping", () => {
  const options = parseArgs([]);
  assert.equal(options.reap, false);
  assert.equal(options.purge, false);
  assert.equal(options.dryRun, false);
  assert.equal(options.staleOnly, false);
  assert.equal(options.olderThanMs, 3 * 24 * 60 * 60 * 1000);
  assert.equal(options.purgeAfterMs, 30 * 24 * 60 * 60 * 1000);
});

test("parseArgs reads --older-than and --reap", () => {
  const options = parseArgs(["--reap", "--older-than", "7d", "--stale-only"]);
  assert.equal(options.reap, true);
  assert.equal(options.staleOnly, true);
  assert.equal(options.olderThanMs, 7 * 24 * 60 * 60 * 1000);
  assert.throws(() => parseArgs(["--older-than"]), /needs a value/);
  assert.throws(() => parseArgs(["--older-than", "3w"]), /invalid duration/);
});

test("parseArgs reads --purge and --purge-after", () => {
  const options = parseArgs(["--purge", "--purge-after", "90d", "--dry-run"]);
  assert.equal(options.purge, true);
  assert.equal(options.dryRun, true);
  assert.equal(options.purgeAfterMs, 90 * 24 * 60 * 60 * 1000);
  assert.throws(() => parseArgs(["--purge-after"]), /needs a value/);
  assert.throws(() => parseArgs(["--purge-after", "1w"]), /invalid duration/);
});

const DAY = 24 * 60 * 60 * 1000;
const NOW = Date.parse("2026-12-04T00:00:00.000Z");

function registryEntry(name, status, ageMs, extra = {}) {
  return { name, ageMs, record: { session: name.replace(/\.json$/, ""), status, ...extra } };
}

test("selectPurgeCandidates deletes only closed entries past the threshold", () => {
  const entries = [
    registryEntry("old-done.json", "done", 40 * DAY),
    registryEntry("old-merged.json", "merged", 40 * DAY),
    registryEntry("old-paused.json", "paused", 40 * DAY),
    registryEntry("old-active.json", "active", 400 * DAY),
    registryEntry("fresh-done.json", "done", 5 * DAY),
  ];
  const candidates = selectPurgeCandidates(entries, { purgeAfterMs: 30 * DAY, now: NOW });
  assert.deepEqual(
    candidates.map((entry) => entry.name),
    ["old-done.json", "old-merged.json", "old-paused.json"],
  );
});

test("purge age honours closure timestamps newer than the file mtime", () => {
  const entry = registryEntry("closed-late.json", "merged", 60 * DAY, {
    mergedAt: new Date(NOW - 2 * DAY).toISOString(),
  });
  assert.equal(purgeAgeMs(entry, NOW), 2 * DAY);
  assert.deepEqual(selectPurgeCandidates([entry], { purgeAfterMs: 30 * DAY, now: NOW }), []);
});

test("purge age falls back to file age when timestamps are missing or unusable", () => {
  const entry = registryEntry("no-stamps.json", "done", 45 * DAY);
  assert.equal(purgeAgeMs(entry, NOW), 45 * DAY);
  const bogus = registryEntry("bogus.json", "done", 45 * DAY, { endedAt: "not a date" });
  assert.equal(purgeAgeMs(bogus, NOW), 45 * DAY);
});
