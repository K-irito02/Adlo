import { spawnSync } from "node:child_process";

/**
 * Node 内置 `fetch` 默认不读代理环境变量，也不读 git 的 http.proxy：
 * 未在进程启动时设 `NODE_USE_ENV_PROXY=1` 时，直接走直连（本机实测 GitHub 直连
 * 超时，而 gh/git 走代理正常）。这里把 git 代理配置转成启动期环境变量，
 * 在需要 Node fetch 的 CLI 入口重新执行自身一次。
 */

/** 从环境或 git `http.proxy` / `https.proxy` 推导 Node fetch 需要的代理变量。 */
export function resolveProxyEnvironment({
  env = process.env,
  gitProxy = "",
  httpsProxy = "",
} = {}) {
  const hasEnvProxy = Boolean(
    env.HTTPS_PROXY ||
    env.https_proxy ||
    env.HTTP_PROXY ||
    env.http_proxy ||
    env.ALL_PROXY ||
    env.all_proxy,
  );
  if (hasEnvProxy) {
    return { hasProxy: true, source: "env", proxyEnv: {} };
  }
  const http = String(gitProxy ?? "").trim();
  const https = String(httpsProxy ?? "").trim();
  if (!http && !https) {
    return { hasProxy: false, source: null, proxyEnv: {} };
  }
  return {
    hasProxy: true,
    source: "git",
    proxyEnv: {
      HTTP_PROXY: http || https,
      HTTPS_PROXY: https || http,
    },
  };
}

/** 读取当前仓库的 git 代理配置；输出永不含代理 URL（可能带凭据）。 */
export function readGitProxy(repoRoot, { run = spawnSync } = {}) {
  const read = (key) => {
    const result = run("git", ["config", "--get", key], {
      cwd: repoRoot,
      encoding: "utf8",
      timeout: 5_000,
    });
    return result?.status === 0 ? String(result.stdout ?? "").trim() : "";
  };
  return { gitProxy: read("http.proxy"), httpsProxy: read("https.proxy") };
}

/**
 * 若当前进程启动时未启用 `NODE_USE_ENV_PROXY` 且存在代理配置（环境或 git），
 * 用补齐后的环境重新执行自身并返回 `{ reexec: true, status }`；调用方应随即退出。
 * 重入由 `ADL_PROXY_REEXEC=1` 与 `NODE_USE_ENV_PROXY=1` 双重守卫。
 */
export function ensureNodeProxy({
  env = process.env,
  argv = process.argv,
  repoRoot = process.cwd(),
  run = spawnSync,
  gitReader = readGitProxy,
  execPath = process.execPath,
} = {}) {
  if (String(env.NODE_USE_ENV_PROXY ?? "").toLowerCase() === "1") {
    return { reexec: false, status: 0, source: "env" };
  }
  if (env.ADL_PROXY_REEXEC === "1") {
    return { reexec: false, status: 0, source: null };
  }
  const { gitProxy, httpsProxy } = gitReader(repoRoot, { run });
  const config = resolveProxyEnvironment({ env, gitProxy, httpsProxy });
  if (!config.hasProxy) {
    return { reexec: false, status: 0, source: null };
  }
  const childEnv = {
    ...env,
    ...config.proxyEnv,
    NODE_USE_ENV_PROXY: "1",
    ADL_PROXY_REEXEC: "1",
  };
  const result = run(execPath, argv.slice(1), {
    cwd: repoRoot,
    env: childEnv,
    stdio: "inherit",
  });
  return {
    reexec: true,
    status: typeof result?.status === "number" ? result.status : 1,
    source: config.source,
  };
}
