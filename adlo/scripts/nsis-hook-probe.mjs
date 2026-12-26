#!/usr/bin/env node
/**
 * 安全执行 `installer-hooks.nsh` 的 NSIS 探针：编译最小安装器并用假 sidecar 进程名运行钩子。
 *
 * 为什么走本脚本：钩子里的 `taskkill /F /IM ${ADL_SIDECAR_IMAGE} /T` 若以默认
 * `adl-server.exe` / `adlo.exe` 运行，会杀掉宿主正在使用的 Adlo 实例与 OpenCode serve。
 * 本脚本向 makensis 传入按进程生成的假 `ADL_SIDECAR_IMAGE`（`/DADL_SIDECAR_IMAGE=...`），
 * 并把诊断日志写到探针临时目录，隔离真实进程与用户日志。
 *
 * 用法（在 adlo/ 下）：
 *   node scripts/nsis-hook-probe.mjs [--lock-ms 1000] [--keep]
 *
 * 流程：预置全部会被钩子等待的文件 → 可选地用 PowerShell 独占锁定 `adlo.exe` 一段时间
 * → 静默运行探针安装器 → 断言安装器退出 0 且全部目标文件被新内容覆盖、未产生失败诊断。
 */
import { spawn, spawnSync } from "node:child_process";
import {
  cpSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import process from "node:process";
import { fileURLToPath } from "node:url";

const SCRIPT_DIR = dirname(fileURLToPath(import.meta.url));
const ADLO_ROOT = resolve(SCRIPT_DIR, "..");
const HOOKS_PATH = join(ADLO_ROOT, "src-tauri", "installer-hooks.nsh");
const TAURI_CONF_PATH = join(ADLO_ROOT, "src-tauri", "tauri.conf.json");
const FIXED_TARGETS = ["adlo.exe", "adl-server.exe", "ghostty-vt.dll", "uninstall.exe"];
const DEFAULT_LOCK_MS = 1000;
const MAX_LOCK_MS = 5000;
const PAYLOAD_PREFIX = "probe-new:";

function parseArgs(argv) {
  const options = { lockMs: DEFAULT_LOCK_MS, keep: false, help: false };
  for (let index = 0; index < argv.length; index += 1) {
    const arg = argv[index];
    if (arg === "--help" || arg === "-h") {
      options.help = true;
    } else if (arg === "--keep") {
      options.keep = true;
    } else if (arg === "--lock-ms") {
      const value = Number(argv[index + 1]);
      if (!Number.isInteger(value) || value < 0 || value > MAX_LOCK_MS) {
        throw new Error(`--lock-ms must be an integer between 0 and ${MAX_LOCK_MS}`);
      }
      options.lockMs = value;
      index += 1;
    } else {
      throw new Error(`unknown argument: ${arg}`);
    }
  }
  return options;
}

function findMakensis() {
  const candidates = [
    process.env.MAKENSIS,
    process.env.LOCALAPPDATA
      ? join(process.env.LOCALAPPDATA, "tauri", "NSIS", "makensis.exe")
      : null,
    "C:\\Program Files (x86)\\NSIS\\makensis.exe",
    "C:\\Program Files\\NSIS\\makensis.exe",
  ].filter(Boolean);
  const found = candidates.find((candidate) => existsSync(candidate));
  if (!found) {
    throw new Error("makensis.exe not found; set MAKENSIS to its full path");
  }
  return found;
}

function readResourceTargets() {
  const config = JSON.parse(readFileSync(TAURI_CONF_PATH, "utf8"));
  const resources = config?.bundle?.resources;
  if (!Array.isArray(resources)) {
    throw new Error("bundle.resources missing from tauri.conf.json");
  }
  return resources.map((resource) => String(resource).replace(/\//g, "\\"));
}

/** 探针专用的假 sidecar 名（与真实应用 / 编辑器进程名区分）。 */
export function probeSidecarImage(pid = process.pid) {
  return `adl-probe-sidecar-${pid}.exe`;
}

function assertIsolatedSidecar(image) {
  const normalized = image.trim().toLowerCase();
  if (
    !normalized.startsWith("adl-probe-sidecar-") ||
    normalized === "adl-server.exe" ||
    normalized === "adlo.exe" ||
    normalized.startsWith("opencode")
  ) {
    throw new Error(`refusing unsafe ADL_SIDECAR_IMAGE: ${image}`);
  }
}

function quoteNsis(value) {
  return `"${String(value).replace(/\$/g, "$$$$").replace(/"/g, '$\\"')}"`;
}

function buildNsisScript(targets, installDir) {
  const payloadWrites = targets
    .map((target) =>
      [
        `  FileOpen $0 "$INSTDIR\\${target}" w`,
        `  FileWrite $0 "${PAYLOAD_PREFIX}${target}"`,
        "  FileClose $0",
      ].join("\n"),
    )
    .join("\n");

  return [
    "Unicode true",
    '!include "MUI2.nsh"',
    '!include "LogicLib.nsh"',
    '!include "FileFunc.nsh"',
    'Name "Adlo Installer Hook Probe"',
    'OutFile "probe-installer.exe"',
    `InstallDir ${quoteNsis(installDir)}`,
    "RequestExecutionLevel user",
    "SilentInstall silent",
    '!define MAINBINARYNAME "adlo"',
    '!include "installer-hooks.nsh"',
    "",
    'Section "ProbePayload"',
    '  SetOutPath "$INSTDIR"',
    "  !insertmacro NSIS_HOOK_PREINSTALL",
    payloadWrites,
    "  !insertmacro NSIS_HOOK_POSTINSTALL",
    "SectionEnd",
    "",
  ].join("\n");
}

function writeProbeFixture(installDir, targets) {
  mkdirSync(installDir, { recursive: true });
  for (const target of targets) {
    const filePath = join(installDir, target);
    mkdirSync(dirname(filePath), { recursive: true });
    writeFileSync(filePath, `probe-old:${target}`, "utf8");
  }
}

async function waitForFile(filePath, timeoutMs) {
  const deadline = Date.now() + timeoutMs;
  while (Date.now() < deadline) {
    if (existsSync(filePath)) return true;
    await new Promise((resolveWait) => setTimeout(resolveWait, 20));
  }
  return existsSync(filePath);
}

function waitForChildExit(child, timeoutMs) {
  return new Promise((resolveWait) => {
    if (child.exitCode !== null) {
      resolveWait(true);
      return;
    }
    const timer = setTimeout(() => resolveWait(false), timeoutMs);
    child.once("exit", () => {
      clearTimeout(timer);
      resolveWait(true);
    });
  });
}

async function main() {
  let options;
  try {
    options = parseArgs(process.argv.slice(2));
  } catch (error) {
    console.error(`[nsis-probe] ${String(error)}`);
    console.error("usage: node scripts/nsis-hook-probe.mjs [--lock-ms 0..5000] [--keep]");
    process.exit(1);
  }
  if (options.help) {
    console.log("usage: node scripts/nsis-hook-probe.mjs [--lock-ms 0..5000] [--keep]");
    return;
  }
  if (process.platform !== "win32") {
    console.error("[nsis-probe] Windows only");
    process.exit(1);
  }

  const makensis = findMakensis();
  const sidecarImage = probeSidecarImage();
  assertIsolatedSidecar(sidecarImage);
  const targets = [...FIXED_TARGETS, ...readResourceTargets()];
  const workDir = mkdtempSync(join(tmpdir(), "adl-nsis-probe-"));
  const installDir = join(workDir, "inst");
  const diagPath = join(workDir, "update-install-failure.log");
  const installerPath = join(workDir, "probe-installer.exe");
  const readyPath = join(workDir, "lock-ready");
  const lockScriptPath = join(workDir, "lock-file.ps1");
  let lockChild = null;

  try {
    cpSync(HOOKS_PATH, join(workDir, "installer-hooks.nsh"));
    writeFileSync(join(workDir, "probe.nsi"), buildNsisScript(targets, installDir), "utf8");
    writeProbeFixture(installDir, targets);

    console.log(`[nsis-probe] workDir=${workDir}`);
    console.log(`[nsis-probe] isolated sidecar image=${sidecarImage}`);
    const compile = spawnSync(
      makensis,
      ["/INPUTCHARSET", "UTF8", `/DADL_SIDECAR_IMAGE=${sidecarImage}`, "probe.nsi"],
      { cwd: workDir, encoding: "utf8" },
    );
    if (compile.status !== 0) {
      console.error(`${compile.stdout ?? ""}${compile.stderr ?? ""}`.trim());
      throw new Error(`makensis failed with exit code ${compile.status}`);
    }

    if (options.lockMs > 0) {
      writeFileSync(
        lockScriptPath,
        [
          "param([string]$Path, [int]$HoldMs, [string]$ReadyPath)",
          "$ErrorActionPreference = 'Stop'",
          "$stream = [System.IO.File]::Open(",
          "  $Path,",
          "  [System.IO.FileMode]::Open,",
          "  [System.IO.FileAccess]::ReadWrite,",
          "  [System.IO.FileShare]::None",
          ")",
          "try {",
          "  [System.IO.File]::WriteAllText($ReadyPath, 'locked')",
          "  Start-Sleep -Milliseconds $HoldMs",
          "} finally {",
          "  $stream.Close()",
          "}",
          "",
        ].join("\r\n"),
        "utf8",
      );
      lockChild = spawn(
        "powershell.exe",
        [
          "-NoProfile",
          "-ExecutionPolicy",
          "Bypass",
          "-File",
          lockScriptPath,
          "-Path",
          join(installDir, "adlo.exe"),
          "-HoldMs",
          String(options.lockMs),
          "-ReadyPath",
          readyPath,
        ],
        { stdio: "ignore", windowsHide: true },
      );
      const ready = await waitForFile(readyPath, 5000);
      if (!ready) {
        throw new Error("lock helper did not acquire adlo.exe within 5s");
      }
    }

    const run = spawnSync(installerPath, [], {
      cwd: workDir,
      encoding: "utf8",
      timeout: 30000,
      windowsHide: true,
      env: {
        ...process.env,
        ADL_UPDATE_DIAG_FILE: diagPath,
        ADL_UPDATE_FROM_VERSION: "0.0.0-probe-from",
        ADL_UPDATE_TO_VERSION: "0.0.0-probe-to",
      },
    });
    if (run.error) throw run.error;
    if (run.status !== 0) {
      throw new Error(`probe installer exited with ${run.status}`);
    }
    for (const target of targets) {
      const content = readFileSync(join(installDir, target), "utf8");
      const expectedSource =
        target === "ghostty-vt.dll" ? "resources\\libghostty-vt\\x64\\ghostty-vt.dll" : target;
      const expected = `${PAYLOAD_PREFIX}${expectedSource}`;
      if (content !== expected) {
        throw new Error(`target was not replaced: ${target} (content=${JSON.stringify(content)})`);
      }
    }
    if (existsSync(diagPath)) {
      throw new Error(`unexpected failure diagnostics: ${readFileSync(diagPath, "utf8")}`);
    }
    console.log(
      `[nsis-probe] OK: ${targets.length} targets replaced${
        options.lockMs > 0 ? ` after ${options.lockMs}ms lock` : ""
      }`,
    );
  } finally {
    if (lockChild) {
      await waitForChildExit(lockChild, options.lockMs + 2000);
    }
    if (options.keep) {
      console.log(`[nsis-probe] kept ${workDir}`);
    } else {
      rmSync(workDir, { recursive: true, force: true });
    }
  }
}

const isMain =
  Boolean(process.argv[1]) &&
  resolve(process.argv[1]).toLowerCase() === resolve(fileURLToPath(import.meta.url)).toLowerCase();

if (isMain) {
  main().catch((error) => {
    console.error(`[nsis-probe] FAILED: ${error instanceof Error ? error.message : String(error)}`);
    process.exitCode = 1;
  });
}
