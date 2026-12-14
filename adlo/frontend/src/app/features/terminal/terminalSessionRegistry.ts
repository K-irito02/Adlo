/**
 * 终端会话登记处（应用级单例的共享部分）。
 *
 * 为什么独立：此前「这个会话还活着吗」有五个回答者——`createdSessionIds`、
 * `liveSessionIds`、`retiredSessionIds`、xterm 池的键、WS 客户端的 knownSessions，
 * 外加落盘后又在水合时擦除的 `pane.sessionId`。任何一处忘了问第二遍，窗格就会
 * 显示死会话、杀掉后复活成空白，或在替换会话时把尾随输出写进已释放的池条目。
 *
 * 现在身份与生命周期只在这里维护：
 * - `created`：本次运行内新建过（区分重启恢复的标签）；
 * - `live`：当前存活；
 * - `retired`：已退役/终止（有界墓碑，忽略尾随输出）；
 * - `paneToSession`：窗格身份映射（同窗格 kill→重建）；
 * - `dims`：最近一次上报给 PTY 的网格（尺寸未变时不重复上报）。
 *
 * 运行时（terminalPtyRuntime）只保留与身份无关的节奏状态（待写输入、OSC 扫描、
 * 激活汇流）。store 的 `pane.sessionId` 是这里的投影，不再是存活真相。
 */

export interface SessionDims {
  cols: number;
  rows: number;
}

const MAX_RETIRED = 4096;

export class TerminalSessionRegistry {
  private created = new Set<string>();
  private live = new Set<string>();
  private retired = new Set<string>();
  private paneToSession = new Map<string, string>();
  private dims = new Map<string, SessionDims>();

  isCreated(sessionId: string): boolean {
    return this.created.has(sessionId);
  }

  isLive(sessionId: string): boolean {
    return this.live.has(sessionId);
  }

  isRetired(sessionId: string): boolean {
    return this.retired.has(sessionId);
  }

  /** 窗格当前绑定的会话 id（kill→重建期间会换成新 id）。 */
  sessionOfPane(paneId: string): string | undefined {
    return this.paneToSession.get(paneId);
  }

  bindPane(paneId: string, sessionId: string): void {
    this.paneToSession.set(paneId, sessionId);
  }

  unbindPane(paneId: string): void {
    this.paneToSession.delete(paneId);
  }

  /** 新建 PTY 成功：记入本次运行，并视为存活。 */
  markCreated(sessionId: string): void {
    this.created.add(sessionId);
    this.live.add(sessionId);
  }

  /**
   * 标记会话已死（自然退出 / 用户 kill）：存活与尺寸作废并记墓碑，
   * 但保留「本次运行创建过」——否则视图侧激活 effect 会把「已终止」误判为
   * 「重启恢复的空白窗格」并自动重建，与「kill 后等用户点按再重建」的约定冲突。
   */
  markDead(sessionId: string): void {
    this.live.delete(sessionId);
    this.dims.delete(sessionId);
    this.addRetired(sessionId);
  }

  /** 关闭/替换：连「本次运行创建过」一起清掉，并解除窗格绑定。 */
  retire(sessionId: string): void {
    this.created.delete(sessionId);
    this.markDead(sessionId);
    for (const [paneId, bound] of this.paneToSession) {
      if (bound === sessionId) {
        this.paneToSession.delete(paneId);
      }
    }
  }

  private addRetired(sessionId: string): void {
    this.retired.add(sessionId);
    // 只淘汰最旧一条，不整表清空，避免把仍在产出尾随输出的旧会话放回缓冲路径。
    if (this.retired.size > MAX_RETIRED) {
      const oldest = this.retired.values().next().value;
      if (oldest !== undefined) {
        this.retired.delete(oldest);
      }
    }
  }

  /** 尺寸未变时返回 false；变化时记住新值并返回 true，调用方据此上报 PTY。 */
  updateDims(sessionId: string, cols: number, rows: number): boolean {
    const effective = this.dims.get(sessionId);
    if (effective && effective.cols === cols && effective.rows === rows) {
      return false;
    }
    this.dims.set(sessionId, { cols, rows });
    return true;
  }

  dimsOf(sessionId: string): SessionDims | undefined {
    return this.dims.get(sessionId);
  }

  clear(): void {
    this.created.clear();
    this.live.clear();
    this.retired.clear();
    this.paneToSession.clear();
    this.dims.clear();
  }
}
