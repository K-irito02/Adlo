/**
 * shell 上报的当前目录（OSC 9;9）的规范化工具。
 *
 * 为什么需要它：重启后我们启动的是一个**新 shell 进程**，进程里没有旧进程的目录状态，
 * 因此 `cd` 的结果无法被继承，终端提示符的路径与历史结尾对不上。
 * 业界（Windows Terminal / VS Code）的解决办法是让 shell 每次打印提示符前，用
 * **OSC 9;9**（`ESC ] 9 ; 9 ; <目录> ST|BEL`）把当前目录报给终端，终端记住它，
 * 下次为该标签起 shell 时把起始目录设回去；当前实现由 libghostty-vt 解析并通过
 * `pwd` 控制事件上报。
 */

const WINDOWS_ABS_PATH = /^[a-zA-Z]:[\\/]/;

/**
 * MSYS / Git-Bash 路径转 Windows 路径：
 * `/e/AI-DIGITAL-LIFE/SourceWorkspace` → `E:\AI-DIGITAL-LIFE\SourceWorkspace`，`/e` → `E:\`。
 * 不匹配（例如 WSL 的 `/mnt/c/...`、或 `~`）时返回 `null`，表示无法转换。
 *
 * Git Bash 的 `$PWD` 是 MSYS 形式，在前端转换可以避免为每个提示符启动一次 `cygpath` 进程。
 */
export function msysPathToWindows(msysPath: string): string | null {
  const match = /^\/([a-zA-Z])(?:\/(.*))?$/.exec(msysPath);
  if (!match) {
    return null;
  }
  const drive = match[1].toUpperCase();
  const rest = (match[2] ?? '')
    .split('/')
    .filter((segment) => segment.length > 0)
    .join('\\');
  return rest ? `${drive}:\\${rest}` : `${drive}:\\`;
}

/**
 * 把 shell 上报的原始目录规范化为可用的 Windows 绝对路径。
 * 无法确认时返回 `null`（宁可不恢复，也不要把无效目录交给 spawn）。
 */
export function normalizeReportedCwd(raw: string, options: { msys: boolean }): string | null {
  const trimmed = raw.trim();
  if (!trimmed) {
    return null;
  }
  if (WINDOWS_ABS_PATH.test(trimmed)) {
    return trimmed;
  }
  return options.msys ? msysPathToWindows(trimmed) : null;
}
