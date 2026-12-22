import { spawn } from "node:child_process";
import { existsSync } from "node:fs";
import path from "node:path";

const PROJECT_MARKER = ".codegraph";

/**
 * Resolve the directory containing `.codegraph/` from candidate starts (session
 * directory / worktree / cwd). Supports both running from the repo root (where
 * the index lives in `adlo/`) and from inside `adlo/`.
 */
export function findCodegraphProjectRoot(starts) {
  for (const start of starts) {
    if (!start) continue;
    let current = path.resolve(String(start));
    for (let depth = 0; depth < 4; depth += 1) {
      for (const candidate of [path.join(current, "adlo"), current]) {
        if (existsSync(path.join(candidate, PROJECT_MARKER))) {
          return candidate;
        }
      }
      const parent = path.dirname(current);
      if (parent === current) break;
      current = parent;
    }
  }
  return null;
}

export function normalizeMaxFiles(value) {
  const parsed = Number(value);
  if (!Number.isInteger(parsed)) return undefined;
  return Math.max(1, Math.min(20, parsed));
}

export function buildExploreArgs({ query, maxFiles }) {
  const args = ["explore"];
  const normalized = normalizeMaxFiles(maxFiles);
  if (normalized !== undefined) {
    args.push("--max-files", String(normalized));
  }
  args.push(String(query));
  return args;
}

export async function runCodegraphExplore({ query, maxFiles, projectPath, starts, signal }) {
  const text = String(query ?? "").trim();
  if (!text) {
    throw new Error("[codegraph-explore] query must be a non-empty string");
  }
  const roots = [];
  if (projectPath) roots.push(projectPath);
  roots.push(...(starts ?? []));
  const root = findCodegraphProjectRoot(roots);
  if (!root) {
    throw new Error(
      "[codegraph-explore] no .codegraph index found; run `pnpm --dir adlo run setup:worktree` in the worktree first",
    );
  }
  const args = buildExploreArgs({ query: text, maxFiles });
  return await new Promise((resolve, reject) => {
    const executable = process.platform === "win32" ? "cmd" : "codegraph";
    const executableArgs =
      process.platform === "win32" ? ["/d", "/s", "/c", "codegraph", ...args] : args;
    const child = spawn(executable, executableArgs, {
      cwd: root,
      windowsHide: true,
      stdio: ["ignore", "pipe", "pipe"],
      signal,
    });
    let stdout = "";
    let stderr = "";
    const appendLimited = (current, chunk) =>
      current.length >= 32 * 1024 * 1024 ? current : current + chunk.toString("utf8");
    child.stdout.on("data", (chunk) => {
      stdout = appendLimited(stdout, chunk);
    });
    child.stderr.on("data", (chunk) => {
      stderr = appendLimited(stderr, chunk);
    });
    child.on("error", (error) => reject(error));
    child.on("close", (code) => {
      if (code === 0) {
        resolve({ content: stdout.trim(), projectRoot: root });
        return;
      }
      reject(
        new Error(
          `[codegraph-explore] codegraph exited ${code}: ${(stderr || stdout).trim().slice(0, 2000)}`,
        ),
      );
    });
  });
}

export default {
  id: "codegraph-explore",
  async setup(ctx) {
    if (typeof ctx?.tool?.transform !== "function") {
      return;
    }
    const location = ctx.location;
    await ctx.tool.transform((editor) => {
      editor.add({
        name: "codegraph_explore",
        description:
          "PRIMARY TOOL — call FIRST for symbol/call-path/impact questions or before editing cross-file code. " +
          "Queries the local CodeGraph index and returns verbatim source + call paths + blast radius in ONE call " +
          "(Read-equivalent: do not re-open returned files or crawl them with grep/read). " +
          "Use precise symbol/file names; keep maxFiles at 3 for focused answers.",
        options: { codemode: false },
        input: {
          type: "object",
          properties: {
            query: {
              type: "string",
              description:
                "Symbol names, file names, or short code terms to explore; a natural-language question also works.",
            },
            maxFiles: {
              type: "integer",
              minimum: 1,
              maximum: 20,
              description: "Maximum number of files to return source from (keep 3 for focused answers).",
            },
            projectPath: {
              type: "string",
              description:
                "Optional absolute project path; defaults to the current session worktree (adlo/ index).",
            },
          },
          required: ["query"],
          additionalProperties: false,
        },
        async execute(input, context) {
          const result = await runCodegraphExplore({
            query: input.query,
            maxFiles: input.maxFiles,
            projectPath: input.projectPath,
            starts: [
              location?.directory,
              context?.worktree,
              context?.directory,
              process.cwd(),
            ],
            signal: context?.signal,
          });
          return {
            content: result.content,
            metadata: { projectRoot: result.projectRoot },
          };
        },
      });
    });
  },
};
