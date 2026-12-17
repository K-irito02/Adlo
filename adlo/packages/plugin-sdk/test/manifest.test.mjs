import { describe, it } from "node:test";
import assert from "node:assert/strict";

import {
  SUPPORTED_SPEC,
  isSafeRelativePath,
  requiredCapability,
  validateManifest,
} from "../src/index.ts";

const valid = {
  spec: SUPPORTED_SPEC,
  id: "dev.example.page-highlight",
  name: "页面高亮助手",
  version: "0.3.1",
  entry: { panel: "panel/index.html" },
  capabilities: [
    { id: "panel.ui" },
    { id: "plugin.storage", quotaKb: 5120 },
    {
      id: "browser.contentScript",
      matches: ["http://localhost:5173/*"],
      js: "content.js",
      css: "content.css",
    },
  ],
  icon: "assets/icon.png",
  minHost: "0.1.0",
};

describe("validateManifest", () => {
  it("accepts the reference manifest", () => {
    const result = validateManifest(valid);

    assert.equal(result.ok, true);
    assert.equal(result.manifest.id, "dev.example.page-highlight");
    assert.equal(result.manifest.capabilities.length, 3);
    assert.equal(result.manifest.icon, "assets/icon.png");
    assert.equal(result.manifest.minHost, "0.1.0");
  });

  it("rejects unknown top-level fields instead of ignoring them", () => {
    const result = validateManifest({ ...valid, permissions: ["*"] });

    assert.equal(result.ok, false);
    assert.match(result.error.message, /未知清单字段/);
  });

  it("rejects the removed `domain` field", () => {
    // 回归：插件不再有「域」概念。若把 "domain" 加回 `KNOWN_FIELDS`，SDK 会
    // 接受第三方清单里的该字段，而宿主 `deny_unknown_fields` 仍拒绝 —— 两端分叉。
    const result = validateManifest({ ...valid, domain: "browser" });

    assert.equal(result.ok, false);
    assert.match(result.error.message, /未知清单字段/);
  });

  it("rejects an unknown capability id", () => {
    const result = validateManifest({
      ...valid,
      entry: undefined,
      capabilities: [{ id: "browser.teleport" }],
    });

    assert.equal(result.ok, false);
    assert.match(result.error.message, /未知能力/);
    assert.equal(result.error.code, "INVALID_INPUT");
  });

  it("rejects a capability id named after an Object prototype key", () => {
    // 回归：`id in KNOWN_CAPABILITY_FIELDS` 会把 `constructor` / `toString` 当成已知能力，
    // 随后按其取值的 `.has()` 抛 TypeError（而不是返回可读的校验错误）。
    for (const id of ["constructor", "__proto__", "toString", "hasOwnProperty"]) {
      const result = validateManifest({
        ...valid,
        entry: undefined,
        capabilities: [{ id }],
      });

      assert.equal(result.ok, false, `${id} must be rejected`);
      assert.match(result.error.message, /未知能力/);
      assert.equal(result.error.code, "INVALID_INPUT");
    }
  });

  it("rejects duplicate capabilities", () => {
    const result = validateManifest({
      ...valid,
      capabilities: [{ id: "panel.ui" }, { id: "panel.ui" }],
    });

    assert.equal(result.ok, false);
    assert.match(result.error.message, /重复声明/);
  });

  it("requires panel.ui and entry.panel to appear together", () => {
    const withoutEntry = validateManifest({ ...valid, entry: undefined });
    assert.equal(withoutEntry.ok, false);
    assert.match(withoutEntry.error.message, /成对出现/);

    const withoutCapability = validateManifest({
      ...valid,
      capabilities: [{ id: "plugin.storage" }],
    });
    assert.equal(withoutCapability.ok, false);
    assert.match(withoutCapability.error.message, /成对出现/);
  });

  it("rejects a content script without matches or js", () => {
    const withoutMatches = validateManifest({
      ...valid,
      entry: { panel: "panel/index.html" },
      capabilities: [
        { id: "browser.contentScript", matches: [], js: "content.js" },
      ],
    });
    assert.equal(withoutMatches.ok, false);

    const withoutJs = validateManifest({
      ...valid,
      entry: { panel: "panel/index.html" },
      capabilities: [
        { id: "browser.contentScript", matches: ["https://example.com/*"] },
      ],
    });
    assert.equal(withoutJs.ok, false);
  });

  it("rejects a non-semver version and an invalid id", () => {
    assert.equal(validateManifest({ ...valid, version: "1.0" }).ok, false);
    assert.equal(
      validateManifest({ ...valid, id: "Not.A.Reverse.Domain" }).ok,
      false,
    );
    assert.equal(validateManifest({ ...valid, id: "nodots" }).ok, false);
  });

  it("rejects an icon with an unsupported extension or unsafe path", () => {
    assert.equal(
      validateManifest({ ...valid, icon: "assets/icon.gif" }).ok,
      false,
    );
    assert.equal(validateManifest({ ...valid, icon: "../icon.png" }).ok, false);
    assert.equal(validateManifest({ ...valid, icon: "C:/icon.png" }).ok, false);
  });

  it("rejects an out-of-range storage quota", () => {
    const base = {
      ...valid,
      entry: undefined,
      capabilities: [{ id: "plugin.storage" }],
    };
    assert.equal(
      validateManifest({
        ...base,
        capabilities: [{ id: "plugin.storage", quotaKb: 0 }],
      }).ok,
      false,
    );
    assert.equal(
      validateManifest({
        ...base,
        capabilities: [{ id: "plugin.storage", quotaKb: 2_000_000 }],
      }).ok,
      false,
    );
  });
});

describe("isSafeRelativePath", () => {
  it("accepts nested relative paths and rejects traversal/absolute forms", () => {
    assert.equal(isSafeRelativePath("panel/index.html"), true);
    assert.equal(isSafeRelativePath("assets/icons/app.svg"), true);
    for (const bad of [
      "",
      "/abs",
      "a\\b",
      "C:/a",
      "a/../b",
      "a/./b",
      "a//b",
      "a:b",
    ]) {
      assert.equal(isSafeRelativePath(bad), false, bad);
    }
  });
});

describe("requiredCapability", () => {
  it("maps the storage, injection and translation methods to their capabilities", () => {
    assert.equal(requiredCapability("plugin.storage.get"), "plugin.storage");
    assert.equal(requiredCapability("plugin.storage.set"), "plugin.storage");
    assert.equal(requiredCapability("plugin.storage.delete"), "plugin.storage");
    assert.equal(requiredCapability("browser.inject"), "browser.contentScript");
    assert.equal(requiredCapability("translate.status"), "panel.ui");
    assert.equal(requiredCapability("translate.install"), "panel.ui");
    assert.equal(requiredCapability("translate.uninstall"), "panel.ui");
    assert.equal(requiredCapability("host.info"), null);
    assert.equal(requiredCapability("constructor"), null);
    assert.equal(requiredCapability("__proto__"), null);
  });
});
