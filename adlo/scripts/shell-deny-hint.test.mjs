import assert from "node:assert/strict";
import path from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import {
  findDenyHint,
  findWorkdirHint,
  globToRegExp,
  hintFor,
  loadDenyPermissions,
  rewriteRootCargo,
  suggestReplacement,
} from "../../.opencode/plugins/shell-deny-hint/index.ts";
import plugin from "../../.opencode/plugins/shell-deny-hint/index.ts";

const REPO_ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..", "..");

test("globToRegExp matches project deny wildcards case-insensitively", () => {
  assert.equal(globToRegExp("*Select-String*").test("Get-Content x | select-string foo"), true);
  assert.equal(globToRegExp("*Select-String*").test("git status"), false);
  assert.equal(globToRegExp("*Out-File*").test("foo | Out-File -Path x"), true);
});

test("findDenyHint returns the matched rule and an actionable replacement", () => {
  const permissions = loadDenyPermissions([]);
  const hit = findDenyHint("Select-String -Path README.md -Pattern x", permissions);
  assert.deepEqual(hit, {
    resource: "*Select-String*",
    hint: 'grep tool（如 grep({ pattern: "foo", path: "adlo" })；不要管道筛选）',
  });
  assert.equal(
    findDenyHint("Get-Content file.txt", permissions)?.hint,
    'read tool（如 read({ filePath: "adlo/AGENTS.md", offset: 1, limit: 200 })）；日志尾部用 pnpm run log:tail -- --file <path> --tail <n>',
  );
  assert.deepEqual(findDenyHint("Get-ChildItem adlo/docs -Recurse -Filter SPEC.md", permissions), {
    resource: "*Get-ChildItem*-Recurse*",
    hint: 'glob tool（如 glob({ pattern: "**/*.ts", path: "adlo" })）或 `git ls-files`（单层用 `Get-ChildItem -Name <dir>`）',
  });
  assert.deepEqual(findDenyHint("gci adlo -Recurse", permissions), {
    resource: "*gci*-Recurse*",
    hint: 'glob tool（如 glob({ pattern: "**/*.ts", path: "adlo" })）或 `git ls-files`（单层用 `Get-ChildItem -Name <dir>`）',
  });
  assert.deepEqual(findDenyHint('node -e "console.log(1)"', permissions), {
    resource: "*node -e*",
    hint: "write 临时脚本到 $env:TEMP\\opencode\\<session-id>-probe.mjs 后 `node <file>`（write 工具创建，不使用内联 JS）",
  });
  assert.equal(findDenyHint("Get-ChildItem adlo -Depth 1", permissions), null);
  assert.equal(findDenyHint("node scripts/check.mjs", permissions), null);
  assert.match(hintFor("*Select-String*"), /grep tool（如 grep/);
  assert.match(hintFor("*Get-ChildItem*-Recurse*"), /glob|git ls-files/);
  assert.match(hintFor("*node -e*"), /临时脚本/);
});

test("findWorkdirHint catches root cargo and .git/ log redirects with deterministic fixes", () => {
  const rootCargo = findWorkdirHint("cargo test -p adl-pty", REPO_ROOT, REPO_ROOT);
  assert.equal(rootCargo?.kind, "cargo-workdir");
  assert.match(rootCargo.hint, /workdir 设为 adlo/);
  const chainedCargo = findWorkdirHint(
    "pnpm install && cargo clippy -p adl-pty",
    REPO_ROOT,
    REPO_ROOT,
  );
  assert.equal(chainedCargo?.kind, "cargo-workdir");
  assert.equal(
    findWorkdirHint("cargo test -p adl-pty", path.join(REPO_ROOT, "adlo"), REPO_ROOT),
    null,
  );
  assert.equal(
    findWorkdirHint("cargo test --manifest-path adlo/Cargo.toml", REPO_ROOT, REPO_ROOT),
    null,
  );
  assert.equal(findWorkdirHint("cd adlo; cargo test", REPO_ROOT, REPO_ROOT), null);
  assert.equal(findWorkdirHint("pnpm --dir adlo run cargo:test", REPO_ROOT, REPO_ROOT), null);
  const gitRedirect = findWorkdirHint(
    "pnpm --dir adlo run check:repo *> .git/check.log",
    REPO_ROOT,
    REPO_ROOT,
  );
  assert.equal(gitRedirect?.kind, "git-dir-redirect");
  assert.match(gitRedirect.hint, /\$env:TEMP/);
  assert.equal(
    findWorkdirHint(
      "pnpm --dir adlo run check:fast > $env:TEMP/check.log",
      REPO_ROOT,
      REPO_ROOT,
    ),
    null,
  );
});

test("suggestReplacement builds concrete tool calls for common denied commands", () => {
  assert.equal(
    suggestReplacement('Get-Content "adlo/Cargo.toml"'),
    'read({ filePath: "adlo/Cargo.toml" })',
  );
  assert.equal(
    suggestReplacement("Get-Content adlo/.adl-logs/app.log -Tail 30"),
    "pnpm --dir adlo run log:tail -- --file adlo/.adl-logs/app.log --tail 30",
  );
  assert.equal(
    suggestReplacement("Select-String -Path README.md -Pattern install"),
    'grep({ pattern: "install", path: "README.md" })',
  );
  assert.equal(
    suggestReplacement("Get-ChildItem adlo/docs -Recurse -Filter SPEC.md"),
    'glob({ pattern: "**/SPEC.md", path: "adlo/docs" })',
  );
  assert.match(suggestReplacement('node -e "console.log(1)"'), /\$env:TEMP\\opencode/);
  assert.equal(suggestReplacement("git status"), null);
});

test("rewriteRootCargo prepends the workspace manifest path for simple root cargo calls", () => {
  assert.equal(
    rewriteRootCargo("cargo test -p adl-pty", REPO_ROOT, REPO_ROOT),
    "cargo --manifest-path adlo/Cargo.toml test -p adl-pty",
  );
  assert.equal(
    rewriteRootCargo("cargo.exe clippy --workspace", REPO_ROOT, REPO_ROOT),
    "cargo.exe --manifest-path adlo/Cargo.toml clippy --workspace",
  );
  assert.equal(
    rewriteRootCargo("cargo test -p adl-pty", path.join(REPO_ROOT, "adlo"), REPO_ROOT),
    null,
  );
  assert.equal(rewriteRootCargo("pnpm install && cargo test", REPO_ROOT, REPO_ROOT), null);
  assert.equal(rewriteRootCargo("cargo --version", REPO_ROOT, REPO_ROOT), null);
});

test("plugin hooks execute.before and throws the hint for denied shell commands", async () => {
  let before;
  await plugin.setup({
    tool: {
      hook: async (name, callback) => {
        assert.equal(name, "execute.before");
        before = callback;
      },
    },
  });
  assert.equal(typeof before, "function");
  assert.throws(
    () => before({ tool: "shell", input: { command: "Get-Content x.txt" } }),
    /请改用 read tool（如 read/,
  );
  assert.throws(
    () => before({ tool: "shell", input: { command: "Get-Content x.txt" } }),
    /具体建议：read\(\{ filePath: "x.txt" \}\)/,
  );
  assert.throws(
    () => before({ tool: "shell", input: { command: "Get-ChildItem adlo/docs -Recurse" } }),
    /请改用 glob tool/,
  );
  assert.throws(
    () => before({ tool: "shell", input: { command: 'node -e "console.log(1)"' } }),
    /请改用 write 临时脚本到 \$env:TEMP/,
  );
  assert.doesNotThrow(() => before({ tool: "shell", input: { command: "node app.mjs" } }));
  assert.doesNotThrow(() => before({ tool: "read", input: { filePath: "x.txt" } }));
  const rootCargoEvent = {
    tool: "shell",
    input: { command: "cargo test -p adl-pty", workdir: REPO_ROOT },
  };
  assert.doesNotThrow(() => before(rootCargoEvent));
  assert.equal(
    rootCargoEvent.input.command,
    "cargo --manifest-path adlo/Cargo.toml test -p adl-pty",
  );
  assert.doesNotThrow(() =>
    before({
      tool: "shell",
      input: { command: "cargo test -p adl-pty", workdir: path.join(REPO_ROOT, "adlo") },
    }),
  );
  assert.throws(
    () =>
      before({
        tool: "shell",
        input: { command: "pnpm --dir adlo run check:repo *> .git/check.log", workdir: REPO_ROOT },
      }),
    /\$env:TEMP/,
  );
});
