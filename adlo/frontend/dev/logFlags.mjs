// 开发阶段日志 / 性能遥测 CLI 参数解析：`pnpm dev:tauri -- --log-level trace` 等。
//
// 与 Rust 侧保持同一套 flag → env 映射：
// - 带值日志 flag：`adl_logging::LogOverrides::from_cli_args`；
// - 布尔 `--perf-telemetry`：`adl_logging::perf_telemetry::apply_cli_args`。
// 使「启动脚本 → Tauri 应用 / ad-server」与「应用自身解析 argv」两条路径语义一致；
// 取值合法性由 Rust 侧统一校验（非法值打印告警并忽略），此处只做透传。

export const LOG_FLAG_ENV = {
  '--log-level': 'ADL_LOG_LEVEL',
  '--terminal-log-mode': 'ADL_TERMINAL_LOG_MODE',
  '--debug-log-mode': 'ADL_DEBUG_LOG_MODE',
  // 兼容简写：同时设置终端与调试两个模式。
  '--log-mode': 'ADL_CLI_LOG_MODE',
};

/** 布尔型本地测试 opt-in：不取值，等价于 `ADL_PERF_TELEMETRY=1`。 */
const PERF_TELEMETRY_FLAG = '--perf-telemetry';

/**
 * @param {string[]} argv 调用方切掉已消费前缀后的透传参数（`run-project-surface`
 *   用 `process.argv.slice(3)`（含 mode 位），`ad-server-launch` 用 `slice(2)`）
 * @param {(msg: string) => void} [warn]
 * @returns {{ env: Record<string,string>, restArgs: string[] }}
 *   - `env`：注入给子进程环境（shell 派生的 ad-server 会继承）——**唯一的传递通道**：
 *     `cargo tauri dev` 会把 `--` 之后的参数当作 cargo 参数（实测报
 *     `unexpected argument '--log-level'`），故不依赖 argv 透传。
 *   - `restArgs`：未消费的其余参数（原样转发给 Vite 等）
 *
 * 语义：重复 flag 取最后一次（与 Rust `from_cli_args` 一致）；裸 `--`
 * 分隔符直接跳过（pnpm/npm 透传时常见，不进入 restArgs）。
 */
export function parseLogFlags(argv, warn = console.warn) {
  const env = {};
  const restArgs = [];

  for (let i = 0; i < argv.length; i += 1) {
    const arg = argv[i];
    if (arg === '--') {
      continue;
    }
    if (arg === PERF_TELEMETRY_FLAG) {
      env.ADL_PERF_TELEMETRY = '1';
      continue;
    }
    const key = LOG_FLAG_ENV[arg];
    if (!key) {
      restArgs.push(arg);
      continue;
    }
    const value = argv[i + 1];
    if (value === undefined || value.startsWith('--')) {
      warn(`[adl-run] ignoring ${arg} with no value`);
      continue;
    }
    // 空串视同缺值（Closing L2）：否则 `ADL_LOG_LEVEL=''` 进 env，`??` 链看到
    // 非 null 会胜出并注入 `VITE_*`，而 Rust 侧判非法忽略 —— 两端分叉。
    // 注意空槽位仍要消费（`i += 1`），否则空串会掉进 restArgs 转发给 Vite。
    if (value === '') {
      warn(`[adl-run] ignoring ${arg} with no value`);
      i += 1;
      continue;
    }
    env[key] = value;
    i += 1;
  }

  return { env, restArgs };
}

/**
 * 浏览器（Vite）前端可读的调试日志模式：`import.meta.env` 只暴露 `VITE_` 前缀，
 * 故把 CLI/env 覆盖映射为 `VITE_ADL_DEBUG_LOG_MODE`。
 */
export function debugLogModeForVite(env) {
  return env.ADL_DEBUG_LOG_MODE ?? env.ADL_CLI_LOG_MODE;
}
