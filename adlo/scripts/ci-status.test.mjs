import test from "node:test";
import assert from "node:assert/strict";
import {
  formatRunTable,
  mapApiRun,
  parseArgs,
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
    all: true,
    watch: false,
  });
  assert.equal(parseArgs(["--branch", "main", "--limit", "3"]).limit, 3);
  assert.equal(parseArgs(["--limit", "nope"]).limit, 10);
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
