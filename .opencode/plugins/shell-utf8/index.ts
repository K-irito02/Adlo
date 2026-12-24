/**
 * OpenCode shell UTF-8 guard: OpenCode invokes a fresh `pwsh -NoProfile` per
 * shell tool call, so a "chcp once per session" rule is a no-op. This plugin
 * prefixes every Windows shell command with a one-line UTF-8 console setup so
 * child-process output (pnpm / vitest / git) decodes as UTF-8 in tool results.
 *
 * Mutates the command text when present; non-shell tools and empty/non-string commands pass through.
 */

export const UTF8_PREFIX =
  "chcp 65001 > $null; [Console]::OutputEncoding = [Text.UTF8Encoding]::new($false); $OutputEncoding = [Console]::OutputEncoding; ";

export function wrapShellCommandForUtf8(command, platform = process.platform) {
  if (
    platform !== "win32" ||
    typeof command !== "string" ||
    command.trim() === ""
  ) {
    return command;
  }
  if (command.includes("chcp 65001")) {
    return command;
  }
  return `${UTF8_PREFIX}${command}`;
}

export function applyUtf8ToShellEvent(event, platform = process.platform) {
  if (!event || (event.tool !== "shell" && event.tool !== "bash")) {
    return event;
  }
  const targets = [event.input, event.args].filter(
    (value, index, list) =>
      value && typeof value === "object" && list.indexOf(value) === index,
  );
  for (const input of targets) {
    if (typeof input.command === "string") {
      input.command = wrapShellCommandForUtf8(input.command, platform);
    } else if (typeof input.cmd === "string") {
      input.cmd = wrapShellCommandForUtf8(input.cmd, platform);
    }
  }
  return event;
}

export default {
  id: "shell-utf8",
  async setup(ctx) {
    if (typeof ctx?.tool?.hook !== "function") {
      return;
    }
    await ctx.tool.hook("execute.before", (event) => {
      applyUtf8ToShellEvent(event);
    });
  },
};
