import type { IpcResult } from '@adlo/kernel';
import type { TerminalRenderFrame } from './terminal-protocol';

export interface PtyMouseInput {
  sessionId: string;
  action: 'press' | 'release' | 'motion';
  button?:
    | 'left'
    | 'right'
    | 'middle'
    | 'four'
    | 'five'
    | 'six'
    | 'seven'
    | 'eight'
    | 'nine'
    | 'ten'
    | 'eleven';
  mods?: string[] | number;
  x: number;
  y: number;
  geometry?: {
    screenWidth: number;
    screenHeight: number;
    cellWidth: number;
    cellHeight: number;
    paddingTop?: number;
    paddingBottom?: number;
    paddingLeft?: number;
    paddingRight?: number;
  };
}

export interface PtyScrollRequest {
  sessionId: string;
  action: 'top' | 'bottom' | 'delta' | 'row';
  delta?: number;
  row?: number;
}

export interface PtySearchRequest {
  sessionId: string;
  action: 'set' | 'next' | 'prev' | 'clear';
  query?: string;
}

export interface PtyThemeInput {
  foreground?: [number, number, number];
  background?: [number, number, number];
  cursor?: [number, number, number];
  palette?: [number, number, number][];
}

export interface PtyKeyInput {
  sessionId: string;
  key: string | number;
  action?: 'press' | 'release' | 'repeat';
  mods?: string[] | number;
  text?: string;
  unshiftedCodepoint?: number;
  composing?: boolean;
  win32?: {
    virtualKey: number;
    scanCode: number;
    extended?: boolean;
    hasUnicodeChar?: boolean;
    unicodeChar?: number;
  };
}

interface PtySearchPoint {
  x: number;
  y: number;
}

export interface PtySearchMatch {
  start: PtySearchPoint;
  end: PtySearchPoint;
}

type TerminalMouseShape =
  | 'default'
  | 'context-menu'
  | 'help'
  | 'pointer'
  | 'progress'
  | 'wait'
  | 'cell'
  | 'crosshair'
  | 'text'
  | 'vertical-text'
  | 'alias'
  | 'copy'
  | 'move'
  | 'no-drop'
  | 'not-allowed'
  | 'grab'
  | 'grabbing'
  | 'all-scroll'
  | 'col-resize'
  | 'row-resize'
  | 'n-resize'
  | 'e-resize'
  | 's-resize'
  | 'w-resize'
  | 'ne-resize'
  | 'nw-resize'
  | 'se-resize'
  | 'sw-resize'
  | 'ew-resize'
  | 'ns-resize'
  | 'nesw-resize'
  | 'nwse-resize'
  | 'zoom-in'
  | 'zoom-out';

export type PtyControlEvent =
  | { kind: 'pwd'; sessionId: string; cwd: string }
  | {
      kind: 'mouseShape';
      sessionId: string;
      shape: TerminalMouseShape;
    }
  | {
      kind: 'scrollbar';
      sessionId: string;
      total: number;
      offset: number;
      len: number;
      mouseTracking: boolean;
    }
  | {
      kind: 'search';
      sessionId: string;
      query: string;
      total: number;
      index: number | null;
      selected: PtySearchMatch | null;
      matches?: PtySearchMatch[];
    }
  | {
      kind: 'image';
      sessionId: string;
      imageId: number;
      generation: number;
      width: number;
      height: number;
      format: number;
      pixels: Uint8Array;
    };

export interface PtySessionInfo {
  sessionId: string;
  shell: string;
  cwd: string;
  cols: number;
  rows: number;
  status: 'Running' | 'Terminated';
}

export interface PtyOutputEvent {
  sessionId: string;
  /** 会话已终止（EOF/退出/被杀） */
  terminated?: boolean;
}

/**
 * PTY (伪终端) 会话管理桥接能力
 * 用于: 创建 PTY 会话、发送输入/按键/鼠标/粘贴/搜索/主题/可见性控制、调整大小、结束会话、列出会话与订阅帧/事件
 * 桌面与浏览器模式都经共享 `/pty` WebSocket 连接 `adl-server` 终端引擎；
 * 浏览器模式无可用 adl-server 时返回明确的不可用错误（不提供本地假终端）。
 */
export interface PtyBridge {
  /**
   * 创建新的 PTY 会话
   * @param input 终端配置对象：`shell`（`powershell`/`cmd`/`bash` profile 名称，缺省 `powershell`）、`cwd` 工作目录、`cols` 列数、`rows` 行数
   * @returns 新建会话的 ID
   * @command /pty WebSocket frame kind: "create"
   * @see tauri-bridge.ts → pty.create
   * @see mock-bridge.ts → pty.create
   * @see preview-bridge/index.ts → pty.create
   */
  create: (input: {
    shell?: string;
    cwd?: string;
    cols: number;
    rows: number;
  }) => Promise<IpcResult<{ sessionId: string }>>;
  /**
   * 向 PTY 会话发送输入
   * @param sessionId PTY 会话 ID
   * @param data 输入数据 (按键/命令)
   * @returns 是否成功发送
   * @command /pty WebSocket frame kind: "input"
   * @see tauri-bridge.ts → pty.input
   * @see mock-bridge.ts → pty.input
   * @see preview-bridge/index.ts → pty.input
   */
  input: (sessionId: string, data: string) => Promise<IpcResult<boolean>>;
  /**
   * 调整 PTY 会话的终端大小
   * @param sessionId PTY 会话 ID
   * @param cols 新的列数
   * @param rows 新的行数
   * @returns 是否成功调整
   * @command /pty WebSocket frame kind: "resize"
   * @see tauri-bridge.ts → pty.resize
   * @see mock-bridge.ts → pty.resize
   * @see preview-bridge/index.ts → pty.resize
   */
  resize: (
    sessionId: string,
    cols: number,
    rows: number,
    cellWidth?: number,
    cellHeight?: number,
  ) => Promise<IpcResult<boolean>>;
  /**
   * 结束 PTY 会话 (杀掉子进程)
   * @param sessionId PTY 会话 ID
   * @returns 是否成功结束
   * @command /pty WebSocket frame kind: "kill"
   * @see tauri-bridge.ts → pty.kill
   * @see mock-bridge.ts → pty.kill
   * @see preview-bridge/index.ts → pty.kill
   */
  kill: (sessionId: string) => Promise<IpcResult<boolean>>;
  /**
   * 列出当前活跃的 PTY 会话
   * @returns PTY 会话信息列表 (sessionId/shell/cwd/状态等)
   * @command 无独立命令（返回本客户端通过 /pty WebSocket 创建的会话列表）
   * @see tauri-bridge.ts → pty.list
   * @see mock-bridge.ts → pty.list
   * @see preview-bridge/index.ts → pty.list
   */
  list: () => Promise<IpcResult<PtySessionInfo[]>>;
  /** 发送按键事件（后端按终端当前模式编码后写入 PTY）。 */
  sendKey?: (input: PtyKeyInput) => void;
  /** 发送鼠标事件（按下/拖拽/释放/滚轮，后端按终端鼠标跟踪模式编码）。 */
  sendMouse?: (input: PtyMouseInput) => void;
  /** 发送焦点进入/离开事件。 */
  sendFocus?: (sessionId: string, gained: boolean) => void;
  /** 滚动回滚视口。 */
  scroll?: (request: PtyScrollRequest) => void;
  /** 终端内搜索（设置查询词/导航/清空）。 */
  search?: (request: PtySearchRequest) => void;
  /** 同步主题颜色到后端终端状态。 */
  setTheme?: (sessionId: string, theme: PtyThemeInput) => void;
  /** 粘贴文本（bracketed 由前端/终端模式决定）。 */
  paste?: (sessionId: string, text: string, bracketed?: boolean) => Promise<IpcResult<boolean>>;
  /** 上报会话可见性（隐藏时后端节流渲染帧）。 */
  setVisibility?: (sessionId: string, hidden: boolean) => void;
  /** 订阅后端渲染帧（二进制协议解码后的完整/差分帧）。 */
  subscribeFrames?: (listener: (frame: TerminalRenderFrame) => void) => () => void;
  /** 订阅引擎控制事件（pwd/滚动条/搜索回执/图片等）。 */
  subscribeEvents?: (listener: (event: PtyControlEvent) => void) => () => void;
}
