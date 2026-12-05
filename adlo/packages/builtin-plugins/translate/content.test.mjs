import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";

import { chunkNodes, isTranslatableTag, splitIntoBatches } from "./content.mjs";

test("isTranslatableTag accepts content tags and rejects non-content tags", () => {
  for (const tag of [
    "SCRIPT",
    "STYLE",
    "NOSCRIPT",
    "CODE",
    "PRE",
    "TEXTAREA",
    "INPUT",
    "SVG",
    "CANVAS",
  ]) {
    assert.equal(isTranslatableTag(tag), false, tag);
  }
  for (const tag of ["P", "DIV", "SPAN", "LI", "TD", "H1"]) {
    assert.equal(isTranslatableTag(tag), true, tag);
  }
});

test("splitIntoBatches respects both the node count and character budget", () => {
  const nodes = Array.from({ length: 45 }, () => ({
    textContent: "x".repeat(100),
  }));
  const batches = splitIntoBatches(nodes, { maxNodes: 20, maxChars: 4000 });

  assert.equal(batches.length, 3);
  // 45 个节点必须一个不丢、顺序不变。
  assert.equal(batches.flat().length, 45);
  for (const batch of batches) {
    assert.ok(batch.length <= 20, `节点数 ${batch.length} 超过上限`);
    const chars = batch.reduce((sum, node) => sum + node.textContent.length, 0);
    assert.ok(chars <= 4000, `字符数 ${chars} 超过预算`);
  }
});

test("splitIntoBatches stops at the character budget before the node cap", () => {
  const nodes = Array.from({ length: 10 }, () => ({
    textContent: "x".repeat(1000),
  }));
  const batches = splitIntoBatches(nodes, { maxNodes: 20, maxChars: 4000 });

  assert.deepEqual(
    batches.map((batch) => batch.length),
    [4, 4, 2],
  );
});

test("splitIntoBatches keeps an oversized single node in its own batch", () => {
  const nodes = [{ textContent: "x".repeat(5000) }, { textContent: "small" }];
  const batches = splitIntoBatches(nodes, { maxNodes: 20, maxChars: 4000 });

  assert.deepEqual(
    batches.map((batch) => batch.length),
    [1, 1],
  );
});

test("chunkNodes drops whitespace-only and already-translated nodes", () => {
  const make = (text, translated) => ({
    textContent: text,
    parentElement: {
      hasAttribute: (name) => name === "data-adl-translated" && translated,
      getAttribute: () => null,
    },
  });
  const nodes = [make("   ", false), make("hello", false), make("done", true)];
  const kept = chunkNodes(nodes);

  assert.equal(kept.length, 1);
  assert.equal(kept[0].textContent, "hello");
});

test('chunkNodes drops contenteditable and translate="no" subtrees', () => {
  const make = (text, attributes) => ({
    textContent: text,
    parentElement: {
      hasAttribute: (name) => Object.hasOwn(attributes, name),
      getAttribute: (name) =>
        Object.hasOwn(attributes, name) ? attributes[name] : null,
    },
  });
  const nodes = [
    make("editable", { contenteditable: "" }),
    make("no-translate", { translate: "no" }),
    make("keep me", {}),
  ];
  const kept = chunkNodes(nodes);

  assert.equal(kept.length, 1);
  assert.equal(kept[0].textContent, "keep me");
});

/**
 * 取 `function <name>(...) { ... }` 的源码片段，用花括号计数找到函数结尾
 * （两份实现都没有字符串或注释里的花括号，够用）。
 */
function extractFunction(source, name) {
  const start = source.indexOf(`function ${name}`);
  assert.ok(start >= 0, `源码缺少 function ${name}`);
  const open = source.indexOf("{", start);
  assert.ok(open >= 0, `function ${name} 缺少函数体`);
  let depth = 0;
  for (let i = open; i < source.length; i += 1) {
    if (source[i] === "{") depth += 1;
    else if (source[i] === "}") {
      depth -= 1;
      if (depth === 0) return source.slice(start, i + 1);
    }
  }
  assert.fail(`function ${name} 的函数体没有闭合`);
}

test("content.js carries verbatim copies of the pure helpers from content.mjs", () => {
  const js = readFileSync(new URL("./content.js", import.meta.url), "utf8");
  const mjs = readFileSync(new URL("./content.mjs", import.meta.url), "utf8");

  // 内容脚本不能 import，只能复制；这条断言是两份实现不漂移的主要防线。
  for (const name of ["isTranslatableTag", "splitIntoBatches"]) {
    assert.ok(js.includes(`function ${name}`), `content.js 缺少 ${name}`);
    const normalize = (text) => text.replace(/\s+/g, " ").trim();
    assert.equal(
      normalize(extractFunction(js, name)),
      normalize(extractFunction(mjs, name)),
      `content.js 与 content.mjs 的 ${name} 已漂移`,
    );
  }
});
