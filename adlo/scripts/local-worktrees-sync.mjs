#!/usr/bin/env node
/**
 * Explicit, local-only alignment for a small ownership manifest (not a file mirror).
 *
 * Usage: node ./scripts/local-worktrees-sync.mjs [--check] [--only <id|id,...>]
 *
 * The registry is tracked; its units are not. Directories are symmetric units. A file
 * may have a `root` (leader) branch, or participate only on the branches it lists.
 * Absence is intentional when allowed; it is not inferred from an earlier snapshot.
 * An unregistered path in a managed unit stops alignment before any write.
 */
import fs from "node:fs";
import crypto from "node:crypto";
import path from "node:path";
import process from "node:process";
import { spawnSync } from "node:child_process";
import { fileURLToPath } from "node:url";
import { createDigestCache } from "./skills-digest-cache.mjs";

const scriptDir = path.dirname(fileURLToPath(import.meta.url));
const root = path.resolve(scriptDir, "../..");

/** Tied to the tracked sync tool; a new classification is a reviewed code/docs change. */
export const LOCAL_REGISTRY = Object.freeze({
  version: 1,
  rules: [
    {
      id: "docs-roadmap",
      kind: "directory",
      path: "docs/roadmap",
      presence: "all",
      ignore: "gitignore",
      policy: "共享仓库之外的本地规划；同步内容，不删除任何一侧独有文件。",
    },
    {
      id: "maoxiong-vpn",
      kind: "directory",
      path: "docs/maoxiong-vpn",
      presence: "all",
      ignore: "gitignore",
      policy: "用户确认共享的本机订阅规则源；与 roadmap 同为本地文档。",
    },
    {
      id: "reference-ghostty",
      kind: "directory",
      path: "references/ghostty",
      presence: "all",
      ignore: "gitignore",
      policy: "本地参考源码，只读；禁止 vendor 成产品源码后继续标成参考。",
    },
    {
      id: "reference-bklit",
      kind: "directory",
      path: "references/bklit-ui",
      presence: "all",
      ignore: "gitignore",
      policy:
        "用户确认跨三树共享的本地外部参考源码；保持忽略，materialize 只读副本，不 vendor 成产品源码。",
    },
    {
      id: "memory",
      kind: "directory",
      path: ".workbuddy/memory",
      presence: "all",
      ignore: "gitignore",
      policy: "对已有日期且未对齐的本地副本补齐；只读这些副本，不创建缺失日期。",
      ignoreDates: true,
    },
    {
      id: "inv-backup",
      kind: "directory",
      path: "adlo/.adl-instance/skills-worktrees-orphans",
      presence: "session-only",
      ignore: "gitignore",
      policy: "技能退役备份仅留在原树，不共享或删除。",
    },
    // 根目录 release/latest.json 是随 Git 发布、供 Gitee 更新源读取的清单（ADR-0026），
    // 不是本地资料单元；本地发布暂存与签名产物在 .release（inv-release）。
    {
      id: "inv-release",
      kind: "directory",
      path: ".release",
      presence: "session-only",
      ignore: "gitignore",
      policy: "隔离的发布暂存、签名产物与笔记，不同步。",
    },
    {
      id: "inv-logs",
      kind: "directory",
      path: ".adl-logs",
      presence: "session-only",
      ignore: "gitignore",
      policy: "运行日志隔离。",
    },
    {
      id: "inv-instance",
      kind: "directory",
      path: "adlo/.adl-instance",
      presence: "session-only",
      ignore: "gitignore",
      policy: "应用数据、缓存、日志和备份只留原树。",
    },
    {
      id: "inv-agent-state",
      kind: "directory",
      path: ".commandcode",
      presence: "session-only",
      ignore: "gitignore",
      policy: "本机代理设置、缓存与临时状态。",
    },
    {
      id: "inv-scratch",
      kind: "directory",
      path: ".scratch",
      presence: "session-only",
      ignore: "gitignore",
      policy: "代理临时草稿，不在树间复制。",
    },
    {
      id: "inv-review",
      kind: "directory",
      path: ".review-diffs",
      presence: "session-only",
      ignore: "gitignore",
      policy: "各树审查快照隔离。",
    },
    {
      id: "inv-runtime",
      kind: "directory",
      path: "adlo/.run-logs",
      presence: "session-only",
      ignore: "gitignore",
      policy: "应用进程输出隔离。",
    },
    {
      id: "inv-release-artifacts",
      kind: "directory",
      path: "test-artifacts",
      presence: "session-only",
      ignore: "gitignore",
      policy: "验证截图和临时演示产物隔离。",
    },
    {
      id: "inv-env",
      kind: "files",
      branches: ["main", "slot-1", "slot-2"],
      entries: [
        { path: "adlo/.env", root: "main" },
        { path: "adlo/.env.local", root: "main" },
      ],
      presence: "session-only",
      ignore: "gitignore",
      policy: "环境和凭据不复制。",
    },
    {
      id: "inv-codegraph",
      kind: "directory",
      path: "adlo/.codegraph",
      presence: "session-only",
      ignore: "gitignore",
      policy: "工作树各自维护的索引。",
    },
    {
      id: "docs-drift",
      kind: "files",
      branches: ["main", "slot-1", "slot-2"],
      presence: "all",
      ignore: "tracked",
      eolOnly: true,
      policy: "既有 17 份被跟踪文档的字节差仅来自 CRLF/LF；只对齐原字节，保持 Git 内容。",
      entries: [
        ["docs/knowledge-base/code-quality/opencode-phase2-audit", "opencode-audit-fix-2026-07.md"],
        ["docs/knowledge-base/interaction/terminal", "terminal-history-live-parity-2026-09-15.md"],
        [
          "docs/knowledge-base/refactoring/architecture",
          "crate-split-and-dep-inversion-2026-06-08.md",
        ],
        ["docs/knowledge-base/refactoring/process", "execution-lessons.md"],
        ["docs/knowledge-base/refactoring/process", "progress-summary.md"],
        ["docs/knowledge-base/refactoring/process", "refactoring-process-lessons.md"],
        ["docs/knowledge-base/refactoring/store-ui", "ui-store-migration-2026-06-07.md"],
        ["docs/plans/refactoring/2026-06", "2026-06-30-refactor-plan.md"],
        ["docs/plans/refactoring/2026-07", "2026-07-07-opencode-audit-fix.md"],
        ["docs/root-cause-to-close/2026-10", "progress-2026-10-19-095312.md"],
        ["docs/root-cause-to-close/2026-10", "progress-2026-10-22-084925.md"],
        ["docs/root-cause-to-close/2026-10", "progress-2026-10-23-230432.md"],
        ["docs/root-cause-to-close/2026-10", "progress-2026-10-25-155542.md"],
        ["docs/root-cause-to-close/2026-10", "progress-2026-10-25-175330.md"],
        ["docs/specs", "README.md"],
        ["docs/superpowers/plans", "2026-10-11-log-settings-and-dev-cli.md"],
        ["docs/superpowers/specs", "2026-10-11-log-settings-and-dev-cli-design.md"],
      ].map(([directory, name]) => ({ path: `${directory}/${name}`, root: "slot-2" })),
    },
  ],
});

export function validateRegistry(registry = LOCAL_REGISTRY) {
  if (registry?.version !== 1 || !Array.isArray(registry.rules)) {
    throw new Error("unsupported local alignment registry version");
  }
  const ids = new Set();
  const paths = new Set();
  const sessionRoots = new Set();
  const configurable = new Set();
  for (const rule of registry.rules) {
    const where = rule.path ?? rule.id;
    if (!/^[a-z0-9]+(?:-[a-z0-9]+)*$/.test(rule.id) || ids.has(rule.id)) {
      throw new Error(`invalid or duplicate local unit id: ${rule.id}`);
    }
    ids.add(rule.id);
    const children = rule.kind === "files" ? rule.entries.map((entry) => entry.path) : [rule.path];
    if (!children.length || new Set(children).size !== children.length) {
      throw new Error(`invalid local unit ${where}: empty or duplicate entries`);
    }
    for (const rel of children) {
      const normalized = typeof rel === "string" && rel.replaceAll("\\", "/");
      if (
        !normalized ||
        normalized !== rel ||
        normalized.startsWith("/") ||
        /^[A-Za-z]:/.test(normalized) ||
        normalized.split("/").includes("..") ||
        normalized.split("/").includes(".")
      ) {
        throw new Error(`unsafe local path in ${where}: ${rel}`);
      }
      if (paths.has(normalized)) throw new Error(`duplicate or overlapping local units at ${rel}`);
      let ancestor = path.posix.dirname(normalized);
      while (ancestor !== ".") {
        const parent = registry.rules.find((r) => r.path === ancestor);
        const sessionNested =
          rule.presence === "session-only" && parent?.presence === "session-only";
        if (paths.has(ancestor) && !sessionNested)
          throw new Error(`overlapping local units at ${ancestor}`);
        ancestor = path.posix.dirname(ancestor);
      }
      const nested = [...paths].filter((existing) => existing.startsWith(normalized + "/"));
      if (
        nested.some((child) => {
          const existing = registry.rules.find((r) => r.kind === "directory" && r.path === child);
          return (
            existing && !(rule.presence === "session-only" && existing.presence === "session-only")
          );
        })
      )
        throw new Error(`overlapping local units at ${normalized}`);
      // Child units may already be registered before their enclosing directory.
      paths.add(normalized);
      if (rule.presence === "session-only") sessionRoots.add(normalized);
    }
    if (
      !["all", "main-only", "session-only"].includes(rule.presence) ||
      !["gitignore", "tracked", "session-only"].includes(rule.ignore) ||
      (rule.ignore === "session-only" &&
        rule.kind === "directory" &&
        rule.presence !== "session-only" &&
        rule.id !== "memory") ||
      !rule.policy
    ) {
      throw new Error(`incomplete local unit: ${where}`);
    }
    if (
      rule.eolOnly !== undefined &&
      (typeof rule.eolOnly !== "boolean" ||
        (rule.eolOnly && (rule.kind !== "files" || rule.ignore !== "tracked")))
    ) {
      throw new Error(`invalid eolOnly policy: ${where}`);
    }
    const tracked = rule.ignore === "tracked";
    const session = rule.ignore === "session-only";
    if (rule.kind === "files") {
      if (
        !Array.isArray(rule.branches) ||
        rule.branches.length < 2 ||
        new Set(rule.branches).size !== rule.branches.length ||
        (!rule.branches.includes("main") && rule.ignore !== "gitignore") ||
        (rule.entries.length < 2 && rule.ignore !== "gitignore" && rule.id !== "inv-env")
      ) {
        throw new Error(`invalid file-unit policy: ${where}`);
      }
      for (const entry of rule.entries) {
        if (!rule.branches.includes(entry.root) && rule.ignore !== "gitignore")
          throw new Error(`unknown file root in ${where}`);
        if (!tracked && rule.ignore === "gitignore" && configurable.has(entry.path)) {
          throw new Error(`conflicting classification for ${entry.path}`);
        }
        if (!tracked) configurable.add(entry.path);
      }
    } else if (!tracked) configurable.add(rule.path);
    if (rule.presence === "main-only" && (tracked || session || rule.kind !== "directory")) {
      throw new Error(`main-only must be an ignored directory: ${where}`);
    }
  }
  return configurable;
}

function same(a, b) {
  return Buffer.from(a).equals(Buffer.from(b));
}

function directoryPolicy(rule) {
  return rule.kind === "files"
    ? "file"
    : rule.presence === "session-only"
      ? "session"
      : rule.ignore === "tracked"
        ? "tracked"
        : "shared";
}

function task(label) {
  if (process.env.ADL_LOCAL_WORKTREES_TRACE === "1")
    console.error(`[local-worktrees] phase ${label}`);
}

function classifyIgnore(tree, rel) {
  return classifyLocalIgnores(tree, [rel])[rel.replaceAll("\\", "/")] ?? "unclassified";
}

function isMemoryBranch(branch) {
  return ["main", "slot-1", "slot-2"].includes(branch);
}

function snapshot(dir) {
  const out = new Map();
  const walk = (current, prefix = "") => {
    for (const e of fs.readdirSync(current, { withFileTypes: true })) {
      const rel = prefix ? `${prefix}/${e.name}` : e.name;
      if (rel.split("/").includes(".git")) continue;
      const full = path.join(current, e.name);
      if (e.isSymbolicLink()) {
        if (!e.isDirectory()) throw new Error(`unsupported file symlink: ${rel}`);
        continue; // linked third-party trees are not material for copying
      }
      if (e.isDirectory()) walk(full, rel);
      else if (e.isFile()) out.set(rel, full);
      else throw new Error(`unsupported local entry: ${rel}`);
    }
  };
  walk(dir);
  return out;
}

function getWorktrees(cwd) {
  const run = spawnSync("git", ["--no-optional-locks", "worktree", "list", "--porcelain", "-z"], {
    cwd,
    encoding: "utf8",
    timeout: 15_000,
    killSignal: "SIGKILL",
  });
  if (run.status !== 0)
    throw new Error(`cannot list worktrees: ${run.error?.message ?? run.stderr}`);
  return run.stdout
    .split("\0\0")
    .filter(Boolean)
    .map((record) => {
      const fields = Object.fromEntries(
        record.split("\0").map((line) => [line.split(" ")[0], line.slice(line.indexOf(" ") + 1)]),
      );
      return { path: fields.worktree, branch: fields.branch?.replace("refs/heads/", "") ?? null };
    });
}

const fullPath = (dir) => path.resolve(dir);

function materialize(shared, target) {
  const stat = fs.lstatSync(shared, { throwIfNoEntry: false });
  if (!stat) return false;
  if (stat.isDirectory()) {
    const existing = fs.lstatSync(target, { throwIfNoEntry: false });
    if (!existing) {
      fs.mkdirSync(target, { recursive: true });
      for (const item of fs.readdirSync(shared, { withFileTypes: true })) {
        if (item.name === ".git" || item.isSymbolicLink()) continue;
        materialize(path.join(shared, item.name), path.join(target, item.name));
      }
      return true;
    }
    if (!existing.isDirectory() || existing.isSymbolicLink())
      throw new Error(`reference directory collision: ${target}`);
    for (const item of fs.readdirSync(shared, { withFileTypes: true })) {
      if (item.name === ".git" || item.isSymbolicLink()) continue;
      materialize(path.join(shared, item.name), path.join(target, item.name));
    }
  } else if (stat.isFile()) {
    const existing = fs.lstatSync(target, { throwIfNoEntry: false });
    if (!existing) {
      fs.copyFileSync(shared, target);
      return true;
    }
    if (!existing.isFile() || existing.isSymbolicLink())
      throw new Error(`reference file collision: ${target}`);
    if (!fs.readFileSync(shared).equals(fs.readFileSync(target)))
      throw new Error(`unexpected reference copy (not overwritten): ${target}`);
    return false;
  }
  return false;
}

function digestFile(file, stat, cache) {
  const cached = cache.lookup(file, stat);
  if (cached) return cached;
  const hash = crypto.createHash("sha256");
  const buffer = Buffer.allocUnsafe(1024 * 1024);
  const fd = fs.openSync(file, "r");
  try {
    let read;
    while ((read = fs.readSync(fd, buffer, 0, buffer.length, null)) > 0)
      hash.update(buffer.subarray(0, read));
  } finally {
    fs.closeSync(fd);
  }
  const result = hash.digest("hex");
  cache.remember(file, stat, result);
  return result;
}

export function verifyReferenceTree(
  shared,
  target,
  { allowMissing = false, digestCache = createDigestCache() } = {},
) {
  const sharedStat = fs.lstatSync(shared, { throwIfNoEntry: false });
  const targetStat = fs.lstatSync(target, { throwIfNoEntry: false });
  if (!sharedStat?.isDirectory() || sharedStat.isSymbolicLink())
    throw new Error(`reference source unavailable or linked: ${shared}`);
  if (!targetStat) {
    if (allowMissing) return false;
    throw new Error(`reference directory missing: ${target}`);
  }
  if (!targetStat.isDirectory() || targetStat.isSymbolicLink())
    throw new Error(`reference target not an ordinary directory: ${target}`);
  const allowed = snapshot(shared);
  const unexpected = [];
  const read = (p, prefix = "") => {
    for (const e of fs.readdirSync(p, { withFileTypes: true })) {
      const rel = prefix ? `${prefix}/${e.name}` : e.name;
      const full = path.join(p, e.name);
      if (rel.split("/").includes(".git") || allowed.has(rel)) continue;
      const sourceDirectory = fs.lstatSync(path.join(shared, rel), { throwIfNoEntry: false });
      if (sourceDirectory?.isDirectory() && e.isDirectory() && !e.isSymbolicLink()) {
        read(full, rel);
      } else if (e.isSymbolicLink() || !e.isDirectory() || !allowMissing) {
        unexpected.push(rel);
      }
    }
  };
  read(target);
  if (unexpected.length)
    throw new Error(
      `unclassified reference files (not copied, overwritten or removed): ${unexpected.join(", ")}`,
    );
  for (const [rel, full] of allowed) {
    const other = path.join(target, rel);
    const stat = fs.lstatSync(other, { throwIfNoEntry: false });
    if (!stat?.isFile() || stat.isSymbolicLink())
      throw new Error(`reference file missing or linked: ${other}`);
    if (digestFile(full, fs.lstatSync(full), digestCache) !== digestFile(other, stat, digestCache))
      throw new Error(`reference content differs: ${other}`);
  }
  return true;
}

export function planLocalAlignment(registry, worktrees, fsOps = {}, options = {}) {
  validateRegistry(registry);
  const names = new Set(worktrees.map((tree) => tree.branch));
  const treeById = new Map(worktrees.map((tree) => [tree.branch, tree]));
  const actions = [],
    conflicts = [],
    exclusions = [],
    areas = [];
  const lstat = fsOps.lstatSync ?? fs.lstatSync;
  if (options.allWorktrees) {
    if (!options.allWorktrees.every((tree) => names.has(tree.branch))) {
      throw new Error("snapshot does not cover all registered worktrees");
    }
    for (const branch of names) {
      for (const other of options.allWorktrees) {
        if (
          other.branch !== branch &&
          lstat(path.join(treeById.get(branch).path, other.branch), {
            throwIfNoEntry: false,
          })?.isDirectory()
        ) {
          throw new Error(`unclassified worktree/directory collision: ${branch}/${other.branch}`);
        }
      }
    }
  }
  const selected = options.only ? new Set(options.only) : null;
  const read = fsOps.readFileSync ?? fs.readFileSync;
  const digests = fsOps.digestCache === false ? null : (fsOps.digestCache ?? createDigestCache());
  const digest = (file, stat) => {
    const known = digests?.lookup(file, stat);
    if (known) return known;
    const value = crypto.createHash("sha256").update(read(file)).digest("hex");
    digests?.remember(file, stat, value);
    return value;
  };
  const readDir = fsOps.readdirSync ?? fs.readdirSync;
  if (selected)
    for (const id of selected)
      if (!registry.rules.some((rule) => rule.id === id))
        throw new Error(`unknown local unit: ${id}`);
  for (const rule of registry.rules) {
    if (selected && !selected.has(rule.id)) continue;
    if (rule.kind === "directory" && rule.presence === "session-only") {
      areas.push({
        id: rule.id,
        kind: rule.kind,
        policy: rule.ignore,
        eolOnly: rule.eolOnly === true,
        branches: [...names],
        count: 0,
      });
      exclusions.push({ id: rule.id, reason: "session-only" });
      continue;
    }
    const branchSet =
      rule.kind === "files"
        ? new Set(rule.branches)
        : new Set(rule.presence === "main-only" ? ["main"] : names);
    if (rule.presence === "main-only" && !names.has("main")) {
      throw new Error(`${rule.id} requires the main worktree`);
    }
    for (const b of branchSet)
      if (!treeById.has(b)) throw new Error(`${rule.id} missing branch ${b}`);
    const subjects =
      rule.kind === "files"
        ? rule.entries
        : [
            {
              path: rule.path,
              root:
                rule.presence === "all"
                  ? ([...branchSet].find((b) => b === "slot-2") ?? [...branchSet][0])
                  : [...branchSet][0],
            },
          ];
    let count = 0;
    for (const subject of subjects) {
      const targets = [...branchSet].sort((a, b) => a.localeCompare(b)); // stable order: main, slot-1, slot-2
      if (rule.kind === "directory" && rule.id === "reference-ghostty") {
        for (const branch of targets) {
          const old = path.join(treeById.get(branch).path, "docs/参考/ghostty");
          const next = path.join(treeById.get(branch).path, rule.path);
          if (fs.existsSync(old) && !fs.existsSync(next))
            actions.push({
              id: rule.id,
              path: "docs/参考/ghostty",
              branch,
              from: old,
              to: next,
              reason: "relocate",
            });
        }
      }
      const copies = new Map();
      const actualBranches =
        rule.kind === "directory" &&
        rule.id !== "memory" &&
        rule.id !== "reference-bklit" &&
        rule.id !== "reference-ghostty" &&
        rule.id !== "docs-roadmap" &&
        rule.id !== "maoxiong-vpn"
          ? []
          : targets;
      for (const branch of actualBranches) {
        const abs = path.join(treeById.get(branch).path, subject.path);
        if (rule.kind === "files") {
          const stat = lstat(path.resolve(abs), { throwIfNoEntry: false });
          if (stat?.isFile()) {
            const entries = copies.get(subject.path) ?? [];
            entries.push([branch, { abs, digest: digest(abs, stat), mtimeMs: stat.mtimeMs }]);
            copies.set(subject.path, entries);
          }
        } else {
          const stat = lstat(abs, { throwIfNoEntry: false });
          if (stat?.isSymbolicLink())
            throw new Error(`linked local root not copied: ${branch}:${subject.path}`);
          if (stat?.isDirectory()) {
            for (const [rel, full] of snapshot(fullPath(abs))) {
              const key = subject.path + "/" + rel;
              const files = copies.get(key) ?? new Map();
              const fileStat = lstat(full);
              files.set(branch, {
                abs: full,
                digest: digest(full, fileStat),
                mtimeMs: fileStat.mtimeMs,
              });
              copies.set(key, files);
            }
          }
        }
      }
      // A directory with no material still has to exist. Files are individually enumerated.
      count += rule.kind === "files" ? 1 : Math.max(copies.size, 1);
      for (const item of copies) {
        const key = item[0],
          files = item[1];
        if (!files?.length && !files?.size) continue;
        const present = rule.kind === "files" ? [...files] : [...files.entries()];
        if (!present.length) continue;
        const anchor = present.find(([branch]) => branch === subject.root);
        const canonical = anchor
          ? anchor[1]
          : present.reduce((best, next) => (next[1].mtimeMs > best[1].mtimeMs ? next : best))[1];
        if (
          rule.id === "reference-bklit" &&
          present.some(([, value]) => value.digest !== canonical.digest)
        ) {
          conflicts.push({
            path: key,
            ids: [rule.id],
            branches: present.map(([branch]) => branch),
            reason: "content",
          });
          continue;
        }
        const alignedWith = (f) => Boolean(f?.digest) && f.digest === canonical.digest;
        if (rule.kind === "directory") {
          if (rule.ignore === "tracked")
            throw new Error(`tracked material found in a directory unit: ${key}`);
          if (
            rule.ignore === "session-only" &&
            fsOps.classify === classifyIgnore &&
            fsOps.classify(treeById.get(anchor ? subject.root : "main").path, key) === "tracked"
          ) {
            conflicts.push({
              path: key,
              ids: [rule.id],
              branches: targets,
              reason: "tracked-copy",
            });
            continue;
          }
          if (
            rule.id === "memory" &&
            fsOps.classify &&
            fsOps.classify(treeById.get(anchor ? subject.root : "main").path, key) === "tracked"
          )
            continue;
          if (
            rule.ignore !== "session-only" &&
            rule.id !== "inv-env" &&
            !rule.id.startsWith("inv-") &&
            !(
              rule.id === "reference-ghostty" &&
              fs.existsSync(path.join(treeById.get("slot-1").path, "references/ghostty/.git"))
            ) &&
            fsOps.classify &&
            fsOps.classify(treeById.get(anchor ? subject.root : "main").path, key) !== rule.ignore
          ) {
            throw new Error(
              `ignore policy drift for ${key}: expected ${rule.ignore}; ${rule.policy}`,
            );
          }
          if (
            fsOps.classified &&
            fsOps.classified(
              treeById.get(anchor ? subject.root : "main").path,
              path.dirname(key),
            ) !== rule.ignore
          )
            throw new Error(`ancestor ignore policy drift for ${key}`);
        } else {
          const mode = fsOps.classify
            ? fsOps.classify(treeById.get("main").path, key)
            : rule.ignore;
          if (rule.ignore === "tracked" && mode !== "tracked" && mode !== "gitignore")
            throw new Error(`ignore policy drift for ${key}: got ${mode}`);
        }
        for (const branch of targets) {
          const existing =
            files instanceof Map
              ? files.get(branch)
              : (files.find(([name]) => name === branch)?.[1] ?? null);
          if (
            rule.kind === "files" &&
            !present.every(([_, f]) => alignedWith(f)) &&
            rule.ignore !== "gitignore" &&
            rule.eolOnly !== true
          ) {
            conflicts.push({
              path: key,
              ids: [rule.id],
              branches: present.map(([branch]) => branch),
              reason: "content",
            });
            continue;
          }
          const canScale = !rule.ignoreDates || branch === subject.root;
          if (!canScale) continue;
          const material = options.allWorktrees?.find((tree) => tree.branch === branch)?.entries;
          const hasMaterial = existing || (!material && present.some(([b]) => b === branch));
          const inSnapshot =
            hasMaterial &&
            (material ? material.includes(key) : present.some(([b]) => b === branch));
          if (rule.presence === "session-only") {
            if (inSnapshot && !alignedWith(existing)) {
              actions.push({
                id: rule.id,
                path: key,
                branch,
                from: canonical.abs,
                to: existing.abs,
                reason: "session-copy",
              });
            } else if (!existing) {
              actions.push({
                id: rule.id,
                path: key,
                branch,
                from: canonical.abs,
                to: path.join(treeById.get(branch).path, key),
                reason: inSnapshot ? "session-copy" : "missing-copy",
              });
            }
            continue;
          }
          if (rule.kind === "files") {
            if (rule.eolOnly === true) {
              if (branch === subject.root) continue;
              if (existing) {
                if (!alignedWith(existing))
                  actions.push({
                    id: rule.id,
                    path: key,
                    branch,
                    from: canonical.abs,
                    to: existing.abs,
                    reason: "eol",
                  });
              } else {
                actions.push({
                  id: rule.id,
                  path: key,
                  branch,
                  from: canonical.abs,
                  to: path.join(treeById.get(branch).path, key),
                  reason: "missing-copy",
                });
              }
              continue;
            }
            if (!existing) {
              actions.push({
                id: rule.id,
                path: key,
                branch,
                from: canonical.abs,
                to: path.join(treeById.get(branch).path, key),
                reason: "missing-copy",
              });
            } else if (!alignedWith(existing)) {
              actions.push({
                id: rule.id,
                path: key,
                branch,
                from: canonical.abs,
                to: existing.abs,
                reason: rule.ignore === "gitignore" ? "content" : "eol",
              });
            }
            continue;
          }
          const allowed =
            rule.id === "docs-roadmap" ||
            rule.id === "maoxiong-vpn" ||
            rule.id === "reference-ghostty" ||
            rule.id === "reference-bklit" ||
            (rule.id === "memory" && isMemoryBranch(branch));
          if (existing) {
            if (allowed) {
              if (!alignedWith(existing) && branch !== subject.root) {
                actions.push({
                  id: rule.id,
                  path: key,
                  branch,
                  from: canonical.abs,
                  to: existing.abs,
                  reason: "content",
                });
              }
            } else if (rule.id === "reference-bklit" && branch !== "main") {
              actions.push({
                id: rule.id,
                path: key,
                branch,
                from: canonical.abs,
                to: existing.abs,
                reason: "content",
              });
            }
          } else if (allowed && !(material && rule.id !== "memory")) {
            actions.push({
              id: rule.id,
              path: key,
              branch,
              from: canonical.abs,
              to: path.join(treeById.get(branch).path, key),
              reason: rule.ignore === "gitignore" ? "missing-copy" : "session-copy",
            });
          }
        }
      }
      if (rule.kind === "directory") {
        for (const branch of targets) {
          if (
            actualBranches.includes(branch) &&
            [...copies.values()].some((f) => f instanceof Map && f.has(branch))
          )
            continue;
          const targetDir = path.join(treeById.get(branch).path, subject.path);
          if (lstat(targetDir, { throwIfNoEntry: false })?.isFile())
            throw new Error(`directory is blocked by a file: ${branch}:${subject.path}`);
          if (
            rule.presence === "all" &&
            !lstat(targetDir, { throwIfNoEntry: false })?.isDirectory()
          )
            actions.push({
              id: rule.id,
              path: subject.path,
              branch,
              from: null,
              to: targetDir,
              reason: "missing-dir",
            });
        }
      }
    }
    areas.push({
      id: rule.id,
      kind: rule.kind,
      policy: rule.ignore,
      eolOnly: rule.eolOnly === true,
      branches: [...branchSet],
      count,
    });
    if (rule.presence === "session-only") {
      exclusions.push({ id: rule.id, reason: "session-only" });
    }
  }
  if (selected)
    for (const id of selected)
      if (!registry.rules.some((rule) => rule.id === id))
        throw new Error(`unknown local unit: ${id}`);
  return { actions, conflicts, exclusions, areas };
}

function allowedSnapshot(registry, worktrees) {
  return worktrees.map((tree) => {
    const entries = [];
    for (const rule of registry.rules) {
      if (rule.presence === "main-only" && tree.branch !== "main") continue;
      if (rule.kind === "directory" && rule.presence !== "session-only") {
        const base = path.join(tree.path, rule.path);
        if (fs.existsSync(base))
          for (const rel of snapshot(base).keys()) entries.push(`${rule.path}/${rel}`);
      }
    }
    return { branch: tree.branch, entries };
  });
}

function git(tree, args, input) {
  const result = spawnSync("git", ["-C", tree, "--no-optional-locks", ...args], {
    cwd: tree,
    encoding: "utf8",
    input,
    timeout: 15_000,
    killSignal: "SIGKILL",
    maxBuffer: 16 * 1024 * 1024,
  });
  if (
    result.error ||
    (result.status !== 0 && !(args.includes("check-ignore") && result.status === 1))
  )
    throw new Error(
      `git ${args[0]} failed: ${result.error?.message || (result.stderr ?? "").trim()}`,
    );
  return result.stdout;
}

export function classifyLocalIgnores(tree, paths) {
  const unique = [...new Set(paths.map((rel) => String(rel).replaceAll("\\", "/")))];
  const queries = [];
  for (const rel of unique) {
    const full = path.join(tree, rel);
    if (!fs.lstatSync(full, { throwIfNoEntry: false })?.isDirectory()) {
      queries.push(rel);
      continue;
    }
    for (const entry of fs.readdirSync(full, { withFileTypes: true })) {
      if (entry.name === ".git") continue;
      const key = `${rel}/${entry.name}`;
      if (!entry.isDirectory()) queries.push(key);
      else if (
        fs.lstatSync(path.join(full, entry.name), { throwIfNoEntry: false })?.isSymbolicLink()
      )
        queries.push(key);
    }
    queries.push(rel);
  }
  const ignored = new Set(
    git(
      tree,
      ["check-ignore", "--no-index", "--stdin", "-z"],
      queries.map((rel) => `${rel}\0`).join(""),
    )
      .split("\0")
      .filter(Boolean)
      .map((rel) => rel.replace(/\/$/, "")),
  );
  const rest = queries.filter((rel) => !ignored.has(rel));
  const status = rest.length
    ? git(tree, ["status", "--porcelain=v1", "-z", "--untracked-files=all", "--", ...rest])
    : "";
  const statuses = new Map([...ignored].map((rel) => [rel.replace(/\/$/, ""), "gitignore"]));
  const rows = status.split("\0");
  for (let i = 0; i < rows.length; i++) {
    const row = rows[i];
    if (!row) continue;
    const code = row.slice(0, 2),
      name = row.slice(3).replaceAll("\\", "/");
    if (code[0] === "R" || code[0] === "C") i++;
    if (code === "??") {
      const untrackedPath = path.join(tree, name);
      if (fs.lstatSync(untrackedPath, { throwIfNoEntry: false })?.isDirectory()) {
        const children = fs
          .readdirSync(untrackedPath, { withFileTypes: true })
          .filter((entry) => entry.name !== ".git")
          .map((entry) => `${name}/${entry.name}`)
          .filter((key) => !ignored.has(key) && !statuses.has(key));
        for (const key of children) statuses.set(key, "unclassified");
      }
    }
    statuses.set(name.replace(/\/$/, ""), code === "??" ? "unclassified" : "tracked");
  }
  if (rest.length) {
    // 用一次 ls-files 为干净已跟踪路径补全 tracked 分类（git status 输出覆盖变更/未跟踪路径），
    // 并把包含已跟踪文件的父目录（如 release/ 之于 release/latest.json）归为 tracked。
    const trackedOutput = git(tree, ["ls-files", "-z", "--", ...rest]);
    const trackedPaths = new Set();
    for (const file of trackedOutput.split("\0").filter(Boolean)) {
      trackedPaths.add(file);
      for (
        let parent = path.posix.dirname(file);
        parent !== ".";
        parent = path.posix.dirname(parent)
      )
        trackedPaths.add(parent);
    }
    for (const rel of rest)
      if (!statuses.has(rel) && trackedPaths.has(rel)) statuses.set(rel, "tracked");
  }
  const resolve = (rel) => {
    let found = statuses.get(rel);
    for (
      let parent = path.posix.dirname(rel);
      !found && parent !== ".";
      parent = path.posix.dirname(parent)
    ) {
      const mode = statuses.get(parent);
      if (mode === "gitignore") found = mode;
    }
    return found ?? "unclassified";
  };
  const output = {};
  for (const rel of unique) {
    output[rel] = resolve(rel);
    const full = path.join(tree, rel);
    if (fs.lstatSync(full, { throwIfNoEntry: false })?.isDirectory())
      for (const child of fs.readdirSync(full, { withFileTypes: true }))
        if (child.name !== ".git") output[`${rel}/${child.name}`] = resolve(`${rel}/${child.name}`);
  }
  return output;
}

export function inspectUnknownLocalPaths(worktrees, registry = LOCAL_REGISTRY) {
  const known = new Map();
  for (const rule of registry.rules) {
    const paths = rule.kind === "files" ? rule.entries.map((entry) => entry.path) : [rule.path];
    for (const rel of paths) known.set(rel, rule);
  }
  const findings = [];
  const main = worktrees.find((tree) => tree.branch === "main");
  if (!main) return findings;
  for (const tree of worktrees.filter((tree) => fs.existsSync(path.join(tree.path, ".git")))) {
    const directories = [...known.keys()].flatMap((rel) => {
      const stat = fs.lstatSync(path.join(tree.path, rel), { throwIfNoEntry: false });
      return stat?.isDirectory()
        ? [
            rel,
            ...fs
              .readdirSync(path.join(tree.path, rel), { withFileTypes: true })
              .filter((child) => child.name !== ".git")
              .map((child) => `${rel}/${child.name}`),
          ]
        : [rel];
    });
    const modes = classifyLocalIgnores(tree.path, directories);
    for (const [rel, rule] of known) {
      const stat = fs.lstatSync(path.join(tree.path, rel), { throwIfNoEntry: false });
      if (!stat) continue;
      const mode = modes[rel];
      const id = rule.id;
      if (mode === "unclassified")
        findings.push(`${tree.branch}:${rel} (unclassified; unit ${id})`);
      const expected = rule.ignore === "tracked" ? "tracked" : "gitignore";
      if (mode !== "unclassified" && mode !== expected)
        findings.push(
          `${tree.branch}:${rel} (policy drift: expected ${expected}, got ${mode}; unit ${id})`,
        );
      if (stat.isDirectory()) {
        for (const key of directories.filter((p) => p !== rel && p.startsWith(`${rel}/`))) {
          const childMode = modes[key];
          if (childMode !== mode)
            findings.push(
              `${tree.branch}:${key} (${childMode}; add explicit path or ignore policy)`,
            );
        }
      }
    }
  }
  for (const tree of worktrees) {
    for (const top of fs.readdirSync(tree.path, { withFileTypes: true })) {
      if (!top.isDirectory() || !["references", "docs"].includes(top.name)) continue;
      if (top.name === "references") {
        for (const child of fs.readdirSync(path.join(tree.path, top.name), {
          withFileTypes: true,
        })) {
          if (!child.isDirectory()) continue;
          const rel = `${top.name}/${child.name}`;
          if (known.has(rel)) continue;
          findings.push(`${tree.branch}:${rel} (unclassified reference project)`);
        }
      }
      if (top.name === "docs" && fs.existsSync(path.join(tree.path, "docs", "参考")))
        findings.push(`${tree.branch}:docs/参考 (legacy reference root)`);
    }
  }
  return findings;
}

export function main(argv = process.argv.slice(2)) {
  const options = { check: false, only: null, help: false, audit: false };
  for (let i = 0; i < argv.length; i++) {
    const arg = argv[i];
    if (arg === "--check") options.check = true;
    else if (arg === "--audit") options.audit = true;
    else if (arg === "--only") options.only = argv[++i]?.split(/[,\s]+/);
    else if (arg === "--help" || arg === "-h") options.help = true;
    else throw new Error(`unknown argument: ${arg}`);
  }
  validateRegistry(LOCAL_REGISTRY);
  if (options.help) {
    console.log(
      "usage: node ./scripts/local-worktrees-sync.mjs [--check] [--audit] [--only <id,...>]",
    );
    return 0;
  }
  if (options.only?.some((id) => !id)) throw new Error("--only requires at least one unit id");
  task("enumerate worktrees");
  const worktrees = getWorktrees(root);
  if (worktrees.length <= 1) {
    console.log(`[local-worktrees] 只有 ${worktrees.length} 棵工作树，跳过`);
    return 0;
  }
  if (options.audit) {
    task("audit local paths");
    const findings = inspectUnknownLocalPaths(worktrees);
    for (const finding of findings) console.log(`[local-worktrees] REVIEW ${finding}`);
    if (!findings.length)
      console.log(
        "[local-worktrees] no unclassified top-level roots: confirm unit policy before claiming repo-wide closure",
      );
    return findings.length ? 1 : 0;
  }
  if (!options.only)
    for (const tree of worktrees) {
      for (const pathName of ["references", "docs"]) {
        if (!fs.existsSync(path.join(tree.path, pathName, "参考"))) continue;
        const p = `${pathName}/参考`;
        if (classifyIgnore(tree.path, p) !== "gitignore")
          throw new Error(`reference migration path is not ignored: ${tree.branch}:${p}`);
      }
    }
  task("snapshot local roots");
  const snapshotForRun = allowedSnapshot(
    LOCAL_REGISTRY,
    worktrees.filter(
      (tree) =>
        !options.only ||
        LOCAL_REGISTRY.rules.some(
          (rule) =>
            rule.kind === "directory" &&
            options.only.includes(rule.id) &&
            fs.existsSync(path.join(tree.path, rule.path)) &&
            !rule.id.startsWith("inv-"),
        ),
    ),
  );
  const digests = createDigestCache();
  task("classify and plan");
  const plan = planLocalAlignment(
    LOCAL_REGISTRY,
    worktrees,
    { digestCache: digests },
    { ...options, allWorktrees: snapshotForRun.length ? snapshotForRun : undefined },
  );
  if (argv.includes("--check")) {
    for (const unit of LOCAL_REGISTRY.rules) {
      if (unit.kind !== "directory" || !selectedUnit(unit.id)) continue;
      const scope =
        unit.presence === "all" ? worktrees : worktrees.filter((tree) => tree.branch === "main");
      const names = new Set(
        scope.flatMap((tree) => {
          const base = path.join(tree.path, unit.path);
          return fs.existsSync(base) ? [...snapshot(base).keys()] : [];
        }),
      );
      for (const rel of names) {
        if (unit.id === "memory" && !/^\d{4}-\d{2}-\d{2}\.md$/.test(rel)) {
          console.error(`[local-worktrees] REVIEW unregistered memory entry: ${unit.path}/${rel}`);
          return 1;
        }
      }
    }
  }
  function selectedUnit(id) {
    return !options.only || options.only.includes(id);
  }
  for (const area of plan.areas)
    console.log(
      `[local-worktrees] ${area.id} (${area.policy}${area.eolOnly ? ", tracked EOL only" : ""}): ${area.branches.join("/")}`,
    );
  for (const { id } of plan.exclusions)
    console.log(`[local-worktrees] excluded ${id}: local session state`);
  for (const c of plan.conflicts)
    console.error(
      `[local-worktrees] CONFLICT ${c.reason}: ${c.path} (${c.branches.join("/")}; ${c.ids.join(",")})`,
    );
  for (const a of plan.actions)
    console.log(`[local-worktrees] ${a.reason}: ${a.path} → ${a.branch}`);
  if (options.check || plan.conflicts.length) {
    if (!plan.actions.length && !plan.conflicts.length)
      console.log("[local-worktrees] all selected units aligned");
    return plan.actions.length || plan.conflicts.length ? 1 : 0;
  }
  // Preflight all paths and all targets before writing anything; no deletion branch.
  // Preflight every selected plan item before touching the filesystem.
  const checked = new Set();
  for (const action of plan.actions) {
    const key = action.branch + ":" + action.to;
    const parentKey = action.branch + ":" + path.resolve(action.to);
    if (checked.has(key) && action.reason === "relocate")
      throw new Error(`relocation target already planned: ${action.to}`);
    if (
      action.reason !== "relocate" &&
      action.from === null &&
      [...checked].some((item) => item.startsWith(parentKey + path.sep))
    )
      continue;
    checked.add(key);
    const root = worktrees.find((w) => w.branch === action.branch).path;
    if (path.relative(root, action.to).startsWith(".."))
      throw new Error(`target outside its worktree: ${action.to}`);
    if (action.from === null && fs.lstatSync(action.to, { throwIfNoEntry: false })?.isFile())
      throw new Error(`cannot create directory at ${action.to}`);
    if (action.from && fs.lstatSync(action.to, { throwIfNoEntry: false })?.isDirectory())
      throw new Error(`directory blocks file target ${action.to}`);
  }
  const relocations = plan.actions.filter((action) => action.reason === "relocate");
  for (const action of relocations) {
    const treeRoot = worktrees.find((w) => w.branch === action.branch).path;
    const from = path.relative(treeRoot, action.from);
    const to = path.relative(treeRoot, action.to);
    if (from !== path.join("docs", "参考", "ghostty") || to !== path.join("references", "ghostty"))
      throw new Error("unexpected reference relocation");
    if (
      fs.lstatSync(path.resolve(treeRoot, from), { throwIfNoEntry: false })?.isSymbolicLink() ||
      fs.lstatSync(path.resolve(treeRoot, to), { throwIfNoEntry: false })
    )
      throw new Error("reference relocation destination/source is occupied or linked");
    if (
      !fs.existsSync(path.join(treeRoot, ".git")) &&
      (classifyIgnore(treeRoot, "references/ghostty") !== "gitignore" ||
        classifyIgnore(treeRoot, "references/参考") !== "gitignore")
    )
      throw new Error("reference relocation must stay ignored");
    fs.mkdirSync(path.dirname(action.to), { recursive: true });
    fs.renameSync(action.from, action.to);
  }
  const oldDir = [...new Set(relocations.map((action) => path.dirname(action.from)))];
  for (const old of oldDir) {
    if (path.basename(old) === "参考" && fs.readdirSync(old).length === 0) fs.rmdirSync(old);
  }
  let materialized = 0;
  const checkedDigests = createDigestCache();
  try {
    if (plan.actions.some((action) => action.id === "reference-bklit")) {
      const shared = LOCAL_REGISTRY.rules.find((rule) => rule.id === "reference-bklit");
      const source = worktrees.find((tree) => tree.branch === "main");
      if (!source) throw new Error("reference-bklit requires the main worktree");
      const sharedDir = path.join(source.path, shared.path);
      for (const tree of worktrees.filter((item) => item.branch !== "main")) {
        const target = path.join(tree.path, shared.path);
        // No staging or overwrite: protect both the shared project and the
        // top-level reference root from unrelated local material.
        verifyReferenceTree(sharedDir, target, { allowMissing: true, digestCache: checkedDigests });
        materialize(sharedDir, target);
        verifyReferenceTree(sharedDir, target, { digestCache: checkedDigests });
        materialized++;
      }
    }
  } finally {
    checkedDigests.flush();
  }
  const remaining = plan.actions.filter(
    (action) =>
      action.reason !== "relocate" && action.reason !== "eol" && action.id !== "reference-bklit",
  );
  for (const action of plan.actions.filter((action) => action.reason === "eol")) {
    const mine = fs.readFileSync(action.to);
    const fixed = Buffer.from(mine.toString("utf8").replace(/\r\n/g, "\n"));
    if (!same(fixed, fs.readFileSync(action.from)))
      throw new Error(`refusing non-EOL overwrite: ${action.path}`);
    fs.writeFileSync(action.to, fixed);
  }
  for (const [i, action] of remaining.entries()) {
    for (const earlier of remaining.slice(0, i)) {
      if (earlier.to === action.to && earlier.reason !== action.reason)
        throw new Error(`overlap in planned targets: ${action.to}`);
    }
    if (action.from === null) {
      const stat = fs.lstatSync(action.to, { throwIfNoEntry: false });
      if (stat && !stat.isDirectory()) throw new Error(`cannot create directory at ${action.to}`);
    }
  }
  let dirs = 0,
    files = 0;
  for (const action of remaining) {
    if (action.from === null) {
      fs.mkdirSync(action.to, { recursive: true });
      dirs++;
    } else {
      if (
        path
          .relative(worktrees.find((w) => w.branch === action.branch).path, action.to)
          .startsWith("..")
      )
        throw new Error("target outside its worktree");
      if (fs.lstatSync(action.to, { throwIfNoEntry: false })?.isDirectory())
        throw new Error(`directory blocks target file ${action.to}`);
      fs.mkdirSync(path.dirname(action.to), { recursive: true });
      fs.copyFileSync(action.from, action.to);
      files++;
    }
    // Compare the written bytes after a second read, so equal mtimes cannot hide disagreement.
    if (action.from) {
      const mine = fs.readFileSync(action.to);
      const candidate = fs.readFileSync(action.from);
      if (action.reason === "eol" ? !same(mine, candidate) : !mine.equals(candidate)) {
        throw new Error(`write verification failed: ${action.to}`);
      }
    }
  }
  digests.flush();
  const after = planLocalAlignment(
    LOCAL_REGISTRY,
    worktrees,
    { digestCache: digests },
    { ...options, allWorktrees: allowedSnapshot(LOCAL_REGISTRY, worktrees) },
  );
  if (after.actions.length || after.conflicts.length) {
    throw new Error(
      `alignment did not converge (${after.actions.length} pending, ${after.conflicts.length} conflict)`,
    );
  }
  console.log(
    `[local-worktrees] OK (${dirs} directories, ${files} files, ${materialized} reference copies updated)`,
  );
  return 0;
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  try {
    process.exitCode = main();
  } catch (error) {
    console.error(`[local-worktrees] ${error.message}`);
    process.exitCode = 1;
  }
}
