import test from "node:test";
import assert from "node:assert/strict";
import { ensureNodeProxy, readGitProxy, resolveProxyEnvironment } from "./lib/proxy-env.mjs";

test("prefers explicit proxy environment variables", () => {
  const resolved = resolveProxyEnvironment({
    env: { HTTPS_PROXY: "http://env-proxy:8080" },
    gitProxy: "http://git-proxy:7890",
  });
  assert.deepEqual(resolved, { hasProxy: true, source: "env", proxyEnv: {} });
});

test("falls back to git http.proxy for both schemes when env proxy is unset", () => {
  const resolved = resolveProxyEnvironment({
    env: {},
    gitProxy: "http://127.0.0.1:17890",
  });
  assert.deepEqual(resolved, {
    hasProxy: true,
    source: "git",
    proxyEnv: {
      HTTP_PROXY: "http://127.0.0.1:17890",
      HTTPS_PROXY: "http://127.0.0.1:17890",
    },
  });
  assert.equal(resolveProxyEnvironment({ env: {} }).hasProxy, false);
});

test("reads http.proxy and https.proxy from git config", () => {
  const calls = [];
  const run = (command, args) => {
    calls.push([command, ...args]);
    return {
      status: 0,
      stdout: args.at(-1) === "http.proxy" ? "http://127.0.0.1:17890\n" : "",
    };
  };
  assert.deepEqual(readGitProxy("E:/repo", { run }), {
    gitProxy: "http://127.0.0.1:17890",
    httpsProxy: "",
  });
  assert.equal(calls.length, 2);
});

test("re-execs with NODE_USE_ENV_PROXY and the resolved git proxy", () => {
  const calls = [];
  const result = ensureNodeProxy({
    env: { PATH: "x" },
    argv: ["node", "scripts/release.mjs", "verify", "--tag", "v0.1.10"],
    repoRoot: "E:/repo",
    gitReader: () => ({ gitProxy: "http://127.0.0.1:17890", httpsProxy: "" }),
    run: (command, args, options) => {
      calls.push({ command, args, options });
      return { status: 0 };
    },
    execPath: "node",
  });
  assert.deepEqual(result, { reexec: true, status: 0, source: "git" });
  assert.equal(calls.length, 1);
  assert.deepEqual(calls[0].args, ["scripts/release.mjs", "verify", "--tag", "v0.1.10"]);
  assert.equal(calls[0].options.env.NODE_USE_ENV_PROXY, "1");
  assert.equal(calls[0].options.env.HTTPS_PROXY, "http://127.0.0.1:17890");
  assert.equal(calls[0].options.env.HTTP_PROXY, "http://127.0.0.1:17890");
  assert.equal(calls[0].options.env.ADL_PROXY_REEXEC, "1");
});

test("does not re-exec when already enabled or when no proxy is configured", () => {
  let ran = false;
  const run = () => {
    ran = true;
    return { status: 0 };
  };
  assert.deepEqual(
    ensureNodeProxy({ env: { NODE_USE_ENV_PROXY: "1" }, run, gitReader: () => ({}) }),
    { reexec: false, status: 0, source: "env" },
  );
  assert.deepEqual(
    ensureNodeProxy({
      env: {},
      gitReader: () => ({ gitProxy: "", httpsProxy: "" }),
      run,
    }),
    { reexec: false, status: 0, source: null },
  );
  assert.deepEqual(
    ensureNodeProxy({
      env: { ADL_PROXY_REEXEC: "1" },
      gitReader: () => ({ gitProxy: "http://127.0.0.1:17890" }),
      run,
    }),
    { reexec: false, status: 0, source: null },
  );
  assert.equal(ran, false);
});

test("re-execs when a proxy env exists without NODE_USE_ENV_PROXY", () => {
  const calls = [];
  const result = ensureNodeProxy({
    env: { HTTPS_PROXY: "http://env-proxy:8080" },
    argv: ["node", "script.mjs"],
    gitReader: () => ({ gitProxy: "", httpsProxy: "" }),
    run: (_command, _args, options) => {
      calls.push(options);
      return { status: 0 };
    },
    execPath: "node",
  });
  assert.equal(result.reexec, true);
  assert.equal(result.source, "env");
  assert.equal(calls[0].env.NODE_USE_ENV_PROXY, "1");
  assert.equal(calls[0].env.HTTPS_PROXY, "http://env-proxy:8080");
});
