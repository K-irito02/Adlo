/**
 * Inspect the out-of-repo session registry (`<worktree-pool>/.sessions/*.json`)
 * and optionally close out `active` entries that have gone stale.
 *
 * Why: finished sessions are often never marked done/paused, so every cleanup
 * run has to ask the user whether a "active" entry is real. This is the tool the
 * skill means by "先向用户确认" — it turns that into a deterministic step.
 *
 * Usage:
 *   pnpm run worktree:sessions                          # list everything
 *   pnpm run worktree:sessions -- --stale-only          # list only stale active entries
 *   pnpm run worktree:sessions -- --reap                # mark stale actives paused (24h default)
 *   pnpm run worktree:sessions -- --reap --older-than 7d
 *   pnpm run worktree:sessions -- --purge               # delete closed entries older than 30d
 *   pnpm run worktree:sessions -- --purge --purge-after 90d --dry-run
 *
 * `--reap` also runs the purge, so the routine maintenance command keeps the
 * registry from growing without bound. Closed entries (`done` / `merged` /
 * `paused`) older than `--purge-after` (default 30d) are deleted; entries that
 * are still `active` are skipped by the purge regardless of age. Every other
 * field is preserved. This script is meant to be run by a human, not by an agent
 * on someone else's session file.
 */
import fs from "node:fs";
import path from "node:path";
import process from "node:process";
import { spawnSync } from "node:child_process";
import { fileURLToPath } from "node:url";
import { formatAge, sessionsDirFor, STALE_AFTER_MS } from "./worktree-registry.mjs";

const repoRoot = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");

export function parseDuration(text) {
  const match = /^(\d+)([dh])$/i.exec(String(text ?? "").trim());
  if (!match) {
    throw new Error(`invalid duration: ${text} (expected e.g. 3d or 48h)`);
  }
  const value = Number(match[1]);
  return value * (match[2].toLowerCase() === "d" ? 24 * 60 * 60 * 1000 : 60 * 60 * 1000);
}

export function parseArgs(argv) {
  const options = {
    reap: false,
    purge: false,
    dryRun: false,
    staleOnly: false,
    olderThanMs: STALE_AFTER_MS,
    purgeAfterMs: 30 * 24 * 60 * 60 * 1000,
    help: false,
  };
  for (let index = 0; index < argv.length; index += 1) {
    const arg = argv[index];
    if (arg === "--reap") {
      options.reap = true;
    } else if (arg === "--purge") {
      options.purge = true;
    } else if (arg === "--dry-run") {
      options.dryRun = true;
    } else if (arg === "--stale-only") {
      options.staleOnly = true;
    } else if (arg === "--older-than") {
      const next = argv[index + 1];
      if (!next) {
        throw new Error("--older-than needs a value (e.g. 3d or 48h)");
      }
      options.olderThanMs = parseDuration(next);
      index += 1;
    } else if (arg === "--purge-after") {
      const next = argv[index + 1];
      if (!next) {
        throw new Error("--purge-after needs a value (e.g. 30d)");
      }
      options.purgeAfterMs = parseDuration(next);
      index += 1;
    } else if (arg === "--help" || arg === "-h") {
      options.help = true;
    } else {
      throw new Error(`unknown option: ${arg}`);
    }
  }
  return options;
}

function git(args, cwd) {
  const result = spawnSync("git", ["-C", cwd, ...args], { encoding: "utf8" });
  return result.status === 0 ? (result.stdout ?? "").trim() : "";
}

function readEntries(sessionsDir, now) {
  let names;
  try {
    names = fs.readdirSync(sessionsDir);
  } catch {
    return [];
  }
  const entries = [];
  for (const name of names) {
    if (!name.endsWith(".json")) {
      continue;
    }
    const file = path.join(sessionsDir, name);
    let record;
    try {
      record = JSON.parse(fs.readFileSync(file, "utf8"));
    } catch {
      console.log(`[worktree:sessions] WARN malformed JSON skipped: ${file}`);
      continue;
    }
    let ageMs = 0;
    try {
      ageMs = Math.max(0, now - fs.statSync(file).mtimeMs);
    } catch {
      ageMs = 0;
    }
    entries.push({ file, name, record, ageMs });
  }
  return entries;
}

function reapEntry(entry, now) {
  const stamp = new Date(now).toISOString();
  entry.record.status = "paused";
  entry.record.pausedAt = stamp;
  const note = `[reaped ${stamp} as stale active (${formatAge(entry.ageMs)})]`;
  entry.record.notes = entry.record.notes ? `${entry.record.notes} ${note}` : note;
  fs.writeFileSync(entry.file, `${JSON.stringify(entry.record, null, 2)}\n`, "utf8");
}

const CLOSED_STATUSES = new Set(["done", "merged", "paused"]);

/**
 * Age used for purging: the newest of the file mtime and the recorded closure
 * timestamps, so an entry that was closed later (or touched for notes) is not
 * deleted early. Callers filter on `status` via `CLOSED_STATUSES`.
 */
export function purgeAgeMs(entry, now) {
  let ageMs = entry.ageMs;
  for (const key of ["endedAt", "mergedAt", "pausedAt"]) {
    const stamp = Date.parse(entry.record?.[key] ?? "");
    if (Number.isFinite(stamp)) {
      ageMs = Math.min(ageMs, Math.max(0, now - stamp));
    }
  }
  return ageMs;
}

/** Closed registry entries older than `purgeAfterMs` (pure; caller deletes). */
export function selectPurgeCandidates(entries, { purgeAfterMs, now = Date.now() }) {
  return entries.filter(
    (entry) => CLOSED_STATUSES.has(entry.record?.status) && purgeAgeMs(entry, now) >= purgeAfterMs,
  );
}

function purge(entries, options, now) {
  const candidates = selectPurgeCandidates(entries, { purgeAfterMs: options.purgeAfterMs, now });
  if (candidates.length === 0) {
    console.log("[worktree:sessions] purge: nothing older than the threshold");
    return 0;
  }
  for (const entry of candidates) {
    const age = formatAge(purgeAgeMs(entry, now));
    if (options.dryRun) {
      console.log(
        `[worktree:sessions] DRY-RUN would purge ${entry.name} (${age}, ${entry.record.status})`,
      );
      continue;
    }
    try {
      fs.rmSync(entry.file, { force: true });
      console.log(`[worktree:sessions] purged ${entry.name} (${age}, ${entry.record.status})`);
    } catch (error) {
      console.error(`[worktree:sessions] purge failed for ${entry.name}: ${error.message}`);
    }
  }
  const prefix = options.dryRun ? "DRY-RUN " : "";
  console.log(
    `[worktree:sessions] ${prefix}purge: ${candidates.length} entr${candidates.length === 1 ? "y" : "ies"} older than ${formatAge(options.purgeAfterMs)}`,
  );
  return candidates.length;
}

function printUsage() {
  console.log(
    [
      "Usage: pnpm run worktree:sessions -- [options]",
      "",
      "  (no flags)                 list every registry entry",
      "  --stale-only               list only active entries older than the threshold",
      "  --older-than <24h|3d>      staleness threshold (default 24h, same as registry stale)",
      "  --reap                     mark stale active entries as paused (runs purge too)",
      "  --purge                    delete closed entries older than --purge-after",
      "  --purge-after <30d>        purge threshold (default 30d)",
      "  --dry-run                  print what purge would delete",
    ].join("\n"),
  );
}

function main() {
  let options;
  try {
    options = parseArgs(process.argv.slice(2));
  } catch (error) {
    console.error(`[worktree:sessions] ${error.message}`);
    printUsage();
    process.exit(2);
  }
  if (options.help) {
    printUsage();
    return;
  }

  const toplevel = git(["rev-parse", "--show-toplevel"], repoRoot);
  if (!toplevel) {
    console.error("[worktree:sessions] not inside a git worktree");
    process.exit(1);
  }
  const sessionsDir = sessionsDirFor(toplevel);
  if (!fs.existsSync(sessionsDir)) {
    console.log(`[worktree:sessions] no registry at ${sessionsDir}`);
    return;
  }

  const now = Date.now();
  const entries = readEntries(sessionsDir, now);
  const isStale = (entry) => entry.record.status === "active" && entry.ageMs >= options.olderThanMs;
  const selected = options.staleOnly ? entries.filter(isStale) : entries;

  console.log(
    `[worktree:sessions] ${sessionsDir} (stale after ${formatAge(options.olderThanMs)}, registry stale flag ${formatAge(
      STALE_AFTER_MS,
    )})`,
  );
  if (selected.length === 0) {
    console.log("  (none)");
  }
  for (const entry of selected) {
    const status = entry.record.status ?? "unknown";
    const marker = isStale(entry) ? "STALE " : "";
    console.log(
      `  ${marker}${String(status).padEnd(7)} ${String(entry.record.slot ?? "—").padEnd(8)} ` +
        `${formatAge(entry.ageMs).padStart(6)}  ${entry.name}`,
    );
  }

  if (!options.reap && !options.purge) {
    const stale = entries.filter(isStale).length;
    if (stale > 0) {
      console.log(
        `[worktree:sessions] ${stale} stale active entr${stale === 1 ? "y" : "ies"}; add --reap to close them out`,
      );
    }
    const purgeable = selectPurgeCandidates(entries, {
      purgeAfterMs: options.purgeAfterMs,
      now,
    }).length;
    if (purgeable > 0) {
      console.log(
        `[worktree:sessions] ${purgeable} closed entr${purgeable === 1 ? "y" : "ies"} older than ${formatAge(
          options.purgeAfterMs,
        )}; add --purge to delete them`,
      );
    }
    return;
  }

  if (options.reap) {
    const reaped = entries.filter(isStale);
    for (const entry of reaped) {
      if (options.dryRun) {
        console.log(`[worktree:sessions] DRY-RUN would reap ${entry.name} -> paused`);
        continue;
      }
      reapEntry(entry, now);
      console.log(
        `[worktree:sessions] reaped ${entry.name} -> paused (age ${formatAge(entry.ageMs)})`,
      );
    }
    const prefix = options.dryRun ? "DRY-RUN " : "";
    console.log(
      `[worktree:sessions] ${prefix}reaped ${reaped.length} entr${reaped.length === 1 ? "y" : "ies"}`,
    );
  }

  // `--reap` implies purge: the routine command keeps the registry bounded.
  // Re-read so entries that were just reaped counted at their new mtime.
  const fresh = options.dryRun ? entries : readEntries(sessionsDir, Date.now());
  if (options.purge || options.reap) {
    purge(fresh, options, Date.now());
  }
}

const entry = process.argv[1] ? path.resolve(process.argv[1]) : "";
if (entry === fileURLToPath(import.meta.url)) {
  main();
}
