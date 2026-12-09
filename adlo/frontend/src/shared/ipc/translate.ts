import type { IpcResult } from '@adlo/kernel';

export type { IpcResult };

/**
 * 端侧离线翻译桥接能力。
 *
 * 翻译在宿主进程（adl-server）里跑真实模型，网页侧不参与推理：第三方页面普遍
 * 有 CSP，`unsafe-eval` 往往被禁，WASM 在上游页面里根本编译不了（实测 github.com
 * 即如此）。因此内容脚本只做 DOM 抽取/替换，推理都走这里。
 *
 * 网页侧只用得到状态查询与模型装卸；`POST /translate/run` 由内容脚本链路
 * （宿主 Rust 侧）直连，不经这里。
 *
 * @command GET  /translate/status
 * @command POST /translate/install   (body { source, target })
 * @command POST /translate/uninstall (body { source, target })
 * @see tauri-bridge/index.ts（...http 继承）
 * @see mock-bridge.ts → translate
 * @see preview-bridge/index.ts → translate
 */

/**
 * 一个语言对的安装状态。
 *
 * 字段随 `GET /translate/status` 原样返回；`displayName` / `architecture` 当前无
 * 前端读取点，保留是为了让 TS 类型与后端响应形状一致。
 */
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

/**
 * 下载进度快照；`null` 表示当前没有进行中的下载。
 *
 * 明细字段（`done` / `total` / `current` / `fraction`）当前无前端读取点，
 * 保留是为了让 TS 类型与后端响应形状一致。
 */
export interface TranslateProgress {
  done: number;
  total: number;
  current: string;
  /** 0–1；`total === 0` 时为 0。 */
  fraction: number;
}

/**
 * `GET /translate/status` 的返回。
 *
 * 首启向导读 `packs` 里的 `installed` / `totalSize`，并读顶层 `simdBackend`
 * 判断是否提示兼容模式；翻译面板经插件总线读 `progress` 判断「是否正在下载」。
 * `engineReady` 当前无消费方，保留是为了让 TS 类型与后端响应形状一致。
 */
export interface TranslateStatus {
  packs: TranslatePack[];
  /** 引擎是否可用；`false` 表示宿主未初始化翻译能力。 */
  engineReady: boolean;
  /**
   * 当前进程实际使用的 int8 GEMM 内核（如 `"avx2"` / `"i8mm+neon64"`）。
   *
   * `"scalar"` 表示该构建没有加速内核，或当前 CPU 缺少所需指令集（如旧 CPU 无
   * AVX2），引擎已自动退回纯 Rust 标量路径：翻译仍可用，但速度明显较慢。界面
   * 据此提示「兼容模式」。
   */
  simdBackend: string;
  progress: TranslateProgress | null;
}

export interface TranslateBridge {
  /**
   * 列出清单里的语言对与安装状态。
   * @command GET /translate/status
   */
  status: () => Promise<IpcResult<TranslateStatus>>;

  /**
   * 下载并校验某个语言对的模型。阻塞到完成为止。
   * 体积以 `status().packs[].totalSize` 为准（清单各文件解压后大小之和，约 50 MB），
   * 实际下载流量通常更小（模型文件经 zstd 压缩，压缩率随内容而变）。期间可轮询 `status` 读 `progress`。
   * @command POST /translate/install (body { source, target })
   */
  install: (
    source: string,
    target: string,
  ) => Promise<IpcResult<{ installed: boolean; alreadyInstalled: boolean }>>;

  /**
   * 删除某个语言对的模型（先卸载引擎再删文件）。
   * @command POST /translate/uninstall (body { source, target })
   */
  uninstall: (source: string, target: string) => Promise<IpcResult<{ removed: boolean }>>;
}
