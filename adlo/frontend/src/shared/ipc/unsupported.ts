import type { MediaSessionBridge } from './mediaSession';

/**
 * 桌面壳独有域在不支持端（HTTP / Preview / Mock）共用的回落实现。
 *
 * 这类域的「不支持语义」只有一份：`supported: false` + 全部 no-op，消费端据此
 * 回落到 Web 标准能力（系统媒体卡片回落到 `navigator.mediaSession`）。此前
 * httpBridge 与 mock 各写一份字面量，`supported` 与 no-op 行为会各自漂移。
 */
export function createUnsupportedMediaSessionBridge(): MediaSessionBridge {
  return {
    supported: false,
    update: async () => undefined,
    clear: async () => undefined,
    onCommand: () => () => undefined,
  };
}
