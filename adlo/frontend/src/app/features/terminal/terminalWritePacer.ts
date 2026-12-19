/**
 * 终端输出写入节奏（单一 owner）。
 *
 * 为什么独立：写入合批、首屏补写、字节账本、rAF 调度与解析预算此前全在 xterm 池里，
 * 池同时管实例生命周期、网格提交、渲染器和主题。这里只回答「输出怎么排队、按什么
 * 节奏交给 xterm」；实例是否存在、是否可见、落地回调与日志由池通过 hooks 提供。
 */
import {
  MAX_PREMOUNT_OUTPUT_BYTES,
  MAX_WRITE_QUEUE_BYTES,
  parseBudgetFor,
} from './terminalOutputPacing';

/** 一次落地后的观测（成功或失败）。 */
export interface TerminalWriteFlushEvent {
  sessionId: string;
  bytes: number;
  elapsedMs: number;
  /** 同步阀（改网格 / 复用实例 / 内存上限）而非 rAF 预算落地。 */
  sync: boolean;
  /** rAF 落地时该会话是否不可见；同步阀为 null。 */
  hidden: boolean | null;
  remaining: number;
  error?: unknown;
}

export interface TerminalWritePacerHooks {
  /** 该会话此刻是否有可写实例。 */
  hasTerminal: (sessionId: string) => boolean;
  /** 把一批字节交给 xterm；返回 false 表示实例已不存在。 */
  writeToTerminal: (sessionId: string, data: string, onParsed?: () => void) => boolean;
  /** 该会话当前是否在用户眼前（决定单帧预算）。 */
  isHostVisible: (sessionId: string) => boolean;
  /** 帧调度（生产为 requestAnimationFrame）。 */
  scheduleFrame: (callback: () => void) => void;
  /** 一批字节落地完成（解析回调之后）；`error` 存在表示写入抛错。 */
  onFlush: (event: TerminalWriteFlushEvent) => void;
  /** 队列触及内存上限，按在途头寸有界同步溢出队首字节（或头寸用尽时仅记录停发遥测）。 */
  onOverflow: (sessionId: string, flushedBytes: number, incomingBytes: number) => void;
  /** 首屏缓冲超限被整段丢弃（实例尚未建立）。 */
  onPendingOverflow: (sessionId: string, bufferedBytes: number) => void;
}

export class TerminalWritePacer {
  private buffers = new Map<string, string[]>();
  /** 每会话待写字节数（与 `buffers` 同步维护）。 */
  private bytes = new Map<string, number>();
  /** 每会话已交给 xterm、但解析回调尚未返回的字节账本（对象随 rekey 转移，旧回调仍指向同一账本）。 */
  private inFlightCounters = new Map<string, { bytes: number }>();
  private overflowStalled = new Set<string>();
  private scheduled = new Set<string>();
  /** 池条目尚未建立时的输出缓冲：shell 首次提示符可能早于 xterm 挂载。 */
  private pendingOutput = new Map<string, string>();

  /**
   * @param immediate 测试环境没有真实帧节奏：入队后立即按同一预算落地。
   */
  constructor(
    private readonly hooks: TerminalWritePacerHooks,
    private readonly immediate = false,
  ) {}

  /** 公共写入口：有实例则入队，无实例则首屏缓冲。 */
  write(sessionId: string, data: string): void {
    if (!this.hooks.hasTerminal(sessionId)) {
      this.appendPending(sessionId, data);
      return;
    }
    this.enqueue(sessionId, data);
    if (this.immediate) {
      this.flushScheduled(sessionId);
    }
  }

  /** 入队一批输出；超过每会话内存上限时先有界同步溢出当前积压。 */
  enqueue(sessionId: string, data: string): void {
    const bufferedBytes = this.bytes.get(sessionId) ?? 0;
    if (bufferedBytes > 0 && bufferedBytes + data.length > MAX_WRITE_QUEUE_BYTES) {
      const overflowDelta = bufferedBytes + data.length - MAX_WRITE_QUEUE_BYTES;
      const headroom = Math.max(0, MAX_WRITE_QUEUE_BYTES - this.inFlight(sessionId));
      // 有界同步溢出只消耗在途剩余头寸；头寸用尽时不再把积压交给 xterm，等解析回调释放后再继续。
      const spillBudget = Math.min(bufferedBytes, overflowDelta, headroom);
      const flushed = spillBudget > 0 ? this.spillBounded(sessionId, spillBudget) : 0;
      if (flushed > 0) {
        this.hooks.onOverflow(sessionId, flushed, data.length);
      } else if (headroom <= 0 && !this.overflowStalled.has(sessionId)) {
        this.overflowStalled.add(sessionId);
        this.hooks.onOverflow(sessionId, 0, data.length);
      }
    }
    const chunks = this.buffers.get(sessionId) ?? [];
    chunks.push(data);
    this.buffers.set(sessionId, chunks);
    this.bytes.set(sessionId, (this.bytes.get(sessionId) ?? 0) + data.length);
    this.ensureScheduled(sessionId);
  }

  /**
   * 同步落地当前积压（改网格 / 复用实例前调用），返回落地字节数。
   * 实例已不存在时丢弃积压并返回 0。
   */
  flushSync(sessionId: string): number {
    this.scheduled.delete(sessionId);
    const pending = this.buffers.get(sessionId);
    if (!pending || pending.length === 0) {
      this.bytes.delete(sessionId);
      return 0;
    }
    this.buffers.delete(sessionId);
    this.bytes.delete(sessionId);
    const joined = pending.join('');
    const start = performance.now();
    let written = false;
    try {
      written = this.handOff(sessionId, joined);
    } catch (error) {
      // 同步落地抛错：整批放回队首并恢复调度，避免改网格 / 复用时丢输出。
      this.prepend(sessionId, joined);
      this.hooks.onFlush({
        sessionId,
        bytes: joined.length,
        elapsedMs: performance.now() - start,
        sync: true,
        hidden: null,
        remaining: this.bytes.get(sessionId) ?? 0,
        error,
      });
      this.ensureScheduled(sessionId);
      return 0;
    }
    if (!written) {
      return 0;
    }
    this.hooks.onFlush({
      sessionId,
      bytes: joined.length,
      elapsedMs: performance.now() - start,
      sync: true,
      hidden: null,
      remaining: 0,
    });
    return joined.length;
  }

  /** rAF 落地：按会话可见性 + 在途头寸取预算内的一批，积压留到下一帧。 */
  flushScheduled(sessionId: string): void {
    this.scheduled.delete(sessionId);
    if (!this.hooks.hasTerminal(sessionId)) {
      this.drop(sessionId);
      return;
    }
    const backlog = this.bytes.get(sessionId) ?? 0;
    const hidden = !this.hooks.isHostVisible(sessionId);
    const headroom = Math.max(0, MAX_WRITE_QUEUE_BYTES - this.inFlight(sessionId));
    if (headroom > 0) {
      this.overflowStalled.delete(sessionId);
    }
    const budget = Math.min(parseBudgetFor(hidden, backlog), headroom);
    if (budget <= 0) {
      this.ensureScheduled(sessionId);
      return;
    }
    const batch = this.takeBudgeted(sessionId, budget);
    if (!batch) {
      return;
    }
    const start = performance.now();
    try {
      const written = this.handOff(sessionId, batch.data, () => {
        this.hooks.onFlush({
          sessionId,
          bytes: batch.data.length,
          elapsedMs: Math.round(performance.now() - start),
          sync: false,
          hidden,
          remaining: batch.remaining,
        });
      });
      if (!written) {
        return;
      }
    } catch (error) {
      // 写入抛错：批次回到队首并恢复调度，保序等待下一次落地。
      this.prepend(sessionId, batch.data);
      this.hooks.onFlush({
        sessionId,
        bytes: batch.data.length,
        elapsedMs: Math.round(performance.now() - start),
        sync: false,
        hidden,
        remaining: this.bytes.get(sessionId) ?? 0,
        error,
      });
      this.ensureScheduled(sessionId);
      return;
    }
    this.ensureScheduled(sessionId);
  }

  /** 有界同步溢出：只取预算内的队首字节同步交给 xterm（不整段倾倒）。 */
  private spillBounded(sessionId: string, maxBytes: number): number {
    const batch = this.takeBudgeted(sessionId, maxBytes);
    if (!batch) {
      return 0;
    }
    const start = performance.now();
    let written = false;
    try {
      written = this.handOff(sessionId, batch.data);
    } catch (error) {
      this.prepend(sessionId, batch.data);
      this.hooks.onFlush({
        sessionId,
        bytes: batch.data.length,
        elapsedMs: performance.now() - start,
        sync: true,
        hidden: null,
        remaining: this.bytes.get(sessionId) ?? 0,
        error,
      });
      this.ensureScheduled(sessionId);
      return 0;
    }
    if (!written) {
      return 0;
    }
    this.hooks.onFlush({
      sessionId,
      bytes: batch.data.length,
      elapsedMs: performance.now() - start,
      sync: true,
      hidden: null,
      remaining: batch.remaining,
    });
    return batch.data.length;
  }

  /** 池条目建立前的首屏缓冲；超限整段丢弃，避免按 UTF-16 码元截断转义序列。 */
  appendPending(sessionId: string, data: string): void {
    const buffered = (this.pendingOutput.get(sessionId) ?? '') + data;
    if (buffered.length > MAX_PREMOUNT_OUTPUT_BYTES) {
      this.pendingOutput.delete(sessionId);
      this.hooks.onPendingOverflow(sessionId, buffered.length);
      return;
    }
    this.pendingOutput.set(sessionId, buffered);
  }

  /** 取出并清空首屏缓冲（acquire 补写用）。 */
  takePending(sessionId: string): string | undefined {
    const pending = this.pendingOutput.get(sessionId);
    if (pending !== undefined) {
      this.pendingOutput.delete(sessionId);
    }
    return pending;
  }

  dropPending(sessionId: string): void {
    this.pendingOutput.delete(sessionId);
  }

  /** 丢弃一个会话的全部写入状态（关闭 / 退役 / 重建实例）。 */
  drop(sessionId: string): void {
    this.buffers.delete(sessionId);
    this.bytes.delete(sessionId);
    this.inFlightCounters.delete(sessionId);
    this.overflowStalled.delete(sessionId);
    this.scheduled.delete(sessionId);
  }

  /** 池条目改名复用时，把旧会话的在途账本对象交给新会话（旧解析回调仍扣减同一对象）。 */
  rekeySession(fromSessionId: string, toSessionId: string): void {
    if (fromSessionId === toSessionId) {
      return;
    }
    const counter = this.inFlightCounters.get(fromSessionId);
    if (!counter) {
      return;
    }
    this.inFlightCounters.delete(fromSessionId);
    this.overflowStalled.delete(fromSessionId);
    const existing = this.inFlightCounters.get(toSessionId);
    if (existing && existing !== counter) {
      counter.bytes += existing.bytes;
    }
    this.inFlightCounters.set(toSessionId, counter);
  }

  /** 性能探针用快照（按会话积压 + 在途）。 */
  snapshot(): { sessionId: string; backlogBytes: number; inFlightBytes: number }[] {
    const ids = new Set([...this.bytes.keys(), ...this.inFlightCounters.keys()]);
    return [...ids].map((sessionId) => ({
      sessionId,
      backlogBytes: this.bytes.get(sessionId) ?? 0,
      inFlightBytes: this.inFlight(sessionId),
    }));
  }

  private inFlight(sessionId: string): number {
    return this.inFlightCounters.get(sessionId)?.bytes ?? 0;
  }

  private counterFor(sessionId: string): { bytes: number } {
    let counter = this.inFlightCounters.get(sessionId);
    if (!counter) {
      counter = { bytes: 0 };
      this.inFlightCounters.set(sessionId, counter);
    }
    return counter;
  }

  /** 有积压且当前未排帧时补排一帧（写入完成 / 抛错回队 / 在途头寸释放后）。 */
  private ensureScheduled(sessionId: string): void {
    if (this.scheduled.has(sessionId)) {
      return;
    }
    if ((this.bytes.get(sessionId) ?? 0) <= 0) {
      return;
    }
    this.scheduled.add(sessionId);
    this.hooks.scheduleFrame(() => this.flushScheduled(sessionId));
  }

  /** 交给 xterm 并在解析回调返回时释放对应在途字节；抛错 / 失败主路径当场释放。 */
  private handOff(sessionId: string, data: string, onParsed?: () => void): boolean {
    const size = data.length;
    const counter = size > 0 ? this.counterFor(sessionId) : null;
    if (counter) {
      counter.bytes += size;
    }
    let settled = false;
    const release = () => {
      if (settled) {
        return;
      }
      settled = true;
      if (!counter) {
        return;
      }
      counter.bytes = Math.max(0, counter.bytes - size);
    };
    const handleParsed = () => {
      if (settled) {
        return;
      }
      release();
      onParsed?.();
      this.ensureScheduled(sessionId);
    };
    try {
      const written = this.hooks.writeToTerminal(sessionId, data, handleParsed);
      if (!written) {
        release();
        return false;
      }
      return true;
    } catch (error) {
      release();
      throw error;
    }
  }

  /** 把尚未落地的字节放回队首（保序重试）。 */
  private prepend(sessionId: string, data: string): void {
    if (!data) {
      return;
    }
    const chunks = this.buffers.get(sessionId) ?? [];
    chunks.unshift(data);
    this.buffers.set(sessionId, chunks);
    this.bytes.set(sessionId, (this.bytes.get(sessionId) ?? 0) + data.length);
  }

  /**
   * 按字节预算从待写队列取一批（预算外的部分留在队列里，不改写顺序）。
   * 切分点落在代理对中间时多带一个码元：xterm 能跨 write 保持转义序列状态，
   * 但孤立代理会渲染成乱码。
   */
  private takeBudgeted(
    sessionId: string,
    budget: number,
  ): { data: string; remaining: number } | null {
    const chunks = this.buffers.get(sessionId);
    if (!chunks || chunks.length === 0) {
      this.bytes.delete(sessionId);
      return null;
    }
    const parts: string[] = [];
    let taken = 0;
    while (chunks.length > 0 && taken < budget) {
      const head = chunks[0] ?? '';
      const room = budget - taken;
      if (head.length <= room) {
        parts.push(head);
        taken += head.length;
        chunks.shift();
        continue;
      }
      let cut = Math.max(1, room);
      const code = head.charCodeAt(cut - 1);
      if (code >= 0xd800 && code <= 0xdbff) {
        cut += 1;
      }
      parts.push(head.slice(0, cut));
      chunks[0] = head.slice(cut);
      taken += cut;
      break;
    }
    if (chunks.length === 0) {
      this.buffers.delete(sessionId);
      this.bytes.delete(sessionId);
    } else {
      this.bytes.set(sessionId, Math.max(0, (this.bytes.get(sessionId) ?? 0) - taken));
    }
    return { data: parts.join(''), remaining: this.bytes.get(sessionId) ?? 0 };
  }
}
