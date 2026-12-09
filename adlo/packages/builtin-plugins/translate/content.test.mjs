import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";

import {
  chunkNodes,
  hasSkippedAncestor,
  isTranslatableTag,
  splitIntoBatches,
  splitTextIntoChunks,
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

test("splitIntoBatches measures work items through sizeOf", () => {
  const items = Array.from({ length: 5 }, () => ({ text: "x".repeat(150) }));
  const batches = splitIntoBatches(items, {
    maxNodes: 20,
    maxChars: 400,
    sizeOf: (item) => item.text.length,
  });

  assert.deepEqual(
    batches.map((batch) => batch.length),
    [2, 2, 1],
  );
});

test("splitTextIntoChunks preserves every character and respects the limit", () => {
  const text =
    "The quick brown fox jumps over the lazy dog. ".repeat(40) +
    "这是一段没有空格的中文长文本，用来验证切片不会丢字。".repeat(30);
  const chunks = splitTextIntoChunks(text, 120);

  assert.equal(chunks.join(""), text, "切片拼回必须等于原文");
  for (const chunk of chunks) {
    assert.ok(chunk.length > 0, "切片不能为空");
    assert.ok(chunk.length <= 120, `切片 ${chunk.length} 超过上限`);
  }

  // 模拟流式回填的偏移：每个切片必须是原文对应区间，consumed 最终覆盖全文。
  let consumed = 0;
  for (const chunk of chunks) {
    assert.equal(chunk, text.slice(consumed, consumed + chunk.length));
    consumed += chunk.length;
  }
  assert.equal(consumed, text.length);
});

test("splitTextIntoChunks prefers sentence boundaries", () => {
  const text = "First sentence. Second sentence. Third sentence. Fourth sentence.";
  const chunks = splitTextIntoChunks(text, 24);

  assert.equal(chunks.join(""), text);
  // 前几片应在句号后切开，而不是把句子从中间截断。
  assert.ok(chunks[0].endsWith("."), `实际切片：${JSON.stringify(chunks)}`);
});

test("splitTextIntoChunks never splits a surrogate pair", () => {
  const text = "😀".repeat(200);
  const chunks = splitTextIntoChunks(text, 7);
  const isHigh = (code) => code >= 0xd800 && code <= 0xdbff;
  const isLow = (code) => code >= 0xdc00 && code <= 0xdfff;

  assert.equal(chunks.join(""), text);
  for (const chunk of chunks) {
    // 切片不能以「孤立的高代理」结尾（那说明低代理被留到了下一片）。
    assert.ok(
      !isHigh(chunk.charCodeAt(chunk.length - 1)),
      "切片不能以孤立高代理结尾",
    );
    if (isHigh(chunk.charCodeAt(0))) {
      // 以高代理开头是合法的，但同一片里必须紧跟它的低代理。
      assert.ok(
        chunk.length >= 2 && isLow(chunk.charCodeAt(1)),
        "高代理后必须紧跟低代理",
      );
    }
    assert.ok(!isLow(chunk.charCodeAt(0)), "切片不能以孤立低代理开头");
  }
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
    "splitTextIntoChunks",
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

test("status badge is square-cornered and painted in theme-aware blue", () => {
  // 用户要求（2026-12-08）：角标四角完全直角；填充统一用蓝色，亮暗各一套；
  // 不使用白/黑填充。
  const js = readFileSync(new URL("./content.js", import.meta.url), "utf8");

  assert.ok(js.includes("border-radius:0"), "角标必须是直角（border-radius:0）");
  assert.ok(
    /const BADGE_THEME = \{[\s\S]*?light:[\s\S]*?dark:/.test(js),
    "角标配色必须区分亮 / 暗两套",
  );

  const palette = extractFunction(js, "paintStatus");
  // 取色必须真的来自配色表：`paintStatus` 里要出现 `BADGE_THEME` 的引用，
  // 不能靠「全文包含 BADGE_THEME 定义」兜底（那样删掉取色逻辑也不会变红）。
  assert.ok(palette.includes("BADGE_THEME"), "取色必须来自 BADGE_THEME 配色表");
  // 不允许再出现硬编码的黑 / 白填充（`#111` / `#fff` 是旧实现的填充色）。
  assert.ok(!/#111\b/.test(js), "不得用 #111 填充角标");
  assert.ok(
    !/background:#fff\b/.test(js),
    "不得用 #fff 填充角标",
  );
});

test("status badge follows the host language and theme", () => {
  const js = readFileSync(new URL("./content.js", import.meta.url), "utf8");

  assert.ok(js.includes("__adlPluginHostEnv"), "必须读宿主下发的语言 / 主题");
  assert.ok(js.includes("adl:plugin-host-env"), "宿主推送语言 / 主题变化时要就地重绘");
  assert.ok(js.includes("STATUS_COPY"), "角标文案必须走中 / 英两套表");
  assert.ok(js.includes('"zh-CN"') && js.includes('"en-US"'), "两套语言都要有");
  // 语言必须**取自宿主下发的值**，而不是常量查表：
  // `copyFor` 里出现 `readHostEnv()`、且不是恒返回某一套表（删掉跟随逻辑必须变红）。
  const copyFor = extractFunction(js, "copyFor");
  assert.ok(copyFor.includes("readHostEnv"), "copyFor 必须从宿主环境读语言");
  assert.ok(
    !/return\s+STATUS_COPY\[\s*["']zh-CN["']\s*\]/.test(copyFor),
    "copyFor 不得恒返回某一套文案（否则语言不跟随宿主）",
  );

  // 本用例断言：没有 `showStatus("…")` / `showStatus(`…`)` 这种直接传字符串的调用。
  // 原因：语言需要就地热切换，实现里传入的是「取文案的函数」。
  assert.ok(
    !/showStatus\(\s*["'`]/.test(js),
    "showStatus 不得直接传字符串：语言需要热切换，必须传取文案的函数",
  );
  assert.ok(
    !/showStatus\(\s*`/.test(js),
    "showStatus 不得直接传模板字符串：语言需要热切换，必须传取文案的函数",
  );
});

test("panel compat hint is a square-cornered blue chip", () => {
  const html = readFileSync(new URL("./panel/index.html", import.meta.url), "utf8");
  const rule = html.match(/\.hint--compat\s*\{([^}]*)\}/);
  assert.ok(rule, "缺少 .hint--compat 规则");
  assert.ok(rule[1].includes("border-radius: 0"), "兼容提示必须四角完全直角");
  assert.ok(rule[1].includes("background: var(--adl-compat-bg)"));
  assert.ok(rule[1].includes("color: var(--adl-compat-fg)"));
  // 与宿主「当前版本」徽章同源的亮 / 暗两套压暗蓝。
  assert.ok(html.includes("--adl-compat-fg: #3c68ca"), "缺少亮色蓝字");
  assert.ok(html.includes("--adl-compat-fg: #6691c6"), "缺少暗色蓝字");
});
