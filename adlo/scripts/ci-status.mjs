#!/usr/bin/env node
/**
 * 本地读取远程 CI 结果：把「打开网页找 Actions」换成一条可复制、可贴进日志的命令。
 *
 * 为什么需要：`.github/workflows/ci.yml` 让全量门禁真正在远程跑起来，但失败信息如果只能
 * 在网页里翻，排查时仍然要靠人肉点击（2026-12-10 retro 的「黑盒」问题）。
 *
 * 两条数据通路：
 *   - 已登录 `gh`：运行列表、失败步骤、日志尾部都能拉回终端。
 *   - 未登录 / 未安装 `gh`：本仓库是公开仓库，运行列表走匿名 GitHub REST；日志下载需要
 *     认证，此时打印运行页链接而不是直接失败。
 *
 * 用法（在 `adlo/` 下）：
 *   pnpm run ci:status                 # 最近 10 次运行
 *   pnpm run ci:status -- --branch main
 *   pnpm run ci:status -- --watch      # 等当前 HEAD 的运行结束，期间打印已耗时与当前 job/step
 *   pnpm run ci:status -- --watch --sha <sha> --branch main
 *   pnpm run ci:logs                   # 当前分支最近一次运行的失败日志尾部（需要 gh）
 *   pnpm run ci:logs -- --run 1234567  # 指定运行
 *   pnpm run ci:logs -- --all          # 连成功步骤的日志一起取
 */
import { spawnSync } from "node:child_process";
import path from "node:path";
import process from "node:process";
import { fileURLToPath } from "node:url";

const API_ROOT = "https://api.github.com";
const RUN_FIELDS = [
  "databaseId",
  "displayTitle",
  "headBranch",
  "headSha",
  "status",
  "conclusion",
  "event",
  "createdAt",
  "url",
].join(",");

const LOGIN_HINT = [
  "[ci] 完整日志下载需要已登录的 gh。",
  "  1. 安装：winget install GitHub.cli（或 https://cli.github.com/）",
  "  2. 登录：gh auth login -h github.com（勾选 repo；要推送 workflow 文件还需 workflow scope）",
  "  3. 重试：pnpm run ci:logs",
  "未登录时仍可读运行列表与失败步骤名（公开仓库走匿名 REST），只有日志正文需要登录。",
].join("\n");

/** `pnpm run x -- --a b` 会传入分隔符；忽略它。 */
export function parseArgs(argv) {
  const options = {
    mode: "list",
    limit: 10,
    runId: null,
    branch: null,
    sha: null,
    all: false,
    watch: false,
  };
  const args = argv.filter((arg) => arg !== "--");
  for (let i = 0; i < args.length; i += 1) {
    const arg = args[i];
    if (arg === "logs") options.mode = "logs";
    else if (arg === "--watch") options.watch = true;
    else if (arg === "--all") options.all = true;
    else if (arg === "--limit") options.limit = Number(args[(i += 1)]);
    else if (arg === "--branch") options.branch = args[(i += 1)] ?? null;
    else if (arg === "--sha") options.sha = args[(i += 1)] ?? null;
    else if (arg === "--run") options.runId = args[(i += 1)] ?? null;
  }
  if (!Number.isFinite(options.limit) || options.limit <= 0) options.limit = 10;
  return options;
}

/** 取文本最后 `count` 行。`gh --log` 的尾部才是出错现场。 */
export function tailLines(text, count = 120) {
  const lines = String(text).split(/\r?\n/);
  while (lines.length > 0 && lines[lines.length - 1] === "") lines.pop();
  return lines.slice(-count).join("\n");
}

/** 同一 SHA 可能有多条运行（push + schedule）；优先非 schedule。 */
export function pickRunForSha(runs, sha) {
  const matches = runs.filter((run) => run.headSha === sha);
  return matches.find((run) => run.event !== "schedule") ?? matches[0] ?? null;
}

/**
 * `gh run view --json status,conclusion` 的输出 → 轮询状态。
 * 解析失败返回 null，由调用方按「本次读取失败」重试，而不是当成运行失败。
 */
export function parseRunState(stdout) {
  const raw = String(stdout ?? "").trim();
  if (!raw) return null;
  try {
    const data = JSON.parse(raw);
    return {
      status: String(data.status ?? ""),
      conclusion: String(data.conclusion ?? ""),
    };
  } catch {
    return null;
  }
}

function normalizeJob(job) {
  return {
    name: String(job?.name ?? ""),
    status: String(job?.status ?? ""),
    conclusion: String(job?.conclusion ?? ""),
    startedAt: job?.startedAt ?? job?.started_at ?? null,
    steps: Array.isArray(job?.steps)
      ? job.steps.map((step) => ({
          name: String(step?.name ?? ""),
          status: String(step?.status ?? ""),
          conclusion: String(step?.conclusion ?? ""),
          startedAt: step?.startedAt ?? step?.started_at ?? null,
        }))
      : [],
  };
}

/** 解析 `gh run view --json status,conclusion,jobs`：带 job/step 供等待期显示进度。 */
export function parseRunSnapshot(stdout) {
  const raw = String(stdout ?? "").trim();
  if (!raw) return null;
  try {
    const data = JSON.parse(raw);
    return {
      status: String(data.status ?? ""),
      conclusion: String(data.conclusion ?? ""),
      jobs: Array.isArray(data.jobs) ? data.jobs.map(normalizeJob) : [],
    };
  } catch {
    return null;
  }
}

/** 毫秒 → `12m34s` / `1h02m` / `45s`；非法输入返回空串。 */
export function formatDuration(ms) {
  const numeric = Number(ms);
  if (!Number.isFinite(numeric)) return "";
  const total = Math.max(0, Math.floor(numeric / 1000));
  const hours = Math.floor(total / 3600);
  const minutes = Math.floor((total % 3600) / 60);
  const seconds = total % 60;
  if (hours > 0) return `${hours}h${String(minutes).padStart(2, "0")}m`;
  if (minutes > 0) return `${minutes}m${String(seconds).padStart(2, "0")}s`;
  return `${seconds}s`;
}

function elapsedSince(iso, now) {
  const started = Date.parse(String(iso ?? ""));
  if (!Number.isFinite(started)) return "";
  return formatDuration(now - started);
}

/** 等待期的一行进度：总耗时 + 运行中 job 的当前 step 与已耗时。 */
export function formatWatchProgress(state, { now = Date.now(), createdAt = null } = {}) {
  const jobs = Array.isArray(state?.jobs) ? state.jobs : [];
  const active = jobs.filter((job) => job.status && job.status !== "completed");
  const targets = [];
  for (const job of active) {
    const step =
      (job.steps ?? []).find((item) => item.status === "in_progress") ??
      (job.steps ?? []).find((item) => item.status && item.status !== "completed") ??
      null;
    const elapsed = step ? elapsedSince(step.startedAt, now) : elapsedSince(job.startedAt, now);
    const label = step
      ? `${job.name} → ${step.name}`
      : `${job.name}（${job.status === "queued" ? "排队中" : job.status}）`;
    targets.push(elapsed ? `${label}，已 ${elapsed}` : label);
  }
  if (targets.length === 0 && jobs.length > 0) {
    const completed = jobs.filter((job) => job.status === "completed").length;
    targets.push(`${completed}/${jobs.length} 个 job 已完成`);
  }
  const earliest = jobs
    .map((job) => job.startedAt)
    .filter(Boolean)
    .sort()[0];
  const total = elapsedSince(createdAt ?? earliest ?? null, now);
  const prefix = total ? `[ci] 运行中 已 ${total}` : "[ci] 运行中";
  return targets.length > 0 ? `${prefix} · ${targets.join("；")}` : prefix;
}

/** 单次轮询后的动作：retry（读取失败）/ wait（未完成）/ pass（成功）/ fail（完成但失败）。 */
export function watchAction(state) {
  if (!state) return "retry";
  if (state.status !== "completed") return "wait";
  return state.conclusion === "success" ? "pass" : "fail";
}

/** 匿名 REST 的 snake_case 运行对象 → 本脚本与 `gh run list --json` 共用的形状。 */
export function mapApiRun(run) {
  return {
    databaseId: run.id,
    displayTitle: run.display_title,
    headBranch: run.head_branch,
    headSha: run.head_sha,
    status: run.status,
    conclusion: run.conclusion,
    event: run.event,
    createdAt: run.created_at,
    url: run.html_url,
  };
}

/** `https://github.com/o/r.git` / `git@github.com:o/r.git` → `o/r`（取不到时返回 null）。 */
export function repoSlugFromRemote(url) {
  const cleaned = String(url)
    .trim()
    .replace(/\.git$/i, "")
    .replace(/\/+$/, "");
  const matched = /github\.com[:/]([^/]+)\/([^/]+)$/i.exec(cleaned);
  return matched ? `${matched[1]}/${matched[2]}` : null;
}

function abbreviate(text, width) {
  const value = String(text ?? "");
  return value.length <= width ? value : `${value.slice(0, width - 1)}…`;
}

/** 运行列表 → 定宽文本表；列宽按内容算，避免中英混排错位。 */
export function formatRunTable(runs) {
  if (runs.length === 0) return "(没有运行记录)";
  const rows = runs.map((run) => ({
    state: run.conclusion ?? run.status ?? "?",
    branch: run.headBranch ?? "?",
    sha: (run.headSha ?? "").slice(0, 7) || "?",
    event: run.event ?? "?",
    id: String(run.databaseId ?? "?"),
    title: abbreviate(run.displayTitle ?? "", 48),
    created: (run.createdAt ?? "").replace("T", " ").replace("Z", ""),
  }));
  const headers = {
    state: "conclusion",
    branch: "branch",
    sha: "sha",
    event: "event",
    id: "run",
    title: "title",
    created: "created",
  };
  const width = (key) => Math.max(headers[key].length, ...rows.map((row) => row[key].length));
  const widths = Object.fromEntries(Object.keys(headers).map((key) => [key, width(key)]));
  const line = (cells) =>
    Object.keys(headers)
      .map((key) => String(cells[key] ?? "").padEnd(widths[key]))
      .join("  ")
      .trimEnd();
  return [
    line(headers),
    ...rows.map((row) => line(row)),
    "",
    "失败详情：pnpm run ci:logs -- --run <run>",
  ].join("\n");
}

function gh(args, options = {}) {
  return spawnSync("gh", args, { encoding: "utf8", ...options });
}

function ghIsAuthenticated() {
  const probe = gh(["auth", "status"], { timeout: 15_000 });
  return !probe.error && probe.status === 0;
}

function capture(args) {
  const result = spawnSync("git", args, { encoding: "utf8" });
  return result.status === 0 ? (result.stdout ?? "").trim() : "";
}

function currentRepoSlug() {
  const url = capture(["remote", "get-url", "origin"]);
  return repoSlugFromRemote(url);
}

function listRunsGh({ limit, branch }) {
  const args = ["run", "list", "--limit", String(limit), "--json", RUN_FIELDS];
  if (branch) args.push("--branch", branch);
  const result = gh(args);
  if (result.status !== 0) {
    throw new Error(`gh run list failed: ${(result.stderr ?? "").trim()}`);
  }
  return JSON.parse(result.stdout || "[]");
}

/** 公开仓库的匿名运行列表；私有仓库或断网时抛错，由调用方降级提示。 */
async function listRunsAnonymous({ limit, branch }) {
  const slug = currentRepoSlug();
  if (!slug) throw new Error("无法从 origin 解析 GitHub 仓库（形如 owner/repo）");
  const url = new URL(`${API_ROOT}/repos/${slug}/actions/runs`);
  url.searchParams.set("per_page", String(limit));
  if (branch) url.searchParams.set("branch", branch);
  const body = await fetchJson(url);
  return (body.workflow_runs ?? []).map(mapApiRun);
}

async function fetchJson(url) {
  const response = await fetch(url, {
    headers: { accept: "application/vnd.github+json", "user-agent": "adlo-ci-status" },
  });
  if (!response.ok) {
    throw new Error(`匿名读取 GitHub API 失败：HTTP ${response.status}`);
  }
  return response.json();
}

/** 匿名读一条运行的 job/step 结论：够定位「哪一步红了」，但没有日志正文。 */
async function showAnonymousLogs(runId) {
  const slug = currentRepoSlug();
  if (!slug) throw new Error("无法从 origin 解析 GitHub 仓库（形如 owner/repo）");
  let id = runId;
  if (!id) {
    const run = pickRunForSha(await listRunsAnonymous({ limit: 20, branch: null }), currentSha());
    if (!run) throw new Error("HEAD 还没有 CI 运行；推送后再试，或用 --run <id> 指定");
    id = run.databaseId;
  }
  const body = await fetchJson(`${API_ROOT}/repos/${slug}/actions/runs/${id}/jobs?per_page=100`);
  const jobs = body.jobs ?? [];
  const failed = jobs.filter((job) => job.conclusion === "failure");
  console.log(
    `[ci] 运行 ${id}：${failed.length ? `${failed.length} 个 job 失败` : "没有失败的 job"}`,
  );
  for (const job of failed) {
    const steps = (job.steps ?? [])
      .filter((step) => step.conclusion === "failure")
      .map((step) => step.name);
    console.log(
      `  - ${job.name}${steps.length ? ` → ${steps.join(", ")}` : ""}（${job.html_url}）`,
    );
  }
  console.log(`\n运行页：https://github.com/${slug}/actions/runs/${id}`);
  if (failed.length > 0) console.log(LOGIN_HINT);
  process.exitCode = failed.length > 0 ? 1 : 0;
}

function currentSha() {
  return capture(["rev-parse", "HEAD"]);
}

function runIdForHead() {
  const sha = currentSha();
  if (!sha) throw new Error("读不到 HEAD：本命令需要在 git 仓库内运行");
  const runs = listRunsGh({ limit: 20, branch: null });
  const run = pickRunForSha(runs, sha);
  if (!run) {
    throw new Error(`HEAD ${sha.slice(0, 7)} 还没有 CI 运行；推送后再试，或用 --run <id> 指定`);
  }
  return run.databaseId;
}

/** 打印一条运行的失败 job/step 清单（比日志尾部更先定位到哪一步）。 */
function printFailedJobs(runId) {
  const result = gh(["run", "view", String(runId), "--json", "conclusion,jobs,url"]);
  if (result.status !== 0) return;
  let data;
  try {
    data = JSON.parse(result.stdout || "{}");
  } catch {
    return;
  }
  const failed = (data.jobs ?? []).filter((job) => job.conclusion === "failure");
  if (failed.length === 0) return;
  console.log(`\n[ci] 失败 job（${failed.length}）:`);
  for (const job of failed) {
    const steps = (job.steps ?? [])
      .filter((step) => step.conclusion === "failure")
      .map((step) => step.name);
    console.log(`  - ${job.name}${steps.length ? ` → ${steps.join(", ")}` : ""}`);
  }
  if (data.url) console.log(`  ${data.url}`);
}

function showLogs({ runId, all }) {
  const id = runId ?? runIdForHead();
  printFailedJobs(id);
  const args = ["run", "view", String(id)];
  args.push(all ? "--log" : "--log-failed");
  const result = gh(args);
  if (result.status !== 0) {
    throw new Error(
      `gh run view ${id} 失败：${(result.stderr ?? "").trim()}\n` +
        "如果运行已过期被清理，去 Actions 页面下载日志包，或重跑一次。",
    );
  }
  const body = tailLines(result.stdout, 120);
  if (!body) {
    console.log(`[ci] 运行 ${id} 没有失败日志（可能被取消或仍在运行）：gh run view ${id} --web`);
    return;
  }
  console.log(`\n[ci] 运行 ${id} 日志尾部:\n${body}`);
}

const WATCH_INTERVAL_MS = 15_000;
const WATCH_MAX_READ_FAILURES = 10;
const WATCH_MAX_FIND_ATTEMPTS = 24;

const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

function readRunState(runId) {
  const result = gh(["run", "view", String(runId), "--json", "status,conclusion,jobs"]);
  if (result.status !== 0) return null;
  return parseRunSnapshot(result.stdout);
}

async function readAnonymousRunState(runId) {
  const slug = currentRepoSlug();
  if (!slug) return null;
  try {
    const body = await fetchJson(`${API_ROOT}/repos/${slug}/actions/runs/${runId}`);
    return {
      status: String(body.status ?? ""),
      conclusion: String(body.conclusion ?? ""),
    };
  } catch {
    return null;
  }
}

async function readWatchState(runId, authed) {
  return authed ? readRunState(runId) : readAnonymousRunState(runId);
}

async function listWatchRuns(authed, branch) {
  if (authed) return listRunsGh({ limit: 20, branch });
  return listRunsAnonymous({ limit: 20, branch });
}

/**
 * 推送后 GitHub 的运行记录有短暂创建延迟：轮询等待匹配 SHA 的运行出现，
 * 而不是一次性 list 不到就报错。`--branch main` 可避免看到其它分支的同 SHA 事件。
 */
export async function findWatchRun({
  sha,
  branch = null,
  authed = false,
  listRuns = null,
  sleepFn = sleep,
  intervalMs = WATCH_INTERVAL_MS,
  maxAttempts = WATCH_MAX_FIND_ATTEMPTS,
}) {
  console.log(
    `[ci] 等待 ${sha.slice(0, 7)} 的 CI 运行出现${branch ? `（branch=${branch}）` : ""} ...`,
  );
  let lastError = "";
  for (let attempt = 0; attempt < maxAttempts; attempt += 1) {
    try {
      const runs = listRuns
        ? await listRuns({ limit: 20, branch })
        : await listWatchRuns(authed, branch);
      const run = pickRunForSha(runs, sha);
      if (run) return run;
    } catch (error) {
      lastError = error instanceof Error ? error.message : String(error);
    }
    if (attempt < maxAttempts - 1) await sleepFn(intervalMs);
  }
  throw new Error(
    `等待 ${sha.slice(0, 7)} 的 CI 运行超时${lastError ? `（${lastError}）` : ""}；推送后再试，或用 --run <id> 指定`,
  );
}

/**
 * 轮询运行状态，而不是 `gh run watch` 的流式连接。
 * 代理抖动时流式连接会 `unexpected EOF`；轮询每次都是独立请求，某个包失败只重试。
 * gh 未登录时降级用公开 REST 读状态（运行列表与状态都可匿名读）。
 */
async function watch({ sha, branch, authed }) {
  const run = await findWatchRun({ sha, branch, authed });
  const id = run.databaseId;
  console.log(`[ci] 等待运行 ${id} (${sha.slice(0, 7)}) ...`);
  let readFailures = 0;
  for (;;) {
    const state = await readWatchState(id, authed);
    const action = watchAction(state);
    if (action === "retry") {
      readFailures += 1;
      if (readFailures >= WATCH_MAX_READ_FAILURES) {
        console.error(
          `[ci] 连续 ${readFailures} 次读不到运行状态（网络/代理）；运行页：` +
            (webRunUrl(id) ?? `https://github.com/actions/runs/${id}`),
        );
        process.exit(2);
      }
    } else {
      readFailures = 0;
      if (action === "pass") {
        console.log("[ci] 运行通过");
        return;
      }
      if (action === "fail") {
        console.error(`\n[ci] 运行失败；拉日志：pnpm run ci:logs -- --run ${id}`);
        process.exit(1);
      }
      if (action === "wait") {
        console.log(formatWatchProgress(state, { createdAt: run.createdAt ?? null }));
      }
    }
    await sleep(WATCH_INTERVAL_MS);
  }
}

function webRunUrl(runId) {
  const slug = currentRepoSlug();
  if (!slug) return null;
  return runId
    ? `https://github.com/${slug}/actions/runs/${runId}`
    : `https://github.com/${slug}/actions`;
}

async function main(argv = process.argv.slice(2)) {
  const options = parseArgs(argv);
  const authed = ghIsAuthenticated();

  try {
    if (options.mode === "logs") {
      if (authed) showLogs(options);
      else await showAnonymousLogs(options.runId);
      return;
    }
    if (options.watch) {
      await watch({ sha: options.sha ?? currentSha(), branch: options.branch, authed });
      return;
    }
    const runs = authed
      ? listRunsGh(options)
      : await listRunsAnonymous(options).catch((error) => {
          throw new Error(
            `${error instanceof Error ? error.message : String(error)}\n` +
              "列表也读不到时用网页入口：https://github.com/" +
              (currentRepoSlug() ?? "<owner>/<repo>") +
              "/actions",
          );
        });
    console.log(formatRunTable(runs));
    const failing = runs.filter((run) => run.conclusion === "failure");
    if (failing.length > 0) {
      const hint = authed
        ? `pnpm run ci:logs -- --run ${failing[0].databaseId}`
        : `pnpm run ci:logs -- --run ${failing[0].databaseId}（未登录 gh 时给出失败步骤名，完整日志需登录）`;
      console.log(`\n[ci] ${failing.length} 条失败：${hint}`);
    }
  } catch (error) {
    console.error(`[ci] ${error instanceof Error ? error.message : String(error)}`);
    process.exit(1);
  }
}

const isMain =
  Boolean(process.argv[1]) &&
  path.resolve(process.argv[1]).toLowerCase() === fileURLToPath(import.meta.url).toLowerCase();
if (isMain) {
  main();
}
