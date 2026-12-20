/// <reference types="vite/client" />

interface ImportMetaEnv {
  /** Set when the bundle runs inside the Tauri WebView (Vite Tauri plugin). */
  readonly TAURI_ENV_PLATFORM?: string;
  /**
   * 自动性能遥测能力开关（构建期写入）：正式发布构建强制 `"0"`，本地测试构建
   * `release:build:local` 强制 `"1"`；dev 模式由 `DEV` 允许能力。前端仍默认关闭，
   * 需运行期显式 opt-in（`ADL_PERF_TELEMETRY=1` / `--perf-telemetry`）才启动。
   */
  readonly VITE_ADL_PERF_TELEMETRY_ALLOWED?: string;
}

interface ImportMeta {
  readonly env: ImportMetaEnv;
}
