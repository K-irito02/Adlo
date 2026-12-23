import type { IpcResult } from '@adlo/kernel';
import type {
  PtyControlEvent,
  PtyKeyInput,
  PtyMouseInput,
  PtyOutputEvent,
  PtySearchMatch,
  PtySearchRequest,
  PtyScrollRequest,
  PtySessionInfo,
  PtyThemeInput,
} from './pty';
import { decodeImageFrame, decodeRenderFrame, type TerminalRenderFrame } from './terminal-protocol';

/**
 * Shared WebSocket PTY client — the single implementation that both the
 * browser preview (`preview-pty-bridge.ts`) and, after Task 10, the Tauri
 * desktop drive against the ad-server `GET /pty` WebSocket endpoint.
 *
 * Wire protocol (text JSON frames + binary frame/image frames mirroring
 * `crates/server/src/pty_ws.rs`; command/event kinds and fields are defined by
 * that dispatcher and `terminal-protocol.ts`): `create` / `input` /
 * `key` / `mouse` / `focus` / `paste` / `resize` / `theme` / `search` /
 * `searchNext` / `searchPrev` / `searchClear` / `selection` / `scroll` /
 * `visibility` / `reset` / `rekey` / `kill` / `ping` are sent
 * as `{kind, ...}` JSON; server replies with JSON control frames whose kinds
 * are defined by `pty_ws.rs` / `EngineEvent::to_json` (e.g. created,
 * terminated, error, pwd, title, bell, mouseShape, scrollbar, search, pong) and binary
 * render/image frames.
 *
 * ping/pong 由连接层处理（`handleMessage` 提前拦截），不进入业务分发。
 *
 * The client keeps a single socket, queues outbound frames while it is
 * (re)connecting, reconnects with exponential backoff, resolves `create` when
 * the matching `created` frame arrives, and fans binary render frames out to
 * `subscribeFrames` / image frames to `subscribeEvents`. Once connected the
 * socket is kept open for the lifetime of the client (until `close()`), so
 * PTY sessions survive the terminal panel being hidden/unsubscribed. `list`
 * reports the sessions created through this client (the protocol has no WS
 * list response; callers should not treat it as authoritative).
 */

export interface PtyWsClient {
  subscribePtyOutput(listener: (event: PtyOutputEvent) => void): () => void;
  pty: {
    create(input: {
      shell?: string;
      cwd?: string;
      cols: number;
      rows: number;
    }): Promise<IpcResult<{ sessionId: string }>>;
    input(sessionId: string, data: string): Promise<IpcResult<boolean>>;
    resize(
      sessionId: string,
      cols: number,
      rows: number,
      cellWidth?: number,
      cellHeight?: number,
    ): Promise<IpcResult<boolean>>;
    kill(sessionId: string): Promise<IpcResult<boolean>>;
    list(): Promise<IpcResult<PtySessionInfo[]>>;
    sendKey(input: PtyKeyInput): void;
    sendMouse(input: PtyMouseInput): void;
    sendFocus(sessionId: string, gained: boolean): void;
    scroll(request: PtyScrollRequest): void;
    search(request: PtySearchRequest): void;
    setTheme(sessionId: string, theme: PtyThemeInput): void;
    paste(sessionId: string, text: string, bracketed?: boolean): Promise<IpcResult<boolean>>;
    setVisibility(sessionId: string, hidden: boolean): void;
    subscribeFrames(listener: (frame: TerminalRenderFrame) => void): () => void;
    subscribeEvents(listener: (event: PtyControlEvent) => void): () => void;
  };
  /** Explicitly tear down the socket and any pending create. */
  close(): void;
}

export interface PtyWsClientOptions {
  /** Test seam: replaces the default `new WebSocket(url)` constructor. */
  wsFactory?: () => WebSocket;
  /** Initial reconnect delay; doubles until `maxReconnectDelayMs`. */
  reconnectDelayMs?: number;
  maxReconnectDelayMs?: number;
}

interface PtyWsDiagnosticsHook {
  onDecodeError(error: unknown): void;
  onWsError(): void;
  onReconnectScheduled(): void;
  onErrorFrame(message: string): void;
}

let diagnosticsHook: PtyWsDiagnosticsHook | null = null;

/** 供应用层遥测注册只读诊断钩子（shared 层不反向依赖 app）。 */
export function setPtyWsDiagnosticsHook(hook: PtyWsDiagnosticsHook | null): void {
  diagnosticsHook = hook;
}

/** Numeric WebSocket readyState constants (avoids depending on a global). */
const WS_CONNECTING = 0;
const WS_OPEN = 1;

/** create 超时毫秒数（测试绑定此常量，改值须同步改单测）。 */
export const CREATE_TIMEOUT_MS = 30_000;
/** 心跳超时阈值：超过该时长未收到 pong 才判定连接失效（60s，宽松阈值避免误杀活跃会话） */
const HEARTBEAT_TIMEOUT_MS = 60_000;

interface CreateResolver {
  input: { shell?: string; cwd?: string; cols: number; rows: number };
  resolve: (result: IpcResult<{ sessionId: string }>) => void;
  timer: ReturnType<typeof setTimeout>;
}

/** Convert an http(s) base URL into the `/pty` WebSocket URL used by the client. */
function toWsUrl(baseUrl: string): string {
  const base = baseUrl.trim().replace(/\/+$/, '');
  if (!base) {
    return '/pty';
  }
  return `${base.replace(/^http:/, 'ws:').replace(/^https:/, 'wss:')}/pty`;
}

function ptyError(message: string): IpcResult<never> {
  return { ok: false, error: { code: 'PTY_ERROR', message } };
}

export function createPtyWsClient(baseUrl = '', options: PtyWsClientOptions = {}): PtyWsClient {
  const { wsFactory, reconnectDelayMs = 1000, maxReconnectDelayMs = 30_000 } = options;
  const listeners = new Set<(event: PtyOutputEvent) => void>();
  const frameListeners = new Set<(frame: TerminalRenderFrame) => void>();
  const eventListeners = new Set<(event: PtyControlEvent) => void>();
  const knownSessions = new Map<string, PtySessionInfo>();

  let socket: WebSocket | null = null;
  let reconnectTimer: ReturnType<typeof setTimeout> | null = null;
  let reconnectDelay = reconnectDelayMs;
  let closed = false;
  /**
   * 待匹配的 create 请求队列（FIFO）。
   *
   * 服务端在单读循环里串行处理 create 并保序回复 `created`
   *（`crates/server/src/pty_ws.rs::handle_socket` 在请求间 `await`，
   * 无并发交错——这是当前服务端实现的（一）属性，不是协议保证；
   * 若服务端将来改为并发处理，此处必须改走请求 ID 精确匹配）。
   * 故按到达顺序依次匹配队首在当前实现下成立。
   *
   * 曾经的单槽位 `pendingCreate` 在重启恢复等多窗格并发激活时，
   * 后一次 create 会覆盖前一次的 resolver：只有最后一个窗格能拿到会话，
   * 其余窗格的 promise 永久挂起（连超时都因槽位被清空而失效），
   * 页面呈现"多窗格仅一格有提示符"（跟进 5/11 根因）。
   */
  const pendingCreates: CreateResolver[] = [];
  /** 并发 create 软上限：防编程错误无界堆积（正常场景个位数）。 */
  const MAX_PENDING_CREATES = 32;
  const outbox: string[] = [];
  /** 发件箱软上限：正常个位数；超限只告警（仍入队保证语义），防编程错误无界堆积。 */
  const MAX_OUTBOX_FRAMES = 64;
  let heartbeatTimer: ReturnType<typeof setInterval> | null = null;
  let lastPongTime = Date.now();

  function sendFrame(frame: unknown): void {
    if (closed) {
      return;
    }
    const text = JSON.stringify(frame);
    if (socket !== null && socket.readyState === WS_OPEN) {
      socket.send(text);
    } else {
      if (outbox.length >= MAX_OUTBOX_FRAMES) {
        console.warn(`[pty-ws] outbox overflow (${outbox.length} frames), still queueing`);
      }
      outbox.push(text);
    }
  }

  function startHeartbeat(): void {
    if (heartbeatTimer !== null) {
      clearInterval(heartbeatTimer);
    }
    lastPongTime = Date.now();
    // 连续漏检计数：睡眠唤醒/后台节流后首次 tick 可能出现超大 gap，
    // 但下一次 ping 通常已收到 pong（本地服务毫秒级响应），不会误杀会话。
    let consecutiveMisses = 0;
    heartbeatTimer = setInterval(() => {
      // 先无条件 ping：即使处于漏检状态也保持探测，确保 pong 能刷新 lastPongTime 自愈
      sendFrame({ kind: 'ping' });
      // 窗口隐藏时定时器被节流（interval 可能 1 次/分钟），据此判死会误杀会话
      if (document.hidden) {
        consecutiveMisses = 0;
        return;
      }
      const timeSinceLastPong = Date.now() - lastPongTime;
      if (timeSinceLastPong > HEARTBEAT_TIMEOUT_MS) {
        consecutiveMisses += 1;
        // 连续 2 次漏检才判定连接失效，规避瞬时抖动/后台节流误杀活跃会话
        if (consecutiveMisses >= 2) {
          console.warn(`PTY heartbeat: no pong for ${timeSinceLastPong}ms, reconnecting`);
          // 重连统一由 onclose 调度，避免双重新连计时器
          socket?.close();
        }
      } else {
        consecutiveMisses = 0;
      }
    }, 5000);
  }

  function stopHeartbeat(): void {
    if (heartbeatTimer !== null) {
      clearInterval(heartbeatTimer);
      heartbeatTimer = null;
    }
  }

  function flushOutbox(): void {
    if (socket === null || socket.readyState !== WS_OPEN) {
      return;
    }
    let frame = outbox.shift();
    while (frame !== undefined) {
      socket.send(frame);
      frame = outbox.shift();
    }
  }

  /** 取出队首并结算，返回被结算项（调用方用其 input 登记会话元信息，避免二次索引）。 */
  function resolveOldestCreate(
    result: IpcResult<{ sessionId: string }>,
  ): CreateResolver | undefined {
    const oldest = pendingCreates.shift();
    if (oldest === undefined) {
      return undefined;
    }
    clearTimeout(oldest.timer);
    oldest.resolve(result);
    return oldest;
  }

  function handleMessage(raw: string): void {
    let frame: {
      kind?: string;
      sessionId?: string;
      message?: string;
      cwd?: string;
      query?: string;
      total?: number;
      index?: number | null;
      selected?: { start: { x: number; y: number }; end: { x: number; y: number } } | null;
      matches?: PtySearchMatch[];
      offset?: number;
      len?: number;
      mouseTracking?: boolean;
      shape?: string;
    };
    try {
      const parsed: unknown = JSON.parse(raw);
      if (parsed === null || typeof parsed !== 'object' || Array.isArray(parsed)) {
        throw new TypeError('pty text frame must be a JSON object');
      }
      frame = parsed as typeof frame;
    } catch (error) {
      diagnosticsHook?.onDecodeError(error);
      return;
    }
    // 心跳 pong 响应：仅刷新最后 pong 时间
    if (frame.kind === 'pong') {
      lastPongTime = Date.now();
      return;
    }
    switch (frame.kind) {
      case 'created': {
        const sessionId = frame.sessionId ?? '';
        if (sessionId === '') {
          // 畸形帧：不结算任何排队请求（空 id 绑定会导致空白窗格），等其超时。
          console.warn('[pty-ws] created frame without sessionId, dropping');
          return;
        }
        // 结算即取回被结算项，用其输入参数登记会话元信息（一次索引，无双访）；
        // 空队列返回 undefined 即无主丢弃（防幽灵会话进 knownSessions）。
        // resolve 只排队微任务，同步的 set 在回调之前执行，无撕裂。
        const settled = resolveOldestCreate({ ok: true, data: { sessionId } });
        if (settled === undefined) {
          return;
        }
        const input = settled.input;
        knownSessions.set(sessionId, {
          sessionId,
          shell: input?.shell ?? '',
          cwd: input?.cwd ?? '',
          cols: input?.cols ?? 80,
          rows: input?.rows ?? 24,
          status: 'Running',
        });
        return;
      }
      case 'pwd': {
        if (frame.sessionId !== undefined && typeof frame.cwd === 'string') {
          const event: PtyControlEvent = {
            kind: 'pwd',
            sessionId: frame.sessionId,
            cwd: frame.cwd,
          };
          eventListeners.forEach((fn) => fn(event));
        }
        return;
      }
      case 'mouseShape': {
        if (
          frame.sessionId !== undefined &&
          typeof frame.shape === 'string' &&
          frame.shape !== ''
        ) {
          const event: PtyControlEvent = {
            kind: 'mouseShape',
            sessionId: frame.sessionId,
            shape: frame.shape as Extract<PtyControlEvent, { kind: 'mouseShape' }>['shape'],
          };
          eventListeners.forEach((fn) => fn(event));
        }
        return;
      }
      case 'scrollbar': {
        if (frame.sessionId !== undefined) {
          const event: PtyControlEvent = {
            kind: 'scrollbar',
            sessionId: frame.sessionId,
            total: typeof frame.total === 'number' ? frame.total : 0,
            offset: typeof frame.offset === 'number' ? frame.offset : 0,
            len: typeof frame.len === 'number' ? frame.len : 0,
            mouseTracking: frame.mouseTracking === true,
          };
          eventListeners.forEach((fn) => fn(event));
        }
        return;
      }
      case 'search': {
        if (frame.sessionId !== undefined) {
          const event: PtyControlEvent = {
            kind: 'search',
            sessionId: frame.sessionId,
            query: typeof frame.query === 'string' ? frame.query : '',
            total: typeof frame.total === 'number' ? frame.total : 0,
            index: typeof frame.index === 'number' ? frame.index : null,
            selected: frame.selected ?? null,
            matches: Array.isArray(frame.matches) ? frame.matches : [],
          };
          eventListeners.forEach((fn) => fn(event));
        }
        return;
      }
      case 'terminated': {
        const sessionId = frame.sessionId ?? '';
        if (sessionId !== '') {
          knownSessions.delete(sessionId);
          listeners.forEach((fn) => fn({ sessionId, terminated: true }));
        }
        return;
      }
      case 'error': {
        const message = frame.message ?? 'PTY server error';
        diagnosticsHook?.onErrorFrame(message);
        // 带 sessionId 的错误来自 input/resize/kill 等点对点操作（服务端发错必带 sid，
        // 见 dispatch_frame），与排队中的 create 无关：只记录，不归因。
        // 空串 sid 视为无 ID（服务端从不以空串发错），走下面的无 ID 归因。
        // 无 ID 的 error 除 create 失败外，也可能来自 dispatch_frame 对畸形/缺字段/未知
        // kind 帧返回的 DispatchOutcome::error(None, …)；两者都按队首 create 归因是当前
        // 无请求 ID 协议下的权宜之计，后续应改走请求 ID 归因（见 pendingCreates 注释）。
        if (frame.sessionId !== undefined && frame.sessionId !== '') {
          console.warn('[pty-ws] server error:', message);
          return;
        }
        if (pendingCreates.length > 0) {
          console.error(`PTY create failed: ${message}`);
          resolveOldestCreate(ptyError(message));
        } else {
          console.warn('[pty-ws] server error:', message);
        }
        return;
      }
      default:
        return;
    }
  }

  function handleBinary(data: ArrayBuffer | ArrayBufferView): void {
    const bytes =
      data instanceof Uint8Array
        ? data
        : ArrayBuffer.isView(data)
          ? new Uint8Array(data.buffer, data.byteOffset, data.byteLength)
          : new Uint8Array(data);
    if (bytes[0] === 2) {
      let image;
      try {
        image = decodeImageFrame(bytes);
      } catch (error) {
        diagnosticsHook?.onDecodeError(error);
        console.warn('[pty-ws] failed to decode binary image frame', error);
        return;
      }
      const event: PtyControlEvent = { kind: 'image', ...image };
      eventListeners.forEach((fn) => fn(event));
      return;
    }
    let frame;
    try {
      frame = decodeRenderFrame(bytes);
    } catch (error) {
      diagnosticsHook?.onDecodeError(error);
      console.warn('[pty-ws] failed to decode binary frame', error);
      return;
    }
    frameListeners.forEach((fn) => fn(frame));
  }

  function closeSocket(): void {
    if (reconnectTimer !== null) {
      clearTimeout(reconnectTimer);
      reconnectTimer = null;
    }
    if (socket !== null) {
      const ws = socket;
      socket = null;
      ws.onclose = null;
      try {
        ws.close();
      } catch {
        // already closing / never opened
        console.warn('PTY closeSocket: ws.close() threw (already closing / never opened)');
      }
    }
  }

  function ensureConnected(): void {
    if (closed || reconnectTimer !== null) {
      return;
    }
    if (socket !== null) {
      if (socket.readyState === WS_OPEN || socket.readyState === WS_CONNECTING) {
        return;
      }
      // Dead socket (CLOSED) whose `onclose` has not run yet — replace it.
      // 先停掉旧心跳，避免替换后双心跳 interval 泄漏
      stopHeartbeat();
      socket = null;
    }
    const wsUrl = toWsUrl(baseUrl);
    const ws = (wsFactory ?? (() => new WebSocket(wsUrl)))();
    socket = ws;
    try {
      ws.binaryType = 'arraybuffer';
    } catch {
      // 测试替身可能不实现 binaryType
    }
    ws.onopen = () => {
      reconnectDelay = reconnectDelayMs;
      lastPongTime = Date.now();
      startHeartbeat();
      flushOutbox();
    };
    ws.onmessage = (event) => {
      if (typeof event.data === 'string') {
        handleMessage(event.data);
      } else if (event.data instanceof ArrayBuffer) {
        handleBinary(event.data);
      } else if (ArrayBuffer.isView(event.data)) {
        handleBinary(event.data);
      } else if (typeof Blob !== 'undefined' && event.data instanceof Blob) {
        void event.data.arrayBuffer().then(handleBinary);
      }
    };
    ws.onclose = () => {
      // 仅处理属于当前 socket 的关闭事件（替换旧 CLOSED socket 后，
      // 旧 onclose 不得停掉新连接的心跳或调度重连）
      if (socket === ws) {
        stopHeartbeat();
        socket = null;
        if (!closed) {
          diagnosticsHook?.onReconnectScheduled();
          reconnectTimer = setTimeout(() => {
            reconnectTimer = null;
            ensureConnected();
          }, reconnectDelay);
          reconnectDelay = Math.min(reconnectDelay * 2, maxReconnectDelayMs);
        }
      }
    };
    ws.onerror = (event) => {
      diagnosticsHook?.onWsError();
      console.error('PTY WebSocket error:', event);
      // `onclose` always follows an error; nothing else to do here.
    };
  }

  function create(input: {
    shell?: string;
    cwd?: string;
    cols: number;
    rows: number;
  }): Promise<IpcResult<{ sessionId: string }>> {
    if (closed) {
      console.error('PTY create failed: connection closed');
      return Promise.resolve(ptyError('PTY connection closed'));
    }
    // 上限检查在连接副作用之前：超限即拒，不触发重连/建连。
    // 调用方必须处理返回的 {ok:false}（恢复流程把超限视为本次激活失败，
    // 由用户点击重试，不静默丢弃）。
    if (pendingCreates.length >= MAX_PENDING_CREATES) {
      console.error(`PTY create rejected: ${pendingCreates.length} pending creates`);
      return Promise.resolve(ptyError('too many pending creates'));
    }
    ensureConnected();
    return new Promise((resolve) => {
      const entry: CreateResolver = {
        input,
        resolve,
        timer: setTimeout(() => {
          // 只移除自己：其它并发 create 不受影响，各自独立超时。
          // 已知接受的风险（无 ID 协议固有）：若服务端在超时后仍回 created，
          // 该迟到帧会被 FIFO 归给队首（错配）或被丢弃；服务端会话侧不做取消。
          // 30s 超时远大于本地建会话耗时（实测 <1s），仅服务端故障时可达。
          const index = pendingCreates.indexOf(entry);
          if (index !== -1) {
            pendingCreates.splice(index, 1);
            console.error(`PTY create timed out after ${CREATE_TIMEOUT_MS}ms`);
            resolve(ptyError('PTY create timed out'));
          }
        }, CREATE_TIMEOUT_MS),
      };
      pendingCreates.push(entry);
      const frame = {
        kind: 'create',
        shell: input.shell,
        cwd: input.cwd,
        cols: input.cols,
        rows: input.rows,
      };
      sendFrame(frame);
    });
  }

  function input(sessionId: string, data: string): Promise<IpcResult<boolean>> {
    ensureConnected();
    sendFrame({ kind: 'input', sessionId, data });
    return Promise.resolve({ ok: true, data: true });
  }

  function resize(
    sessionId: string,
    cols: number,
    rows: number,
    cellWidth?: number,
    cellHeight?: number,
  ): Promise<IpcResult<boolean>> {
    ensureConnected();
    const frame: Record<string, unknown> = { kind: 'resize', sessionId, cols, rows };
    if (cellWidth !== undefined) {
      frame.cellWidth = cellWidth;
    }
    if (cellHeight !== undefined) {
      frame.cellHeight = cellHeight;
    }
    sendFrame(frame);
    // 同步本地元信息：`list()` 报的是本客户端缓存（协议无 list 应答），
    // 不更新的话读数会停在出生尺寸（排查 PTY 与网格是否同源时会被误导）。
    const cached = knownSessions.get(sessionId);
    if (cached) {
      knownSessions.set(sessionId, { ...cached, cols, rows });
    }
    return Promise.resolve({ ok: true, data: true });
  }

  function kill(sessionId: string): Promise<IpcResult<boolean>> {
    ensureConnected();
    sendFrame({ kind: 'kill', sessionId });
    knownSessions.delete(sessionId);
    return Promise.resolve({ ok: true, data: true });
  }

  function list(): Promise<IpcResult<PtySessionInfo[]>> {
    return Promise.resolve({ ok: true, data: Array.from(knownSessions.values()) });
  }

  function sendKey(input: PtyKeyInput): void {
    ensureConnected();
    sendFrame({ kind: 'key', ...input });
  }

  function sendMouse(input: PtyMouseInput): void {
    ensureConnected();
    sendFrame({ kind: 'mouse', ...input });
  }

  function sendFocus(sessionId: string, gained: boolean): void {
    ensureConnected();
    sendFrame({ kind: 'focus', sessionId, gained });
  }

  function scroll(request: PtyScrollRequest): void {
    ensureConnected();
    sendFrame({ kind: 'scroll', ...request });
  }

  function search(request: PtySearchRequest): void {
    ensureConnected();
    const kinds: Record<PtySearchRequest['action'], string> = {
      prev: 'searchPrev',
      next: 'searchNext',
      clear: 'searchClear',
      set: 'search',
    };
    const kind = kinds[request.action] ?? 'searchClear';
    sendFrame({
      kind,
      sessionId: request.sessionId,
      query: request.action === 'set' ? (request.query ?? '') : '',
    });
  }

  function setTheme(sessionId: string, theme: PtyThemeInput): void {
    ensureConnected();
    sendFrame({ kind: 'theme', sessionId, ...theme });
  }

  function paste(sessionId: string, text: string, bracketed = false): Promise<IpcResult<boolean>> {
    ensureConnected();
    sendFrame({ kind: 'paste', sessionId, text, bracketed });
    return Promise.resolve({ ok: true, data: true });
  }

  function setVisibility(sessionId: string, hidden: boolean): void {
    ensureConnected();
    sendFrame({ kind: 'visibility', sessionId, hidden });
  }

  function subscribeFrames(listener: (frame: TerminalRenderFrame) => void): () => void {
    frameListeners.add(listener);
    ensureConnected();
    return () => {
      frameListeners.delete(listener);
    };
  }

  function subscribeEvents(listener: (event: PtyControlEvent) => void): () => void {
    eventListeners.add(listener);
    ensureConnected();
    return () => {
      eventListeners.delete(listener);
    };
  }

  function subscribePtyOutput(listener: (event: PtyOutputEvent) => void): () => void {
    listeners.add(listener);
    ensureConnected();
    return () => {
      listeners.delete(listener);
    };
  }

  function close(): void {
    closed = true;
    stopHeartbeat();
    // 结算全部挂起的 create（逐个清定时器），避免调用方永久挂起。
    let pending = pendingCreates.shift();
    while (pending !== undefined) {
      clearTimeout(pending.timer);
      pending.resolve(ptyError('PTY connection closed'));
      pending = pendingCreates.shift();
    }
    // 清空未发送队列：连接已死，残留帧永不发送，留着只会造成重放歧义。
    outbox.length = 0;
    closeSocket();
    listeners.clear();
    frameListeners.clear();
    eventListeners.clear();
  }

  return {
    subscribePtyOutput,
    pty: {
      create,
      input,
      resize,
      kill,
      list,
      sendKey,
      sendMouse,
      sendFocus,
      scroll,
      search,
      setTheme,
      paste,
      setVisibility,
      subscribeFrames,
      subscribeEvents,
    },
    close,
  };
}
