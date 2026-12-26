/**
 * Claim / close / inspect session-registry entries for the current worktree.
 *
 * Usage:
 *   pnpm --dir adlo run worktree:session -- list
 *   pnpm --dir adlo run worktree:session -- claim skills-refresh-2026-11-22 --scope "adlo/scripts/**"
 *   pnpm --dir adlo run worktree:session -- close skills-refresh-2026-11-22 --status merged --merge-commit <sha>
 *   pnpm --dir adlo run worktree:session -- auto-close --note "auto-closed after commit <sha>"
 *   pnpm --dir adlo run worktree:session -- check
 *
 * The registry lives outside the repo at `<root>-worktrees/.sessions/*.json`.
 * `check` is the pre-commit guard: non-stale active entries must name the
 * current branch (stale claims only print a NOTE).
 */
import fs from "node:fs";
import path from "node:path";
import process from "node:process";
import { spawnSync } from "node:child_process";
import { fileURLToPath } from "node:url";
import {
  blockingClaims,
  closeActiveSessions,
  findRecentAutoClosedSession,
  formatAge,
  readActiveSessions,
  sessionsDirFor,
  staleClaims,
  staleTakeoverHint,
} from "./worktree-registry.mjs";

const repoRoot = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");

function git(args, cwd = repoRoot) {
  const result = spawnSync("git", ["-C", cwd, ...args], { encoding: "utf8" });
  return result.status === 0 ? (result.stdout ?? "").trim() : "";
}

function currentWorktree() {
  const toplevel = git(["rev-parse", "--show-toplevel"]);
  if (!toplevel) {
    throw new Error("not inside a git worktree");
  }
  return {
    toplevel,
    branch: git(["branch", "--show-current"]) || "—",
    slot: path.basename(toplevel),
  };
}

/** 收口提示：关闭自己的会话后仍有哪些他人 active claim，以及用户批准后的处理命令。 */
export function remainingActiveHint(remaining) {
  if (remaining.length === 0) {
    return [];
  }
  const names = remaining.map(({ record, name }) => record.session ?? name).join(", ");
  return [
    `[worktree:session] NOTE: other active claim(s) remain: ${names}`,
    "[worktree:session] after user approval, retire one with: pnpm --dir adlo run worktree:session -- close <old-session> --status done",
    "[worktree:session] or inspect stale ones with: pnpm --dir adlo run worktree:sessions -- --stale-only",
  ];
}

/** 子代理提交提示：派生的子代理 session id 与登记 owner 不同时，给出 commit-only 环境变量做法。 */
export function delegatedCommitHint(foreign) {
  const owner = foreign
    .map(({ record }) => record?.owner)
    .find((value) => typeof value === "string" && value.length > 0);
  if (!owner) return null;
  return `[worktree:session] delegated subagent? retry the commit with OPENCODE_SESSION_ID=${owner} (commit-only env), or let the parent session commit.`;
}

function writeEntry(dir, record) {
  fs.mkdirSync(dir, { recursive: true });
  const file = path.join(dir, `${record.session}.json`);
  fs.writeFileSync(file, `${JSON.stringify(record, null, 2)}\n`, "utf8");
  return file;
}

function readEntry(file) {
  return JSON.parse(fs.readFileSync(file, "utf8"));
}

export function parseArgs(argv) {
  const first = argv[0] ?? "list";
  const help = first === "help" || first === "--help" || first === "-h";
  const options = {
    command: help ? "help" : first,
    name: null,
    scopes: [],
    contracts: [],
    note: null,
    force: false,
    keepActive: false,
    status: "done",
    mergedInto: "main",
    mergeCommit: null,
    help,
  };
  const positional = [];
  for (let index = 1; index < argv.length; index += 1) {
    const arg = argv[index];
    if (arg === "--scope") {
      options.scopes.push(argv[++index] ?? "");
    } else if (arg === "--contract") {
      options.contracts.push(argv[++index] ?? "");
    } else if (arg === "--note") {
      options.note = argv[++index] ?? "";
    } else if (arg === "--status") {
      options.status = argv[++index] ?? "done";
    } else if (arg === "--merged-into") {
      options.mergedInto = argv[++index] ?? "main";
    } else if (arg === "--merge-commit") {
      options.mergeCommit = argv[++index] ?? null;
    } else if (arg === "--force") {
      options.force = true;
    } else if (arg === "--keep-active") {
      options.keepActive = true;
    } else if (arg === "--help" || arg === "-h") {
      options.help = true;
    } else if (arg.startsWith("--")) {
      throw new Error(`unknown option: ${arg}`);
    } else {
      positional.push(arg);
    }
  }
  options.name = positional[0] ?? null;
  return options;
}

function printUsage() {
  console.log(
    [
      "Usage: pnpm --dir adlo run worktree:session -- <command> [options]",
      "",
      "  list                         list registry entries",
      "  claim <name>                 claim this worktree for <name>",
      "    --scope <glob>             repeatable; recorded in the entry",
      "    --contract <glob>          repeatable; recorded in the entry",
      "    --note <text>              session note",
      "    --force                    take over another active session",
      "    --keep-active              multi-commit mode: auto-close after commit leaves it active until explicit close",
      "  close <name>                 close this session",
      "    --status done|merged       default done",
      "    --merged-into <branch>     default main",
      "    --merge-commit <sha>       optional",
      "    --note <text>              closure note",
      "  auto-close                   close the current worktree branch's active session(s)",
      "    --status done|merged       default done",
      "    --merged-into <branch>     default main",
      "    --merge-commit <sha>       optional",
      "    --note <text>              closure note",
      "  check                        fail if a non-stale active entry names another branch",
    ].join("\n"),
  );
}

function claim(options) {
  if (!options.name) {
    throw new Error("claim needs a session name");
  }
  const { toplevel, branch, slot } = currentWorktree();
  const active = readActiveSessions(toplevel);
  const stale = staleClaims(active).filter((entry) => entry.record.session !== options.name);
  if (stale.length > 0) {
    const staleNames = stale
      .map(({ record, name, ageMs }) => `${record.session ?? name} (${formatAge(ageMs)} stale)`)
      .join(", ");
    console.log(
      `[worktree:session] NOTE: ignoring stale claim(s) for conflict check: ${staleNames} ` +
        "(ask the user, then --reap or close them)",
    );
  }
  const conflict = blockingClaims(active).find((entry) => entry.record.session !== options.name);
  if (conflict && !options.force) {
    throw new Error(
      `worktree ${toplevel} is already claimed by ${conflict.record.session}; ` +
        "close it or pass --force after user approval",
    );
  }

  const dir = sessionsDirFor(toplevel);
  const file = path.join(dir, `${options.name}.json`);
  const existing = fs.existsSync(file) ? readEntry(file) : null;
  const history = Array.isArray(existing?.history) ? [...existing.history] : [];
  if (!history.includes(branch)) {
    history.push(branch);
  }
  const now = new Date().toISOString();
  const record = {
    session: options.name,
    mode: /-worktrees$/i.test(path.basename(path.dirname(toplevel)))
      ? "existing-worktree"
      : "main-worktree",
    slot,
    worktree: toplevel,
    branch,
    history,
    owner: process.env.OPENCODE_SESSION_ID ?? `agent-session-${now}`,
    scope: options.scopes.length > 0 ? options.scopes : (existing?.scope ?? []),
    contractFiles:
      options.contracts.length > 0 ? options.contracts : (existing?.contractFiles ?? []),
    startedAt: existing?.startedAt ?? now,
    ...(options.keepActive ? { keepActive: true } : {}),
    status: "active",
    notes: options.note ?? existing?.notes ?? "",
  };
  const written = writeEntry(dir, record);
  console.log(`[worktree:session] claimed ${options.name} on ${branch} -> ${written}`);
}

function close(options) {
  if (!options.name) {
    throw new Error("close needs a session name");
  }
  if (!["done", "merged"].includes(options.status)) {
    throw new Error(`invalid --status: ${options.status} (expected done or merged)`);
  }
  const { toplevel } = currentWorktree();
  const dir = sessionsDirFor(toplevel);
  const file = path.join(dir, `${options.name}.json`);
  if (!fs.existsSync(file)) {
    throw new Error(`session not found: ${file}`);
  }
  const record = readEntry(file);
  const now = new Date().toISOString();
  record.status = options.status;
  record.endedAt = now;
  if (options.note) {
    record.closure = options.note;
  }
  if (options.status === "merged") {
    record.mergedAt = now;
    record.mergedInto = options.mergedInto;
    if (options.mergeCommit) {
      record.mergeCommit = options.mergeCommit;
    }
  }
  const written = writeEntry(dir, record);
  console.log(`[worktree:session] closed ${options.name} as ${options.status} -> ${written}`);
  const remaining = readActiveSessions(toplevel).filter(
    ({ record: active }) => active.session !== options.name,
  );
  for (const line of remainingActiveHint(remaining)) {
    console.log(line);
  }
}

/** 自动收口当前工作树分支的活动会话登记（提交/对齐/推送后的收尾入口）。 */
function autoClose(options) {
  if (!["done", "merged"].includes(options.status)) {
    throw new Error(`invalid --status: ${options.status} (expected done or merged)`);
  }
  const { toplevel, branch, slot } = currentWorktree();
  const kept = readActiveSessions(toplevel)
    .filter(
      ({ record }) => record.keepActive === true && (!record.branch || record.branch === branch),
    )
    .map(({ record }) => record.session);
  const closed = closeActiveSessions(toplevel, {
    branch,
    skipKeepActive: true,
    status: options.status,
    mergedInto: options.mergedInto,
    mergeCommit: options.mergeCommit,
    note: options.note ?? `auto-closed on ${branch}`,
  });
  for (const session of kept) {
    console.log(
      `[worktree:session] kept active session ${session} on ${branch} (--keep-active; close explicitly when done)`,
    );
  }
  if (closed.length === 0) {
    if (kept.length === 0) {
      console.log(`[worktree:session] no active session to auto-close on ${branch} (${slot})`);
    }
    return;
  }
  for (const entry of closed) {
    console.log(
      `[worktree:session] auto-closed ${entry.record.session} as ${entry.record.status} ` +
        `on ${branch} -> ${entry.file}`,
    );
  }
}

/** 该路径是否属于需要工作树会话的可执行/配置改动（docs、rules 不算）。 */
export function isCodePath(file) {
  const normalized = file.replace(/\\/g, "/");
  if (!normalized.startsWith("adlo/") && !normalized.startsWith(".husky/")) {
    return false;
  }
  if (normalized.startsWith("adlo/docs/")) {
    return false;
  }
  if (normalized.startsWith(".husky/")) {
    return true;
  }
  if (/\.(ts|tsx|js|jsx|mjs|cjs|rs|css)$/.test(normalized)) {
    return true;
  }
  return /(?:^|\/)(?:package\.json|Cargo\.toml|Cargo\.lock|pnpm-lock\.yaml|tauri\.conf\.json)$/.test(
    normalized,
  );
}

function stagedCodeChanges() {
  return git(["diff", "--cached", "--name-only", "--diff-filter=ACMR"])
    .split(/\r?\n/)
    .map((file) => file.trim())
    .filter((file) => file && isCodePath(file));
}

/** 区分当前会话自己的 claim 与同工作树的他人 active claim（无 session id 时保留旧行为）。 */
export function classifyActiveClaims(active, selfOwner) {
  if (!selfOwner) {
    return { self: [], foreign: [] };
  }
  return {
    self: active.filter(({ record }) => record.owner === selfOwner),
    foreign: active.filter(({ record }) => record.owner !== selfOwner),
  };
}

function check() {
  const { toplevel, branch } = currentWorktree();
  const active = readActiveSessions(toplevel);
  const stale = staleClaims(active);
  for (const entry of stale) {
    console.log(
      `[worktree:session] NOTE: ignoring stale active claim: ${entry.record.session} ` +
        `(${entry.record.branch ?? "—"}, ${formatAge(entry.ageMs)} stale); ` +
        `ask the user, then run: ${staleTakeoverHint(stale)}`,
    );
  }
  const blocking = blockingClaims(active);
  if (blocking.length === 0) {
    // main 是集成分支，不要求开发会话；slot 分支上的代码提交需要有登记。
    if (branch !== "main" && stagedCodeChanges().length > 0) {
      console.error(
        "[worktree:session] no active session for this worktree, but staged code changes exist.",
      );
      console.error(
        "[worktree:session] run `pnpm --dir adlo run worktree:session -- claim <name>` before committing code (docs-only commits are exempt).",
      );
      const recent = findRecentAutoClosedSession(toplevel, { branch });
      if (recent) {
        console.error(
          `[worktree:session] last session ${recent.record.session} ${recent.record.closure}; ` +
            `re-claim to continue: pnpm --dir adlo run worktree:session -- claim ${recent.record.session}`,
        );
      }
      process.exitCode = 1;
    } else {
      console.log("[worktree:session] no active session for this worktree");
    }
    return;
  }
  let failed = false;
  for (const entry of blocking) {
    const record = entry.record;
    if (record.branch && record.branch !== branch) {
      console.error(
        `[worktree:session] ${record.session} is active on branch ${record.branch}, ` +
          `but this worktree is on ${branch}`,
      );
      failed = true;
    } else {
      console.log(`[worktree:session] active: ${record.session} (${record.branch ?? "—"})`);
    }
  }
  const selfOwner = process.env.OPENCODE_SESSION_ID ?? "";
  const { self: selfClaims, foreign } = classifyActiveClaims(blocking, selfOwner);
  if (foreign.length > 0) {
    const names = foreign.map(({ record }) => record.session).join(", ");
    if (selfClaims.length === 0) {
      console.error(
        `[worktree:session] foreign active claim(s) on this worktree: ${names}; this session is not registered.`,
      );
      console.error(
        '[worktree:session] after user approval run: pnpm --dir adlo run worktree:session -- claim <session-name> --force --note "reuse approved by user"',
      );
      console.error(
        "[worktree:session] then retry (worktree:env -- --allow-shared suppresses the env block), or close the old entry after user approval: pnpm --dir adlo run worktree:session -- close <old-session> --status done",
      );
      const hint = delegatedCommitHint(foreign);
      if (hint) console.error(hint);
      failed = true;
    } else {
      console.log(
        `[worktree:session] WARN shared claim: ${names} also active on this worktree (self: ${selfClaims
          .map(({ record }) => record.session)
          .join(", ")})`,
      );
    }
  }
  if (failed) {
    process.exitCode = 1;
  }
}

function list() {
  const { toplevel } = currentWorktree();
  const dir = sessionsDirFor(toplevel);
  let names;
  try {
    names = fs
      .readdirSync(dir)
      .filter((name) => name.endsWith(".json"))
      .sort();
  } catch {
    console.log(`[worktree:session] no registry at ${dir}`);
    return;
  }
  console.log(`[worktree:session] ${dir}`);
  for (const name of names) {
    const file = path.join(dir, name);
    try {
      const record = readEntry(file);
      const age = formatAge(Math.max(0, Date.now() - fs.statSync(file).mtimeMs));
      console.log(
        `  ${String(record.status ?? "unknown").padEnd(7)} ${String(record.slot ?? "—").padEnd(8)} ` +
          `${age.padStart(6)}  ${record.session ?? name}`,
      );
    } catch {
      console.log(`  INVALID  ${name}`);
    }
  }
}

function main() {
  let options;
  try {
    options = parseArgs(process.argv.slice(2));
  } catch (error) {
    console.error(`[worktree:session] ${error.message}`);
    printUsage();
    process.exit(2);
  }
  if (options.help) {
    printUsage();
    return;
  }
  try {
    if (options.command === "list") {
      list();
    } else if (options.command === "claim") {
      claim(options);
    } else if (options.command === "close") {
      close(options);
    } else if (options.command === "auto-close") {
      autoClose(options);
    } else if (options.command === "check") {
      check();
    } else {
      throw new Error(`unknown command: ${options.command}`);
    }
  } catch (error) {
    console.error(`[worktree:session] ${error.message}`);
    process.exit(1);
  }
}

const invoked = process.argv[1] ? path.resolve(process.argv[1]) : "";
if (invoked === fileURLToPath(import.meta.url)) {
  main();
}
