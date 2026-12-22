/// <reference types="vite/client" />

interface ImportMetaEnv {
  /** Set when the bundle runs inside the Tauri WebView (Vite Tauri plugin). */
  readonly TAURI_ENV_PLATFORM?: string;
  /**
   * 自动性能遥测能力开关（构建期写入）：正式发布构建强制 `"0"`，本地测试构建
   * `release:build:local` 强制 `"1"`；dev 模式由 `DEV` 允许能力。
   */
  readonly VITE_ADL_PERF_TELEMETRY_ALLOWED?: string;
  /**
   * 本地测试构建默认自动开启自动性能遥测（构建期写入）：仅本地测试构建强制 `"1"`，
   * 正式发布构建强制 `"0"`；dev 仍按运行期显式请求开启。
   */
  readonly VITE_ADL_PERF_TELEMETRY_DEFAULT?: string;
}

interface ImportMeta {
  readonly env: ImportMetaEnv;
}
