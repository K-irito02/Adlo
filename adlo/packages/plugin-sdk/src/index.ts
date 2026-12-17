/**
 * `@adlo/plugin-sdk` —— Adlo Plugin Spec (APS) 的插件侧 SDK。
 *
 * 只依赖标准 Web 平台类型，不引用 Adlo 应用代码；第三方宿主/插件按
 * `docs/plugin-spec/SPEC.md` 与本包即可接入。
 */

export {
  CAPABILITY_IDS,
  BUILTIN_TRANSLATE_PLUGIN_ID,
  PLUGIN_BUS_CAPABILITIES,
  PLUGIN_BUS_PLUGIN_ID_RESTRICTIONS,
  PLUGIN_BUS_VERSION,
  SUPPORTED_SPEC,
  isSafeRelativePath,
  requiredCapability,
  validateManifest,
} from "./manifest.ts";
export type {
  BusRequest,
  BusResponse,
  BusResult,
  CapabilityId,
  HostInfo,
  ManifestCapability,
  ManifestErrorCode,
  ManifestValidation,
  PluginManifest,
  PluginStatus,
} from "./manifest.ts";

export { PluginBusError, createPluginBusClient } from "./bus.ts";
export type { PluginBusClient, PluginBusClientOptions } from "./bus.ts";
