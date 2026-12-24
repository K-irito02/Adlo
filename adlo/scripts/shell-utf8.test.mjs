import assert from "node:assert/strict";
import test from "node:test";
import plugin, {
  UTF8_PREFIX,
  applyUtf8ToShellEvent,
  wrapShellCommandForUtf8,
} from "../../.opencode/plugins/shell-utf8/index.ts";

test("wrapShellCommandForUtf8 prefixes Windows shell commands once", () => {
  const wrapped = wrapShellCommandForUtf8("pnpm --dir adlo run check:changed", "win32");
  assert.equal(wrapped, `${UTF8_PREFIX}pnpm --dir adlo run check:changed`);
  assert.equal(
    wrapShellCommandForUtf8(wrapped, "win32"),
    wrapped,
    "already wrapped stays idempotent",
  );
  assert.equal(wrapShellCommandForUtf8("echo hi", "linux"), "echo hi");
  assert.equal(wrapShellCommandForUtf8("", "win32"), "");
});

test("applyUtf8ToShellEvent mutates input/args commands but ignores non-shell tools", () => {
  const input = { command: "git status" };
  const event = { tool: "shell", input };
  applyUtf8ToShellEvent(event, "win32");
  assert.equal(input.command, `${UTF8_PREFIX}git status`);

  const args = { cmd: "pnpm test" };
  const bashEvent = { tool: "bash", args };
  applyUtf8ToShellEvent(bashEvent, "win32");
  assert.equal(args.cmd, `${UTF8_PREFIX}pnpm test`);

  const readEvent = { tool: "read", input: { filePath: "x" } };
  applyUtf8ToShellEvent(readEvent, "win32");
  assert.deepEqual(readEvent.input, { filePath: "x" });
});

test("plugin hooks execute.before and wraps shell commands", async () => {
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
  const input = { command: "pnpm run test" };
  before({ tool: "shell", input });
  assert.equal(input.command, `${UTF8_PREFIX}pnpm run test`);
});
