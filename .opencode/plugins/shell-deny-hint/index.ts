import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const FALLBACK_PERMISSIONS = [
  { action: "shell", resource: "*Select-String*", effect: "deny" },
  { action: "shell", resource: "*node -e*", effect: "deny" },
  { action: "shell", resource: "*git grep*", effect: "deny" },
  { action: "shell", resource: "*rg -n*", effect: "deny" },
  { action: "shell", resource: "*rg --line-number*", effect: "deny" },
  { action: "shell", resource: "*rg --json*", effect: "deny" },
  { action: "shell", resource: "*rg -C*", effect: "deny" },
  { action: "shell", resource: "*rg -A*", effect: "deny" },
  { action: "shell", resource: "*rg -B*", effect: "deny" },
  { action: "shell", resource: "*findstr *", effect: "deny" },
  { action: "shell", resource: "*Get-ChildItem*-Recurse*", effect: "deny" },
  { action: "shell", resource: "*gci*-Recurse*", effect: "deny" },
  { action: "shell", resource: "*Get-Content*", effect: "deny" },
  { action: "shell", resource: "*-replace*", effect: "deny" },
  { action: "shell", resource: "*Add-Content*", effect: "deny" },
  { action: "shell", resource: "*Set-Content*", effect: "deny" },
  { action: "shell", resource: "*Out-File*", effect: "deny" },
  { action: "shell", resource: "*WriteAllText*", effect: "deny" },
  { action: "shell", resource: "*WriteAllLines*", effect: "deny" },
  { action: "shell", resource: "*writeFileSync*", effect: "deny" },
  { action: "shell", resource: "*appendFileSync*", effect: "deny" },
  { action: "shell", resource: "*createWriteStream*", effect: "deny" },
  { action: "shell", resource: "*sed -i*", effect: "deny" },
];

const HINTS = [
  [
    "select-string",
    'grep tool（如 grep({ pattern: "foo", path: "adlo" })；不要管道筛选）',
  ],
  [
    "node -e",
    "write 临时脚本到 $env:TEMP\\opencode\\<session-id>-probe.mjs 后 `node <file>`（write 工具创建，不使用内联 JS）",
  ],
  ["git grep", 'grep tool（如 grep({ pattern: "foo", path: "adlo" })）'],
  ["rg -", 'grep tool（如 grep({ pattern: "foo", path: "adlo" })）'],
  ["findstr", 'grep tool（如 grep({ pattern: "foo", path: "adlo" })）'],
  [
    "get-childitem",
    'glob tool（如 glob({ pattern: "**/*.ts", path: "adlo" })）或 `git ls-files`（单层用 `Get-ChildItem -Name <dir>`）',
  ],
  [
    "gci",
    'glob tool（如 glob({ pattern: "**/*.ts", path: "adlo" })）或 `git ls-files`（单层用 `Get-ChildItem -Name <dir>`）',
  ],
  [
    "get-content",
    'read tool（如 read({ filePath: "adlo/AGENTS.md", offset: 1, limit: 200 })）；日志尾部用 pnpm run log:tail -- --file <path> --tail <n>',
  ],
  ["-replace", "edit/write tools"],
  ["out-file", "write tool (or `>` to `$env:TEMP` then read)"],
  ["set-content", "write tool (or `>` to `$env:TEMP` then read)"],
  ["add-content", "write tool (or `>` to `$env:TEMP` then read)"],
  ["writealltext", "write/edit tools"],
  ["writealllines", "write/edit tools"],
  ["writefilesync", "write/edit tools"],
  ["appendfilesync", "write/edit tools"],
  ["createwritestream", "write/edit tools"],
  ["sed -i", "edit/write tools"],
];

const PLUGIN_ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "../../..");

export function globToRegExp(pattern) {
  const escaped = String(pattern).replace(/[.+?^${}()|[\]\\]/g, "\\$&");
  return new RegExp(`^${escaped.replaceAll("*", ".*")}$`, "i");
}

function normalizePath(value) {
  return path.resolve(value).replace(/\\/g, "/").replace(/\/+$/, "").toLowerCase();
}

/**
 * 确定性的工作目录防错提示：
 * - 在仓库根直接运行 cargo 会找不到 adlo/Cargo.toml；提示改用 workdir=adlo / --manifest-path。
 * - worktree 的 .git 是文件而非目录；重定向到 .git/ 会失败并污染路径语义，提示改用临时目录。
 */
export function findWorkdirHint(command, workdir, repoRoot = PLUGIN_ROOT) {
  const text = String(command ?? "");
  const root = normalizePath(repoRoot);
  const base = process.cwd();
  const rawWorkdir = workdir ? String(workdir) : base;
  const cwd = normalizePath(path.isAbsolute(rawWorkdir) ? rawWorkdir : path.resolve(base, rawWorkdir));
  if (cwd === root) {
    const cargoInvocation = /(?:^|[;&|]\s*)cargo(?:\.exe)?(?:\s|$)/i.test(text);
    const hasManifest = /--manifest-path(?:\s+|=)/i.test(text);
    const changesIntoAdlo =
      /(?:^|[;&|]\s*)(?:cd|set-location|push-location)\s+(?:\.\/)?["']?adlo["']?(?:\s|$|[;&|])/i.test(
        text,
      );
    if (cargoInvocation && !hasManifest && !changesIntoAdlo) {
      return {
        kind: "cargo-workdir",
        hint: '在仓库根直接运行 cargo 找不到 adlo/Cargo.toml：请把 workdir 设为 adlo（workdir="adlo"），或用 `pnpm --dir adlo run ...` / `cargo --manifest-path adlo/Cargo.toml`',
      };
    }
  }
  if (/(?:^|[\s;&|(])[0-9*]?>{1,2}\s*["']?\.git[\\/]/i.test(text)) {
    return {
      kind: "git-dir-redirect",
      hint: "worktree 的 .git 是文件而非目录：日志请重定向到 `$env:TEMP\\opencode\\` 或 `adlo/.adl-instance/`，再用 read 工具读取",
    };
  }
  return null;
}

export function hintFor(resource) {
  const lower = String(resource).toLowerCase();
  const matched = HINTS.find(([needle]) => lower.includes(needle));
  return matched ? matched[1] : "a non-shell tool or an allowed command path";
}

function unquote(token) {
  return String(token ?? "").replace(/^["']|["']$/g, "");
}

function extractAfter(command, pattern) {
  const match = pattern.exec(command);
  return match ? unquote(match[1]) : null;
}

/** Concrete replacement tool call for common denied commands (best effort). */
export function suggestReplacement(command) {
  const text = String(command ?? "");
  if (/\bget-content\b/i.test(text)) {
    const file = extractAfter(
      text,
      /\bGet-Content\s+(?:-(?:Path|LiteralPath)\s+)?["']?([^"'\s|;]+)/i,
    );
    if (file && !file.startsWith("-")) {
      const tail = extractAfter(text, /\s-Tail\s+(\d+)/i);
      if (tail) {
        return `pnpm --dir adlo run log:tail -- --file ${file} --tail ${tail}`;
      }
      return `read({ filePath: ${JSON.stringify(file)} })`;
    }
  }
  if (/\bselect-string\b/i.test(text)) {
    const pattern = extractAfter(text, /\s-Pattern\s+["']?([^"'\s|;]+)/i);
    const path = extractAfter(text, /\s-Path\s+["']?([^"'\s|;]+)/i);
    if (pattern) {
      return `grep({ pattern: ${JSON.stringify(pattern)}, path: ${JSON.stringify(path ?? "adlo")} })`;
    }
  }
  if (/\b(?:get-childitem|gci)\b/i.test(text)) {
    const path = extractAfter(
      text,
      /\b(?:Get-ChildItem|gci)\s+(?:-(?:Path|LiteralPath)\s+)?["']?([^"'\s|;]+)/i,
    );
    const filter = extractAfter(text, /\s-Filter\s+["']?([^"'\s|;]+)/i);
    const target = path && !path.startsWith("-") ? path : ".";
    return `glob({ pattern: ${JSON.stringify(filter ? `**/${filter}` : "**/*")}, path: ${JSON.stringify(target)} })`;
  }
  if (/\bnode\s+-e\b/i.test(text)) {
    const session = String(process.env.OPENCODE_SESSION_ID ?? "<session-id>").replace(
      /[^A-Za-z0-9._-]/g,
      "_",
    );
    const script = `$env:TEMP\\opencode\\${session}-probe.mjs`;
    return `用 write 工具把临时脚本写到 ${script}，再执行 \`node ${script}\``;
  }
  return null;
}

/**
 * Root cargo calls can be made valid in place by adding the workspace manifest path.
 * Only a simple command that starts with `cargo` is rewritten; chained commands keep
 * the explicit workdir hint.
 */
export function rewriteRootCargo(command, workdir, repoRoot = PLUGIN_ROOT) {
  const text = String(command ?? "");
  const hit = findWorkdirHint(text, workdir, repoRoot);
  if (!hit || hit.kind !== "cargo-workdir") return null;
  if (!/^\s*cargo(?:\.exe)?(?=\s|$)/i.test(text)) return null;
  if (/^\s*cargo(?:\.exe)?\s+(?:--version|-V)\b/i.test(text)) return null;
  return text.replace(
    /^(\s*)cargo(\.exe)?(?=\s|$)/i,
    (_match, lead, exe = "") => `${lead}cargo${exe ?? ""} --manifest-path adlo/Cargo.toml`,
  );
}

function applyRootCargoRewrite(event, workdir) {
  const targets = [event.input, event.args].filter(
    (value, index, list) =>
      value && typeof value === "object" && list.indexOf(value) === index,
  );
  let changed = false;
  for (const input of targets) {
    for (const key of ["command", "cmd"]) {
      if (typeof input[key] !== "string") continue;
      const rewritten = rewriteRootCargo(input[key], workdir);
      if (!rewritten) continue;
      input[key] = rewritten;
      changed = true;
    }
  }
  return changed;
}

export function findDenyHint(command, permissions) {
  for (const rule of permissions) {
    if (rule.action !== "shell" || rule.effect !== "deny") {
      continue;
    }
    if (globToRegExp(rule.resource).test(command)) {
      return { resource: rule.resource, hint: hintFor(rule.resource) };
    }
  }
  return null;
}

export function loadDenyPermissions(directories) {
  for (const dir of directories) {
    if (!dir) continue;
    for (const rel of [".opencode/opencode.json", "opencode.json"]) {
      const file = path.join(dir, rel);
      try {
        const parsed = JSON.parse(fs.readFileSync(file, "utf8"));
        if (Array.isArray(parsed.permissions)) {
          return parsed.permissions;
        }
      } catch {
        // try the next candidate
      }
    }
  }
  return FALLBACK_PERMISSIONS;
}

const permissions = loadDenyPermissions([process.cwd()]);

export default {
  id: "shell-deny-hint",
  async setup(ctx) {
    if (typeof ctx?.tool?.hook !== "function") {
      return;
    }
    await ctx.tool.hook("execute.before", (event) => {
      if (event?.tool !== "shell" && event?.tool !== "bash") {
        return;
      }
      const input = event.input ?? event.args ?? {};
      const workdir = input.workdir ?? input.cwd ?? input.directory ?? process.cwd();
      if (applyRootCargoRewrite(event, workdir)) {
        return;
      }
      const command = String(input.command ?? input.cmd ?? "");
      const workdirHit = findWorkdirHint(command, workdir);
      if (workdirHit) {
        throw new Error(
          `[shell-deny-hint] 阻止了会导致失败或污染工作树的 shell 命令（${workdirHit.kind}）：${workdirHit.hint}；见 docs/agents/agent-products.md 与 AGENTS.md「工具选择」。`,
        );
      }
      const hit = findDenyHint(command, permissions);
      if (!hit) {
        return;
      }
      const suggestion = suggestReplacement(command);
      const concrete = suggestion ? `；具体建议：${suggestion}` : "";
      throw new Error(
        `[shell-deny-hint] 阻止了已被项目规则禁止的 shell 命令（匹配 ${hit.resource}）：请改用 ${hit.hint}${concrete}；见 docs/agents/agent-products.md 与 AGENTS.md「工具选择」。`,
      );
    });
  },
};
