import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

const packageJson = JSON.parse(readFileSync(new URL("../package.json", import.meta.url), "utf8"));
const reviewBrief = readFileSync(
  new URL("../../.agents/skills/root-cause-to-close/references/review-brief.md", import.meta.url),
  "utf8",
);
const commandsRule = readFileSync(
  new URL("../../.agents/rules/commands.md", import.meta.url),
  "utf8",
);

test("review-tests:log wraps check:changed --tests-only without nested pnpm -- separators", () => {
  const script = packageJson.scripts["review-tests:log"];
  assert.equal(typeof script, "string");
  assert.match(script, /run-logged\.mjs start --name review-tests --force --/);
  assert.match(
    script,
    /node \.\/frontend\/scripts\/check-changed\.mjs --tests-only --base merge-base/,
  );
  assert.doesNotMatch(script, /-- pnpm /);
});

test("P4 review brief uses the review-tests:log package script", () => {
  assert.match(reviewBrief, /pnpm --dir adlo run review-tests:log/);
  assert.doesNotMatch(
    reviewBrief,
    /run:logged start --name review-tests --force -- pnpm --dir frontend run check:changed -- --tests-only/,
  );
});

test("commands rule documents pnpm's required -- separator after the run:logged script name", () => {
  assert.match(commandsRule, /pnpm run run:logged -- start --name <name> --force -- <命令>/);
  assert.doesNotMatch(commandsRule, /pnpm run run:logged start --name <name> -- <命令>/);
});
