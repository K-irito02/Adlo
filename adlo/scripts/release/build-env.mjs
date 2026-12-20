/**
 * 发布构建的自动性能遥测通道设置（纯函数，便于守卫测试直接调用）。
 *
 * 正式发布强制 `"0"`（覆盖外部误设环境变量）；仅 `--local` 本地测试包允许 `"1"`，
 * 且运行期仍需显式 opt-in（`ADL_PERF_TELEMETRY=1` / `--perf-telemetry`）才会启动。
 */
export const PERF_TELEMETRY_BUILD_ENV = "VITE_ADL_PERF_TELEMETRY_ALLOWED";

export function applyPerfTelemetryBuildEnv(env, local) {
  env[PERF_TELEMETRY_BUILD_ENV] = local ? "1" : "0";
  return env;
}
