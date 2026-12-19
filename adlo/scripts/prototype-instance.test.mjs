import assert from "node:assert/strict";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import test from "node:test";
import { readInstanceMarker, writeInstanceMarker } from "./dev-instance.mjs";
import {
  PROTOTYPE_TOKEN_PATH,
  prototypeMarkerPath,
  readPrototypeToken,
  shouldClearPrototypeMarker,
  stopPrototypeInstance,
} from "./prototype-instance.mjs";

const okResponse = (text) => ({ ok: true, text: async () => text });

test("prototypeMarkerPath defaults to the worktree state dir and honors an explicit stateDir", () => {
  const root = path.resolve("E:/tmp/adl-prototype-example");
  assert.equal(
    prototypeMarkerPath(root),
    path.join(root, ".adl-instance", "prototype-server.json"),
  );
  assert.equal(
    prototypeMarkerPath(root, path.join(root, "custom-state")),
    path.join(root, "custom-state", "prototype-server.json"),
  );
});

test("shouldClearPrototypeMarker only clears the same pid and port registration", () => {
  const owner = { pid: 1234, port: 5201 };
  assert.equal(shouldClearPrototypeMarker(owner, null), true);
  assert.equal(shouldClearPrototypeMarker(null, null), true);
  assert.equal(shouldClearPrototypeMarker(null, owner), false);
  assert.equal(shouldClearPrototypeMarker(owner, { ...owner }), true);
  assert.equal(shouldClearPrototypeMarker(owner, { ...owner, pid: 5678 }), false);
  assert.equal(shouldClearPrototypeMarker(owner, { ...owner, port: 5202 }), false);
});

test("readPrototypeToken reads the token endpoint and tolerates failures", async () => {
  const seen = [];
  assert.equal(
    await readPrototypeToken(5201, async (url) => {
      seen.push(url);
      return okResponse(" tok-1\n");
    }),
    "tok-1",
  );
  assert.match(seen[0], new RegExp(`${PROTOTYPE_TOKEN_PATH.replace("/", "\\/")}$`));
  assert.equal(await readPrototypeToken(5201, async () => ({ ok: false })), null);
  assert.equal(await readPrototypeToken(5201, async () => okResponse("")), null);
  assert.equal(
    await readPrototypeToken(5201, async () => {
      throw new Error("ECONNREFUSED");
    }),
    null,
  );
});

async function withStoppedInstance(setup, run) {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), "adl-prototype-instance-"));
  const stateDir = path.join(root, "state");
  const markerPath = prototypeMarkerPath(root, stateDir);
  try {
    await setup({ root, stateDir, markerPath });
    return await run({ root, stateDir, markerPath });
  } finally {
    fs.rmSync(root, { recursive: true, force: true });
  }
}

test("stopPrototypeInstance reports missing and corrupt markers", async () => {
  await withStoppedInstance(
    async () => {},
    async ({ root, stateDir }) => {
      assert.equal((await stopPrototypeInstance(root, { stateDir })).status, "missing");
    },
  );
  await withStoppedInstance(
    async ({ markerPath }) => {
      fs.mkdirSync(path.dirname(markerPath), { recursive: true });
      fs.writeFileSync(markerPath, '{"pid":', "utf8");
    },
    async ({ root, stateDir }) => {
      assert.equal((await stopPrototypeInstance(root, { stateDir })).status, "corrupt");
    },
  );
});

test("stopPrototypeInstance clears a stale marker when the port is closed without killing anything", async () => {
  await withStoppedInstance(
    async ({ markerPath }) => {
      writeInstanceMarker(markerPath, { pid: 111, port: 5201, token: "tok-1" });
    },
    async ({ root, stateDir, markerPath }) => {
      let killed = false;
      const result = await stopPrototypeInstance(root, {
        stateDir,
        fetchImpl: async () => {
          throw new Error("ECONNREFUSED");
        },
        waitClosed: async () => true,
        killProcess: () => {
          killed = true;
        },
      });
      assert.equal(result.status, "stale");
      assert.equal(killed, false);
      assert.equal(readInstanceMarker(markerPath), null);
    },
  );
});

test("stopPrototypeInstance stops and clears the verified own server", async () => {
  await withStoppedInstance(
    async ({ markerPath }) => {
      writeInstanceMarker(markerPath, { pid: 222, port: 5202, token: "tok-own" });
    },
    async ({ root, stateDir, markerPath }) => {
      const killed = [];
      const waited = [];
      const result = await stopPrototypeInstance(root, {
        stateDir,
        fetchImpl: async () => okResponse("tok-own"),
        waitClosed: async (port) => {
          waited.push(port);
          return true;
        },
        killProcess: (pid) => killed.push(pid),
      });
      assert.deepEqual(result, {
        status: "stopped",
        port: 5202,
        pid: 222,
        markerPath,
      });
      assert.deepEqual(killed, [222]);
      assert.deepEqual(waited, [5202]);
      assert.equal(readInstanceMarker(markerPath), null);
    },
  );
});

test("stopPrototypeInstance refuses to kill when the port serves another instance token", async () => {
  await withStoppedInstance(
    async ({ markerPath }) => {
      writeInstanceMarker(markerPath, { pid: 333, port: 5203, token: "tok-own" });
    },
    async ({ root, stateDir, markerPath }) => {
      let killed = false;
      const result = await stopPrototypeInstance(root, {
        stateDir,
        fetchImpl: async () => okResponse("tok-other"),
        waitClosed: async () => true,
        killProcess: () => {
          killed = true;
        },
      });
      assert.equal(result.status, "mismatch");
      assert.equal(killed, false);
      assert.deepEqual(readInstanceMarker(markerPath), {
        pid: 333,
        port: 5203,
        token: "tok-own",
      });
    },
  );
});

test("stopPrototypeInstance keeps the marker when the port stays open", async () => {
  await withStoppedInstance(
    async ({ markerPath }) => {
      writeInstanceMarker(markerPath, { pid: 444, port: 5204, token: "tok-own" });
    },
    async ({ root, stateDir, markerPath }) => {
      const result = await stopPrototypeInstance(root, {
        stateDir,
        fetchImpl: async () => okResponse("tok-own"),
        waitClosed: async () => false,
        killProcess: () => {},
      });
      assert.equal(result.status, "still-listening");
      assert.notEqual(readInstanceMarker(markerPath), null);
    },
  );
});

test("prototype lifecycle scripts wire marker, token endpoint, status and stop", () => {
  const source = (file) => fs.readFileSync(new URL(`./${file}`, import.meta.url), "utf8");
  const serve = source("serve-prototype.mjs");
  const status = source("dev-status.mjs");
  const stopSurface = source("stop-project-surface.mjs");
  const stopPrototype = source("stop-prototype.mjs");
  assert.match(serve, /writeInstanceMarker\(markerPath, markerWritten\)/);
  assert.match(serve, /pathname === PROTOTYPE_TOKEN_PATH/);
  assert.match(serve, /process\.on\("SIGINT", \(\) => shutdown\(0\)\)/);
  assert.match(serve, /preferredPrototypePort\(instance\.suffix\)/);
  assert.match(status, /readPrototypeToken\(port\)/);
  assert.match(status, /PROTOTYPE_PORTS/);
  assert.match(stopSurface, /stopPrototypeInstance\(repoRoot/);
  assert.match(stopPrototype, /stopPrototypeInstance\(repoRoot/);
  const pkg = JSON.parse(fs.readFileSync(new URL("../package.json", import.meta.url), "utf8"));
  assert.equal(pkg.scripts["prototype:serve"], "node ./scripts/serve-prototype.mjs");
  assert.equal(pkg.scripts["prototype:stop"], "node ./scripts/stop-prototype.mjs");
});
