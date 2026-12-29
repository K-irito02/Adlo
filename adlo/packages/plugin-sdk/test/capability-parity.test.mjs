import { readFileSync } from "node:fs";
import { describe, it } from "node:test";
import assert from "node:assert/strict";

import {
  BUILTIN_TRANSLATE_PLUGIN_ID,
  PLUGIN_BUS_CAPABILITIES,
  PLUGIN_BUS_PLUGIN_ID_RESTRICTIONS,
  requiredCapability,
} from "../src/index.ts";

describe("SDK capability policies", () => {
  it("maps every bus method to its declared required capability", () => {
    for (const method of Object.keys(PLUGIN_BUS_CAPABILITIES).sort()) {
      const expected = PLUGIN_BUS_CAPABILITIES[method];
      assert.equal(requiredCapability(method), expected, method);
    }
  });

  it("declares plugin-identity restrictions for builtin-only methods", () => {
    const restrictedMethods = Object.keys(
      PLUGIN_BUS_PLUGIN_ID_RESTRICTIONS,
    ).sort();
    assert.deepEqual(restrictedMethods, [
      "translate.install",
      "translate.status",
      "translate.uninstall",
    ]);
    assert.equal(
      BUILTIN_TRANSLATE_PLUGIN_ID,
      PLUGIN_BUS_PLUGIN_ID_RESTRICTIONS["translate.status"],
    );
  });

  it("documents the builtin translate identity restriction in README", () => {
    const readme = readFileSync(
      new URL("../README.md", import.meta.url),
      "utf8",
    );
    for (const needle of [
      "PLUGIN_BUS_PLUGIN_ID_RESTRICTIONS",
      BUILTIN_TRANSLATE_PLUGIN_ID,
      "panel.ui",
      "仅内置翻译插件",
    ]) {
      assert.ok(readme.includes(needle), `README should mention ${needle}`);
    }
  });

  it("treats unknown and prototype-chain method names as unmapped", () => {
    for (const method of [
      "host.teleport",
      "constructor",
      "__proto__",
      "toString",
    ]) {
      assert.equal(requiredCapability(method), null, method);
    }
  });
});
