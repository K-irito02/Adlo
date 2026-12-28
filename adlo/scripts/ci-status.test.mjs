import test from "node:test";
import assert from "node:assert/strict";
import {
  findWatchRun,
  formatDuration,
  formatRunTable,
  formatWatchProgress,
  mapApiRun,
  parseArgs,
  parseRunSnapshot,
  parseRunState,
  pickRunForSha,
  repoSlugFromRemote,
  tailLines,
  watchAction,
} from "./ci-status.mjs";

test("parseArgs ignores the pnpm separator and reads flags", () => {
  assert.deepEqual(parseArgs(["--", "logs", "--run", "42", "--all"]), {
    mode: "logs",
    limit: 10,
    runId: "42",
    branch: null,
    sha: null,
    all: true,
    watch: false,
  });
  assert.equal(parseArgs(["--branch", "main", "--limit", "3"]).limit, 3);
  assert.equal(parseArgs(["--limit", "nope"]).limit, 10);
  assert.equal(parseArgs(["--watch", "--sha", "abc123", "--branch", "main"]).sha, "abc123");
});

test("findWatchRun waits for a newly pushed run to appear", async () => {
  const sleeps = [];
  let calls = 0;
  const run = await findWatchRun({
    sha: "abc123",
    branch: "main",
    maxAttempts: 3,
    intervalMs: 1,
    sleepFn: async (ms) => {
      sleeps.push(ms);
    },
    listRuns: async () => {
      calls += 1;
      return calls === 1 ? [] : [{ databaseId: 7, headSha: "abc123", event: "push" }];
    },
  });
  assert.equal(run.databaseId, 7);
  assert.equal(calls, 2);
  assert.deepEqual(sleeps, [1]);
  await assert.rejects(
    findWatchRun({
      sha: "fff",
      maxAttempts: 2,
      sleepFn: async () => {},
      listRuns: async () => [],
    }),
    /等待 fff 的 CI 运行超时/,
  );
});

test("tailLines keeps the last lines and drops trailing blanks", () => {
  assert.equal(tailLines("a\nb\nc\n\n", 2), "b\nc");
  assert.equal(tailLines("only", 5), "only");
  assert.equal(tailLines("", 5), "");
});

test("pickRunForSha prefers the push run over the scheduled one", () => {
  const runs = [
    { databaseId: 1, headSha: "aaa", event: "schedule" },
    { databaseId: 2, headSha: "aaa", event: "push" },
  ];
  assert.equal(pickRunForSha(runs, "aaa").databaseId, 2);
  assert.equal(pickRunForSha(runs, "bbb"), null);
});

test("formatRunTable renders conclusions and points at the log command", () => {
  const text = formatRunTable([
    {
      databaseId: 7,
      displayTitle: "chore(ci): 接入 CI",
      headBranch: "main",
      headSha: "0123456789abcdef",
      status: "completed",
      conclusion: "failure",
      event: "push",
      createdAt: "2026-12-10T18:00:00Z",
    },
  ]);
  assert.match(text, /conclusion\s+branch\s+sha/);
  assert.match(text, /failure\s+main\s+0123456/);
  assert.match(text, /ci:logs -- --run <run>/);
});

test("mapApiRun converts the REST snake_case shape", () => {
  assert.deepEqual(
    mapApiRun({
      id: 9,
      display_title: "CI",
      head_branch: "main",
      head_sha: "abc",
      status: "completed",
      conclusion: "success",
      event: "push",
      created_at: "2026-12-10T18:00:00Z",
      html_url: "https://github.com/o/r/actions/runs/9",
    }),
    {
      databaseId: 9,
      displayTitle: "CI",
      headBranch: "main",
      headSha: "abc",
      status: "completed",
      conclusion: "success",
      event: "push",
      createdAt: "2026-12-10T18:00:00Z",
      url: "https://github.com/o/r/actions/runs/9",
    },
  );
});

test("repoSlugFromRemote handles https and ssh remotes", () => {
  assert.equal(repoSlugFromRemote("https://github.com/K-irito02/Adlo.git"), "K-irito02/Adlo");
  assert.equal(repoSlugFromRemote("git@github.com:K-irito02/Adlo.git"), "K-irito02/Adlo");
  assert.equal(repoSlugFromRemote("https://gitee.com/K_irito/Adlo.git"), null);
});

test("formatRunTable handles an empty list", () => {
  assert.equal(formatRunTable([]), "(没有运行记录)");
});

test("parseRunState tolerates empty or malformed output", () => {
  assert.deepEqual(parseRunState('{"status":"in_progress","conclusion":null}'), {
    status: "in_progress",
    conclusion: "",
  });
  assert.equal(parseRunState(""), null);
  assert.equal(parseRunState("not json"), null);
});

test("watchAction separates network retries from real outcomes", () => {
  assert.equal(watchAction(null), "retry");
  assert.equal(watchAction({ status: "queued", conclusion: "" }), "wait");
  assert.equal(watchAction({ status: "completed", conclusion: "success" }), "pass");
  assert.equal(watchAction({ status: "completed", conclusion: "failure" }), "fail");
});

test("parseRunSnapshot keeps job and step timing for progress display", () => {
  const snapshot = parseRunSnapshot(
    JSON.stringify({
      status: "in_progress",
      conclusion: null,
      jobs: [
        {
          name: "full gate (check:all)",
          status: "in_progress",
          conclusion: "",
          startedAt: "2026-12-28T13:24:27Z",
          steps: [
            {
              name: "check:all",
              status: "in_progress",
              conclusion: "",
              startedAt: "2026-12-28T13:30:00Z",
            },
          ],
        },
      ],
    }),
  );
  assert.equal(snapshot.conclusion, "");
  assert.equal(snapshot.jobs[0].steps[0].name, "check:all");
  assert.equal(snapshot.jobs[0].steps[0].startedAt, "2026-12-28T13:30:00Z");
  assert.equal(parseRunSnapshot("not json"), null);
});

test("formatDuration renders compact elapsed durations", () => {
  assert.equal(formatDuration(0), "0s");
  assert.equal(formatDuration(45_000), "45s");
  assert.equal(formatDuration(754_000), "12m34s");
  assert.equal(formatDuration(3_720_000), "1h02m");
  assert.equal(formatDuration("nope"), "");
});

test("formatWatchProgress reports elapsed time and the active job step", () => {
  const now = Date.parse("2026-12-28T13:45:00Z");
  const progress = formatWatchProgress(
    {
      status: "in_progress",
      jobs: [
        {
          name: "full gate (check:all)",
          status: "in_progress",
          startedAt: "2026-12-28T13:24:27Z",
          steps: [
            {
              name: "install dependencies",
              status: "completed",
              startedAt: "2026-12-28T13:24:30Z",
            },
            {
              name: "check:all",
              status: "in_progress",
              startedAt: "2026-12-28T13:30:00Z",
            },
          ],
        },
      ],
    },
    { createdAt: "2026-12-28T13:24:24Z", now },
  );
  assert.match(progress, /运行中 已 20m36s/);
  assert.match(progress, /full gate \(check:all\) → check:all，已 15m00s/);
  const queued = formatWatchProgress(
    {
      status: "queued",
      jobs: [{ name: "full gate (check:all)", status: "queued", steps: [] }],
    },
    { createdAt: "2026-12-28T13:24:24Z", now },
  );
  assert.match(queued, /full gate \(check:all\)（排队中）/);
  const anonymous = formatWatchProgress(
    { status: "in_progress" },
    { createdAt: "2026-12-28T13:24:24Z", now },
  );
  assert.equal(anonymous, "[ci] 运行中 已 20m36s");
});
