import type { TranslateBridge } from '../shared/ipc';

/**
 * 内存版翻译 mock（浏览器 mock 模式 / 预览模式在 ad-server 连不上时的回退）。
 *
 * 不做真实翻译：没有模型就没有推理，编一个假译文只会让人误以为功能可用。
 * 因此：
 *
 * - `status` 报告 `engineReady: false` 与空语言对清单——如实反映「这里没有引擎」；
 * - `install` / `uninstall` 同样回 `NOT_SUPPORTED`。
 *
 * 上层据此可以把「翻译不可用」呈现为可解释的状态，而不是静默失败或假装成功。
 */
export const mockTranslate: TranslateBridge = {
  status: async () => ({
    ok: true,
    data: { packs: [], engineReady: false, simdBackend: 'unavailable', progress: null },
  }),
  install: async (source: string, target: string) => ({
    ok: false,
    error: {
      code: 'NOT_SUPPORTED',
      message: `[mock] no on-device translation engine; cannot install the ${source} -> ${target} model`,
    },
  }),
  uninstall: async (source: string, target: string) => ({
    ok: false,
    error: {
      code: 'NOT_SUPPORTED',
      message: `[mock] no on-device translation engine; cannot uninstall the ${source} -> ${target} model`,
    },
  }),
};
