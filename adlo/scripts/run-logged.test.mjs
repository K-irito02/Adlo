import test from "node:test";
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { basename, dirname, join } from "node:path";
import {
  activeLoggedJobs,
  buildPaths,
  parseArgs,
  runWorker,
  startLogged,
  tailText,
  waitLogged,
  worktreeFingerprint,
  worktreeLogRoot,
} from "./run-logged.mjs";
import { acquireRedProofLock } from "./worktree-lock.mjs";

test("parses start and wait commands", () => {
  assert.deepEqual(parseArgs(["start", "--name", "check-all", "--", "pnpm", "run", "check:all"]), {
    command: "start",
    name: "check-all",
    commandText: "pnpm run check:all",
    cwd: process.cwd(),
    root: process.env.ADL_LOG_ROOT ?? undefined,
    tail: 80,
    timeoutMs: 1_800_000,
    force: false,
    help: false,
  });
  assert.deepEqual(parseArgs(["tail", "--name", "check-all", "--tail", "12"]), {
    command: "tail",
    name: "check-all",
    commandText: "",
    cwd: process.cwd(),
    root: process.env.ADL_LOG_ROOT ?? undefined,
    tail: 12,
    timeoutMs: 1_800_000,
    force: false,
    help: false,
  });
});

test("rejects unsafe names and missing start commands", () => {
  assert.throws(
    () => parseArgs(["start", "--name", "../bad", "--", "echo", "x"]),
    /invalid --name/,
  );
  assert.throws(() => parseArgs(["start", "--name", "ok"]), /missing command/);
});

test("builds stable log and result paths", () => {
  const paths = buildPaths("C:/temp/adl-logs", "check-all");
  assert.equal(paths.logPath, join("C:/temp/adl-logs", "check-all.log"));
  assert.equal(paths.resultPath, join("C:/temp/adl-logs", "check-all.json"));
  assert.equal(paths.metaPath, join("C:/temp/adl-logs", "check-all.meta.json"));
});

test("default log root is namespaced per worktree", () => {
  const slot1 = worktreeLogRoot("C:/worktrees/slot-1");
  const slot2 = worktreeLogRoot("C:/worktrees/slot-2");
  assert.notEqual(slot1, slot2);
  assert.equal(dirname(slot1), join(tmpdir(), "adl-logs"));
  assert.equal(basename(slot1), "slot-1");
  assert.equal(basename(slot2), "slot-2");
  assert.equal(buildPaths(undefined, "check-review").dir, worktreeLogRoot());
});

test("bounds log tails by line count", () => {
  assert.equal(tailText("1\n2\n3\n4\n", 2), "3\n4\n");
  assert.equal(tailText("1\n2\n", 10), "1\n2\n");
});

test("worker records complete output and success exit code", () => {
  const dir = mkdtempSync(join(tmpdir(), "adl-logged-ok-"));
  try {
    const fixture = join(dir, "ok.mjs");
    writeFileSync(fixture, 'process.stdout.write("out\\n"); process.stderr.write("err\\n");\n');
    const metaPath = join(dir, "job.meta.json");
    writeFileSync(
      metaPath,
      JSON.stringify({ name: "ok", command: `"${process.execPath}" "${fixture}"`, cwd: dir }),
    );
    const result = runWorker(metaPath);
    assert.equal(result.exitCode, 0);
    assert.match(readFileSync(join(dir, "ok.log"), "utf8"), /out/);
    assert.match(readFileSync(join(dir, "ok.log"), "utf8"), /err/);
    assert.equal(JSON.parse(readFileSync(join(dir, "ok.json"), "utf8")).exitCode, 0);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("worker preserves non-zero exit codes", () => {
  const dir = mkdtempSync(join(tmpdir(), "adl-logged-fail-"));
  try {
    const fixture = join(dir, "fail.mjs");
    writeFileSync(fixture, "process.exit(7);\n");
    const metaPath = join(dir, "job.meta.json");
    writeFileSync(
      metaPath,
      JSON.stringify({ name: "fail", command: `"${process.execPath}" "${fixture}"`, cwd: dir }),
    );
    const result = runWorker(metaPath);
    assert.equal(result.exitCode, 7);
    assert.equal(JSON.parse(readFileSync(join(dir, "fail.json"), "utf8")).exitCode, 7);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("worker preserves separator-like tokens after --", () => {
  const dir = mkdtempSync(join(tmpdir(), "adl-logged-tokens-"));
  try {
    const fixture = join(dir, "echo-args.mjs");
    writeFileSync(fixture, 'process.stdout.write(process.argv.slice(2).join(" ") + "\\n");\n');
    const metaPath = join(dir, "tokens.meta.json");
    writeFileSync(
      metaPath,
      JSON.stringify({
        name: "tokens",
        command: `"${process.execPath}" "${fixture}" --tests-only --base merge-base`,
        cwd: dir,
      }),
    );
    const result = runWorker(metaPath);
    assert.equal(result.exitCode, 0);
    assert.match(readFileSync(join(dir, "tokens.log"), "utf8"), /--tests-only --base merge-base/);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("forced rerun archives prior evidence and starts a fresh fixed-name job", async () => {
  const dir = mkdtempSync(join(tmpdir(), "adl-logged-rerun-"));
  try {
    const fixture = join(dir, "job.mjs");
    writeFileSync(fixture, 'process.stdout.write(process.argv[2] + "\\n");\n');
    const commandText = `"${process.execPath}" "${fixture}"`;
    startLogged({ name: "repeat", commandText: `${commandText} first`, cwd: dir, root: dir });
    await waitLogged({ name: "repeat", root: dir, timeoutMs: 10_000 });
    assert.match(readFileSync(join(dir, "repeat.log"), "utf8"), /first/);

    startLogged({
      name: "repeat",
      commandText: `${commandText} second`,
      cwd: dir,
      root: dir,
      force: true,
    });
    await waitLogged({ name: "repeat", root: dir, timeoutMs: 10_000 });
    assert.match(readFileSync(join(dir, "repeat.log"), "utf8"), /second/);
    const archived = readdirSync(dir).filter((name) => name.startsWith("repeat.previous-"));
    assert.equal(archived.length, 1);
    assert.match(readFileSync(join(dir, archived[0], "repeat.log"), "utf8"), /first/);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("activeLoggedJobs lists only live jobs without result files", () => {
  const dir = mkdtempSync(join(tmpdir(), "adl-logged-active-"));
  try {
    writeFileSync(
      join(dir, "running.meta.json"),
      JSON.stringify({ name: "running", workerPid: process.pid, startedAt: "now" }),
    );
    writeFileSync(
      join(dir, "done.meta.json"),
      JSON.stringify({ name: "done", workerPid: process.pid, startedAt: "now" }),
    );
    writeFileSync(join(dir, "done.json"), JSON.stringify({ exitCode: 0 }));
    assert.deepEqual(
      activeLoggedJobs(dir).map((job) => job.name),
      ["running"],
    );
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("startLogged refuses to start while review:red-proof holds the worktree lock", () => {
  const dir = mkdtempSync(join(tmpdir(), "adl-logged-blocked-"));
  try {
    const release = acquireRedProofLock({ test: "src/a.test.ts" }, dir);
    try {
      assert.throws(
        () =>
          startLogged({
            name: "gate",
            commandText: `"${process.execPath}" -e ""`,
            cwd: dir,
            root: dir,
            worktreeRoot: dir,
          }),
        /red-proof is mutating source files/,
      );
    } finally {
      release();
    }
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("worker completes after the short-lived starter process disconnects", async () => {
  const dir = mkdtempSync(join(tmpdir(), "adl-logged-disconnect-"));
  try {
    const job = join(dir, "job.mjs");
    writeFileSync(job, 'process.stdout.write("survived\\n"); process.exit(5);\n');
    const runnerUrl = new URL("./run-logged.mjs", import.meta.url).href;
    const starter = join(dir, "starter.mjs");
    writeFileSync(
      starter,
      `import { startLogged } from ${JSON.stringify(runnerUrl)};\n` +
        `startLogged({ name: "disconnect", commandText: ${JSON.stringify(`"${process.execPath}" "${job}"`)}, cwd: ${JSON.stringify(dir)}, root: ${JSON.stringify(dir)} });\n`,
    );
    const started = spawnSync(process.execPath, [starter], { encoding: "utf8" });
    assert.equal(started.status, 0, started.stderr);
    const result = await waitLogged({ name: "disconnect", root: dir, timeoutMs: 10_000 });
    assert.equal(result.exitCode, 5);
    assert.match(readFileSync(join(dir, "disconnect.log"), "utf8"), /survived/);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("detached start can be awaited and returns the child exit code", async () => {
  const dir = mkdtempSync(join(tmpdir(), "adl-logged-detached-"));
  try {
    const fixture = join(dir, "job.mjs");
    writeFileSync(fixture, 'process.stdout.write("finished\\n");\n');
    const started = startLogged({
      name: "detached",
      commandText: `"${process.execPath}" "${fixture}"`,
      cwd: dir,
      root: dir,
    });
    assert.ok(started.pid > 0);
    const result = await waitLogged({ name: "detached", root: dir, timeoutMs: 10_000 });
    assert.equal(result.exitCode, 0);
    assert.match(readFileSync(join(dir, "detached.log"), "utf8"), /finished/);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("worktreeFingerprint detects input drift and waitLogged marks stale results", async () => {
  const dir = mkdtempSync(join(tmpdir(), "adl-logged-stale-"));
  try {
    assert.equal(worktreeFingerprint(dir), null);
    const git = (args) => spawnSync("git", ["-C", dir, ...args], { encoding: "utf8" });
    assert.equal(git(["init", "-q"]).status, 0);
    git(["config", "user.email", "test@example.com"]);
    git(["config", "user.name", "test"]);
    writeFileSync(join(dir, "tracked.txt"), "one\n");
    git(["add", "tracked.txt"]);
    git(["commit", "-q", "-m", "init"]);
    const before = worktreeFingerprint(dir);
    assert.ok(before);
    writeFileSync(join(dir, "tracked.txt"), "two\n");
    assert.notEqual(worktreeFingerprint(dir), before);

    const fixture = join(dir, "slow.mjs");
    writeFileSync(fixture, "setTimeout(() => process.stdout.write('done\\n'), 150);\n");
    startLogged({
      name: "stale",
      commandText: `"${process.execPath}" "${fixture}"`,
      cwd: dir,
      root: dir,
    });
    writeFileSync(join(dir, "tracked.txt"), "changed while running\n");
    const result = await waitLogged({ name: "stale", root: dir, timeoutMs: 10_000 });
    assert.equal(result.exitCode, 0);
    assert.equal(result.stale, true);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("reports the log tail when a worker exits without a result file", async () => {
  const dir = mkdtempSync(join(tmpdir(), "adl-logged-dead-"));
  try {
    writeFileSync(
      join(dir, "dead.meta.json"),
      JSON.stringify({ name: "dead", root: dir, workerPid: 999_999 }),
    );
    writeFileSync(join(dir, "dead.log"), "line one\nline two\nfailed here\n");
    await assert.rejects(
      () => waitLogged({ name: "dead", root: dir, tail: 2, timeoutMs: 5_000 }),
      (error) => {
        assert.match(error.message, /stopped without a result file/);
        assert.match(error.message, /log=.*dead\.log/);
        assert.match(error.message, /line two\nfailed here/);
        return true;
      },
    );
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("marks an empty log when a worker exits without a result file", async () => {
  const dir = mkdtempSync(join(tmpdir(), "adl-logged-dead-empty-"));
  try {
    writeFileSync(
      join(dir, "dead.meta.json"),
      JSON.stringify({ name: "dead", root: dir, workerPid: 999_999 }),
    );
    writeFileSync(join(dir, "dead.log"), "");
    await assert.rejects(
      () => waitLogged({ name: "dead", root: dir, timeoutMs: 5_000 }),
      /\(log is empty\)/,
    );
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});
