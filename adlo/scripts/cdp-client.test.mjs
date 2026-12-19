import assert from "node:assert/strict";
import { test } from "node:test";
import {
  connectCdp,
  evaluate as evaluateClient,
  formatEvaluationError,
} from "./lib/cdp-client.mjs";

class FakeWebSocket {
  static instances = [];

  constructor(url) {
    this.url = url;
    this.listeners = new Map();
    this.sent = [];
    this.closed = false;
    FakeWebSocket.instances.push(this);
  }

  static last() {
    return FakeWebSocket.instances.at(-1);
  }

  addEventListener(type, listener) {
    const list = this.listeners.get(type) ?? [];
    list.push(listener);
    this.listeners.set(type, list);
  }

  emit(type, event = {}) {
    for (const listener of this.listeners.get(type) ?? []) {
      listener(event);
    }
  }

  send(payload) {
    this.sent.push(JSON.parse(payload));
  }

  close() {
    if (this.closed) return;
    this.closed = true;
    this.emit("close");
  }

  respond(id, result) {
    this.emit("message", { data: JSON.stringify({ id, result }) });
  }

  respondError(id, message) {
    this.emit("message", { data: JSON.stringify({ id, error: { message } }) });
  }
}

async function openFakeClient(options = {}) {
  FakeWebSocket.instances = [];
  const clientPromise = connectCdp("ws://fake/cdp", { WebSocketImpl: FakeWebSocket, ...options });
  const socket = FakeWebSocket.last();
  socket.emit("open");
  const client = await clientPromise;
  return { client, socket };
}

test("request resolves on matching response and rejects CDP errors", async () => {
  const { client, socket } = await openFakeClient();
  const first = client.send("Runtime.enable");
  const second = client.send("Runtime.evaluate", { expression: "1 + 1" });
  assert.deepEqual(socket.sent, [
    { id: 1, method: "Runtime.enable", params: {} },
    { id: 2, method: "Runtime.evaluate", params: { expression: "1 + 1" } },
  ]);
  socket.respond(2, { result: { value: 2 } });
  socket.respond(1, {});
  assert.deepEqual(await second, { result: { value: 2 } });
  assert.deepEqual(await first, {});

  const failing = client.send("Bad.method");
  const failCheck = assert.rejects(failing, /method not found/);
  socket.respondError(3, "method not found");
  await failCheck;
});

test("request rejects on timeout", async () => {
  const { client, socket } = await openFakeClient({ requestTimeout: 20 });
  await assert.rejects(
    () => client.send("Page.captureScreenshot"),
    /CDP request timed out after 20ms: Page\.captureScreenshot/,
  );
  // 超时后迟到的响应被忽略：pending 已移除，不触发二次结算。
  socket.respond(1, { data: "late" });
  const next = client.send("Runtime.enable");
  assert.equal(socket.sent.at(-1).id, 2);
  socket.respond(2, {});
  assert.deepEqual(await next, {});
});

test("closing the socket rejects all pending requests", async () => {
  const { client, socket } = await openFakeClient();
  const pending = [client.send("A.one"), client.send("B.two")];
  const checks = pending.map((promise) =>
    assert.rejects(promise, /CDP websocket closed before the request completed/),
  );
  client.close();
  await Promise.all(checks);
  await assert.rejects(
    () => client.send("C.three"),
    /CDP websocket closed before the request completed/,
  );
  assert.equal(socket.closed, true);
});

test("socket error rejects all pending requests", async () => {
  const { client, socket } = await openFakeClient();
  const pending = [client.send("A.one"), client.send("B.two")];
  const checks = pending.map((promise) => assert.rejects(promise, /CDP websocket error/));
  socket.emit("error");
  await Promise.all(checks);
});

test("connect rejects when the socket errors or closes before opening", async () => {
  FakeWebSocket.instances = [];
  const errored = connectCdp("ws://fake/cdp", { WebSocketImpl: FakeWebSocket });
  const errorCheck = assert.rejects(errored, /CDP websocket error/);
  FakeWebSocket.last().emit("error");
  await errorCheck;

  const closed = connectCdp("ws://fake/cdp", { WebSocketImpl: FakeWebSocket });
  const closeCheck = assert.rejects(closed, /CDP websocket closed before the request completed/);
  FakeWebSocket.last().emit("close");
  await closeCheck;
});

test("evaluate unwraps Runtime.evaluate results and formats exceptions", async () => {
  const { client, socket } = await openFakeClient();
  const ok = evaluateClient(client, "40 + 2");
  const call = socket.sent.at(-1);
  assert.equal(call.method, "Runtime.evaluate");
  assert.deepEqual(call.params, {
    expression: "40 + 2",
    returnByValue: true,
    awaitPromise: true,
  });
  socket.respond(call.id, { result: { value: 42 } });
  assert.equal(await ok, 42);

  const failed = evaluateClient(client, "missing()");
  const failCheck = assert.rejects(failed, /ReferenceError: missing is not defined/);
  const failCall = socket.sent.at(-1);
  socket.respond(failCall.id, {
    exceptionDetails: {
      text: "Uncaught",
      exception: { description: "ReferenceError: missing is not defined" },
    },
  });
  await failCheck;
});

test("formatEvaluationError prefers description and falls back to text", () => {
  assert.equal(
    formatEvaluationError({
      text: "Uncaught",
      exception: { description: "TypeError: boom" },
    }),
    "TypeError: boom",
  );
  assert.equal(formatEvaluationError({ text: "Uncaught" }), "Uncaught");
  assert.equal(formatEvaluationError(null), "evaluation failed");
});
