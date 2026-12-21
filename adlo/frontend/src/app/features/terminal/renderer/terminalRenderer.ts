import { TerminalCanvas2dRenderer } from './terminalCanvas2dRenderer';
import { TerminalWebglRenderer } from './terminalWebglRenderer';
import type { TerminalRenderer } from './terminalRendererTypes';
import { recordTerminalRendererFallback } from '../terminalPerfCounters';

export interface TerminalRendererOptions {
  forceCanvas2d?: boolean;
  onContextLost?: () => void;
  /** 测试接缝：覆盖渲染器创建，便于断言 WebGL2/Canvas2D 双路径。 */
  createRenderer?: (host: HTMLElement) => TerminalRenderer;
}

export function createTerminalRenderer(
  host: HTMLElement,
  options: TerminalRendererOptions = {},
): TerminalRenderer {
  if (options.createRenderer) {
    return options.createRenderer(host);
  }
  if (!options.forceCanvas2d) {
    try {
      return new TerminalWebglRenderer(host, options.onContextLost);
    } catch {
      // WebGL2 不可用/初始化失败 → 降级 Canvas2D（计入遥测降级次数）
      recordTerminalRendererFallback();
    }
  }
  return new TerminalCanvas2dRenderer(host);
}

export type { TerminalRenderer };
