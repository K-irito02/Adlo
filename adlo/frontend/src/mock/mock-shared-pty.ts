import type { PtyControlEvent, PtyOutputEvent } from "../shared/ipc/pty";

export const MAX_PTY_LISTENERS = 32;
export const ptyOutputListeners = new Set<(event: PtyOutputEvent) => void>();
export const ptyControlListeners = new Set<(event: PtyControlEvent) => void>();
export const activeMockPtySessions = new Map<string, { shell: string; inputBuffer: string }>();

export function emitPtyOutput(sessionId: string, data: string): void {
  const event: PtyOutputEvent = { sessionId, data };
  ptyOutputListeners.forEach((fn) => fn(event));
}

export function emitPtyControlEvent(event: PtyControlEvent): void {
  ptyControlListeners.forEach((fn) => fn(event));
}

export function buildMockEmptySearchEvent(
  sessionId: string,
  query = '',
): Extract<PtyControlEvent, { kind: 'search' }> {
  return {
    kind: 'search',
    sessionId,
    query,
    total: 0,
    index: null,
    selected: null,
    matches: [],
  };
}

export function getMockPrompt(shell: string): string {
  if (shell === "cmd") return "C:\\Users\\user>";
  if (shell === "bash") return "user@host:~$ ";
  return "PS C:\\Users\\user>";
}

/** 测试 mock 的按键文本回退：把简单 key 输入映射成终端文本。 */
export function mockKeyToInput(key: string, text?: string): string {
  if (text) {
    return text;
  }
  const lower = key.toLowerCase();
  if (lower === "enter") return "\r";
  if (lower === "backspace") return "\x7f";
  if (lower === "tab") return "\t";
  if (lower === "space") return " ";
  return key.length === 1 ? key : "";
}

export function executeMockCommand(cmd: string, shell: string): string | undefined {
  if (!cmd) return undefined;
  const parts = cmd.split(/\s+/);
  const command = parts[0].toLowerCase();
  const args = parts.slice(1);

  if (command === "echo") {
    return args.join(" ");
  }
  if (command === "dir" || command === "ls") {
    return `2026/05/19  10:00    <DIR>          .\r\n2026/05/19  10:00    <DIR>          ..\r\n2026/05/19  10:00             1024  README.md\r\n2026/05/19  10:00            24576  package.json\r\n2026/05/19  10:00              512  index.ts`;
  }
  if (command === "pwd" || command === "cd") {
    return undefined;
  }
  if (command === "date") {
    return new Date().toLocaleString("zh-CN");
  }
  if (command === "whoami") {
    return "user";
  }
  if (command === "help") {
    return `Available commands: echo, dir/ls, pwd, cd, date, whoami, help, cls/clear`;
  }
  return `'${command}' is not recognized as an internal or external command, operable program or batch file.`;
}