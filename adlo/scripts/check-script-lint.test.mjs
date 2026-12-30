import test from "node:test";
import assert from "node:assert/strict";
import { lintSource } from "./check-script-lint.mjs";

test("lintSource accepts clean tooling code", () => {
  const messages = lintSource(
    'const options = { theme: "", focus: "" };\nswitch (arg) { case "--a": break; default: break; }\n',
  );
  assert.deepEqual(messages, []);
});

test("lintSource rejects duplicate switch cases", () => {
  const messages = lintSource(
    'switch (arg) { case "--theme": break; case "--theme": break; default: break; }\n',
  );
  assert.equal(messages.length, 1);
  assert.equal(messages[0].ruleId, "no-duplicate-case");
});

test("lintSource rejects duplicate object keys", () => {
  const messages = lintSource('const options = { theme: "", theme: "dark" };\n');
  assert.equal(messages.length, 1);
  assert.equal(messages[0].ruleId, "no-dupe-keys");
});

test("lintSource catches multiline and quoted duplicate object keys", () => {
  const messages = lintSource('const options = {\n  theme: "",\n  theme: "dark",\n  "a": 1,\n  a: 2,\n};\n');
  assert.deepEqual(messages.map((item) => item.ruleId), ["no-dupe-keys", "no-dupe-keys"]);
  assert.deepEqual(messages.map((item) => item.line), [3, 5]);
});

test("lintSource scopes duplicate switch cases per switch block", () => {
  const clean = lintSource(
    'switch (a) { case "x": break; }\nswitch (b) { case "x": break; }\n',
  );
  assert.deepEqual(clean, []);
  const messages = lintSource(
    'switch (a) { case "x": break; case "x": break; }\n',
  );
  assert.equal(messages.length, 1);
  assert.equal(messages[0].ruleId, "no-duplicate-case");
});

test("lintSource keeps switch scope across nested blocks and allows destructuring", () => {
  const nested = lintSource(
    'switch (a) { case "x": if (b) { f(); } break; case "x": break; }\n',
  );
  assert.equal(nested.length, 1);
  assert.equal(nested[0].ruleId, "no-duplicate-case");
  const destructured = lintSource("const { a: x, a: y } = obj;\n");
  assert.deepEqual(destructured, []);
});

test("lintSource ignores object literals in switch discriminants", () => {
  const messages = lintSource(
    'switch (foo({ a: 1 })) { case "x": break; case "x": break; }\n',
  );
  assert.equal(messages.length, 1);
  assert.equal(messages[0].ruleId, "no-duplicate-case");
});

test("lintSource treats function parameter and assignment destructuring as patterns", () => {
  assert.deepEqual(lintSource("function f({ a: x, a: y }) { return x + y; }\n"), []);
  assert.deepEqual(lintSource("const f = ({ a: x, a: y }) => x + y;\n"), []);
  assert.deepEqual(lintSource("const f = function ({ a: x, a: y }) { return x + y; };\n"), []);
  assert.deepEqual(lintSource("({ a: x, a: y } = obj);\n"), []);
  const literal = lintSource("const obj = { a: 1, a: 2 };\n");
  assert.equal(literal.length, 1);
  assert.equal(literal[0].ruleId, "no-dupe-keys");
});

test("lintSource still checks object literals in parameter defaults and nested calls", () => {
  for (const code of [
    "function f(x = { a: 1, a: 2 }) { return x; }\n",
    "const f = (x = { a: 1, a: 2 }) => x;\n",
    "function f(x = foo({ a: 1, a: 2 })) { return x; }\n",
    "function f({ opts = { a: 1, a: 2 } }) { return opts; }\n",
    "function f(x = [1, { a: 1, a: 2 }]) { return x; }\n",
    "const f = (x = [1, { a: 1, a: 2 }]) => x;\n",
    "function f({ a = [ { k: 1, k: 2 } ] }) { return a; }\n",
    "function f(x = [{ const: 1 }, { a: 1, a: 2 }]) {}\n",
    "const f = (x = [{ let: 1 }, { a: 1, a: 2 }]) => x;\n",
    "function f(x = [{ var: 1 }, { a: 1, a: 2 }]) {}\n",
    "foo(obj.const, { a: 1, a: 2 });\n",
    "obj.const[{ a: 1, a: 2 }];\n",
    "obj.let[{ a: 1, a: 2 }];\n",
    "obj.var[{ a: 1, a: 2 }];\n",
    "obj?.const[{ a: 1, a: 2 }];\n",
    "class C { #const = []; m() { this.#const[{ a: 1, a: 2 }]; } }\n",
    "const o = { const: 1, const: 2 };\n",
  ]) {
    const messages = lintSource(code);
    assert.equal(messages.length, 1, code);
    assert.equal(messages[0].ruleId, "no-dupe-keys", code);
  }
});

test("lintSource allows complementary getter/setter pairs but rejects duplicate accessors", () => {
  assert.deepEqual(lintSource("const o = { get a() { return 1; }, set a(v) {} };\n"), []);
  const duplicateGetter = lintSource(
    "const o = { get a() { return 1; }, get a() { return 2; } };\n",
  );
  assert.equal(duplicateGetter.length, 1);
  assert.equal(duplicateGetter[0].ruleId, "no-dupe-keys");
});

test("lintSource treats object patterns inside parameter and declaration array patterns as destructuring", () => {
  for (const code of [
    "function f([{ a: x, a: y }]) { return x + y; }\n",
    "const f = ([{ a: x, a: y }]) => x + y;\n",
    "function f([{ a: { b: x, b: y } }]) { return x + y; }\n",
    "function f([x, { a: y, a: z }]) { return y + z; }\n",
    "const [{ a: x, a: y }] = arr;\n",
    "([{ a: x, a: y }] = arr);\n",
    "function f(...[{ a: x, a: y }]) { return x + y; }\n",
    "const [...[{ a: x, a: y }]] = [];\n",
    "([...[{ a: x, a: y }]] = []);\n",
    "function f([...[{ a: { b: x, b: y } }]]) { return x + y; }\n",
  ]) {
    assert.deepEqual(lintSource(code), [], code);
  }
});
