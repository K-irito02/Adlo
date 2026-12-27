import test from "node:test";
import assert from "node:assert/strict";
import { mkdirSync, mkdtempSync, rmSync, utimesSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { tmpdir } from "node:os";
import {
  candidateShellDirs,
  collectShellCallWindows,
  commandKey,
  parseSessionExport,
  resolveShellOutputDir,
  summarizeSession,
  summarizeShellOutputs,
  summarizeShellOutputsWithMeta,
} from "./retro-summary.mjs";

const tool = (id, name, created, ran, completed, status = "completed") => ({
  type: "tool",
  id,
  name,
  state: { status, time: { ran, completed } },
});

test("commandKey groups repeated commands by head, not per-argument values", () => {
  assert.equal(
    commandKey("$ node ./scripts/check-changed.mjs --base abc123 --skip-tests\nrest"),
    "node ./scripts/check-changed.mjs",
  );
  assert.equal(
    commandKey("node ./scripts/check-changed.mjs --base def456"),
    "node ./scripts/check-changed.mjs",
  );
  assert.equal(commandKey(""), "(no command)");
  assert.equal(commandKey("\nnode scripts/check.mjs --base a\nout"), "node scripts/check.mjs");
  assert.equal(
    commandKey("Backing up original state…\nrest"),
    "(output headline) Backing up original state…",
  );
  assert.equal(
    commandKey("Compiling adl-env v0.1.0"),
    "(output headline) Compiling adl-env v0.1.0",
  );
});

test("commandKey strips the automatic shell-utf8 prefix", () => {
  const prefix =
    "chcp 65001 > $null; [Console]::OutputEncoding = [Text.UTF8Encoding]::new($false); $OutputEncoding = [Console]::OutputEncoding; ";
  assert.equal(commandKey(`${prefix}pnpm run test -- --run\nout`), "pnpm run test");
});

test("collectShellCallWindows and summarizeShellOutputsWithMeta isolate concurrent sessions", () => {
  const fixtureData = {
    messages: [
      {
        time: { created: 1 },
        content: [
          { type: "tool", id: "c1", name: "shell", time: { ran: 10_000, completed: 10_500 } },
          { type: "tool", id: "c2", name: "shell", time: { ran: 20_000, completed: 20_500 } },
          { type: "tool", id: "r1", name: "read", time: { ran: 12_000, completed: 12_100 } },
        ],
      },
    ],
  };
  const calls = collectShellCallWindows(fixtureData);
  assert.equal(calls.length, 2);
  assert.deepEqual(calls[0], { id: "c1", times: [10_500] });

  const dir = mkdtempSync(join(tmpdir(), "retro-shell-session-"));
  try {
    const ownA = join(dir, "own-a.out");
    const ownB = join(dir, "own-b.out");
    const foreign = join(dir, "foreign.out");
    writeFileSync(ownA, "node own.mjs --a\nout a", "utf8");
    writeFileSync(ownB, "node own.mjs --b\nout b", "utf8");
    writeFileSync(foreign, "node foreign.mjs\nother session", "utf8");
    for (const [file, at] of [
      [ownA, 10_050],
      [ownB, 20_060],
      [foreign, 17_500],
    ]) {
      const time = new Date(at);
      utimesSync(file, time, time);
    }
    const result = summarizeShellOutputsWithMeta(dir, { shellCalls: calls, toleranceMs: 600 });
    assert.deepEqual(
      result.commands.map((entry) => entry.key),
      ["node own.mjs"],
    );
    assert.equal(result.commands[0].count, 2);
    assert.equal(result.meta.mode, "session-shell-call-times");
    assert.equal(result.meta.matched, 2);
    assert.equal(result.meta.candidates, 3);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("summarizeShellOutputs counts repeated commands and their byte volume", () => {
  const dir = mkdtempSync(join(tmpdir(), "retro-shell-"));
  try {
    writeFileSync(join(dir, "a.out"), "node gate.mjs --base a\noutput a", "utf8");
    writeFileSync(join(dir, "b.out"), "node gate.mjs --base b\noutput b", "utf8");
    writeFileSync(join(dir, "c.out"), "node other.mjs\noutput c", "utf8");
    const summary = summarizeShellOutputs(dir);
    assert.equal(summary[0].key, "node gate.mjs");
    assert.equal(summary[0].count, 2);
    assert.equal(summary.at(-1).key, "node other.mjs");
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("summarizeShellOutputs filters project-level shell outputs by session time", () => {
  const dir = mkdtempSync(join(tmpdir(), "retro-shell-since-"));
  try {
    const oldFile = join(dir, "old.out");
    const newFile = join(dir, "new.out");
    writeFileSync(oldFile, "node old-session.mjs\nold", "utf8");
    writeFileSync(newFile, "node new-session.mjs\nnew", "utf8");
    const oldTime = new Date(Date.now() - 60_000);
    utimesSync(oldFile, oldTime, oldTime);
    const summary = summarizeShellOutputs(dir, { since: Date.now() - 1_000 });
    assert.deepEqual(
      summary.map((entry) => entry.key),
      ["node new-session.mjs"],
    );
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("summarizeShellOutputsWithMeta pairs .out files within tolerance and honors until/fallback", () => {
  const dir = mkdtempSync(join(tmpdir(), "retro-shell-match-"));
  try {
    const base = Date.now();
    const files = [
      ["own-a.out", base - 200],
      ["own-b.out", base + 10_000 + 250],
      ["foreign.out", base + 30_000],
      ["after-export.out", base + 50_000],
    ];
    for (const [name, time] of files) {
      const path = join(dir, name);
      writeFileSync(path, `node ${name}\nout`, "utf8");
      const date = new Date(time);
      utimesSync(path, date, date);
    }
    const shellCalls = [
      { id: "c1", times: [base] },
      { id: "c2", times: [base + 10_000] },
    ];
    const result = summarizeShellOutputsWithMeta(dir, {
      since: base - 1_000,
      until: base + 40_000,
      shellCalls,
      toleranceMs: 1_000,
    });
    assert.equal(result.meta.mode, "session-shell-call-times");
    assert.equal(result.meta.matched, 2);
    assert.equal(result.meta.candidates, 3);
    assert.deepEqual(result.commands.map((entry) => entry.key).sort(), [
      "node own-a.out",
      "node own-b.out",
    ]);
    const fallback = summarizeShellOutputsWithMeta(dir, {
      since: base - 1_000,
      until: base + 40_000,
      shellCalls: [{ id: "c3", times: [base + 20_000] }],
      toleranceMs: 1_000,
    });
    assert.equal(fallback.meta.mode, "mtime-since-fallback");
    assert.equal(fallback.meta.matched, 3);
    assert.equal(
      fallback.commands.reduce((sum, entry) => sum + entry.count, 0),
      3,
    );
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("candidateShellDirs includes local share and OPENCODE_SHELL_DIR candidates", () => {
  const home = join(tmpdir(), "retro-home-sentinel");
  assert.deepEqual(candidateShellDirs("project-1", { USERPROFILE: home }), [
    join(home, ".local", "share", "opencode", "shell", "project-1"),
  ]);
  const custom = join(home, "custom-shell");
  assert.deepEqual(
    candidateShellDirs("project-1", { USERPROFILE: home, OPENCODE_SHELL_DIR: custom }),
    [custom, join(home, ".local", "share", "opencode", "shell", "project-1")],
  );
});

test("summarizeShellOutputsWithMeta reports no candidates when a shell output directory is empty", () => {
  const dir = mkdtempSync(join(tmpdir(), "retro-shell-empty-"));
  try {
    const result = summarizeShellOutputsWithMeta(dir, {
      shellCalls: [{ id: "c1", times: [Date.now()] }],
    });
    assert.deepEqual(result.commands, []);
    assert.equal(result.meta.mode, "window-only");
    assert.equal(result.meta.matched, 0);
    assert.equal(result.meta.candidates, 0);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("resolveShellOutputDir falls back from a stale explicit dir to a local-dir with outputs", () => {
  const home = mkdtempSync(join(tmpdir(), "retro-shell-resolve-"));
  try {
    const stale = join(home, "stale-managed");
    mkdirSync(stale, { recursive: true });
    const localDir = join(home, ".local", "share", "opencode", "shell", "project-1");
    mkdirSync(localDir, { recursive: true });
    writeFileSync(join(localDir, "new.out"), "node gate.mjs --base a\nout", "utf8");
    assert.equal(
      resolveShellOutputDir({
        explicitDir: stale,
        projectId: "project-1",
        since: 0,
        env: { USERPROFILE: home },
      }),
      localDir,
    );
    assert.equal(
      resolveShellOutputDir({
        projectId: "project-1",
        since: 0,
        env: { USERPROFILE: home },
      }),
      localDir,
    );
  } finally {
    rmSync(home, { recursive: true, force: true });
  }
});

const fixture = {
  info: { id: "session" },
  messages: [
    { id: "u1", type: "user", time: { created: 100 } },
    {
      id: "a1",
      type: "assistant",
      time: { created: 200 },
      tokens: { input: 500, output: 20, reasoning: 5, cache: { read: 10 } },
      content: [
        { type: "text", text: "REVIEW_SENTINEL_REDACTED_BODY" },
        tool("t1", "shell", 200, 200, 1_200),
        tool("t2", "read", 200, 1_200, 1_700, "error"),
      ],
    },
    {
      id: "a2",
      type: "assistant",
      time: { created: 300 },
      tokens: { input: 1_500, output: 30, reasoning: 10, cache: { read: 20 } },
      content: [tool("t3", "read", 300, 1_700, 2_000), tool("t4", "read", 300, 2_000, 2_300)],
    },
    {
      id: "a3",
      type: "assistant",
      time: { created: 400 },
      content: [tool("t5", "read", 400, 2_300, 2_600)],
    },
    { id: "s1", type: "synthetic", time: { created: 500 } },
  ],
};

test("parses an export with a leading session-id line", () => {
  const raw = `session-1\n${JSON.stringify(fixture)}`;
  assert.deepEqual(parseSessionExport(raw), fixture);
  assert.deepEqual(parseSessionExport(JSON.stringify(fixture)), fixture);
  assert.throws(() => parseSessionExport("not json"), /invalid session export/);
});

test("summarizes messages, tools, durations, errors and token peaks", () => {
  const result = summarizeSession(fixture);
  assert.equal(result.messages, 5);
  assert.equal(result.tools, 5);
  assert.deepEqual(result.byType, { user: 1, assistant: 3, synthetic: 1 });
  assert.deepEqual(result.byName, { shell: 1, read: 4 });
  assert.deepEqual(result.byStatus, { completed: 4, error: 1 });
  assert.equal(result.toolMs, 2_400);
  assert.equal(result.toolMinutes, 0);
  assert.equal(result.errorCount, 1);
  assert.deepEqual(result.errorsByTool, { read: 1 });
  assert.equal(result.errorsTruncated, false);
  assert.equal(result.errors.length, 1);
  assert.equal(result.errors[0].id, "t2");
  assert.equal(result.tokenPeaks[0].input, 1_500);
  assert.equal(result.slowest[0].id, "t1");
  assert.equal(JSON.stringify(result).includes("REVIEW_SENTINEL_REDACTED_BODY"), false);
});

test("detects repeated same-tool runs", () => {
  const result = summarizeSession(fixture);
  assert.ok(result.repeats.some((entry) => entry.name === "read" && entry.count === 4));
});

test("groups truncated first-line error messages without dumping tool bodies", () => {
  const errorTool = (id, name, message) => ({
    type: "tool",
    id,
    name,
    state: { status: "error", error: { message }, time: { ran: 0, completed: 1 } },
  });
  const repeated = "[shell-deny-hint] blocked command\nfull body must stay out";
  const longLine = `${"x".repeat(180)}\nsecond line`;
  const summary = summarizeSession({
    info: {},
    messages: [
      {
        id: "a1",
        type: "assistant",
        time: { created: 1 },
        content: [
          errorTool("e1", "shell", repeated),
          errorTool("e2", "shell", repeated),
          errorTool("e3", "edit", "  Could not find oldString  \nclosest lines"),
          errorTool("e4", "edit", longLine),
        ],
      },
    ],
  });
  assert.deepEqual(summary.errorMessages[0], {
    message: "[shell-deny-hint] blocked command",
    count: 2,
  });
  assert.equal(summary.errorMessages[1].message, "Could not find oldString");
  assert.equal(Array.from(summary.errorMessages[2].message).length, 160);
  assert.ok(summary.errorMessages[2].message.endsWith("…"));
  const serialized = JSON.stringify(summary);
  assert.equal(serialized.includes("full body must stay out"), false);
  assert.equal(serialized.includes("second line"), false);
  assert.equal(summary.errorMessagesTruncated, false);
});

test("caps grouped error messages at 12 distinct headlines", () => {
  const errors = Array.from({ length: 15 }, (_, index) => ({
    type: "tool",
    id: `e${index}`,
    name: "edit",
    state: {
      status: "error",
      error: { message: `failure ${index}` },
      time: { ran: 0, completed: 1 },
    },
  }));
  const summary = summarizeSession({
    info: {},
    messages: [{ id: "a1", type: "assistant", time: { created: 1 }, content: errors }],
  });
  assert.equal(summary.errorMessages.length, 12);
  assert.equal(summary.errorMessagesTruncated, true);
});

test("caps the error id list and groups error counts by tool", () => {
  const errors = Array.from({ length: 25 }, (_, index) =>
    tool(`e${index}`, index % 2 === 0 ? "read" : "shell", 1, 0, 1, "error"),
  );
  const summary = summarizeSession({
    info: {},
    messages: [{ id: "a1", type: "assistant", time: { created: 1 }, content: errors }],
  });
  assert.equal(summary.errorCount, 25);
  assert.deepEqual(summary.errorsByTool, { read: 13, shell: 12 });
  assert.equal(summary.errors.length, 20);
  assert.equal(summary.errorsTruncated, true);
});

test("counts direct codegraph_explore tool calls without emitting gap flags", () => {
  const manyReads = Array.from({ length: 101 }, (_, index) => tool(`r${index}`, "read", 1, 0, 1));
  const withReads = {
    info: {},
    messages: [{ id: "a1", type: "assistant", time: { created: 1 }, content: manyReads }],
  };
  const readSummary = summarizeSession(withReads);
  assert.equal(readSummary.codegraphCalls, 0);
  assert.equal("codegraphGap" in readSummary, false);
  assert.equal("codegraphGapUnverifiable" in readSummary, false);

  const withExplore = {
    info: {},
    messages: [
      {
        id: "a1",
        type: "assistant",
        time: { created: 1 },
        content: [
          ...manyReads,
          tool("c1", "codegraph_explore", 1, 0, 1),
          tool("c2", "codegraph_explore", 1, 0, 1),
        ],
      },
    ],
  };
  const summary = summarizeSession(withExplore);
  assert.equal(summary.codegraphCalls, 2);
  assert.equal("codegraphGap" in summary, false);
});

test("sanitized summaries preserve measurements, count shells and reject unverifiable time slices", () => {
  const native = {
    info: {},
    messages: [
      {
        id: "a",
        type: "assistant",
        time: { created: 10 },
        parts: [
          {
            type: "tool",
            name: "pwsh",
            state: { status: "completed", time: { ran: 100, completed: 71_100 } },
          },
        ],
      },
    ],
  };
  assert.equal(collectShellCallWindows(native).length, 1);
  const summary = summarizeSession({
    messagesRedacted: true,
    tools: 1,
    byName: { pwsh: 1 },
    byStatus: { completed: 1 },
    toolMs: 0,
    shellOver60s: 1,
    errorCount: 0,
    errorsByTool: {},
    shellCalls: 1,
  });
  assert.equal(summary.tools, 1);
  assert.equal(summary.byName.pwsh, 1);
  assert.equal(summary.toolMs, 0);
  assert.equal(summary.shellOver60s, 1);
  assert.equal(summary.shellMatch.mode, "window-only");
  assert.throws(
    () =>
      summarizeSession(
        { messagesRedacted: true, tools: 1, byName: { pwsh: 1 }, byStatus: { completed: 1 } },
        { since: 20 },
      ),
    /full event timeline/,
  );
  const broken = summarizeSession({
    messagesRedacted: true,
    tools: 9,
    byName: {},
    byStatus: { completed: 1 },
    errorCount: 0,
    errorsByTool: { pwsh: 1 },
  });
  assert.deepEqual(broken.warnings.sort(), [
    "errorCount<errorsByTool",
    "tools!=byName",
    "tools!=byStatus",
  ]);
});

test("filters messages and tools by epoch milliseconds", () => {
  const result = summarizeSession(fixture, { since: 300 });
  assert.equal(result.segmentStart, 300);
  assert.equal(result.messages, 3);
  assert.equal(result.tools, 3);
  assert.equal(result.byName.shell, undefined);
  assert.equal(result.byName.read, 3);
  assert.equal(result.errors.length, 0);
});
