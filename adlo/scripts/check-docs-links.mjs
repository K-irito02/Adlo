/**
 * 文档索引链接守卫：`docs/**\/README.md`、`.agents/rules/**`、项目自建技能文档里的
 * 相对链接要能解析到真实存在的文件或目录。
 *
 * 动机：check-kb-counts 只覆盖 `docs/knowledge-base`；2026-12-15 retro 发现删除文档后
 * 规则 / 技能里残留的相对链接会漏过原门禁，因此把规则与项目自建技能文档纳入检查。
 * 第三方技能（gitignored）跳过。
 *
 * 只校验相对链接；带协议前缀（http/file 等）、锚点与绝对路径跳过。代码围栏与行内
 * 代码里的示例不当作链接；`#fragment` / `?query` 在解析前剥掉；路径做一次 URL 解码。
 */
import { existsSync, readFileSync, readdirSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { readThirdPartySkillNames } from "./third-party-skills.mjs";

const here = path.dirname(fileURLToPath(import.meta.url));
const repoRoot = path.resolve(here, "../..");
const docsRoot = path.join(repoRoot, "docs");

const LINK = /\]\(([^)\s]+)(?:\s+"[^"]*")?\)/g;
const SKIP = /^(?:[a-z][a-z0-9+.-]*:|#|\/|\\)/i;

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

function checkFile(file, problems, thirdPartySkills) {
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
      const rel = path.relative(repoRoot, resolved).replaceAll("\\", "/");
      const thirdPartySkill = /^\.agents\/skills\/([^/]+)\//.exec(rel)?.[1];
      const ignoredThirdParty = thirdPartySkill && thirdPartySkills.has(thirdPartySkill);
      if (!existsSync(resolved) || ignoredThirdParty) {
        problems.push(
          `${path.relative(repoRoot, file)}:${index + 1}  ->  ${target}` +
            (ignoredThirdParty
              ? "  (third-party skill is gitignored; absent in clean CI checkout)"
              : ""),
        );
      }
    }
  });
}

const problems = [];
const readmes = collectReadmes(docsRoot);
const ruleAndSkillDocs = collectRuleAndSkillDocs();
const thirdPartySkills = readThirdPartySkillNames();
for (const file of [...readmes, ...ruleAndSkillDocs]) {
  checkFile(file, problems, thirdPartySkills);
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
