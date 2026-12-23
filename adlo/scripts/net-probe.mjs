#!/usr/bin/env node
import path from "node:path";
import process from "node:process";
import { fileURLToPath } from "node:url";
import { ensureNodeProxy } from "./lib/proxy-env.mjs";

/**
 * 网络/代理预检：长操作（git push、gh release、下载）之前先确认目标可达。
 *
 * 背景：2026-11-18 连续两次 `git push` 到 Gitee 各卡 2–5 分钟，而 Node fetch 到
 * 同一域名是通的——只有 git 走系统代理。先探一次能省下这类无谓等待。
 *
 * 判定口径是**可达**，不是**健康**：拿到任何 HTTP 状态码就算通（404/401 说明 TLS 与
 * 路由都正常，只是路径或凭据不同），只有网络错误/超时才判失败。2026-12-02 发版时
 * 旧口径把 Gitee 的 404 当成断网，虚警了一次「先修网络」。
 */
export const PROBES = [
  // Gitee 没有 GitHub 的 /zen；用仓库端点，未授权也会返回 401（同样证明可达）。
  { name: "gitee api", url: "https://gitee.com/api/v5/repos/K_irito/Adlo" },
  {
    name: "gitee git (info/refs)",
    url: "https://gitee.com/K_irito/Adlo.git/info/refs?service=git-upload-pack",
  },
  { name: "github api", url: "https://api.github.com/zen" },
  {
    name: "github git (info/refs)",
    url: "https://github.com/K-irito02/Adlo.git/info/refs?service=git-upload-pack",
  },
];

const TIMEOUT_MS = 8000;

/** 有 HTTP 状态码 = 请求到达了对端；字符串状态只可能来自异常分支。 */
export function isReachable(status) {
  return typeof status === "number";
}

async function probe({ name, url }) {
  const started = Date.now();
  const controller = new AbortController();
  const timer = setTimeout(() => controller.abort(), TIMEOUT_MS);
  try {
    const response = await fetch(url, { signal: controller.signal, redirect: "follow" });
    return { name, url, status: response.status, ms: Date.now() - started };
  } catch (error) {
    const reason =
      error?.name === "AbortError" ? `timeout ${TIMEOUT_MS}ms` : String(error?.message ?? error);
    return { name, url, status: `ERR (${reason})`, ms: Date.now() - started };
  } finally {
    clearTimeout(timer);
  }
}

export async function main() {
  const proxy = ["HTTPS_PROXY", "HTTP_PROXY", "ALL_PROXY", "NO_PROXY"]
    .map((key) => `${key}=${process.env[key] ?? "-"}`)
    .join("  ");
  console.log(`[probe:net] proxy env: ${proxy}`);

  const results = await Promise.all(PROBES.map(probe));
  for (const result of results) {
    console.log(
      `  ${result.name.padEnd(22)} ${String(result.status).padEnd(24)} ${result.ms}ms  ${result.url}`,
    );
  }

  const failed = results.filter((result) => !isReachable(result.status));
  if (failed.length > 0) {
    console.log(`[probe:net] ${failed.length} endpoint(s) unreachable — 长操作前先修网络/代理`);
    process.exitCode = 1;
    return;
  }
  console.log("[probe:net] all endpoints reachable");
}

const isMain =
  process.argv[1] && path.resolve(process.argv[1]) === path.resolve(fileURLToPath(import.meta.url));
if (isMain) {
  const repoRoot = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
  const proxy = ensureNodeProxy({ repoRoot, env: process.env, argv: process.argv });
  if (proxy.reexec) {
    process.exit(proxy.status);
  }
  await main();
}
