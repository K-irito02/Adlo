#!/usr/bin/env node
/**
 * Stop this worktree's prototype static server (`pnpm run prototype:stop`).
 *
 * Only the pid recorded in `<adlo>/.adl-instance/prototype-server.json` is
 * targeted, and only after the listener on that port presents the same per-run
 * token; another worktree's prototype server or an installed app is untouched.
 */
import path from "node:path";
import process from "node:process";
import { fileURLToPath } from "node:url";
import { resolveInstance } from "./instance-id.mjs";
import { stopPrototypeInstance } from "./prototype-instance.mjs";

const repoRoot = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const instance = resolveInstance({ repoRoot });
const result = await stopPrototypeInstance(repoRoot, { stateDir: instance.stateDir });

switch (result.status) {
  case "missing":
    console.log("[prototype:stop] nothing registered for this worktree");
    break;
  case "stale":
    console.log(
      `[prototype:stop] cleared stale marker (port=${result.port}, pid=${result.pid} not running)`,
    );
    break;
  case "stopped":
    console.log(`[prototype:stop] stopped pid=${result.pid} port=${result.port}`);
    break;
  case "corrupt":
    console.error(`[prototype:stop] marker is unreadable or invalid: ${result.markerPath}`);
    process.exitCode = 1;
    break;
  case "mismatch":
    console.error(
      `[prototype:stop] refused: port ${result.port} responded with a different instance token ` +
        "(another worktree's server or an unrelated listener); marker left untouched.",
    );
    process.exitCode = 1;
    break;
  case "still-listening":
    console.error(
      `[prototype:stop] port ${result.port} is still listening after stopping pid=${result.pid}; marker kept.`,
    );
    process.exitCode = 1;
    break;
  default:
    console.error(`[prototype:stop] unexpected status: ${result.status}`);
    process.exitCode = 1;
}
