import { describe, it, beforeEach, afterEach } from "node:test";
import assert from "node:assert/strict";

import { PluginBusError, createPluginBusClient } from "../src/index.ts";

/**
 * 极简宿主夹：`window` 用 EventTarget 模拟，`parent` 是一个记录 postMessage 的假窗口，
 * 测试通过派发 `message` 事件扮演宿主应答。
 */
class FakeWindow extends EventTarget {
  constructor() {
    super();
    this.parent = this;
    this.posted = [];
  }

  postMessage(data) {
    this.posted.push(data);
  }
}

function installWindow() {
  const child = new FakeWindow();
  const parent = new FakeWindow();
  child.parent = parent;
  globalThis.window = child;
  return child;
}

function dispatchReply(child, payload, init = {}) {
  const event = new Event("message");
  event.origin = init.origin ?? "null";
  event.source = init.source ?? child.parent;
  event.data = payload;
  child.dispatchEvent(event);
}

describe("createPluginBusClient", () => {
  let child;

  beforeEach(() => {
    child = installWindow();
  });

  afterEach(() => {
    delete globalThis.window;
  });

  it("posts a typed request envelope and resolves on a matching reply", async () => {
    const client = createPluginBusClient({ createId: () => "req-1" });
    const promise = client.call("plugin.storage.get", { key: "theme" });

    const request = child.parent.posted[0];
    assert.deepEqual(request, {
      kind: "request",
      id: "req-1",
      method: "plugin.storage.get",
      params: { key: "theme" },
    });

    dispatchReply(child, {
      kind: "response",
      id: "req-1",
      ok: true,
      data: { value: "dark" },
    });
    assert.deepEqual(await promise, { value: "dark" });
    client.dispose();
  });

  it("rejects with the host error code instead of hanging", async () => {
    const client = createPluginBusClient({ createId: () => "req-2" });
    const promise = client.call("browser.inject");

    dispatchReply(child, {
      kind: "response",
      id: "req-2",
      ok: false,
      error: { code: "PLUGIN_CAPABILITY_DENIED", message: "未授权" },
    });

    await assert.rejects(promise, (error) => {
      assert.ok(error instanceof PluginBusError);
      assert.equal(error.code, "PLUGIN_CAPABILITY_DENIED");
      return true;
    });
    client.dispose();
  });

  it("ignores replies from another source or a non-opaque origin", async () => {
    const client = createPluginBusClient({
      createId: () => "req-3",
      timeoutMs: 20,
    });
    const promise = client.call("host.info");

    // 顶层文档（origin 非 null）与别的 iframe 的应答都必须被丢弃。
    dispatchReply(
      child,
      { kind: "response", id: "req-3", ok: true, data: { forged: true } },
      { origin: "https://evil.test" },
    );
    dispatchReply(
      child,
      { kind: "response", id: "req-3", ok: true, data: { forged: true } },
      { source: new FakeWindow() },
    );

    await assert.rejects(promise, (error) => {
      assert.ok(error instanceof PluginBusError);
      assert.equal(error.code, "PLUGIN_BUS_TIMEOUT");
      return true;
    });
    client.dispose();
  });

  it("reports hostInfo through the same channel", async () => {
    const client = createPluginBusClient({ createId: () => "req-4" });
    const promise = client.hostInfo();

    dispatchReply(child, {
      kind: "response",
      id: "req-4",
      ok: true,
      data: {
        busVersion: 1,
        pluginId: "dev.example.demo",
        version: "1.0.0",
        grants: [],
      },
    });

    const info = await promise;
    assert.equal(info.busVersion, 1);
    assert.equal(info.pluginId, "dev.example.demo");
    client.dispose();
  });

  it("rejects every pending call after dispose", async () => {
    const client = createPluginBusClient({ createId: () => "req-5" });
    const promise = client.call("host.info");

    client.dispose();

    await assert.rejects(promise, (error) => {
      assert.ok(error instanceof PluginBusError);
      assert.equal(error.code, "PLUGIN_BUS_DISPOSED");
      return true;
    });
    await assert.rejects(client.call("host.info"), /释放|PLUGIN_BUS_DISPOSED/);
  });
});
