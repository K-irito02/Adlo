import type { IpcResult } from '@adlo/kernel';

export type { IpcResult };

/**
 * 端侧离线翻译桥接能力。
 *
 * 翻译在宿主进程（adl-server）里跑真实模型，网页侧不参与推理：第三方页面普遍
 * 有 CSP，`unsafe-eval` 往往被禁，WASM 在上游页面里根本编译不了（实测 github.com
 * 即如此）。因此内容脚本只做 DOM 抽取/替换，推理都走这里。
 *
 * @command GET  /translate/status
 * @command POST /translate/install   (body { source, target })
 * @command POST /translate/run       (body { source, target, texts })
 * @command POST /translate/uninstall (body { source, target })
 * @see tauri-bridge/index.ts（...http 继承）
 * @see mock-bridge.ts → translate
 * @see preview-bridge/index.ts → translate
 */

/** 一个语言对的安装状态。 */
export interface TranslatePack {
  /** BCP-47 风格语言码，如 `en` / `zh-Hans`（不是简写 `zh`）。 */
  source: string;
  target: string;
  /** 人类可读名称，如「英语 → 简体中文」。 */
  displayName: string;
  /** 模型架构标识；目前只有 `base-memory`。 */
  architecture: string;
  /** 解压后总字节数（下载体积约为其 zstd 压缩后大小）。 */
  totalSize: number;
  /** 本机是否已完整安装。 */
  installed: boolean;
}

/** 下载进度快照；`null` 表示当前没有进行中的下载。 */
export interface TranslateProgress {
  done: number;
  total: number;
  current: string;
  /** 0–1；`total === 0` 时为 0。 */
  fraction: number;
}

/** `GET /translate/status` 的返回。 */
export interface TranslateStatus {
  packs: TranslatePack[];
  /** 引擎是否可用；`false` 表示宿主未初始化翻译能力。 */
  engineReady: boolean;
  progress: TranslateProgress | null;
}

export interface TranslateBridge {
  /**
   * 列出清单里的语言对与安装状态。
   * @command GET /translate/status
   */
  status: () => Promise<IpcResult<TranslateStatus>>;

  /**
   * 下载并校验某个语言对的模型。阻塞到完成为止（首次约 31.7 MB）。
   * 期间可轮询 `status` 读 `progress`。
   * @command POST /translate/install (body { source, target })
   */
  install: (
    source: string,
    target: string,
  ) => Promise<IpcResult<{ installed: boolean; alreadyInstalled: boolean }>>;

  /**
   * 批量翻译。返回与入参一一对应的译文；空串/纯空白原样返回空串。
   * @command POST /translate/run (body { source, target, texts })
   */
  run: (source: string, target: string, texts: string[]) => Promise<IpcResult<string[]>>;

  /**
   * 删除某个语言对的模型（先卸载引擎再删文件）。
   * @command POST /translate/uninstall (body { source, target })
   */
  uninstall: (source: string, target: string) => Promise<IpcResult<{ removed: boolean }>>;

  /**
   * 删除**该插件的全部翻译数据**（缓存目录里的所有语言对 + 源配置）。
   *
   * 插件卸载时由宿主调用：模型动辄几十 MB，卸载后留在磁盘上没有任何用处，
   * 且用户会合理地认为「卸载 = 数据也清掉」。
   *
   * @command POST /translate/purge (body { pluginId })
   */
  purgePluginData: (
    pluginId: string,
  ) => Promise<IpcResult<{ removedBytes: number; removedPacks: number }>>;
}
