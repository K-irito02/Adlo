/**
 * 发布构建的自动性能遥测通道设置（纯函数，便于守卫测试直接调用）。
 *
 * 正式发布强制两项都为 `"0"`（覆盖外部误设环境变量）；仅 `--local` 本地测试包
 * 允许能力并默认自动开启：`VITE_ADL_PERF_TELEMETRY_ALLOWED=1` 允许能力，
 * `VITE_ADL_PERF_TELEMETRY_DEFAULT=1` 让应用每次启动自动采样（无需启动参数）。
 */
export const PERF_TELEMETRY_BUILD_ENV = "VITE_ADL_PERF_TELEMETRY_ALLOWED";
export const PERF_TELEMETRY_DEFAULT_ENV = "VITE_ADL_PERF_TELEMETRY_DEFAULT";

export function applyPerfTelemetryBuildEnv(env, local) {
  env[PERF_TELEMETRY_BUILD_ENV] = local ? "1" : "0";
  env[PERF_TELEMETRY_DEFAULT_ENV] = local ? "1" : "0";
  return env;
}
