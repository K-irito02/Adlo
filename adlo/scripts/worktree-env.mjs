/**
 * Print the `[ENV]` snapshot required by the parallel-branch-development skill.
 *
 * Usage: `pnpm run worktree:env` (from `adlo/` or via `pnpm --dir adlo`).
 * `--all` also prints the `[WORKTREES]` table (path / branch / base / dirty /
 * deps / session occupancy) that §3.0 asks for, so agents stop re-deriving it
 * with hand-written `git rev-list` loops.
 *
 * Exit code 2 when another session's non-stale active claim occupies this
 * worktree. Stale claims (>=24h) are advisory only: they print a NOTE and do
 * not block entering the worktree. The snapshot still prints, so the agent can show
 * the user why it stopped. The current session's own registry entry is excluded
 * from that check. Pass `--allow-shared` only after explicit user approval.
 */
import fs from "node:fs";
import path from "node:path";
import process from "node:process";
import { spawnSync } from "node:child_process";
import { fileURLToPath } from "node:url";
import { findLockedDevExecutables } from "./dev-instance.mjs";
import {
  activeClaimMessages,
  depsState,
  formatForeignSession,
  listWorktrees,
  readActiveSessions,
  sessionsDirFor,
  staleClaimNotices,
  summarizeSessions,
} from "./worktree-registry.mjs";
import { planWorktreeSkills } from "./skills-worktrees-sync.mjs";
import { codegraphIndexState } from "./codegraph-index.mjs";
import { LOCAL_REGISTRY, validateRegistry } from "./local-worktrees-sync.mjs";

const repoRoot = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");

function git(args, cwd = repoRoot) {
  const result = spawnSync("git", ["-C", cwd, ...args], { encoding: "utf8" });
  return result.status === 0 ? (result.stdout ?? "").trim() : "";
}

const toplevel = git(["rev-parse", "--show-toplevel"]);
if (!toplevel) {
  console.error("[worktree:env] not inside a git worktree");
  process.exit(1);
}

const branch = git(["branch", "--show-current"]) || "—";
const sha = git(["rev-parse", "--short", "HEAD"]) || "—";
const [behind = "?", ahead = "?"] = git(["rev-list", "--left-right", "--count", "main...HEAD"])
  .split(/\s+/)
  .filter(Boolean);
const dirty = git(["status", "--porcelain"]).split(/\r?\n/).filter(Boolean).length;
const slot = path.basename(toplevel);
const isPoolWorktree = /-worktrees$/i.test(path.basename(path.dirname(toplevel)));
const mode = isPoolWorktree ? "existing-worktree" : "main-worktree";

const active = readActiveSessions(toplevel);
const allowShared = process.argv.includes("--allow-shared");
const selfSession = process.env.OPENCODE_SESSION_ID ?? "";
const foreign = active.filter(({ record }) => !selfSession || record.owner !== selfSession);
const own = selfSession ? active.find(({ record }) => record.owner === selfSession) : null;
const registry = isPoolWorktree ? (own?.name ?? active[0]?.name ?? "missing") : "—";
const others = foreign.map(formatForeignSession);
const deps = depsState(toplevel);

const locked = findLockedDevExecutables(repoRoot);
const instance = locked.length > 0 ? locked.join(", ") : "none";
const hooks = git(["config", "--get", "core.hooksPath"]);
const hooksState = hooks === ".husky" ? "ok" : "missing";
const graphState = codegraphIndexState(repoRoot);
const graph = graphState.state;

const lines = [
  "[ENV]",
  `  toplevel : ${toplevel}`,
  `  branch   : ${branch} @ ${sha}`,
  `  base     : main 落后 ${behind} / 领先 ${ahead}`,
  `  dirty    : ${dirty}`,
  `  slot     : ${slot} / mode : ${mode}`,
  `  others   : ${others.length > 0 ? others.join(", ") : "无"}`,
  `  instance : ${instance}`,
  `  deps     : ${deps}`,
  `  hooks    : ${hooksState} / graph : ${graph}`,
  `  registry : ${registry}`,
];

console.log(lines.join("\n"));

// `registry: missing` 只表示 slot 会话尚未登记，不表示注册表目录不存在；把目录与
// 登记命令直接打出来，避免 agent 去猜/读错 `.sessions` 路径（不进入 11 行快照）。
// 主工作树不参与槽位注册表，不提示 claim。
if (isPoolWorktree && registry === "missing") {
  console.error(
    "[worktree:env] registry: no active entry for this session; claim with " +
      "`pnpm --dir adlo run worktree:session -- claim <name>` " +
      `(dir: ${sessionsDirFor(toplevel)}; usage: \`pnpm --dir adlo run worktree:session -- --help\`)`,
  );
}

const staleNotices = allowShared ? [] : staleClaimNotices(foreign);
const claimMessages = activeClaimMessages(foreign, { allowShared });
for (const message of [...staleNotices, ...claimMessages]) {
  console.error(message);
}
if (claimMessages.length > 0) {
  process.exitCode = 2;
}

if (process.argv.includes("--all")) {
  validateRegistry(LOCAL_REGISTRY);
  console.log("");
  console.log(buildWorktreeTable(toplevel));
}

if (graph === "missing") {
  console.log(
    "[worktree:env] WARN graph index missing; run: pnpm --dir adlo run setup:worktree (then retry)",
  );
} else if (graph === "stale") {
  console.log(
    `[worktree:env] WARN graph index stale (${graphState.pending} pending change(s)); run: pnpm --dir adlo run codegraph:sync (or setup:worktree)`,
  );
} else if (graph === "unknown") {
  console.log(
    "[worktree:env] WARN graph index freshness unknown; run: pnpm --dir adlo run codegraph:sync (or setup:worktree)",
  );
}
if (hooksState === "missing") {
  console.log("[worktree:env] WARN git hooks not enabled; the same setup command enables them.");
}

function buildWorktreeTable(currentToplevel) {
  const worktrees = listWorktrees(currentToplevel);
  const skillPlan = worktrees.length > 1 ? planWorktreeSkills(worktrees) : null;
  const skillDriftPaths = new Set([
    ...(skillPlan?.plans ?? []).map((item) => item.worktree.path),
    ...(skillPlan?.orphans ?? []).map((item) => item.worktree.path),
  ]);
  const skillConflictPaths = new Set(
    (skillPlan?.conflicts ?? []).flatMap((conflict) =>
      conflict.worktrees.map((item) => item.worktree),
    ),
  );
  const rows = worktrees.map((worktree) => {
    const behindAhead = worktree.branch
      ? git(["rev-list", "--left-right", "--count", `main...${worktree.branch}`], worktree.path)
          .split(/\s+/)
          .filter(Boolean)
      : [];
    const dirtyCount = git(["status", "--porcelain"], worktree.path)
      .split(/\r?\n/)
      .filter(Boolean).length;
    const skills = !skillPlan
      ? "—"
      : skillConflictPaths.has(worktree.path)
        ? "conflict"
        : skillDriftPaths.has(worktree.path)
          ? "drift"
          : "ok";
    return {
      branch: worktree.branch ?? (worktree.detached ? "(detached)" : "—"),
      base: behindAhead.length === 2 ? `${behindAhead[0]}/${behindAhead[1]}` : "—",
      dirty: String(dirtyCount),
      deps: depsState(worktree.path),
      skills,
      sessions: summarizeSessions(readActiveSessions(worktree.path)),
      path: worktree.path,
    };
  });

  const width = (header, values) =>
    Math.max(header.length, ...values.map((value) => String(value).length));
  const branchWidth = width(
    "branch",
    rows.map((row) => row.branch),
  );
  const baseHeader = "base (behind/ahead)";
  const baseWidth = width(
    baseHeader,
    rows.map((row) => row.base),
  );
  const dirtyWidth = width(
    "dirty",
    rows.map((row) => row.dirty),
  );
  const depsWidth = width(
    "deps",
    rows.map((row) => row.deps),
  );
  const skillsWidth = width(
    "skills",
    rows.map((row) => row.skills),
  );
  const sessionsWidth = width(
    "sessions",
    rows.map((row) => row.sessions),
  );

  const table = [
    "[WORKTREES]",
    `  ${"branch".padEnd(branchWidth)}  ${baseHeader.padEnd(baseWidth)}  ${"dirty".padEnd(
      dirtyWidth,
    )}  ${"deps".padEnd(depsWidth)}  ${"skills".padEnd(skillsWidth)}  ${"sessions".padEnd(
      sessionsWidth,
    )}  path`,
    ...rows.map(
      (row) =>
        `  ${row.branch.padEnd(branchWidth)}  ${row.base.padEnd(baseWidth)}  ${row.dirty.padEnd(
          dirtyWidth,
        )}  ${row.deps.padEnd(depsWidth)}  ${row.skills.padEnd(skillsWidth)}  ${row.sessions.padEnd(
          sessionsWidth,
        )}  ${row.path}`,
    ),
  ];
  if (skillPlan) {
    const issues = skillPlan.plans.length + skillPlan.orphans.length + skillPlan.conflicts.length;
    if (issues > 0) {
      table.push(
        `[worktree:env] WARN skills drift: ${skillPlan.plans.length} pending, ` +
          `${skillPlan.orphans.length} orphan, ${skillPlan.conflicts.length} conflict; ` +
          "run: pnpm --dir adlo run skills:worktrees:sync",
      );
    }
  }
  const localMode = git(
    ["status", "--porcelain", "--", "adlo/scripts/local-worktrees-sync.mjs"],
    toplevel,
  );
  const localWarnings = localMode
    ? []
    : worktrees.length > 1
      ? spawnSync(
          process.execPath,
          [path.join(toplevel, "adlo/scripts/local-worktrees-sync.mjs"), "--check"],
          { encoding: "utf8", cwd: toplevel },
        ).status === 1
        ? [
            "[worktree:env] WARN local alignment pending/conflict; run: pnpm --dir adlo run local-worktrees:check",
          ]
        : []
      : [];
  return [...table, ...localWarnings].join("\n");
}
