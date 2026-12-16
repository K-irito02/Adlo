/**
 * 文档索引链接守卫：`docs/**\/README.md`、`.agents/rules/**`、项目自建技能文档里的
 * 相对链接要指向 git 已跟踪的路径（CI 干净检出可见）。
 *
 * 动机：check-kb-counts 只覆盖 `docs/knowledge-base`；2026-12-15 删除文档后规则 / 技能
 * 里残留的相对链接会漏过原门禁；2026-12-16 CI 又发现链接指向本地已装但 gitignored 的
 * 第三方技能文件，本地绿而远端红。因此改为按 `git ls-files` 校验目标。
 * 第三方技能（gitignored）文档本身跳过扫描。
 *
 * 只校验相对链接；带协议前缀（http/file 等）、锚点与绝对路径跳过。代码围栏与行内
 * 代码里的示例不当作链接；`#fragment` / `?query` 在解析前剥掉；路径做一次 URL 解码。
 */
import { execFileSync } from "node:child_process";
import { existsSync, readFileSync, readdirSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { readThirdPartySkillNames } from "./third-party-skills.mjs";

const here = path.dirname(fileURLToPath(import.meta.url));
const repoRoot = path.resolve(here, "../..");
const docsRoot = path.join(repoRoot, "docs");

const LINK = /\]\(([^)\s]+)(?:\s+"[^"]*")?\)/g;
const SKIP = /^(?:[a-z][a-z0-9+.-]*:|#|\/|\\)/i;

/** 已跟踪文件 → 文件与全部父目录集合（含 `.`），用于 O(1) 校验链接目标。 */
export function buildTrackedTargetIndex(files) {
  const targets = new Set(["."]);
  for (const raw of files) {
    const file = String(raw).replaceAll("\\", "/").replace(/^\.\//, "");
    if (!file) continue;
    targets.add(file);
    let dir = path.posix.dirname(file);
    while (dir && dir !== ".") {
      targets.add(dir);
      dir = path.posix.dirname(dir);
    }
  }
  return targets;
}

function collectReadmes(dir) {
  const out = [];
  if (!existsSync(dir)) {
    return out;
  }
  for (const entry of readdirSync(dir, { withFileTypes: true })) {
    const full = path.join(dir, entry.name);
    if (entry.isDirectory()) {
      out.push(...collectReadmes(full));
    } else if (entry.name === "README.md") {
      out.push(full);
    }
  }
  return out;
}

function collectMarkdown(dir) {
  const out = [];
  if (!existsSync(dir)) {
    return out;
  }
  for (const entry of readdirSync(dir, { withFileTypes: true })) {
    if (entry.isSymbolicLink()) {
      continue;
    }
    const full = path.join(dir, entry.name);
    if (entry.isDirectory()) {
      out.push(...collectMarkdown(full));
    } else if (entry.name.endsWith(".md")) {
      out.push(full);
    }
  }
  return out;
}

function collectRuleAndSkillDocs() {
  const out = [...collectMarkdown(path.join(repoRoot, ".agents", "rules"))];
  const skillsRoot = path.join(repoRoot, ".agents", "skills");
  if (existsSync(skillsRoot)) {
    const thirdParty = readThirdPartySkillNames();
    for (const entry of readdirSync(skillsRoot, { withFileTypes: true })) {
      if (!entry.isDirectory() || entry.isSymbolicLink() || thirdParty.has(entry.name)) {
        continue;
      }
      out.push(...collectMarkdown(path.join(skillsRoot, entry.name)));
    }
  }
  return out;
}

function safeDecode(value) {
  try {
    return decodeURIComponent(value);
  } catch {
    return value;
  }
}

export function describeMissingTarget(rel, untrackedTargets) {
  return untrackedTargets.has(rel)
    ? `untracked; not tracked by git — stage it with: git add -- "${rel}" before check:changed`
    : "not tracked by git; absent in clean checkout";
}

function checkFile(file, problems, trackedTargets, untrackedTargets) {
  const lines = readFileSync(file, "utf8").split(/\r?\n/);
  let inFence = false;
  lines.forEach((line, index) => {
    if (/^\s*```/.test(line)) {
      inFence = !inFence;
      return;
    }
    if (inFence) {
      return;
    }
    const scanLine = line.replace(/`[^`]*`/g, "");
    for (const match of scanLine.matchAll(LINK)) {
      const target = match[1];
      if (SKIP.test(target)) {
        continue;
      }
      const clean = safeDecode(target.split("#")[0].split("?")[0]);
      if (!clean) {
        continue;
      }
      const resolved = path.resolve(path.dirname(file), clean);
      const rel = path.relative(repoRoot, resolved).replaceAll("\\", "/") || ".";
      if (!trackedTargets.has(rel)) {
        problems.push(
          `${path.relative(repoRoot, file)}:${index + 1}  ->  ${target}  (${describeMissingTarget(rel, untrackedTargets)})`,
        );
      }
    }
  });
}

function main() {
  const tracked = execFileSync("git", ["ls-files", "-z"], {
    cwd: repoRoot,
    encoding: "utf8",
    maxBuffer: 64 * 1024 * 1024,
  });
  const trackedFiles = new Set(
    tracked
      .split("\0")
      .filter(Boolean)
      .map((file) => file.replaceAll("\\", "/").replace(/^\.\//, "")),
  );
  const trackedTargets = buildTrackedTargetIndex(trackedFiles);
  const untracked = execFileSync("git", ["ls-files", "-z", "--others", "--exclude-standard"], {
    cwd: repoRoot,
    encoding: "utf8",
    maxBuffer: 64 * 1024 * 1024,
  });
  const untrackedTargets = buildTrackedTargetIndex(untracked.split("\0").filter(Boolean));
  const isTracked = (file) => trackedFiles.has(path.relative(repoRoot, file).replaceAll("\\", "/"));
  const problems = [];
  const readmes = collectReadmes(docsRoot).filter(isTracked);
  const ruleAndSkillDocs = collectRuleAndSkillDocs().filter(isTracked);
  for (const file of [...readmes, ...ruleAndSkillDocs]) {
    checkFile(file, problems, trackedTargets, untrackedTargets);
  }

  if (problems.length > 0) {
    console.error("[docs-links] 文档索引 / 规则技能文档存在失效链接：");
    for (const problem of problems) {
      console.error(`  ${problem}`);
    }
    process.exit(1);
  }
  console.log(
    `[docs-links] OK (${readmes.length} READMEs + ${ruleAndSkillDocs.length} rule/skill docs, links verified)`,
  );
}

const invoked = process.argv[1] ? path.resolve(process.argv[1]) : "";
if (invoked === fileURLToPath(import.meta.url)) {
  main();
}
