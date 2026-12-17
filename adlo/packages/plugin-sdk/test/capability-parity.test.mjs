import { readFileSync } from "node:fs";
import { describe, it } from "node:test";
import assert from "node:assert/strict";

import {
  BUILTIN_TRANSLATE_PLUGIN_ID,
  PLUGIN_BUS_CAPABILITIES,
  PLUGIN_BUS_PLUGIN_ID_RESTRICTIONS,
  requiredCapability,
} from "../src/index.ts";
import {
  PLUGIN_BUS_METHOD_POLICIES,
  requiredCapability as hostRequiredCapability,
} from "../../../frontend/src/shared/ipc/plugin-bus.ts";

describe("host/SDK capability parity", () => {
  it("maps every shared bus method to the same required capability", () => {
    const sdkMethods = Object.keys(PLUGIN_BUS_CAPABILITIES).sort();
    const hostMethods = Object.keys(PLUGIN_BUS_METHOD_POLICIES).sort();
    assert.deepEqual(hostMethods, sdkMethods);

    for (const method of sdkMethods) {
      const expected = PLUGIN_BUS_CAPABILITIES[method];
      assert.equal(
        PLUGIN_BUS_METHOD_POLICIES[method].capability,
        expected,
        method,
      );
      assert.equal(hostRequiredCapability(method), expected, method);
      assert.equal(requiredCapability(method), expected, method);
    }
  });

  it("mirrors host plugin-identity restrictions for builtin-only methods", () => {
    const restrictedMethods = Object.keys(
      PLUGIN_BUS_PLUGIN_ID_RESTRICTIONS,
    ).sort();
    assert.deepEqual(restrictedMethods, [
      "translate.install",
      "translate.status",
      "translate.uninstall",
    ]);

    for (const method of Object.keys(PLUGIN_BUS_CAPABILITIES).sort()) {
      assert.equal(
        PLUGIN_BUS_METHOD_POLICIES[method].pluginId,
        PLUGIN_BUS_PLUGIN_ID_RESTRICTIONS[method],
        method,
      );
    }
    assert.equal(
      BUILTIN_TRANSLATE_PLUGIN_ID,
      PLUGIN_BUS_METHOD_POLICIES["translate.status"].pluginId,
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
      assert.equal(hostRequiredCapability(method), null, method);
    }
  });
});
