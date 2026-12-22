import assert from "node:assert/strict";
import { mkdirSync, mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import test from "node:test";
import {
  buildExploreArgs,
  findCodegraphProjectRoot,
  normalizeMaxFiles,
} from "../../.opencode/plugins/codegraph-explore/index.ts";
import codegraphPlugin from "../../.opencode/plugins/codegraph-explore/index.ts";

test("builds codegraph explore args and clamps maxFiles", () => {
  assert.deepEqual(buildExploreArgs({ query: "refreshOpenPreviewIfSelected", maxFiles: 3 }), [
    "explore",
    "--max-files",
    "3",
    "refreshOpenPreviewIfSelected",
  ]);
  assert.deepEqual(buildExploreArgs({ query: "foo" }), ["explore", "foo"]);
  assert.equal(normalizeMaxFiles(0), 1);
  assert.equal(normalizeMaxFiles(99), 20);
  assert.equal(normalizeMaxFiles("bad"), undefined);
});

test("registers a direct codegraph_explore tool via ctx.tool.transform", async () => {
  let added;
  await codegraphPlugin.setup({
    location: { directory: "C:/worktree" },
    tool: {
      transform: async (callback) => {
        callback({
          add: (definition) => {
            added = definition;
          },
        });
      },
    },
  });
  assert.equal(added?.name, "codegraph_explore");
  assert.equal(added?.options?.codemode, false);
  assert.equal(added?.input?.required?.[0], "query");
  assert.equal(typeof added?.execute, "function");
});

test("finds the nearest project root containing .codegraph", () => {
  const dir = mkdtempSync(path.join(tmpdir(), "codegraph-explore-root-"));
  try {
    const repoRoot = path.join(dir, "worktree");
    const adloRoot = path.join(repoRoot, "adlo");
    const nested = path.join(adloRoot, "src", "nested");
    mkdirSync(path.join(adloRoot, ".codegraph"), { recursive: true });
    mkdirSync(nested, { recursive: true });

    assert.equal(findCodegraphProjectRoot([path.join(dir, "missing"), repoRoot]), adloRoot);
    assert.equal(findCodegraphProjectRoot([adloRoot]), adloRoot);
    assert.equal(findCodegraphProjectRoot([nested]), adloRoot);

    const directRoot = path.join(dir, "direct");
    mkdirSync(path.join(directRoot, ".codegraph"), { recursive: true });
    assert.equal(findCodegraphProjectRoot([directRoot]), directRoot);
    assert.equal(findCodegraphProjectRoot([path.join(dir, "without-index")]), null);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});
