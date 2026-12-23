import test from "node:test";
import assert from "node:assert/strict";
import { fetchWithRetry, formatFetchFailure } from "./release/fetch.mjs";

test("retries HTTP errors until a successful response (CDN cache window)", async () => {
  let calls = 0;
  const sleeps = [];
  const response = await fetchWithRetry(
    "https://example.test/latest.json",
    {},
    {
      attempts: 3,
      delayMs: 5,
      sleep: async (ms) => sleeps.push(ms),
      fetchImpl: async () => {
        calls += 1;
        return calls < 3 ? { ok: false, status: 404 } : { ok: true, status: 200 };
      },
    },
  );
  assert.equal(response.ok, true);
  assert.equal(calls, 3);
  assert.deepEqual(sleeps, [5, 5]);
});

test("reports the last HTTP status after exhausting retries", async () => {
  let calls = 0;
  await assert.rejects(
    fetchWithRetry(
      "https://example.test/latest.json",
      {},
      {
        attempts: 2,
        delayMs: 1,
        sleep: async () => {},
        fetchImpl: async () => {
          calls += 1;
          return { ok: false, status: 502 };
        },
      },
    ),
    /HTTP 502/,
  );
  assert.equal(calls, 2);
});

test("network failures fail fast with an actionable proxy hint", async () => {
  let calls = 0;
  await assert.rejects(
    fetchWithRetry(
      "https://github.com/example/latest.json",
      {},
      {
        attempts: 6,
        delayMs: 20_000,
        sleep: async () => {
          throw new Error("should not sleep on network failure");
        },
        fetchImpl: async () => {
          calls += 1;
          const error = new TypeError("fetch failed");
          error.cause = { code: "ENOTFOUND" };
          throw error;
        },
      },
    ),
    /fetch failed \(ENOTFOUND\).*NODE_USE_ENV_PROXY=1/,
  );
  assert.equal(calls, 1);
});

test("formats nested connection errors without losing cause codes", () => {
  const error = new Error("fetch failed");
  error.cause = { code: "ECONNRESET" };
  assert.match(formatFetchFailure(error), /fetch failed \(ECONNRESET\)/);
  assert.match(formatFetchFailure(new Error("offline")), /offline/);
});
