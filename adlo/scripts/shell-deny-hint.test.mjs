import assert from "node:assert/strict";
import test from "node:test";
import {
  findDenyHint,
  globToRegExp,
  hintFor,
  loadDenyPermissions,
} from "../../.opencode/plugins/shell-deny-hint/index.ts";
import plugin from "../../.opencode/plugins/shell-deny-hint/index.ts";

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
    hint: "grep tool（pattern + path/include，不要管道筛选）",
  });
  assert.equal(
    findDenyHint("Get-Content file.txt", permissions)?.hint,
    "read tool（直接传文件路径）",
  );
  assert.deepEqual(findDenyHint("Get-ChildItem adlo/docs -Recurse -Filter SPEC.md", permissions), {
    resource: "*Get-ChildItem*-Recurse*",
    hint: "glob tool or `git ls-files`（单层用 `Get-ChildItem -Name <dir>`）",
  });
  assert.deepEqual(findDenyHint("gci adlo -Recurse", permissions), {
    resource: "*gci*-Recurse*",
    hint: "glob tool or `git ls-files`（单层用 `Get-ChildItem -Name <dir>`）",
  });
  assert.deepEqual(findDenyHint('node -e "console.log(1)"', permissions), {
    resource: "*node -e*",
    hint: "read/grep tools or a temp script: write 到 $env:TEMP 后 `node <file>`",
  });
  assert.equal(findDenyHint("Get-ChildItem adlo -Depth 1", permissions), null);
  assert.equal(findDenyHint("node scripts/check.mjs", permissions), null);
  assert.match(hintFor("*Select-String*"), /grep tool（pattern/);
  assert.match(hintFor("*Get-ChildItem*-Recurse*"), /glob|git ls-files/);
  assert.match(hintFor("*node -e*"), /temp script/);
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
    /请改用 read tool（直接传文件路径）/,
  );
  assert.throws(
    () => before({ tool: "shell", input: { command: "Get-ChildItem adlo/docs -Recurse" } }),
    /请改用 glob tool/,
  );
  assert.throws(
    () => before({ tool: "shell", input: { command: 'node -e "console.log(1)"' } }),
    /请改用 read\/grep tools or a temp script/,
  );
  assert.doesNotThrow(() => before({ tool: "shell", input: { command: "node app.mjs" } }));
  assert.doesNotThrow(() => before({ tool: "read", input: { filePath: "x.txt" } }));
});
