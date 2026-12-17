import test from "node:test";
import { spawnSync } from "node:child_process";
import assert from "node:assert/strict";
import {
  mkdirSync,
  mkdtempSync,
  readFileSync,
  readdirSync,
  lstatSync,
  rmSync,
  statSync,
  utimesSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import {
  applyOverlayText,
  buildDesiredTree,
  commitTreePlans,
  parseOverlay,
  planTreeWrite,
  removeGitignoreSkillEntries,
  retrySync,
  syncSkillTree,
  writeSkillUpdateReport,
} from "./skills-sync.mjs";

const overlayDir = fileURLToPath(new URL("../skills-overlays/domain-modeling/", import.meta.url));

const pristineGlossaryFormat = `# GLOSSARY.md Format

**Invoice**:
A request for payment for an **Order**, sent to its **Customer** after delivery.
_Avoid_: Bill, payment request

**Customer**:
A person or organization that places an **Order**.
_Avoid_: Client, buyer, account

## Rules

- **Be opinionated.** When multiple words exist for the same concept, pick the best one and list the others under _Avoid_.
- **Keep definitions tight.** One or two sentences max. Define what it IS, not what it does.
- **Bold other glossary terms inside a definition.** When a definition mentions another term, write it as \`**Order**\`, and let the sentence around it say how the two relate.
- **Only include terms specific to this project's context.**
- **Group terms under subheadings** when natural clusters emerge. If all terms belong to a single cohesive area, a flat list is fine.

## Single vs multi-context repos
`;

test("domain-modeling overlays apply independently to pristine upstream content", () => {
  const overlays = readdirSync(overlayDir)
    .filter((name) => name.endsWith(".overlay"))
    .sort()
    .map((name) => ({ name, ...parseOverlay(readFileSync(join(overlayDir, name), "utf8")) }))
    .filter((overlay) => overlay.target === "GLOSSARY-FORMAT.md");
  assert.ok(overlays.length >= 3, "expected separate example, rule, and insertion overlays");

  let text = pristineGlossaryFormat;
  for (const overlay of overlays) {
    assert.ok(overlay.find.length <= 300, `${overlay.name} anchor spans too much upstream text`);
    text = applyOverlayText(text, overlay, overlay.name);
    assert.equal(
      applyOverlayText(text, overlay, overlay.name),
      text,
      `${overlay.name} must be idempotent`,
    );
  }

  const example = text.split("## Rules")[0];
  assert.match(example, /A person or organization that places an Order\./);
  assert.match(
    example,
    /A request for payment for an Order, sent to its Customer after delivery\./,
  );
  assert.doesNotMatch(example, /\*\*Order\*\*/);
  assert.doesNotMatch(example, /sent to its \*\*Customer\*\*/);
  assert.match(text, /Reference other glossary terms in plain text or with Markdown links\./);
  assert.match(text, /No emphasis in definitions\./);
});

test("tolerates the `--` that pnpm forwards before the command", () => {
  // 文档用法是 `pnpm run skills:mirror -- --all`，pnpm 会把 `--` 一起传进来；这里用无副作用的 `help` 验证解析。
  const script = fileURLToPath(new URL("./skills-sync.mjs", import.meta.url));
  const result = spawnSync(process.execPath, [script, "--", "help"], { encoding: "utf8" });
  assert.equal(result.status, 0, result.stderr);
  assert.match(result.stdout, /skills:<command>/);
});

/** Temp source/destination pair for the incremental-sync tests. */
function makeTrees() {
  const root = mkdtempSync(join(tmpdir(), "adl-skill-sync-"));
  const src = join(root, "src");
  const dest = join(root, "dest");
  mkdirSync(join(src, "assets"), { recursive: true });
  writeFileSync(join(src, "SKILL.md"), "# Skill\n");
  writeFileSync(join(src, "assets", "a.txt"), "a");
  return { root, src, dest };
}

const OPTIONS = { dryRun: false, batchSize: 100, pauseMs: 0 };

test("syncing unchanged content writes nothing (no watcher events)", async () => {
  const { root, src, dest } = makeTrees();
  try {
    const first = await syncSkillTree(src, dest, OPTIONS);
    assert.equal(first.copied, 2);

    const second = await syncSkillTree(src, dest, OPTIONS);
    assert.deepEqual(
      { copied: second.copied, removed: second.removed, unchanged: second.unchanged },
      { copied: 0, removed: 0, unchanged: 2 },
    );
    assert.equal(readFileSync(join(dest, "SKILL.md"), "utf8"), "# Skill\n");
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});

test("sync only rewrites changed files and prunes files removed upstream", async () => {
  const { root, src, dest } = makeTrees();
  try {
    await syncSkillTree(src, dest, OPTIONS);
    writeFileSync(join(src, "SKILL.md"), "# Skill v2\n");
    rmSync(join(src, "assets", "a.txt"));
    writeFileSync(join(src, "extra.md"), "extra");

    const stats = await syncSkillTree(src, dest, OPTIONS);
    assert.deepEqual({ copied: stats.copied, removed: stats.removed }, { copied: 2, removed: 1 });
    assert.equal(readFileSync(join(dest, "SKILL.md"), "utf8"), "# Skill v2\n");
    assert.equal(readdirSync(join(dest, "assets")).length, 0);
    assert.equal(readFileSync(join(dest, "extra.md"), "utf8"), "extra");
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});

test("dry-run counts changes but touches nothing", async () => {
  const { root, src, dest } = makeTrees();
  try {
    const stats = await syncSkillTree(src, dest, { ...OPTIONS, dryRun: true });
    assert.equal(stats.copied, 2);
    assert.equal(readdirSync(root).includes("dest"), false);
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});

test("an existing junction is preserved instead of being materialised", async () => {
  const root = mkdtempSync(join(tmpdir(), "adl-skill-link-"));
  const real = join(root, "media-skill");
  const dest = join(root, "mirror-skill");
  try {
    mkdirSync(real, { recursive: true });
    writeFileSync(join(real, "SKILL.md"), "# linked\n");
    const made = spawnSync("cmd", ["/c", "mklink", "/J", dest, real], { encoding: "utf8" });
    assert.equal(made.status, 0, "mklink /J must succeed for this test");

    const stats = await syncSkillTree(real, dest, OPTIONS);
    assert.equal(stats.linked, true);
    assert.equal(stats.copied, 0);
    // Still a link, not a copied directory.
    assert.equal(lstatSync(dest).isSymbolicLink(), true);
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});

test("apply planning compares overlays against final content and skips unchanged targets", () => {
  const root = mkdtempSync(join(tmpdir(), "adl-skill-overlay-"));
  const src = join(root, "src");
  const dest = join(root, "dest");
  try {
    mkdirSync(src, { recursive: true });
    mkdirSync(dest, { recursive: true });
    writeFileSync(join(src, "SKILL.md"), "keep old wording\n");
    writeFileSync(join(dest, "SKILL.md"), "keep new wording\n");
    const overlay = {
      name: "wording.overlay",
      target: "SKILL.md",
      find: "old wording",
      replace: "new wording",
    };

    const { desired, overlayStatuses } = buildDesiredTree(src, [overlay], { label: "demo" });
    const plan = planTreeWrite(desired, dest);
    assert.equal(plan.stats.copied, 0);
    assert.equal(plan.stats.unchanged, 1);
    assert.equal(overlayStatuses.length, 1);
    assert.equal(overlayStatuses[0].name, "wording.overlay");
    assert.equal(overlayStatuses[0].status, "applied");
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});

test("all tree plans validate before any write and commit as one batch", () => {
  const root = mkdtempSync(join(tmpdir(), "adl-skill-batch-"));
  const src = join(root, "src");
  const agents = join(root, "agents");
  const mirror = join(root, "mirror");
  try {
    mkdirSync(src, { recursive: true });
    writeFileSync(join(src, "SKILL.md"), "old wording\n");
    const overlay = {
      name: "wording.overlay",
      target: "SKILL.md",
      find: "missing anchor",
      replace: "new wording",
    };
    assert.throws(
      () => buildDesiredTree(src, [overlay], { label: "demo" }),
      /anchor matched 0 times/,
    );
    assert.equal(readdirSync(root).includes("agents"), false);

    const { desired } = buildDesiredTree(src, [], { label: "demo" });
    const agentPlan = planTreeWrite(desired, agents);
    const mirrorPlan = planTreeWrite(desired, mirror);
    assert.deepEqual(agentPlan.changes, [{ rel: "SKILL.md", kind: "added" }]);
    commitTreePlans([agentPlan, mirrorPlan]);
    assert.equal(readFileSync(join(agents, "SKILL.md"), "utf8"), "old wording\n");
    assert.equal(readFileSync(join(mirror, "SKILL.md"), "utf8"), "old wording\n");
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});

test("update report lists every changed file and includes exact diffs", () => {
  const root = mkdtempSync(join(tmpdir(), "adl-skill-report-"));
  const src = join(root, "src");
  const dest = join(root, "agents", "demo");
  try {
    mkdirSync(src, { recursive: true });
    mkdirSync(dest, { recursive: true });
    writeFileSync(join(src, "SKILL.md"), "new wording\n");
    writeFileSync(join(src, "added.md"), "fresh file\n");
    writeFileSync(join(dest, "SKILL.md"), "old wording\n");
    writeFileSync(join(dest, "removed.md"), "obsolete\n");

    const { desired } = buildDesiredTree(src, [], { label: "demo" });
    const plan = planTreeWrite(desired, dest);
    const reportPath = join(root, "report.md");
    const written = writeSkillUpdateReport(
      [
        {
          name: "demo",
          plan,
          overlays: [],
          mirrorDirs: [".opencode/skills", ".trae/skills"],
          descriptionChange: { old: "old description", new: "new description" },
        },
      ],
      { reportPath },
    );
    assert.equal(written, reportPath);
    const report = readFileSync(reportPath, "utf8");
    assert.match(report, /### demo/);
    assert.match(report, /`~` `SKILL\.md`/);
    assert.match(report, /`\+` `added\.md`/);
    assert.match(report, /`-` `removed\.md`/);
    assert.match(report, /-old wording/);
    assert.match(report, /\+new wording/);
    assert.match(report, /\.opencode\/skills\/demo/);
    assert.match(report, /\.trae\/skills\/demo/);
    assert.match(report, /上游 description 变化/);
    assert.match(report, /旧：old description/);
    assert.match(report, /新：new description/);
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});

test("retrySync retries transient failures with backoff and eventually rethrows", () => {
  const delays = [];
  let attempts = 0;
  const value = retrySync(
    (attempt) => {
      attempts = attempt;
      if (attempt < 3) throw new Error("tls");
      return "ok";
    },
    { attempts: 4, baseDelayMs: 100, sleep: (ms) => delays.push(ms) },
  );
  assert.equal(value, "ok");
  assert.equal(attempts, 3);
  assert.deepEqual(delays, [100, 200]);

  let failedAttempts = 0;
  assert.throws(
    () =>
      retrySync(
        () => {
          failedAttempts += 1;
          throw new Error("still down");
        },
        { attempts: 3, baseDelayMs: 1, sleep: () => {} },
      ),
    /still down/,
  );
  assert.equal(failedAttempts, 3);
});

test("removeGitignoreSkillEntries removes only that skill's three tree entries", () => {
  const text = [
    ".agents/skills/demo/",
    ".opencode/skills/demo/",
    ".trae/skills/demo/",
    ".agents/skills/demo-extra/",
    ".opencode/skills/other/",
    "",
  ].join("\n");
  const { text: next, removed } = removeGitignoreSkillEntries(text, "demo");
  assert.equal(removed, 3);
  assert.equal(next, ".agents/skills/demo-extra/\n.opencode/skills/other/\n");
});

test("buildDesiredTree reports newestMtimeMs from the same file stats walk and reuses a supplied digest cache", () => {
  const root = mkdtempSync(join(tmpdir(), "adl-skill-desired-stats-"));
  const src = join(root, "src");
  try {
    mkdirSync(src, { recursive: true });
    const older = join(src, "SKILL.md");
    const newer = join(src, "references", "deep.md");
    mkdirSync(join(src, "references"), { recursive: true });
    writeFileSync(older, "a\n");
    writeFileSync(newer, "b\n");
    utimesSync(older, new Date(1_000), new Date(1_000));
    utimesSync(newer, new Date(2_000), new Date(2_000));
    const lookups = [];
    const cache = {
      lookup(fullPath, stat) {
        lookups.push({ fullPath, size: stat.size, mtimeMs: stat.mtimeMs });
        return "cached-digest";
      },
      remember() {},
    };
    const built = buildDesiredTree(src, [], { digestCache: cache });
    assert.equal(built.newestMtimeMs, 2_000);
    assert.equal(built.desired.get("SKILL.md").digest, "cached-digest");
    assert.equal(built.desired.get("references/deep.md").digest, "cached-digest");
    assert.equal(lookups.length, 2);
    assert.equal(
      lookups.some((entry) => entry.fullPath === older && entry.size === 2),
      true,
    );
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});

test("planTreeWrite trusts a matching source stat as unchanged fast path and hashes when mtime drifts", () => {
  const root = mkdtempSync(join(tmpdir(), "adl-skill-stat-fastpath-"));
  const src = join(root, "src");
  const dest = join(root, "dest");
  try {
    mkdirSync(src, { recursive: true });
    const srcFile = join(src, "SKILL.md");
    const destFile = join(dest, "SKILL.md");
    writeFileSync(srcFile, "same\n");
    utimesSync(srcFile, new Date(100_000), new Date(200_000));
    mkdirSync(dest, { recursive: true });
    writeFileSync(destFile, "diff\n");
    const sourceStat = statSync(srcFile);
    utimesSync(destFile, new Date(100_000), new Date(200_000));

    const { desired } = buildDesiredTree(src, [], { label: "demo" });
    // Same size + mtime: trusted as unchanged without reading (deliberate fast path).
    const fast = planTreeWrite(desired, dest);
    assert.equal(fast.writes.length, 0);
    assert.equal(fast.stats.unchanged, 1);

    // Bumped mtime: falls back to digest comparison and sees the content diff.
    const later = new Date(sourceStat.mtimeMs + 5_000);
    utimesSync(destFile, later, later);
    const checked = planTreeWrite(desired, dest);
    assert.equal(checked.writes.length, 1);
    assert.equal(checked.changes[0].kind, "modified");
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});
