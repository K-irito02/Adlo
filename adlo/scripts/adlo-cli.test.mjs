import test from "node:test";
import assert from "node:assert/strict";
import { ADLO_DIR, parseWrapperArgs } from "./adlo-cli.mjs";

test("maps adlo package scripts and raw cargo/pnpm/node commands", () => {
  assert.equal(ADLO_DIR.endsWith("adlo"), true);
  assert.deepEqual(parseWrapperArgs(["check:fast", "--verbose"]), {
    help: false,
    command: "pnpm",
    args: ["run", "check:fast", "--verbose"],
  });
  assert.deepEqual(parseWrapperArgs(["--", "cargo", "test", "-p", "adl-server", "--lib"]), {
    help: false,
    command: "cargo",
    args: ["test", "-p", "adl-server", "--lib"],
  });
  assert.deepEqual(parseWrapperArgs(["pnpm", "--dir", "frontend", "run", "typecheck"]), {
    help: false,
    command: "pnpm",
    args: ["--dir", "frontend", "run", "typecheck"],
  });
  assert.deepEqual(parseWrapperArgs(["node", "scripts/foo.mjs"]), {
    help: false,
    command: "node",
    args: ["scripts/foo.mjs"],
  });
  assert.equal(parseWrapperArgs([]).help, true);
});
