import assert from "node:assert/strict";
import { EventEmitter } from "node:events";
import fs from "node:fs";
import test from "node:test";
import { isPortOpen, probeInstancePorts, readListenerPids, readToken } from "./dev-probe.mjs";

function fakeSocket(outcome) {
  const socket = new EventEmitter();
  socket.destroyed = false;
  socket.setTimeout = () => {};
  socket.destroy = () => {
    socket.destroyed = true;
  };
  queueMicrotask(() => {
    if (outcome === "connect") {
      socket.emit("connect");
    } else {
      socket.emit(outcome);
    }
  });
  return socket;
}

test("isPortOpen resolves true on connect and false on error or timeout", async () => {
  assert.equal(
    await isPortOpen("127.0.0.1", 5173, {
      createConnection: () => fakeSocket("connect"),
    }),
    true,
  );
  assert.equal(
    await isPortOpen("127.0.0.1", 5173, {
      createConnection: () => fakeSocket("error"),
    }),
    false,
  );
  assert.equal(
    await isPortOpen("127.0.0.1", 5173, {
      createConnection: () => fakeSocket("timeout"),
    }),
    false,
  );
  assert.equal(
    await isPortOpen("127.0.0.1", 5173, {
      createConnection: () => {
        throw new Error("socket failed");
      },
    }),
    false,
  );
});

test("readToken trims a successful response and folds failures to null", async () => {
  const ok = await readToken("http://127.0.0.1:5174/__adl_dev_instance__", {
    fetchImpl: async () => ({ ok: true, text: async () => "  token-1\n" }),
  });
  assert.equal(ok, "token-1");
  assert.equal(
    await readToken("http://127.0.0.1:5174/__adl_dev_instance__", {
      fetchImpl: async () => ({ ok: true, text: async () => "   " }),
    }),
    null,
  );
  assert.equal(
    await readToken("http://127.0.0.1:5174/__adl_dev_instance__", {
      fetchImpl: async () => ({ ok: false, status: 404, text: async () => "nope" }),
    }),
    null,
  );
  assert.equal(
    await readToken("http://127.0.0.1:5174/__adl_dev_instance__", {
      fetchImpl: async () => {
        throw new Error("connection refused");
      },
    }),
    null,
  );
});

test("readListenerPids matches exact local ports and takes one snapshot", () => {
  const table = [
    "Active Connections",
    "  Proto  Local Address          Foreign Address        State           PID",
    "  TCP    127.0.0.1:51730        0.0.0.0:0              LISTENING       9001",
    "  TCP    127.0.0.1:5173         0.0.0.0:0              LISTENING       9002",
    "  TCP    127.0.0.1:5173         127.0.0.1:55000        ESTABLISHED     9003",
    "  TCP    [::1]:5200             [::]:0                 LISTENING       9004",
    "  TCP    0.0.0.0:5175           0.0.0.0:0              LISTENING       9005",
  ].join("\r\n");
  const calls = [];
  const runner = (command, args) => {
    calls.push([command, args]);
    return { status: 0, stdout: table };
  };
  const pids = readListenerPids([5173, 51730, 5200, 5175, 5999], {
    platform: "win32",
    runner,
  });
  assert.equal(calls.length, 1);
  assert.deepEqual(calls[0], ["netstat", ["-ano", "-p", "TCP"]]);
  assert.deepEqual(
    [...pids.entries()],
    [
      [5173, "9002"],
      [51730, "9001"],
      [5200, "9004"],
      [5175, "9005"],
    ],
  );
});

test("readListenerPids skips the spawn when there are no ports or off Windows", () => {
  let calls = 0;
  const runner = () => {
    calls += 1;
    return { status: 0, stdout: "" };
  };
  assert.equal(readListenerPids([], { platform: "win32", runner }).size, 0);
  assert.equal(readListenerPids([5173], { platform: "linux", runner }).size, 0);
  assert.equal(calls, 0);
});

test("readListenerPids folds runner failures to an empty map", () => {
  assert.equal(
    readListenerPids([5173], {
      platform: "win32",
      runner: () => {
        throw new Error("netstat missing");
      },
    }).size,
    0,
  );
  assert.equal(
    readListenerPids([5173], {
      platform: "win32",
      runner: () => ({ status: 1, stdout: "" }),
    }).size,
    0,
  );
});

test("probeInstancePorts probes both ranges and resolves pids from one snapshot", async () => {
  const open = new Set([5173, 5175, 5201]);
  const snapshotCalls = [];
  const probed = [];
  const result = await probeInstancePorts([5173, 5174, 5175], [5200, 5201], {
    host: "127.0.0.1",
    isOpenImpl: async (host, port) => {
      probed.push([host, port]);
      return open.has(port);
    },
    listenerPids: (ports) => {
      snapshotCalls.push([...ports]);
      return new Map(ports.map((port) => [port, String(port + 1000)]));
    },
  });
  assert.deepEqual(probed, [
    ["127.0.0.1", 5173],
    ["127.0.0.1", 5174],
    ["127.0.0.1", 5175],
    ["127.0.0.1", 5200],
    ["127.0.0.1", 5201],
  ]);
  assert.deepEqual(result.openDevPorts, [5173, 5175]);
  assert.deepEqual(result.openPrototypePorts, [5201]);
  assert.deepEqual(snapshotCalls, [[5173, 5175, 5201]]);
  assert.deepEqual(
    [...result.pids.entries()],
    [
      [5173, "6173"],
      [5175, "6175"],
      [5201, "6201"],
    ],
  );
});

test("dev-status consumes one listener snapshot instead of per-port netstat", () => {
  const source = fs.readFileSync(new URL("./dev-status.mjs", import.meta.url), "utf8");
  assert.match(source, /probeInstancePorts\(/);
  assert.doesNotMatch(source, /netstat/);
  assert.doesNotMatch(source, /function isOpen\b/);
});
