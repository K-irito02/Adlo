import { describe, it } from "node:test";
import assert from "node:assert/strict";

import {
  PLUGIN_BUS_CAPABILITIES,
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
      assert.equal(PLUGIN_BUS_METHOD_POLICIES[method].capability, expected, method);
      assert.equal(hostRequiredCapability(method), expected, method);
      assert.equal(requiredCapability(method), expected, method);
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
