/**
 * 插件面板「更多操作」里的公开链接。
 *
 * 只放可核验的地址：规范在仓库内（`docs/plugin-spec/README.md`），关于页复用「关于」组
 * 的仓库地址，避免两处硬编码漂移。
 */
import { ABOUT_URLS } from '@features/about/aboutContent';

/** APS 规范入口（仓库内的规范索引）。 */
export const PLUGIN_DEV_DOC_URL = `${ABOUT_URLS.repository}/blob/main/docs/plugin-spec/SPEC.md`;

/** 「关于插件系统」：复用仓库地址（与「关于」组同源）。 */
export const PLUGIN_SYSTEM_ABOUT_URL = ABOUT_URLS.repository;
