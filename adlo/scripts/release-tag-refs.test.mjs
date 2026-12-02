import test from "node:test";
import assert from "node:assert/strict";

import { resolveTagRefs, tagRefArgs } from "./release/tag-refs.mjs";

/**
 * 2026-12-02 发版事故：`release:publish` 对注解 tag 报
 * 「remote tag v0.1.2 on origin points to <tag 对象>, expected HEAD」，
 * 因为查询只给 `refs/tags/<tag>`，git 不返回 peeled 行，tag 对象 SHA 被当成提交。
 */

const COMMIT = "5975712b4bcc20ab9b4441650d8c3663c6f370ef";
const TAG_OBJECT = "e98141422a64f562860040b263ea8178c9383b27";

test("annotated tag resolves to the peeled commit, not the tag object", () => {
  const output = [`${TAG_OBJECT}\trefs/tags/v0.1.2`, `${COMMIT}\trefs/tags/v0.1.2^{}`].join("\n");
  assert.deepEqual(resolveTagRefs("v0.1.2", output), { sha: COMMIT, annotated: true });
});

test("lightweight tag resolves to its own SHA", () => {
  const output = `${COMMIT}\trefs/tags/v0.1.2`;
  assert.deepEqual(resolveTagRefs("v0.1.2", output), { sha: COMMIT, annotated: false });
});

test("a lookup that returns only the tag object is reported as annotated-but-unpeeled", () => {
  // 只给 refname pattern 时 git 的返回形状：有 tag 对象、没有 peeled 行。
  const output = `${TAG_OBJECT}\trefs/tags/v0.1.2`;
  const state = resolveTagRefs("v0.1.2", output);
  assert.equal(state.annotated, false);
  assert.equal(state.sha, TAG_OBJECT, "caller must ask for the peeled ref explicitly");
});

test("missing tag yields no SHA", () => {
  assert.deepEqual(resolveTagRefs("v0.1.2", ""), { sha: null, annotated: false });
  assert.deepEqual(resolveTagRefs("v0.1.2", "  \n\n"), { sha: null, annotated: false });
});

test("other tags with a shared prefix do not leak into the result", () => {
  const output = [`${TAG_OBJECT}\trefs/tags/v0.1.20`, `${COMMIT}\trefs/tags/v0.1.2`].join("\n");
  assert.equal(resolveTagRefs("v0.1.2", output).sha, COMMIT);
});

test("the ls-remote args ask for the tag and its peeled ref", () => {
  assert.deepEqual(tagRefArgs("v0.1.2"), ["refs/tags/v0.1.2", "refs/tags/v0.1.2^{}"]);
});
