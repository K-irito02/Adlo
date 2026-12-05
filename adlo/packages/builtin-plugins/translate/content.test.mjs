import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";

import {
  chunkNodes,
  hasSkippedAncestor,
  isTranslatableTag,
  splitIntoBatches,
} from "./content.mjs";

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

test("isTranslatableTag normalises lowercase tag names from SVG / MathML", () => {
  // SVG / MathML 元素的 tagName 是小写，不归一化会让排除逻辑失效。
  for (const tag of ["svg", "script", "pre", "textarea", "canvas"]) {
    assert.equal(isTranslatableTag(tag), false, tag);
  }
  assert.equal(isTranslatableTag("p"), true);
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

/** 构造假元素：只需要 hasAttribute / getAttribute / tagName / parentElement。 */
function fakeElement(tagName, attributes = {}, parentElement = null) {
  return {
    tagName,
    parentElement,
    hasAttribute: (name) => Object.hasOwn(attributes, name),
    getAttribute: (name) =>
      Object.hasOwn(attributes, name) ? attributes[name] : null,
  };
}

/** 文本节点的假对象：`chunkNodes` 只看 textContent 与 parentElement。 */
function fakeText(text, parentElement) {
  return { textContent: text, parentElement };
}

test("chunkNodes drops whitespace-only and already-translated nodes", () => {
  const plain = fakeElement("P");
  const translated = fakeElement("P", { "data-adl-translated": "1" });
  const nodes = [
    fakeText("   ", plain),
    fakeText("hello", plain),
    fakeText("done", translated),
  ];
  const kept = chunkNodes(nodes);

  assert.equal(kept.length, 1);
  assert.equal(kept[0].textContent, "hello");
});

test('chunkNodes drops contenteditable and translate="no" subtrees', () => {
  const nodes = [
    fakeText("editable", fakeElement("P", { contenteditable: "" })),
    fakeText("no-translate", fakeElement("P", { translate: "no" })),
    fakeText("keep me", fakeElement("P")),
  ];
  const kept = chunkNodes(nodes);

  assert.equal(kept.length, 1);
  assert.equal(kept[0].textContent, "keep me");
});

test("chunkNodes keeps single-character text nodes like content.js", () => {
  const nodes = [fakeText("a", fakeElement("P"))];
  assert.equal(chunkNodes(nodes).length, 1);
});

test("hasSkippedAncestor walks the whole ancestor chain", () => {
  // 祖先里任意一层不可编辑 / 不翻译 / 是代码或代码块，整棵子树都要跳过。
  const editableDiv = fakeElement("DIV", { contenteditable: "" });
  const editableP = fakeElement("P", {}, editableDiv);
  assert.equal(hasSkippedAncestor(editableP), true, "contenteditable 祖先");

  const noTranslateDiv = fakeElement("DIV", { translate: "no" });
  const insideNoTranslate = fakeElement("P", {}, noTranslateDiv);
  assert.equal(
    hasSkippedAncestor(insideNoTranslate),
    true,
    "translate=no 祖先",
  );

  const pre = fakeElement("PRE");
  const spanInPre = fakeElement("SPAN", {}, pre);
  assert.equal(hasSkippedAncestor(spanInPre), true, "pre 祖先");

  const svg = fakeElement("svg");
  const textInSvg = fakeElement("text", {}, svg);
  assert.equal(hasSkippedAncestor(textInSvg), true, "svg 小写祖先");

  const markedDiv = fakeElement("DIV", { "data-adl-translated": "1" });
  const insideMarked = fakeElement("P", {}, markedDiv);
  assert.equal(hasSkippedAncestor(insideMarked), true, "已翻译祖先");

  const plainP = fakeElement("P");
  assert.equal(hasSkippedAncestor(plainP), false, "普通 p 可翻译");

  // contenteditable="false" 是显式关闭，应该允许翻译。
  const readOnly = fakeElement("DIV", { contenteditable: "false" });
  const insideReadOnly = fakeElement("P", {}, readOnly);
  assert.equal(hasSkippedAncestor(insideReadOnly), false);
});

test("chunkNodes skips text inside nested contenteditable and pre", () => {
  const editableDiv = fakeElement("DIV", { contenteditable: "" });
  const editableP = fakeElement("P", {}, editableDiv);
  const pre = fakeElement("PRE");
  const spanInPre = fakeElement("SPAN", {}, pre);
  const plainP = fakeElement("P");
  const nodes = [
    fakeText("typing", editableP),
    fakeText("code", spanInPre),
    fakeText("body", plainP),
  ];
  const kept = chunkNodes(nodes);

  assert.equal(kept.length, 1);
  assert.equal(kept[0].textContent, "body");
});

/**
 * 取 `function <name>(...) { ... }` 的源码片段，用花括号计数找到函数结尾
 * （两份实现都没有字符串或注释里的花括号，够用）。
 *
 * 函数体的 `{` 必须落在参数列表的配对 `)` 之后：`splitIntoBatches(nodes, { maxNodes,
 * maxChars })` 的参数里就有 `{`，直接取第一个 `{` 会把它当成函数体开头，只比到签名，
 * 函数体漂移就检测不到了。
 */
function extractFunction(source, name) {
  const start = source.indexOf(`function ${name}`);
  assert.ok(start >= 0, `源码缺少 function ${name}`);
  const paramsOpen = source.indexOf("(", start);
  assert.ok(paramsOpen >= 0, `function ${name} 缺少参数列表`);
  let parenDepth = 0;
  let paramsClose = -1;
  for (let i = paramsOpen; i < source.length; i += 1) {
    if (source[i] === "(") parenDepth += 1;
    else if (source[i] === ")") {
      parenDepth -= 1;
      if (parenDepth === 0) {
        paramsClose = i;
        break;
      }
    }
  }
  assert.ok(paramsClose >= 0, `function ${name} 的参数列表没有闭合`);
  const open = source.indexOf("{", paramsClose);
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
  for (const name of [
    "isTranslatableTag",
    "hasSkippedAncestor",
    "splitIntoBatches",
  ]) {
    assert.ok(js.includes(`function ${name}`), `content.js 缺少 ${name}`);
    const normalize = (text) => text.replace(/\s+/g, " ").trim();
    assert.equal(
      normalize(extractFunction(js, name)),
      normalize(extractFunction(mjs, name)),
      `content.js 与 content.mjs 的 ${name} 已漂移`,
    );
  }
});
