/**
 * 根治理文档清单：三个门禁脚本与规则/技能表格共同读取此处。
 *
 * 动机（2026-12-04 retro）：同一份清单原本抄在 4 处——`check-deleted-crates.mjs` 的
 * `SCAN_FILES`、`review-snapshot.mjs` 的 `ROOT_DOC_FILES`、`frontend/scripts/check-changed.mjs`
 * 的文档变更正则，以及 `.agents/rules/project-overview.md` 与三个技能里的表格。
 * 移动一个根文档（例如 `FUTURE-ROADMAP.md` → `docs/roadmap/`）要改 8 个地方，
 * 少改一处就会留下失效链接或漏扫。
 *
 * 本文件只列**当前仓库根目录**的治理文档。想加/删根文档时改这里，
 * 三个门禁脚本会自动跟随；规则与技能里的表格改为指向本文件。
 *
 * 不在这里的：`LICENSE`（无扫描价值）、`package.json`（构建清单，由各自门禁处理）。
 */
export const ROOT_DOC_FILES = [
  "AGENTS.md",
  "CONTEXT.md",
  "CONTRIBUTING.md",
  "GLOSSARY.md",
  "README.md",
  "RELEASE-CHECKLIST.md",
  "RULES.md",
  "SECURITY.md",
  "SKILLS.md",
];

/** 实现工作区的同名治理文档（`adlo/` 侧，语义与根文档不同）。 */
export const ADLO_DOC_FILES = [
  "adlo/AGENTS.md",
  "adlo/README.md",
  "adlo/CONTRIBUTING.md",
  "adlo/public/project-design-standard.md",
  "adlo/public/project-design-standard.html",
];

/** 根文档 + 实现工作区文档：需要「删除术语」与「文档变更」两类判定时的完整集合。 */
export const GOVERNANCE_DOC_FILES = [...ROOT_DOC_FILES, ...ADLO_DOC_FILES];

/**
 * 匹配「仅文档变更」的正则源码（供 `new RegExp` 使用）。
 *
 * 覆盖：`docs/**`、三个技能/规则镜像目录下的任意文件，以及根文档与 `adlo/` 实现工作区
 * 文档（按完整路径精确匹配，不做前缀模糊，避免 `adlo/frontend/src/AGENTS.md` 误命中）。
 */
export const GOVERNANCE_DOC_PATTERN = `^(?:docs\\/.*|\\.agents\\/.*|\\.opencode\\/.*|\\.trae\\/.*|${[
  ...ROOT_DOC_FILES,
  ...ADLO_DOC_FILES,
]
  .map((file) => file.replace(/[.*+?^${}()|[\]\\]/g, "\\$&").replace(/\//g, "\\/"))
  .join("|")})$`;
