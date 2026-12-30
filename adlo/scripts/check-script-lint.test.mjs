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
