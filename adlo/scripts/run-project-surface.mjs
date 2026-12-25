import { spawn } from "node:child_process";
import { randomUUID } from "node:crypto";
import fs from "node:fs";
import process from "node:process";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { debugLogModeForVite, parseLogFlags } from "../frontend/dev/logFlags.mjs";
import {
  CDP_PORT_BASE,
  explicitCdpPort,
  findOpenPort,
  preferredCdpPort,
  resolveDevPort,
  stripServerArgs,
} from "./dev-port.mjs";
import { isInstanceLocatorPath, resolveInstance } from "./instance-id.mjs";
import { readToken } from "./dev-probe.mjs";
import {
  clearInstanceMarker,
  devStopHint,
  instanceMarkerPath,
  readInstanceMarker,
  shouldClearMarker,
  writeInstanceMarker,
} from "./dev-instance.mjs";

const __filename = fileURLToPath(import.meta.url);
const __dirname = path.dirname(__filename);
const repoRoot = path.resolve(__dirname, "..");

/** vite 在开发期回显实例令牌的路径（见 `frontend/vite.config.ts` 的中间件）。 */
const DEV_TOKEN_PATH = "/__adl_dev_instance__";

function normalizePath(p) {
  try {
    return fs.realpathSync(p);
  } catch {
    return path.resolve(p);
  }
}

const isMain =
  Boolean(process.argv[1]) &&
  (process.platform === "win32"
    ? normalizePath(process.argv[1]).toLowerCase() === normalizePath(__filename).toLowerCase()
    : normalizePath(process.argv[1]) === normalizePath(__filename));

const modeArg = (process.argv[2] ?? "tauri").toLowerCase();
const modeAliases = {
  app: "tauri",
  browser: "browser",
  both: "both",
  external: "tauri",
  tauri: "tauri",
};
const mode = modeAliases[modeArg];

if (!mode && isMain) {
  console.error(`Unsupported mode "${modeArg}". Use browser, tauri, both, app, or external.`);
  process.exit(1);
}

const cargoCommand = process.platform === "win32" ? "cargo.exe" : "cargo";
const viteEntry = path.join(repoRoot, "frontend", "node_modules", "vite", "bin", "vite.js");
const appImageName = process.platform === "win32" ? "adlo.exe" : "adlo";
// Probe/kill target assumes cargo's default target dir; the workspace has no target-dir
// override (verified in .cargo/config.toml). A future override must update this path too.
// repoRoot is realpath-normalized so the probe/kill path matches PowerShell's canonical
// $_.Path even when the repo is reached through a junction/8.3 short-name segment.
const appDevExePath = path.join(normalizePath(repoRoot), "target", "debug", appImageName);
// Per-worktree app identity: isolated app_data_dir + WebView2 user-data folder in
// worktrees, plain identifier (and real locator) in the main worktree.
const instance = resolveInstance({ repoRoot });
const instanceMarker = instanceMarkerPath(repoRoot, instance.stateDir);
const children = [];
let markerOwned = false;
let markerOwner = null;

if (isMain) {
  main().catch((error) => {
    console.error(error instanceof Error ? error.message : String(error));
    void shutdown(1);
  });
}

async function main() {
  // 先解析 CLI：`--port` / `--host` 是显式覆盖，必须从转发参数里摘掉，
  // 否则与启动器注入的同名 flag 重复（vite 的 CLI 解析会把重复 --port 变成数组并直接崩）。
  const logFlags = parseLogFlags(process.argv.slice(3));
  const restArgs = stripServerArgs(logFlags.restArgs);
  // 端口/宿主解析（校验 + 占用检查 + 稳定端口顺延）与 dev:preview 共用同一实现。
  const {
    bindHost,
    host: runHost,
    port,
  } = await resolveDevPort({ args: logFlags.restArgs, suffix: instance.suffix });
  const devUrl = `http://${runHost}:${port}`;
  // 实例令牌：启动脚本据此确认"devUrl 上跑的确实是自己 spawn 的 vite"，
  // 而不是同端口上另一个工作树的 dev server。
  const devToken = randomUUID();

  // 同工作树的 dev:preview 可能占用 target/debug/adl-server.exe；stage/cargo 的后置
  // 步骤会抛出难懂的 `os error 5`。在启动前按路径预检并给出可操作错误。
  const serverDevExePath = path.join(normalizePath(repoRoot), "target", "debug", "adl-server.exe");
  if (
    process.platform === "win32" &&
    (mode === "tauri" || mode === "both") &&
    isExeLocked(serverDevExePath) &&
    !isExeLocked(appDevExePath)
  ) {
    const marker = readInstanceMarker(instanceMarker);
    const details =
      marker?.mode === "preview"
        ? ` (dev:preview launcherPid=${marker.launcherPid ?? "?"}, port=${marker.port ?? "?"})`
        : marker
          ? ` (${marker.mode ?? "unknown"} launcherPid=${marker.launcherPid ?? "?"})`
          : "";
    console.error(
      `[adl-run] ${serverDevExePath} is locked by another process${details}. ` +
        `${devStopHint()}；后续预览可用 \`pnpm run dev:preview -- --ephemeral\` 避免占用 target/debug 产物。`,
    );
    process.exit(1);
  }

  // 父会话（App 内嵌终端 / 另一个 dev 会话派生的 shell）会继承父实例的 ADL_* 变量：
  // 端口、令牌、locator 都可能是**别人**的（端口/宿主已在上面取过，显式 pin 仍生效）。
  // 本次运行只信自己解析出来的值，先清掉继承项再由 childEnv 显式注入。
  for (const key of ["ADL_DEV_TOKEN", "ADL_PORT", "PORT", "ADL_HOST"]) {
    delete process.env[key];
  }
  if (instance.locatorPath) {
    process.env.ADL_STORAGE_LOCATOR_PATH = instance.locatorPath;
  } else if (isInstanceLocatorPath(process.env.ADL_STORAGE_LOCATOR_PATH)) {
    // 只丢「从别的 dev 实例继承来的」自动 locator；用户/测试显式设置的自定义路径保留。
    delete process.env.ADL_STORAGE_LOCATOR_PATH;
  }

  console.log(`[adl-run] mode=${mode} url=${devUrl} token=${devToken.slice(0, 8)}`);
  console.log(
    `[adl-run] instance=${instance.identifier}` +
      (instance.locatorPath ? ` locator=${instance.locatorPath}` : " (shared data root)"),
  );

  // CDP 调试端口按工作树派生（主工作树 9333，slot-N → 9333+N）；显式设了
  // ADL_WEBVIEW_DEBUG_PORT 就尊重它，不能在下文用派生值覆盖（否则日志与实际端口不一致）。
  // 先于 marker 解析，dev:status 才能按 marker 记录归属自定义实例（ADL_INSTANCE_ID）。
  let cdpPort = null;
  const explicitCdp = explicitCdpPort(process.env);
  if (mode !== "browser") {
    if (explicitCdp) {
      cdpPort = explicitCdp;
    } else {
      const preferred = preferredCdpPort(instance.suffix);
      cdpPort =
        preferred !== undefined
          ? String(preferred)
          : String(await findOpenPort("127.0.0.1", CDP_PORT_BASE));
    }
  }

  // 开发阶段日志 CLI 覆盖：透传参数 → env（子进程继承）——唯一的传递通道，
  // 刻意不拼 Tauri 应用 argv（`cargo tauri dev` 会把 `--` 之后的参数当作 cargo
  // 自身参数并报 `unexpected argument`）。
  // 用法：`pnpm dev:tauri -- --log-level trace --terminal-log-mode multi`
  const childEnv = {
    ADL_HOST: bindHost,
    ADL_PORT: String(port),
    PORT: String(port),
    // 前端只能读 VITE_ 前缀：内置浏览器的「本地预览」快捷链接靠它指向本工作树的端口。
    VITE_PORT: String(port),
    ADL_DEV_TOKEN: devToken,
    ...(instance.locatorPath ? { ADL_STORAGE_LOCATOR_PATH: instance.locatorPath } : {}),
    ...logFlags.env,
  };
  const debugModeForVite = debugLogModeForVite(logFlags.env);
  if (debugModeForVite) {
    // 浏览器前端只暴露 VITE_ 前缀。
    childEnv.VITE_ADL_DEBUG_LOG_MODE = debugModeForVite;
  }
  if (Object.keys(logFlags.env).length > 0) {
    // "已转发"而非"已生效"（Closing L1）：取值合法性由 Rust 侧统一校验，
    // 非法值随后会被 `[ADL-CLI] ignoring invalid …` 忽略，此处不断言生效。
    console.log(
      `[adl-run] log overrides forwarded: ${JSON.stringify(logFlags.env)} (session-only)`,
    );
  }

  const vite = spawnChecked(
    process.execPath,
    [viteEntry, "--host", bindHost, "--port", String(port), ...restArgs],
    childEnv,
    path.join(repoRoot, "frontend"),
  );
  children.push(vite);

  await waitForOwnDevServer(devUrl, devToken, vite, 30_000);
  console.log(`[adl-run] frontend ready at ${devUrl}`);
  try {
    markerOwner = {
      mode,
      port,
      // tauri/both 的 ad-server 由应用内嵌，端口不可在启动器侧预知；浏览器模式无后端。
      serverUrl: null,
      launcherPid: process.pid,
      cdpPort: cdpPort && /^\d+$/.test(cdpPort) ? Number(cdpPort) : null,
      instanceSuffix: instance.suffix,
      identifier: instance.identifier,
    };
    writeInstanceMarker(instanceMarker, markerOwner);
    markerOwned = true;
  } catch (error) {
    // 标记只是诊断线索：写失败不应阻止 dev 启动。
    console.warn(
      `[adl-run] failed to write dev-instance marker: ${error instanceof Error ? error.message : String(error)}`,
    );
  }
  vite.once("exit", (code, signal) => {
    if (!isShuttingDown) {
      void shutdown(code ?? (signal ? 1 : 0));
    }
  });

  if (mode === "browser") {
    console.log("[adl-run] browser mode keeps only the Vite dev server running.");
    console.log(`[adl-run] open ${devUrl}`);
    await holdUntilStopped();
    return;
  }

  // Windows: a leftover dev instance locks target/debug/adlo.exe, which
  // blocks cargo from relinking changed code (tauri dev runs `cargo run` internally).
  // Kill it only when the dev exe is actually locked, right before the dev build, and
  // only processes running that exact exe path (a separate release/installed build is
  // left untouched). Unix linkers replace the binary via rename, so no lock exists there.
  if (process.platform === "win32" && isExeLocked(appDevExePath)) {
    console.warn(
      `[adl-run] existing dev instance detected -- force-terminating it to release the build lock`,
    );
    await killProcessesByName(appImageName, appDevExePath);
    if (!(await waitForUnlock(appDevExePath))) {
      console.warn(
        `[adl-run] ${appDevExePath} is still locked after terminating instances -- the dev build ` +
          "may fail to relink. Stop any running adlo instance manually if the build fails.",
      );
    }
  }

  const tauriConfig = JSON.stringify({
    build: {
      devUrl,
    },
    ...(instance.suffix ? { identifier: instance.identifier } : {}),
  });

  // 桌面应用进程刻意**不带** ADL_PORT/PORT/ADL_DEV_TOKEN：前两者是 vite 的配置
  // （带上会被 App 内嵌终端继承，在其中启动另一个工作树时会被误判成"显式指定端口"）；
  // 令牌只有 vite 需要。VITE_* 仅在 Vite 配置加载时注入 `import.meta.env`，与应用进程无关。
  // locator 仍保留（应用靠它定位本实例的数据根）。
  const appEnv = { ...childEnv };
  delete appEnv.ADL_PORT;
  delete appEnv.PORT;
  delete appEnv.ADL_DEV_TOKEN;
  // RUST_LOG 是 tracing 的硬上限，会盖掉启动器的 `--log-level`：终端日志文件为空、
  // 只有部分模块输出，通常就是它（见 `docs/development/log-system-manual.md` FAQ）。
  // 不擅自删除（排查时可能故意收窄），但显式提示，免得又在一份被过滤的日志里找证据。
  if (appEnv.RUST_LOG) {
    console.warn(
      `[adl-run] RUST_LOG is set (${appEnv.RUST_LOG}) and overrides --log-level; unset it to use the launcher's log level`,
    );
  }

  // 显式 ADL_WEBVIEW_DEBUG_PORT 已在上面解析并保留；只在未设置时派生端口，
  // 并把最终值注入 appEnv（子进程合并 process.env 时不能与显式值冲突）。
  if (cdpPort) {
    appEnv.ADL_WEBVIEW_DEBUG_PORT = cdpPort;
  }
  if (cdpPort) {
    const source = explicitCdp ? "显式 ADL_WEBVIEW_DEBUG_PORT" : "按工作树派生/空闲选择";
    console.log(
      `[adl-run] cdp=${cdpPort}（${source}；CDP 调试端口，编译/窗口就绪后连接，` +
        "可用 `pnpm run dev:wait -- --mode tauri` 等待；连之前先核对归属）",
    );
  }

  pruneStaleBuildScriptOutputs();
  ensureFrontendDist();
  const tauri = spawnChecked(cargoCommand, ["tauri", "dev", "--config", tauriConfig], appEnv);
  children.push(tauri);
  if (mode === "both") {
    console.log(
      `[adl-run] browser tab at ${devUrl} has no VITE_ADL_SERVER_URL (preview/mock fallback; ` +
        "may not mount the full app) — for real browser UI verification run dev:preview separately",
    );
  }

  await holdUntilStopped();
}

/**
 * Tauri 的 `generate_context!` 在**编译期**就要求 `frontendDist` 目录存在，即使 dev
 * 模式实际走 `devUrl`。`frontend/dist` 是构建产物且被 gitignore，干净检出的工作树
 * 没有它 → `cargo tauri dev` 直接 proc macro panic（用户实测 2026-10-30）。
 * dev 模式不会读取该目录内容，缺失时写一个最小占位；release / `tauri build` 的
 * beforeBuildCommand 会真正执行 `pnpm frontend:build` 覆盖它。
 */
function ensureFrontendDist() {
  const distDir = path.join(repoRoot, "frontend", "dist");
  const indexFile = path.join(distDir, "index.html");
  if (fs.existsSync(indexFile)) {
    return;
  }
  fs.mkdirSync(distDir, { recursive: true });
  fs.writeFileSync(
    indexFile,
    '<!doctype html><html><head><meta charset="utf-8"><title>dev placeholder</title></head><body></body></html>\n',
    "utf8",
  );
  console.log(
    "[adl-run] frontend/dist was missing (gitignored build artifact); wrote a dev placeholder so tauri generate_context can compile",
  );
}

/**
 * 目录整体搬家（改名 / 换工作树位置）后，`target/debug/build/<hash>/output` 里仍存着旧的
 * 绝对路径；cargo 认为对应单元是最新的，于是 `cargo run` 会去读已经不存在的目录
 * （2026-11-04 实测：`failed to read ...\<旧目录>\target\debug\build\tauri-…\out\…`）。
 * 启动前扫一遍，只删除「output 里的目标目录已不存在」的构建脚本产物。
 */
function pruneStaleBuildScriptOutputs() {
  const buildDir = path.join(repoRoot, "target", "debug", "build");
  if (!fs.existsSync(buildDir)) {
    return;
  }
  let removed = 0;
  for (const entry of fs.readdirSync(buildDir, { withFileTypes: true })) {
    if (!entry.isDirectory()) {
      continue;
    }
    const outputFile = path.join(buildDir, entry.name, "output");
    if (!fs.existsSync(outputFile)) {
      continue;
    }
    const text = fs.readFileSync(outputFile, "utf8");
    const roots = [...text.matchAll(/([A-Za-z]:[\\/][^\s"']*?)[\\/]target[\\/]/g)].map(
      (match) => match[1],
    );
    if (roots.some((root) => !fs.existsSync(root))) {
      fs.rmSync(path.join(buildDir, entry.name), { recursive: true, force: true });
      removed += 1;
    }
  }
  if (removed > 0) {
    console.warn(
      `[adl-run] removed ${removed} stale build-script output dir(s) -- project directory moved? rebuilding`,
    );
  }
}

/**
 * 把桌面壳子进程的输出另存一份到 `.adl-logs/app-<ts>.log`。
 * 打不开（权限 / 目录被删）时降级为原样 inherit，不阻断启动。
 */
function openAppLogTee() {
  try {
    const dir = path.join(repoRoot, ".adl-logs");
    fs.mkdirSync(dir, { recursive: true });
    const stamp = new Date().toISOString().replace(/[:.]/g, "-");
    const file = path.join(dir, `app-${stamp}.log`);
    const stream = fs.createWriteStream(file, { flags: "a" });
    console.warn(`[adl-run] app log: ${file}`);
    return { stream, file };
  } catch (error) {
    console.warn(`[adl-run] app log tee disabled: ${error.message}`);
    return null;
  }
}

function spawnChecked(command, args, envOverrides, cwd = repoRoot) {
  // 桌面壳（cargo tauri dev）的 stdout 现在同时落一份到 `.adl-logs/app-<ts>.log`：
  // PTY / 渲染器等 shell 侧 tracing 只在子进程 stdout 出现，而 `log-tail` 只读文件，
  // 缺了这一份就只能翻启动器控制台（本仓 2026-12-10 实测：为一个 PTY resize 日志
  // grep 了 10 MB 服务端日志却零命中）。
  const teeLog = command === cargoCommand ? openAppLogTee() : null;
  const child = spawn(command, args, {
    cwd,
    stdio: teeLog ? ["inherit", "pipe", "pipe"] : "inherit",
    env: {
      ...process.env,
      ...envOverrides,
    },
  });

  if (teeLog) {
    child.stdout?.on("data", (chunk) => {
      process.stdout.write(chunk);
      teeLog.stream.write(chunk);
    });
    child.stderr?.on("data", (chunk) => {
      process.stderr.write(chunk);
      teeLog.stream.write(chunk);
    });
    child.once("close", () => teeLog.stream.end());
  }

  child.once("error", (error) => {
    console.error(`[adl-run] failed to start ${command}: ${error.message}`);
    void shutdown(1);
  });

  child.once("exit", (code, signal) => {
    if (isShuttingDown) {
      return;
    }

    if (signal) {
      console.error(`[adl-run] ${command} exited via signal ${signal}`);
      void shutdown(1);
      return;
    }

    if ((code ?? 0) !== 0) {
      console.error(`[adl-run] ${command} exited with code ${code}`);
      void shutdown(code ?? 1);
      return;
    }

    if (command === cargoCommand) {
      void shutdown(0);
    }
  });

  return child;
}

/**
 * 等 `devUrl` 上出现**我们自己**的 dev server（回显本次实例令牌）。
 *
 * 为什么需要令牌（2026-10-25 实测事故）：端口若被另一个工作树的 dev server 占用，
 * 单纯 HTTP 探活会被它立刻满足，Tauri 便去渲染别人的前端；vite 那边虽然
 * 因 `strictPort` 失败退出，但此时窗口已经打开。令牌把"端口有人应答"升级为
 * "应答者是本工作树的 vite"。
 */
export async function waitForOwnDevServer(
  devUrl,
  token,
  vite,
  timeoutMs,
  { fetchImpl = fetch, now = Date.now, sleep = defaultSleep } = {},
) {
  const startedAt = now();
  while (now() - startedAt < timeoutMs) {
    // 信号终止时 `exitCode` 仍为 null（`signalCode` 才有值），两者都要判。
    if (vite.exitCode !== null || vite.signalCode != null) {
      throw new Error(
        `Frontend dev server exited (code ${vite.exitCode ?? "null"}` +
          `${vite.signalCode ? `, signal ${vite.signalCode}` : ""}) before becoming ready at ${devUrl}. ` +
          `Another process may own this port; stop it or let the launcher pick a free one.`,
      );
    }
    // 单次请求超时 2000ms：端口上的进程「接受连接但不回包」时不能让启动器无限挂住。
    const servedToken = await readToken(`${devUrl}${DEV_TOKEN_PATH}`, {
      timeoutMs: 2000,
      fetchImpl,
      emptyAsNull: false,
    });
    if (servedToken !== null) {
      if (servedToken === token) {
        return;
      }
      throw new Error(
        `Port ${new URL(devUrl).port} answered but belongs to a different dev server ` +
          `(instance token mismatch). Stop that instance or let the launcher pick a free one.`,
      );
    }
    await sleep(300);
  }
  throw new Error(`Timed out waiting for ${devUrl}`);
}

function defaultSleep(ms) {
  return new Promise((resolve) => setTimeout(resolve, ms));
}

let isShuttingDown = false;

async function shutdown(exitCode) {
  if (isShuttingDown) {
    return;
  }
  isShuttingDown = true;

  const currentMarker = readInstanceMarker(instanceMarker);
  if (markerOwned && shouldClearMarker(markerOwner, currentMarker)) {
    clearInstanceMarker(instanceMarker);
  }
  const activeChildren = children.filter((child) => child && !child.killed);
  await Promise.all(activeChildren.map((child) => terminateChild(child.pid)));
  process.exit(exitCode);
}

async function terminateChild(pid) {
  if (!pid) {
    return;
  }

  if (process.platform === "win32") {
    await new Promise((resolve) => {
      const killer = spawn("taskkill", ["/PID", String(pid), "/T", "/F"], {
        stdio: "ignore",
      });
      killer.once("exit", () => resolve(undefined));
      killer.once("error", () => resolve(undefined));
    });
    return;
  }

  try {
    process.kill(pid, "SIGTERM");
  } catch {
    // Ignore already-exited processes.
  }
}

function isExeLocked(file) {
  try {
    const fd = fs.openSync(file, "r+");
    fs.closeSync(fd);
    return false;
  } catch (error) {
    // EACCES/EPERM may also be a read-only attribute or an ACL denial, not necessarily a
    // live process holding the image open; the only cost then is a possibly-unnecessary kill.
    // Unusual codes (not EBUSY/EPERM/EACCES/ENOENT) fail OPEN by design: warn and report
    // unlocked, rather than stalling startup on a theoretical sharing-violation alias.
    if (["EBUSY", "EPERM", "EACCES"].includes(error.code)) {
      return true;
    }
    if (error.code !== "ENOENT") {
      console.warn(`[adl-run] unable to probe ${file}: ${error.code ?? error.message}`);
    }
    return false;
  }
}

// Wait (up to timeoutMs) for a file to become writable again after a process kill. taskkill's
// "exit" event does not strictly guarantee the OS has released the image handle yet; a short
// re-probe loop absorbs that lag and also confirms a failed kill (elevated instance, etc.).
async function waitForUnlock(file, timeoutMs = 1500) {
  const deadline = Date.now() + timeoutMs;
  while (Date.now() < deadline) {
    if (!isExeLocked(file)) {
      return true;
    }
    await new Promise((resolve) => setTimeout(resolve, 50));
  }
  return !isExeLocked(file);
}

export async function killProcessesByName(imageName, exePath) {
  if (process.platform === "win32") {
    // Kill only processes whose executable path equals the dev exe, so a concurrently running
    // release/installed build (same image name, different path) is left untouched.
    // Get-Process -Name rejects the ".exe" suffix (stripped here) and accepts wildcards;
    // imageName is a hardcoded constant in the dev flow, so the pattern surface is inert.
    if (!exePath) {
      throw new Error("killProcessesByName: exePath is required on win32");
    }
    const baseName = imageName.replace(/\.exe$/i, "").replace(/'/g, "''");
    const escaped = exePath.replace(/'/g, "''");
    const script =
      `Get-Process -Name '${baseName}' -ErrorAction SilentlyContinue | ` +
      `Where-Object { $_.Path -eq '${escaped}' } | Stop-Process -Force -ErrorAction SilentlyContinue`;
    await withTimeout(
      `cleanup for ${imageName}`,
      (settle, isTimedOut) => {
        const killer = spawn(
          "powershell.exe",
          ["-NoProfile", "-NonInteractive", "-Command", script],
          { stdio: "ignore" },
        );
        let reported = false;
        killer.once("error", (error) => {
          reported = true;
          if (!isTimedOut()) {
            console.warn(`[adl-run] failed to run cleanup for ${imageName}: ${error.message}`);
          }
          settle();
        });
        killer.once("exit", (code) => {
          if (code !== 0 && !reported && !isTimedOut()) {
            console.warn(`[adl-run] cleanup for ${imageName} exited with code ${code}`);
          }
          settle();
        });
        return killer;
      },
      10_000,
    );
    return;
  }

  // Unix: name-based only (pkill matches any process with that image name, regardless of
  // path) -- deliberately diverges from the win32 path-precise contract above. The dev
  // flow only ever reaches the win32 branch, so this path serves the exported helper's
  // cross-platform contract and test/reuse scenarios.
  await withTimeout(
    `pkill ${imageName}`,
    (settle, isTimedOut) => {
      const killer = spawn("pkill", ["-x", imageName], { stdio: "ignore" });
      let reported = false;
      killer.once("error", (error) => {
        reported = true;
        if (!isTimedOut()) {
          console.warn(`[adl-run] failed to run pkill for ${imageName}: ${error.message}`);
        }
        settle();
      });
      killer.once("exit", (code) => {
        if (code !== 0 && code !== 1 && !reported && !isTimedOut()) {
          console.warn(`[adl-run] pkill ${imageName} exited with code ${code}`);
        }
        settle();
      });
      return killer;
    },
    10_000,
  );
}

// Race a spawned-cleanup child against a timeout so a hung process cannot block the
// startup path forever. `run` receives a settle callback and an isTimedOut predicate, and
// must return the spawned child; on timeout the child is killed, a warning is logged, and
// the promise resolves (fail-soft -- waitForUnlock provides the authoritative post-kill
// confirmation). A synchronous throw from `run` also degrades fail-soft.
function withTimeout(label, run, ms) {
  return new Promise((resolve) => {
    let child;
    let timedOut = false;
    const timer = setTimeout(() => {
      timedOut = true;
      console.warn(`[adl-run] timed out waiting for ${label}; continuing`);
      child?.kill();
      resolve(undefined);
    }, ms);
    const settle = () => {
      clearTimeout(timer);
      resolve(undefined);
    };
    try {
      child = run(settle, () => timedOut);
    } catch (error) {
      clearTimeout(timer);
      console.warn(`[adl-run] failed to start ${label}: ${error.message}`);
      resolve(undefined);
    }
  });
}

if (isMain) {
  for (const signal of ["SIGINT", "SIGTERM"]) {
    process.on(signal, () => {
      void shutdown(0);
    });
  }
}

// Keep the process alive indefinitely until a signal (SIGINT/SIGTERM) triggers shutdown.
// The unresolved promise blocks the event loop from exiting, while the signal handlers
// registered above call shutdown() to terminate children and exit.
async function holdUntilStopped() {
  await new Promise(() => {});
}
