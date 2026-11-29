import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import path from "node:path";
import { test } from "node:test";
import {
  checkReadmeParity,
  extractIntro,
  headingLevels,
  paragraphAfterHeading,
  repoRoot,
} from "./check-readme-parity.mjs";

const zh = `# Adlo · 安洛

中文 | [English](./README.en.md)

把工作区收进同一个窗口的桌面应用。

## 它是什么

Adlo · 安洛 是基于 Rust 构建的桌面应用。

## 许可

MIT
`;

const en = `# Adlo · 安洛

[中文](./README.md) | English

Bring everything into a single desktop app.

## What it is

Adlo · 安洛 is a desktop app built with Rust.

## License

MIT
`;

test("extractIntro skips title, language switch, links and images", () => {
  assert.equal(extractIntro(zh), "把工作区收进同一个窗口的桌面应用。");
  assert.equal(extractIntro(en), "Bring everything into a single desktop app.");
});

test("paragraphAfterHeading finds the bilingual What it is paragraph", () => {
  assert.equal(paragraphAfterHeading(zh, /它是什么/), "Adlo · 安洛 是基于 Rust 构建的桌面应用。");
  assert.equal(
    paragraphAfterHeading(en, /What it is/),
    "Adlo · 安洛 is a desktop app built with Rust.",
  );
});

test("headingLevels compares structure, not wording", () => {
  assert.deepEqual(headingLevels(zh), [1, 2, 2]);
  assert.deepEqual(headingLevels(en), [1, 2, 2]);
});

test("aligned bilingual intros produce no problems", () => {
  assert.deepEqual(checkReadmeParity(zh, en), []);
});

test("drifted descriptor wording is reported", () => {
  const driftedEn = en
    .replace("single desktop app", "single Windows desktop workbench")
    .replace("is a desktop app", "is a local desktop workbench");
  const problems = checkReadmeParity(zh, driftedEn);
  assert.ok(problems.some((line) => line.includes("桌面应用 / desktop app")));
  assert.ok(problems.some((line) => line.includes("Windows")));
  assert.ok(problems.some((line) => line.includes("桌面工作台 / desktop workbench")));
  assert.ok(problems.some((line) => line.includes("本地桌面 / local desktop")));
});

test("brand spelling drift is reported", () => {
  const driftedEn = en.replaceAll("Adlo · 安洛", "Adlo (安洛)");
  assert.ok(checkReadmeParity(zh, driftedEn).some((line) => line.includes("品牌写法")));
});

test("a section added to only one README is reported", () => {
  const driftedEn = `${en}\n## Extra section\n`;
  assert.ok(checkReadmeParity(zh, driftedEn).some((line) => line.includes("标题层级序列")));
});

test("current repository READMEs stay aligned", () => {
  const currentZh = readFileSync(path.join(repoRoot, "README.md"), "utf8");
  const currentEn = readFileSync(path.join(repoRoot, "README.en.md"), "utf8");
  assert.deepEqual(checkReadmeParity(currentZh, currentEn), []);
});
