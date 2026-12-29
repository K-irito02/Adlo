/**
 * 推送前的 Rust 门禁（affected scope）。
 *
 * `quality-gates.md` 要求 fmt/clippy，但此前只有需要人工批准的 `check:all` 才会跑，
 * 默认 pre-push 只跑前端 `check:changed` —— 未格式化的 Rust 可以一路推上去
 * （2026-10-30 实测：两个提交带着 `cargo fmt` 差异）。本脚本补上这一腿：
 *
 * - `cargo fmt --all -- --check`：永远执行（秒级）；
 * - 仅当本次推送涉及 Rust 源码/构建配置时执行 clippy（受影响 crate 口径；
 *   工作区级变更走 `--workspace --exclude adlo` 以跳过过渡壳 crate）。
 *
 * 用法：node scripts/check-rust-changed.mjs [--base <ref>] [--all] [--skip-fmt] [--skip-test]
 * 相同 Rust 变更摘要的重复调用会复用 `.adl-instance/check-rust-clippy-cache.json` 跳过 clippy（`--all` 强制重跑）。
 */
import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import fs from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import process from "node:process";
import { fileURLToPath } from "node:url";
import { changedFiles, createGit, resolveBase, resolveRepoRoot } from "./lib/git-scope.mjs";
import { activeLoggedJobs, worktreeLogRoot } from "./run-logged.mjs";
import { vendoredPackages } from "./vendored-crates.mjs";

const implRoot = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const cargo = process.platform === "win32" ? "cargo.exe" : "cargo";
let verbose = false;

/** 该路径变更是否需要跑 Rust lint。 */
export function isRustPath(file) {
  if (!file.startsWith("adlo/")) {
    return false;
  }
  return (
    file.includes("/crates/") ||
    file.startsWith("adlo/browser-engine/") ||
    file.startsWith("adlo/rune-app/") ||
    file === "adlo/Cargo.toml" ||
    file === "adlo/Cargo.lock" ||
    file === "adlo/rustfmt.toml" ||
    file === "adlo/clippy.toml" ||
    file === "adlo/.cargo/config.toml"
  );
}

/** 从变更路径提取受影响的 crate 目录（`crates/<dir>`、`browser-engine`、`rune-app`）。 */
export function affectedCrateDirs(files) {
  const dirs = new Set();
  for (const file of files) {
    const match = /^adlo\/(crates\/[^/]+|browser-engine|rune-app)\//.exec(file);
    if (match) {
      dirs.add(match[1]);
    }
  }
  return [...dirs];
}

/** 读取 `<dir>/Cargo.toml` 的包名（供 `cargo clippy -p` 使用）。 */
export function packageNameOf(dir) {
  const manifest = path.join(implRoot, dir, "Cargo.toml");
  const text = fs.readFileSync(manifest, "utf8");
  const match = /^\s*name\s*=\s*"([^"]+)"/m.exec(text);
  if (!match) {
    throw new Error(`cannot read package name from ${manifest}`);
  }
  return match[1];
}

export function parseArgs(argv) {
  const options = {
    base: null,
    all: false,
    skipFmt: false,
    skipTest: false,
    verbose: false,
    help: false,
  };
  for (let i = 0; i < argv.length; i += 1) {
    const arg = argv[i];
    if (arg === "--help" || arg === "-h") {
      options.help = true;
    } else if (arg === "--all") {
      options.all = true;
    } else if (arg === "--skip-fmt") {
      options.skipFmt = true;
    } else if (arg === "--skip-test") {
      options.skipTest = true;
    } else if (arg === "--verbose") {
      options.verbose = true;
    } else if (arg === "--base") {
      const value = argv[i + 1];
      if (value === undefined) {
        throw new Error("missing value for --base");
      }
      options.base = value;
      i += 1;
    } else {
      throw new Error(`unknown argument: ${arg}`);
    }
  }
  return options;
}

function tailOutput(text, maxLines = 120) {
  const lines = text.trimEnd().split(/\r?\n/);
  if (lines.length <= maxLines) {
    return text.trimEnd();
  }
  return `… (${lines.length - maxLines} lines omitted)\n${lines.slice(-maxLines).join("\n")}`;
}

function run(command, args, label, extraEnv = null) {
  console.log(`[check-rust] ${label}`);
  const env = extraEnv ? { ...process.env, ...extraEnv } : process.env;
  if (verbose) {
    const result = spawnSync(command, args, { cwd: implRoot, stdio: "inherit", env });
    if (result.status !== 0) {
      console.error(`[check-rust] FAILED: ${label}`);
      process.exit(result.status ?? 1);
    }
    return;
  }
  const result = spawnSync(command, args, {
    cwd: implRoot,
    encoding: "utf8",
    maxBuffer: 64 * 1024 * 1024,
    env,
  });
  if (result.status !== 0) {
    console.error(tailOutput(`${result.stdout ?? ""}${result.stderr ?? ""}`));
    console.error(`[check-rust] FAILED: ${label} (rerun with --verbose for full output)`);
    process.exit(result.status ?? 1);
  }
  console.log(`[check-rust] ok: ${label}`);
}

const WORKSPACE_LEVEL_FILES = new Set([
  "adlo/Cargo.toml",
  "adlo/Cargo.lock",
  "adlo/rustfmt.toml",
  "adlo/clippy.toml",
  "adlo/.cargo/config.toml",
]);

const CLIPPY_CACHE_VERSION = 1;

/**
 * 计算 clippy 缓存摘要：受影响 Rust 文件内容 + clippy 参数。
 * TS-only 的 review rev 会得到同一个摘要，从而跳过重复的 clippy。
 */
export function clippyDigest({ repoRoot, files, args }) {
  const digest = createHash("sha256");
  digest.update(JSON.stringify({ version: CLIPPY_CACHE_VERSION, args }));
  for (const file of [...files].sort()) {
    digest.update(`\0${file}\0`);
    try {
      digest.update(fs.readFileSync(path.join(repoRoot, file)));
    } catch {
      digest.update("<missing>");
    }
  }
  return digest.digest("hex");
}

function readClippyCache(cachePath) {
  try {
    const parsed = JSON.parse(fs.readFileSync(cachePath, "utf8"));
    if (
      !parsed ||
      typeof parsed !== "object" ||
      parsed.version !== CLIPPY_CACHE_VERSION ||
      typeof parsed.digest !== "string" ||
      typeof parsed.args !== "string"
    ) {
      return null;
    }
    return parsed;
  } catch {
    return null;
  }
}

function writeClippyCache(cachePath, payload) {
  fs.mkdirSync(path.dirname(cachePath), { recursive: true });
  const temp = `${cachePath}.${process.pid}.${Date.now()}.tmp`;
  try {
    fs.writeFileSync(
      temp,
      `${JSON.stringify({ version: CLIPPY_CACHE_VERSION, ...payload }, null, 2)}\n`,
      "utf8",
    );
    fs.renameSync(temp, cachePath);
  } finally {
    try {
      fs.rmSync(temp, { force: true });
    } catch {
      // rename already moved the temp file
    }
  }
}

export function clippyArgs(files) {
  const workspaceLevel = files.some((file) => WORKSPACE_LEVEL_FILES.has(file));
  const dirs = affectedCrateDirs(files);
  const args = ["clippy"];
  if (workspaceLevel || dirs.length === 0) {
    args.push("--workspace");
    // 过渡壳 crate `adlo` 仍在 workspace 中时排除它，避免 tauri-build 的 sidecar/资源校验。
    args.push("--exclude", "adlo");
    // vendored crate 的 examples/tests 依赖上游仓库布局，作为下游依赖编译不过；
    // 它们的正确性由我们自己的测试覆盖（见 scripts/vendored-crates.mjs）。
    for (const pkg of vendoredPackages()) {
      args.push("--exclude", pkg);
    }
  } else {
    for (const pkg of dirs.map(packageNameOf)) {
      // vendored crate 自身变更时也跳过：我们不改它的 target，改了就无法同步上游。
      if (vendoredPackages().includes(pkg)) {
        continue;
      }
      args.push("-p", pkg);
    }
    if (args.length === 1) {
      // 变更只落在 vendored crate：没有需要 clippy 的第一方 crate。
      console.log("[check-rust] clippy skipped (only vendored crate changed)");
      return null;
    }
  }
  args.push("--all-targets", "--", "-D", "warnings");
  return args;
}

/** CEF feature 代码只有在启用 `cef` 时才编译；browser-engine 变更追加一次 feature clippy。 */
export function cefClippyArgs(files) {
  if (!affectedCrateDirs(files).includes("browser-engine")) {
    return null;
  }
  return [
    "clippy",
    "-p",
    "adlo-browser-engine",
    "--features",
    "cef",
    "--all-targets",
    "--",
    "-D",
    "warnings",
  ];
}

/** 本机 CEF 构建依赖 MSYS2 UCRT64 的 cmake/ninja；存在该目录时补进 PATH。 */
export function cefClippyEnv(
  env = process.env,
  platform = process.platform,
  exists = fs.existsSync,
) {
  const next = { ...env };
  const msysBin = "D:\\msys64\\ucrt64\\bin";
  if (platform !== "win32" || !exists(msysBin)) {
    return next;
  }
  const key = Object.keys(next).find((name) => name.toLowerCase() === "path") ?? "Path";
  const current = String(next[key] ?? "");
  const parts = current.split(";").filter(Boolean);
  if (!parts.some((part) => part.toLowerCase() === msysBin.toLowerCase())) {
    next[key] = `${msysBin};${current}`;
  }
  return next;
}

/**
 * 受影响 crate 的单元测试命令（可能多条）。
 *
 * - 工作区级变更 / 无法定位 crate：`--workspace --lib`（保持快、稳）；
 * - 只影响普通 crate：`-p <pkg...> --lib`；
 * - 只影响 bin-only crate（如 `browser-engine`）：`-p <pkg> --bins`。
 *
 * 变更的集成测试目前仍由开发者按需 `cargo test -p <crate> --tests` 覆盖。
 */
export function testCommands(files) {
  const workspaceLevel = files.some((file) => WORKSPACE_LEVEL_FILES.has(file));
  const dirs = affectedCrateDirs(files);
  if (workspaceLevel) {
    const args = ["test", "--workspace", "--exclude", "adlo", "--lib"];
    // `--workspace --lib` 会静默跳过 bin-only crate（adlo-browser-engine）。
    return [args, ["test", "-p", "adlo-browser-engine", "--bins"]];
  }
  if (dirs.length === 0) {
    return [["test", "--workspace", "--exclude", "adlo", "--lib"]];
  }
  const commands = [];
  const hasLib = (dir) => fs.existsSync(path.join(implRoot, dir, "src", "lib.rs"));
  const libDirs = dirs.filter(hasLib);
  const binOnlyDirs = dirs.filter((dir) => !hasLib(dir));
  if (libDirs.length > 0) {
    commands.push(["test", ...libDirs.flatMap((dir) => ["-p", packageNameOf(dir)]), "--lib"]);
  }
  for (const dir of binOnlyDirs) {
    commands.push(["test", "-p", packageNameOf(dir), "--bins"]);
  }
  return commands;
}

/**
 * 同一个工作树里 `check:changed:log` 正在跑时，直接单跑 `check:rust:changed`
 * 会重复其 fmt/clippy/单测（2026-12-24 实测白耗约 3 分钟）；check:changed 调用的
 * 子进程带 `ADL_CHECK_CHANGED_CHILD=1`，不受此守卫阻断。
 */
export function activeCheckChangedJob(repoRoot, env = process.env) {
  if (env.ADL_CHECK_CHANGED_CHILD === "1") return null;
  const root = env.ADL_LOG_ROOT || worktreeLogRoot(repoRoot);
  return activeLoggedJobs(root).find((job) => job.name === "check-changed") ?? null;
}

function main() {
  let options;
  try {
    options = parseArgs(process.argv.slice(2));
  } catch (error) {
    console.error(`[check-rust] ${error.message}`);
    process.exit(1);
  }
  verbose = options.verbose;
  if (options.help) {
    console.log(
      "usage: node scripts/check-rust-changed.mjs [--base <ref>] [--all] [--skip-fmt] [--skip-test] [--verbose]",
    );
    return;
  }

  const repoRoot = resolveRepoRoot(implRoot);
  if (!repoRoot) {
    console.error("[check-rust] not inside a git repo");
    process.exit(1);
  }
  const runningCheck = activeCheckChangedJob(repoRoot);
  if (runningCheck) {
    console.error(
      `[check-rust] check:changed is already running for this worktree (pid=${runningCheck.pid} started=${runningCheck.startedAt}); ` +
        "it runs affected Rust fmt/clippy/tests itself.",
    );
    console.error(
      "[check-rust] wait for it instead: pnpm --dir adlo run wait:logged -- --name check-changed --tail 120",
    );
    process.exit(2);
  }
  const git = createGit(repoRoot);
  const { base } = resolveBase(git, options.base);
  // 用 `git diff <base>`（工作树 vs base）而不是 `<base>..HEAD`：
  // 否则未提交的 Rust 改动会被漏掉，日常 `check:changed` 里形同虚设。
  const { files } = changedFiles(git, base, { diffFilter: null });
  const rustFiles = files.filter(isRustPath);
  console.log(`[check-rust] base=${base} changed=${files.length} rust=${rustFiles.length > 0}`);

  if (rustFiles.length > 0) {
    run(
      process.execPath,
      [path.join(implRoot, "scripts", "check-rust-pub-docs.mjs"), "--base", base],
      "new pub docs",
    );
  }

  if (!options.skipFmt) {
    run(cargo, ["fmt", "--all", "--", "--check"], "cargo fmt --all -- --check");
  }
  if (options.all || rustFiles.length > 0) {
    const args = clippyArgs(rustFiles);
    if (args === null) {
      // 变更只落在 vendored crate：没有需要 clippy 的第一方 crate。
      return;
    }
    const cefArgs = cefClippyArgs(rustFiles);
    const cacheArgs = [args, cefArgs]
      .filter(Boolean)
      .map((item) => item.join(" "))
      .join(" ; ");
    const cachePath = path.join(implRoot, ".adl-instance", "check-rust-clippy-cache.json");
    let digest = null;
    let cacheHit = null;
    if (!options.all) {
      digest = clippyDigest({ repoRoot, files: rustFiles, args: cacheArgs });
      const cached = readClippyCache(cachePath);
      if (cached && cached.digest === digest && cached.args === cacheArgs) {
        cacheHit = cached;
      }
    }
    if (cacheHit) {
      console.log(
        `[check-rust] clippy skipped (unchanged since full pass at ${cacheHit.recordedAt ?? "unknown time"})`,
      );
    } else {
      run(cargo, args, `cargo ${args.join(" ")}`);
      if (cefArgs) {
        run(cargo, cefArgs, `cargo ${cefArgs.join(" ")}`, cefClippyEnv());
      }
      if (!options.all && digest) {
        try {
          writeClippyCache(cachePath, {
            digest,
            args: cacheArgs,
            recordedAt: new Date().toISOString(),
          });
        } catch (error) {
          console.warn(
            `[check-rust] failed to write clippy cache (${error instanceof Error ? error.message : String(error)}); clippy will rerun next time`,
          );
        }
      }
    }
    if (!options.skipTest) {
      // Keep cargo test server logs out of the repo's adlo/.adl-logs.
      const testLogDir = fs.mkdtempSync(path.join(tmpdir(), "adl-rust-test-logs-"));
      process.once("exit", () => {
        try {
          fs.rmSync(testLogDir, { recursive: true, force: true });
        } catch {
          // Temp log cleanup is best effort.
        }
      });
      for (const test of testCommands(rustFiles)) {
        run(cargo, test, `cargo ${test.join(" ")}`, { ADL_LOG_DIR: testLogDir });
      }
    }
  } else {
    console.log("[check-rust] clippy skipped (no Rust changes in this push)");
  }
}

const isMain =
  Boolean(process.argv[1]) &&
  path.resolve(process.argv[1]).toLowerCase() === fileURLToPath(import.meta.url).toLowerCase();

if (isMain) {
  main();
}
