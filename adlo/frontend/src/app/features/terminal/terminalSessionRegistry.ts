/**
 * 终端会话登记处（应用级单例的共享部分）。
 *
 * 为什么独立：此前「这个会话还活着吗」有多个回答者（`createdSessionIds`、
 * `liveSessionIds`、渲染器会话键、WS 客户端的 knownSessions，外加落盘后又在
 * 水合时擦除的 `pane.sessionId`）。任何一处忘了问第二遍，窗格就会显示死会话、
 * 杀掉后复活成空白。
 *
 * 现在身份与生命周期只在这里维护：
 * - `created`：本次运行内新建过（区分重启恢复的标签）；
 * - `live`：当前存活；
 * - `dims`：最近一次上报给 PTY 的网格与单元格度量（任一变化才重复上报）。
 * WS 客户端的 `knownSessions` 只做连接去重，不参与存活判定。
 *
 * 运行时（terminalPtyRuntime）只保留与身份无关的节奏状态（激活汇流、tabCwds、
 * pwd 事件订阅）。store 的 `pane.sessionId` 是这里的投影，不再是存活真相。
 */

export interface SessionDims {
  cols: number;
  rows: number;
  cellWidth?: number;
  cellHeight?: number;
}

export class TerminalSessionRegistry {
  private created = new Set<string>();
  private live = new Set<string>();
  private dims = new Map<string, SessionDims>();

  isCreated(sessionId: string): boolean {
    return this.created.has(sessionId);
  }

  isLive(sessionId: string): boolean {
    return this.live.has(sessionId);
  }

  /** 新建 PTY 成功：记入本次运行，并视为存活。 */
  markCreated(sessionId: string): void {
    this.created.add(sessionId);
    this.live.add(sessionId);
  }

  /**
   * 标记会话已死（自然退出 / 用户 kill）：存活与尺寸作废，
   * 但保留「本次运行创建过」——否则视图侧激活 effect 会把「已终止」误判为
   * 「重启恢复的空白窗格」并自动重建，与「kill 后等用户点按再重建」的约定冲突。
   */
  markDead(sessionId: string): void {
    this.live.delete(sessionId);
    this.dims.delete(sessionId);
  }

  /** 关闭/替换：连「本次运行创建过」一起清掉。 */
  retire(sessionId: string): void {
    this.created.delete(sessionId);
    this.markDead(sessionId);
  }

  /** 网格或单元格度量未变时返回 false；变化时记住新值并返回 true，调用方据此上报 PTY。 */
  updateDims(
    sessionId: string,
    cols: number,
    rows: number,
    cellWidth?: number,
    cellHeight?: number,
  ): boolean {
    const effective = this.dims.get(sessionId);
    if (
      effective &&
      effective.cols === cols &&
      effective.rows === rows &&
      effective.cellWidth === cellWidth &&
      effective.cellHeight === cellHeight
    ) {
      return false;
    }
    this.dims.set(sessionId, { cols, rows, cellWidth, cellHeight });
    return true;
  }

  clear(): void {
    this.created.clear();
    this.live.clear();
    this.dims.clear();
  }
}
