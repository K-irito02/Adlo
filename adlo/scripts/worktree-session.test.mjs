import test from "node:test";
import assert from "node:assert/strict";
import { isCodePath } from "./worktree-session.mjs";

test("code commits require a worktree session; docs/rules do not", () => {
  for (const file of [
    "adlo/frontend/src/app/App.tsx",
    "adlo/crates/server/src/main.rs",
    "adlo/scripts/worktree-session.mjs",
    "adlo/package.json",
    "adlo/frontend/package.json",
    "adlo/Cargo.toml",
    "adlo/pnpm-lock.yaml",
    ".husky/pre-commit",
  ]) {
    assert.equal(isCodePath(file), true, file);
  }
  for (const file of [
    "docs/architecture/reviews/README.md",
    "adlo/docs/architecture/x.md",
    ".agents/rules/commands.md",
    "README.md",
    "adlo/frontend/src/styles/vendor/x.css.md",
  ]) {
    assert.equal(isCodePath(file), false, file);
  }
});
