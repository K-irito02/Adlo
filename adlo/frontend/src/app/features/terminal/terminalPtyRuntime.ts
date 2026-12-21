import { useAppStore } from '@stores/slicedStore';
import type { TerminalProfile } from '@stores/types';
import { activePaneOf } from '@stores/slices/terminalSliceTypes';
import { isPanelTab } from '@stores/slices/tabLocation';
import { normalizeReportedCwd, scanOsc99 } from './terminalCwdOsc';
import { terminalCwdStore } from './terminalCwdStore';
import { terminalXtermPool } from './terminalXtermPool';
import { proposeTerminalGrid, readTerminalFontFamilyFromCss } from './renderer/terminalFont';
import { clampTerminalFontSize } from '@stores/slices/terminalSliceTypes';
import { TerminalSessionRegistry } from './terminalSessionRegistry';
import { shouldFitTerminal } from './terminalFitGuard';
import { flushCrossSliceWrites } from '@stores/storageHelpers';
import {
  scheduleTerminalFrame,
  TERMINAL_READY_MAX_FRAMES,
  TERMINAL_READY_POLL_MS,
  TERMINAL_READY_TIMEOUT_MS,
} from './terminalTiming';

/** Dev-only Performance 标记：不写 console、不进生产包，供 DevTools Performance 面板排查启动耗时。 */
function devMark(name: string, id: string): void {
  if (!import.meta.env.DEV || typeof performance === 'undefined') {
    return;
  }
  performance.mark(`adl:terminal:${name}:${id}`);
}

function devMeasure(name: string, start: string, end: string): void {
  if (!import.meta.env.DEV || typeof performance === 'undefined') {
    return;
  }
  try {
    performance.measure(`adl:terminal:${name}`, start, end);
  } catch {
    // 标记缺失（如生产裁剪/异常早退）时忽略，测量本身是诊断辅助
  }
}

/**
 * 按**窗格身份**在其宿主容器内查找实时终端画布。
 *
 * 一个标签可含多个窗格，`.adl-terminal-canvas` 在页面里可能有多个；只有按
 * 窗格 id 限定宿主（`TerminalPaneView` 在窗格容器上写 `data-pane-id`）才能量到
 * 正确的容器尺寸。
 */
export function findPaneCanvas(paneId: string): Element | null {
  return document.querySelector(`[data-pane-id="${CSS.escape(paneId)}"] .adl-terminal-canvas`);
}

/**
 * 批量关闭时选出应清理的标签：限定工作区（可选）且**跳过中心标签**。
 * 中心标签的 PTY / xterm 池由中心宿主自行管理，不受面板批量关闭影响。
 */
export function selectTerminalTabsToClose<
  T extends { workspaceId?: string; location?: 'panel' | 'center' },
>(tabs: T[], workspaceId?: string): T[] {
  const scoped =
    workspaceId !== undefined ? tabs.filter((tab) => tab.workspaceId === workspaceId) : tabs;
  return scoped.filter(isPanelTab);
}

/** 视图侧转发输入 / 缩放 / kill 时携带的窗格身份。 */
export interface PaneRef {
  tabId: string;
  paneId: string;
  sessionId?: string;
}

/**
 * 终端 PTY「运行时」——**应用级单例**。
 *
 * 为什么必须是单例：输出订阅与 beforeunload 都是与「哪个视图正在渲染」无关的全局工作。
 * 右面板与中心会各挂载一次 `useTerminalPtyLifecycle`；若这些全局工作按实例各做一遍，
 * 就会输出双写。因此把所有跨实例共享状态与全局副作用收敛到本单例，实例只负责
 * 「渲染 xterm + 转发输入 + 触发激活」。
 *
 * 会话身份与生命周期账本（`TerminalSessionRegistry`）以及 pendingInput、activating、
 * tabCwds、oscCarry 都由本类拥有；全局回调只读写这里的字段，第二个实例不再持有空 refs。
 *
 * 身份：PTY 会话按**窗格**（`paneId`）归属；`pendingInput` / `activating` 以 paneId 为键。
 */
export class TerminalPtyRuntime {
  /**
   * 会话身份与生命周期账本（created / live / retired / pane→session / dims）。
   * 存活真相只在这里；store 的 `pane.sessionId` 是它的投影。
   */
  private sessions = new TerminalSessionRegistry();
  /** paneId → 重建期间缓冲的用户输入（PTY 就绪后补发） */
  private pendingInput = new Map<string, string>();
  /** paneId → 进行中的激活 promise（并发激活汇流成一次） */
  private activating = new Map<string, Promise<void>>();
  /** tabId → 上次所在目录（OSC 9;9 上报，按标签持久化） */
  private tabCwds = new Map<string, string>();
  private tabCwdsLoaded = false;
  /** sessionId → OSC 9;9 跨块尾部片段 */
  private oscCarry = new Map<string, string>();
  /** dev-only：首次输出已计时的会话（避免每次输出重复 measure）。 */
  private devMeasuredFirstOutput = new Set<string>();

  // 全局副作用只启动一次
  private started = false;
  private unsubPtyOutput: (() => void) | null = null;
  private unsubPtyEvents: (() => void) | null = null;
  private beforeUnloadHandler: (() => void) | null = null;
  private themeObserver: MutationObserver | null = null;
  private unsubFontSize: (() => void) | null = null;

  isCreatedSession = (sessionId: string): boolean => this.sessions.isCreated(sessionId);

  hasLiveSession = (sessionId: string): boolean => this.sessions.isLive(sessionId);

  // ---------------------------------------------------------------- 全局副作用启动

  ensureStarted = (): void => {
    if (this.started) {
      return;
    }
    this.started = true;
    this.startOutputSubscription();
    this.startEventSubscription();
    this.startBeforeUnload();
    this.startThemeWatcher();
    this.startFontSizeWatcher();
  };

  private startOutputSubscription = (): void => {
    if (this.unsubPtyOutput || !window.digitalLife?.subscribePtyOutput) {
      return;
    }
    const unsub = window.digitalLife.subscribePtyOutput((event) => {
      if (event.terminated) {
        this.sessions.markDead(event.sessionId);
        terminalXtermPool.dropPending(event.sessionId);
        const state = useAppStore.getState();
        for (const tab of state.terminalTabs) {
          const pane = tab.panes.find((p) => p.sessionId === event.sessionId);
          if (pane) {
            state.terminalUpdatePane(tab.id, pane.id, { status: 'terminated' });
            break;
          }
        }
        return;
      }
      if (this.sessions.isRetired(event.sessionId)) {
        return;
      }

      // OSC 9;9: 按标签记住 shell 上报的当前目录
      const oscScan = scanOsc99((this.oscCarry.get(event.sessionId) ?? '') + event.data);
      if (oscScan.carry) {
        this.oscCarry.set(event.sessionId, oscScan.carry);
      } else {
        this.oscCarry.delete(event.sessionId);
      }
      if (oscScan.cwds.length > 0) {
        const latestCwd = oscScan.cwds[oscScan.cwds.length - 1];
        this.recordReportedCwd(event.sessionId, latestCwd);
      }

      // 原样写入 pool 中该会话的 xterm（所有会话，不仅限活动标签）。
      // 单例保证这里对每个输出事件只写一次；池条目尚未建立时交给 pool 缓冲，
      // 等 XtermTerminal acquire 时补写，避免 shell 首个提示符早于挂载而丢失。
      if (import.meta.env.DEV && !this.devMeasuredFirstOutput.has(event.sessionId)) {
        this.devMeasuredFirstOutput.add(event.sessionId);
        devMark('first-output', event.sessionId);
        devMeasure(
          'first-output',
          `adl:terminal:pty-return:${event.sessionId}`,
          `adl:terminal:first-output:${event.sessionId}`,
        );
      }
      if (import.meta.env.DEV && event.data.length >= 16384) {
        console.debug('[adl-terminal]', 'output.chunk', {
          sessionId: event.sessionId,
          bytes: event.data.length,
          pooled: terminalXtermPool.get(event.sessionId) !== undefined,
        });
      }
      terminalXtermPool.write(event.sessionId, event.data);
    });
    this.unsubPtyOutput = unsub;
  };

  /** 按会话定位所属标签窗格并记录 shell 上报目录（OSC 9;9 或后端 pwd 事件共用）。 */
  private recordReportedCwd(sessionId: string, reportedCwd: string): void {
    const ownerTab = useAppStore
      .getState()
      .terminalTabs.find((t) => t.panes.some((p) => p.sessionId === sessionId));
    if (!ownerTab) {
      return;
    }
    const ownerPane = ownerTab.panes.find((p) => p.sessionId === sessionId);
    const normalized = normalizeReportedCwd(reportedCwd, {
      msys: ownerPane?.profile === 'bash',
    });
    if (normalized && this.tabCwds.get(ownerTab.id) !== normalized) {
      this.tabCwds.set(ownerTab.id, normalized);
      this.persistTabCwds();
    }
  }

  private startEventSubscription = (): void => {
    if (this.unsubPtyEvents) {
      return;
    }
    const bridge = typeof window !== 'undefined' ? window.digitalLife?.pty : undefined;
    if (!bridge?.subscribeEvents) {
      return;
    }
    this.unsubPtyEvents = bridge.subscribeEvents((event) => {
      if (event.kind === 'pwd') {
        this.recordReportedCwd(event.sessionId, event.cwd);
      }
    });
  };

  private startBeforeUnload = (): void => {
    if (this.beforeUnloadHandler) {
      return;
    }
    this.beforeUnloadHandler = () => {
      // 同步落盘去抖中的 localStorage 写入（标签等），否则重启后丢失。
      flushCrossSliceWrites();
    };
    window.addEventListener('beforeunload', this.beforeUnloadHandler);
  };

  /**
   * 主题跟随：面板与中心各挂一次 `useTerminalPtyLifecycle` 时，此前会各建一个
   * MutationObserver；挪到单例后只观察一次。
   */
  private startThemeWatcher = (): void => {
    if (this.themeObserver || typeof MutationObserver === 'undefined') {
      return;
    }
    this.themeObserver = new MutationObserver(() => {
      terminalXtermPool.syncTheme();
    });
    this.themeObserver.observe(document.documentElement, {
      attributes: true,
      attributeFilter: ['data-theme'],
    });
  };

  /** 字号跟随：store 变化时全量套用到存活 xterm（新建实例在 acquire 时取最新值）。 */
  private startFontSizeWatcher = (): void => {
    if (this.unsubFontSize) {
      return;
    }
    let last = useAppStore.getState().terminalFontSize;
    terminalXtermPool.setFontSize(last);
    this.unsubFontSize = useAppStore.subscribe((state) => {
      if (state.terminalFontSize === last) {
        return;
      }
      last = state.terminalFontSize;
      terminalXtermPool.setFontSize(last);
    });
  };

  /** 停止全局副作用并清空共享状态（仅供测试隔离使用） */
  reset = (): void => {
    this.unsubPtyOutput?.();
    this.unsubPtyOutput = null;
    this.unsubPtyEvents?.();
    this.unsubPtyEvents = null;
    if (this.beforeUnloadHandler) {
      window.removeEventListener('beforeunload', this.beforeUnloadHandler);
      this.beforeUnloadHandler = null;
    }
    this.themeObserver?.disconnect();
    this.themeObserver = null;
    this.unsubFontSize?.();
    this.unsubFontSize = null;
    this.started = false;
    this.sessions.clear();
    this.pendingInput.clear();
    this.activating.clear();
    this.tabCwds.clear();
    this.tabCwdsLoaded = false;
    this.oscCarry.clear();
    this.devMeasuredFirstOutput.clear();
  };

  // ---------------------------------------------------------------- 目录

  private ensureTabCwdsLoaded = (): void => {
    if (this.tabCwdsLoaded) {
      return;
    }
    this.tabCwdsLoaded = true;
    const stored = terminalCwdStore.loadAll();
    for (const [tabId, cwd] of Object.entries(stored)) {
      this.tabCwds.set(tabId, cwd);
    }
  };

  private persistTabCwds = (): void => {
    const snapshot: Record<string, string> = {};
    this.tabCwds.forEach((cwd, tabId) => {
      snapshot[tabId] = cwd;
    });
    terminalCwdStore.saveAll(snapshot);
  };

  // ---------------------------------------------------------------- PTY 会话

  private applySessionSize = (sessionId: string, cols: number, rows: number): void => {
    if (cols <= 0 || rows <= 0) {
      return;
    }
    if (!this.sessions.updateDims(sessionId, cols, rows)) {
      return;
    }
    window.digitalLife.pty.resize(sessionId, cols, rows);
    if (!import.meta.env.TEST) {
      console.debug('[adl-terminal]', 'pty.resize', { sessionId, cols, rows });
    }
  };

  /**
   * 结束一个会话的出口：kill PTY、清身份账本，并按 `keepPool` 决定池条目去留。
   *
   * - `keepPool=false`：关闭窗格 / 关闭标签 / 批量关闭（释放 xterm 池，缓冲区丢弃）；
   * - `keepPool=true`：kill 进程 / 替换死会话（保留池条目，窗格里最后一段输出还在）。
   *
   * 这三个场景此前是三份几乎相同的代码，差别只在最后一行；现在差异只剩这个布尔。
   */
  private endSession = (
    sessionId: string,
    options: { keepPool: boolean; forgetCreated: boolean; logLabel: string; paneId?: string },
  ): void => {
    if (options.paneId) {
      this.pendingInput.delete(options.paneId);
    }
    // kill 失败仅日志：关闭流程（store / xterm 池）不受影响。
    void window.digitalLife.pty
      .kill(sessionId)
      .catch((e) => console.warn(`[pty] kill ${options.logLabel} failed:`, e));
    if (options.keepPool) {
      terminalXtermPool.dropPending(sessionId);
    } else {
      terminalXtermPool.release(sessionId);
    }
    this.oscCarry.delete(sessionId);
    if (options.forgetCreated) {
      this.sessions.retire(sessionId);
    } else {
      this.sessions.markDead(sessionId);
    }
  };

  /** 关闭 / 移除窗格：释放池条目并清掉缓冲输入。 */
  private teardownPane = (
    paneId: string,
    sessionId: string | undefined,
    logLabel: string,
  ): void => {
    if (sessionId) {
      this.endSession(sessionId, {
        keepPool: false,
        forgetCreated: true,
        logLabel,
        paneId,
      });
    } else {
      // 无会话时 endSession 不执行；缓冲输入在此清掉。
      this.pendingInput.delete(paneId);
    }
  };

  /** 替换死会话前退役旧会话：保留 xterm 池，供 rekey 复用。 */
  private retireSessionForReplacement = (paneId: string, sessionId: string): void => {
    this.endSession(sessionId, {
      keepPool: true,
      forgetCreated: true,
      logLabel: 'replaced-session',
      paneId,
    });
  };

  private attachSession = async (
    tabId: string,
    paneId: string,
    profile: TerminalProfile,
    workspaceId: string,
    options?: { cwdOverride?: string },
  ): Promise<void> => {
    devMark('attach-start', paneId);
    const cwdOverride = options?.cwdOverride;
    const recentWorkspaces = useAppStore.getState().recentWorkspaces;
    const workspace = workspaceId ? recentWorkspaces.find((w) => w.id === workspaceId) : undefined;
    this.ensureTabCwdsLoaded();
    const cwd = cwdOverride ?? (workspaceId ? (workspace?.path ?? undefined) : undefined);

    // 双保险：activatePane 已用 activating Map 汇流并发激活，这里再拦一次
    // 「该窗格已有存活 PTY」的调用。attachSession 现由 activatePane 唯一调用
    // （handleCreateTab / handleCreatePane 也都经 activatePane 收口）。
    const existingTab = useAppStore.getState().terminalTabsById[tabId];
    if (!existingTab) {
      return;
    }
    const existingPane = existingTab.panes.find((p) => p.id === paneId);
    if (!existingPane) {
      return;
    }
    let replacedSessionId: string | undefined;
    if (existingPane.sessionId) {
      if (this.sessions.isLive(existingPane.sessionId)) {
        return;
      }
      // 死会话（kill → 再次点击，或后端 terminated → 再次点击）：先退役旧 PTY
      // 并清运行时账本；旧 xterm 实例保留待复用（见下方 rekey），创建失败、创建期间
      // 窗格被关闭或抛异常时释放。Ruling C-7 保留「杀死进程」后的缓冲直到本次重新激活。
      replacedSessionId = existingPane.sessionId;
      this.retireSessionForReplacement(paneId, replacedSessionId);
      // 创建新 PTY 前先清掉 store 里残留的死会话 id：若创建失败（如 shell 不存在），
      // 失败分支置 status='terminated' 时 hasError（terminated 且无 sessionId）才成立，
      // 窗格显示「未找到终端程序」而非空白矩形。成功分支随后写入新 sessionId。
      useAppStore.getState().terminalUpdatePane(tabId, paneId, {
        sessionId: undefined,
        status: 'idle',
      });
    }

    try {
      // 等待容器出现且完成布局：React batching 可能导致 XtermTerminal 尚未 mount
      // （querySelector 返回 null），或已挂载但尚未布局（零尺寸，量出的列数极小）。
      // 帧数 + 墙钟双上限：面板隐藏/窗口最小化时 rAF 会被节流甚至暂停。
      const deadline = performance.now() + TERMINAL_READY_TIMEOUT_MS;
      // 一个标签可含多个窗格，页面里可能有多个 `.adl-terminal-canvas`；按窗格身份
      // （data-pane-id 宿主）限定后再查，避免量错容器导致初始 cols/rows 偏差。
      let container: HTMLElement | null = null;
      for (let frame = 0; frame < TERMINAL_READY_MAX_FRAMES; frame++) {
        const candidate = findPaneCanvas(paneId);
        if (
          candidate instanceof HTMLElement &&
          candidate.clientWidth > 0 &&
          candidate.clientHeight > 0
        ) {
          container = candidate;
          break;
        }
        if (performance.now() >= deadline) {
          break;
        }
        await new Promise<void>((resolve) => {
          const timer = setTimeout(resolve, TERMINAL_READY_POLL_MS);
          scheduleTerminalFrame(() => {
            clearTimeout(timer);
            resolve();
          });
        });
      }

      let cols = 80;
      let rows = 24;
      devMark('container-ready', paneId);
      if (container) {
        // 用与 TerminalView 相同的字体度量换算初始网格（不再创建离屏 xterm 实例）。
        const contentWidth = Math.max(1, container.clientWidth - 8);
        const contentHeight = Math.max(1, container.clientHeight - 16);
        const dims = proposeTerminalGrid(
          contentWidth,
          contentHeight,
          {
            fontFamily: readTerminalFontFamilyFromCss(),
            fontSize: clampTerminalFontSize(useAppStore.getState().terminalFontSize),
            ligatures: true,
          },
          window.devicePixelRatio || 1,
        );
        if (dims.cols > 0 && dims.rows > 0) {
          cols = dims.cols;
          rows = dims.rows;
        }
      }

      devMark('measure-done', paneId);
      const result = await window.digitalLife.pty.create({
        shell: profile,
        cwd,
        cols,
        rows,
      });
      if (!result.ok) {
        const errorMsg = result.error?.message || 'Unknown error';
        console.error('Terminal creation failed:', errorMsg);
        if (replacedSessionId) {
          terminalXtermPool.release(replacedSessionId);
        }
        useAppStore.getState().terminalUpdatePane(tabId, paneId, { status: 'terminated' });
        return;
      }

      const sessionId = result.data.sessionId;
      devMark('pty-return', sessionId);
      // PTY 创建期间窗格（或其标签）可能已被关闭：此时这个 PTY 已成孤儿，立即回收。
      const paneStillExists = useAppStore
        .getState()
        .terminalTabsById[tabId]?.panes.some((p) => p.id === paneId);
      if (!paneStillExists) {
        void window.digitalLife.pty.kill(sessionId);
        if (replacedSessionId) {
          terminalXtermPool.release(replacedSessionId);
        }
        return;
      }
      if (replacedSessionId) {
        // 复用旧 xterm（改名 + 清屏）；无旧实例时返回 false，走正常 acquire 新建。
        terminalXtermPool.rekey(replacedSessionId, sessionId);
      }
      this.sessions.markCreated(sessionId);
      this.sessions.updateDims(sessionId, cols, rows);
      // 出生尺寸同步给池：XtermTerminal 挂载时 acquire 消费。
      terminalXtermPool.setBirthDims(sessionId, cols, rows);
      useAppStore.getState().terminalUpdatePane(tabId, paneId, { sessionId, status: 'running' });
      devMark('store-updated', paneId);
      devMeasure(
        'attach',
        `adl:terminal:attach-start:${paneId}`,
        `adl:terminal:store-updated:${paneId}`,
      );
    } catch (err) {
      console.error('Terminal creation error:', err);
      if (replacedSessionId) {
        terminalXtermPool.release(replacedSessionId);
      }
      useAppStore.getState().terminalUpdatePane(tabId, paneId, { status: 'terminated' });
    }
  };

  activatePane = (tabId: string, paneId: string): Promise<void> => {
    const inFlight = this.activating.get(paneId);
    if (inFlight) {
      return inFlight;
    }

    const run = (async () => {
      try {
        const tab = useAppStore.getState().terminalTabsById[tabId];
        if (!tab) {
          return;
        }
        const pane = tab.panes.find((p) => p.id === paneId);
        if (!pane) {
          return;
        }
        if (pane.sessionId && this.sessions.isLive(pane.sessionId)) {
          // PTY 存活：pool entry 已有完整 buffer，只需收敛网格/focus；网格生效后由池回调上报 PTY 尺寸。
          // 窗口最小化/面板隐藏时跳过测量（最小化时视口坍缩到 144×19，容器被
          // 最小尺寸托到 200×120，直接 fit 会得到 23×6 极小网格，重排可能丢失历史），
          // 但焦点仍要交给终端：fit 门控不该影响键盘焦点归属。
          const pooled = terminalXtermPool.get(pane.sessionId);
          if (pooled) {
            if (shouldFitTerminal(pooled.hostEl)) {
              // 走池的排队入口：先落地待写输出、解析排空后再改网格，网格生效后由池回调
              // 挂载侧上报 PTY（激活时重挂补 fit 也常在这里改列数）。
              const dims = terminalXtermPool.requestFit(pane.sessionId);
              if (!import.meta.env.TEST) {
                console.debug('[adl-terminal]', 'activate.fit-request', {
                  sessionId: pane.sessionId,
                  paneId,
                  cols: dims?.cols,
                  rows: dims?.rows,
                });
              }
            }
            pooled.terminal.focus();
          }
          return;
        }

        this.ensureTabCwdsLoaded();
        const rememberedCwd = this.tabCwds.get(tabId);

        await this.attachSession(tabId, paneId, pane.profile, tab.workspaceId, {
          cwdOverride: rememberedCwd,
        });

        // 补发 PTY 创建前缓冲的输入。只补发给「本次新建、且确实存活」的会话。
        const pending = this.pendingInput.get(paneId) ?? '';
        this.pendingInput.delete(paneId);
        const liveSessionId = useAppStore
          .getState()
          .terminalTabsById[tabId]?.panes.find((p) => p.id === paneId)?.sessionId;
        if (pending && liveSessionId && this.sessions.isLive(liveSessionId)) {
          window.digitalLife.pty.input(liveSessionId, pending);
        }
      } catch (err) {
        console.error('Terminal activation failed:', err);
      }
    })();

    this.activating.set(paneId, run);
    void run.then(() => {
      if (this.activating.get(paneId) === run) {
        this.activating.delete(paneId);
      }
    });
    return run;
  };

  // ---------------------------------------------------------------- 实例动作

  handleXtermData = (pane: PaneRef | undefined, data: string): void => {
    if (!pane) {
      return;
    }
    const sessionId = pane.sessionId;
    if (!sessionId || !this.sessions.isLive(sessionId)) {
      // PTY 尚未就绪：缓冲输入并触发激活。xterm 焦点上报的 \x1b[I/\x1b[O 不算用户输入。
      // eslint-disable-next-line no-control-regex
      const userInput = data.replace(/\x1b\[[IO]/g, '');
      if (userInput) {
        const buffered = this.pendingInput.get(pane.paneId) ?? '';
        this.pendingInput.set(pane.paneId, buffered + userInput);
      }
      void this.activatePane(pane.tabId, pane.paneId);
      return;
    }
    window.digitalLife.pty.input(sessionId, data);
  };

  handleXtermResize = (pane: PaneRef | undefined, cols: number, rows: number): void => {
    const targetSession = pane?.sessionId;
    if (!targetSession || !this.sessions.isLive(targetSession)) {
      return;
    }
    this.applySessionSize(targetSession, cols, rows);
  };

  /**
   * 杀死窗格进程（保留窗格本身）。
   *
   * **有意与 `teardownPane` 不同**（Ruling C-7）：`teardownPane` 用于关闭 / 移除窗格，
   * 会释放 xterm 池；而「杀死进程」后窗格仍然存在，必须**保留 xterm 池条目**（即保留
   * 最后一段输出）。否则 `XtermTerminal`（其 effect 只依赖 `[sessionId]`，且 sessionId
   * 仍留在 store）不会重新 acquire，窗格会变成没有任何状态提示的空白矩形，且与后端退出
   * （terminated 事件）路径的表现不一致。因此这里只 kill PTY、把会话标记为已死，
   * 不释放池、不清「本次运行创建过」的记录。
   */
  handleKillPane = (pane: PaneRef | undefined): void => {
    const sessionId = pane?.sessionId;
    if (!pane || !sessionId) {
      return;
    }
    this.endSession(sessionId, {
      keepPool: true,
      forgetCreated: false,
      logLabel: 'pane',
      paneId: pane.paneId,
    });
    // 按窗格更新：一个标签有多个窗格，必须只标记被 kill 的那个。
    useAppStore.getState().terminalUpdatePane(pane.tabId, pane.paneId, { status: 'terminated' });
  };

  handleCreatePane = async (tabId: string, profile?: TerminalProfile): Promise<void> => {
    const tab = useAppStore.getState().terminalTabsById[tabId];
    if (!tab) {
      return;
    }
    const paneId = useAppStore.getState().terminalAddPane(tabId, profile);
    if (!paneId) {
      return;
    }
    // 走 activatePane 而非直接 attachSession：视图侧激活 effect 也会对同一新窗格
    // 调用 activatePane，经其 activating 汇流避免同一窗格被创建出两个 PTY。
    await this.activatePane(tabId, paneId);
  };

  handleClosePane = (tabId: string, paneId: string): void => {
    const tab = useAppStore.getState().terminalTabsById[tabId];
    if (!tab) {
      return;
    }
    // 最后一个窗格：不再删窗格，改走「关闭整个标签」。
    if (tab.panes.length === 1) {
      this.handleCloseTab(tabId);
      return;
    }
    const pane = tab.panes.find((p) => p.id === paneId);
    if (!pane) {
      return;
    }
    this.teardownPane(paneId, pane.sessionId, 'on pane close');
    // store 内在移除活动窗格时重设 activePaneId。
    useAppStore.getState().terminalRemovePane(tabId, paneId);
  };

  handleCreateTab = async (profile?: TerminalProfile, workspaceId?: string): Promise<void> => {
    const { defaultTerminalProfile: currentDefault, workspaceDefaultProfiles: currentProfiles } =
      useAppStore.getState();

    let finalProfile: TerminalProfile;
    if (profile) {
      finalProfile = profile;
    } else if (workspaceId && currentProfiles[workspaceId]) {
      finalProfile = currentProfiles[workspaceId];
    } else {
      finalProfile = currentDefault;
    }

    useAppStore.getState().terminalCreateTab(finalProfile, workspaceId ?? '');
    const createdTab =
      useAppStore.getState().terminalTabsById[useAppStore.getState().terminalActiveTabId];
    const firstPane = createdTab?.panes[0];
    if (!createdTab || !firstPane) {
      return;
    }
    // 同 handleCreatePane：经 activatePane 去重，避免与视图侧激活 effect 双建 PTY。
    await this.activatePane(createdTab.id, firstPane.id);
  };

  handleSelectPane = (tabId: string, paneId: string): void => {
    useAppStore.getState().terminalSetActivePane(tabId, paneId);
    const pane = useAppStore.getState().terminalTabsById[tabId]?.panes.find((p) => p.id === paneId);
    // 无存活会话（空白 / 已退出）时点按即重建 shell；存活会话仅切换活动态。
    if (pane && !(pane.sessionId && this.sessions.isLive(pane.sessionId))) {
      void this.activatePane(tabId, paneId);
    }
  };

  handleSelectTab = (tabId: string): void => {
    const currentActiveTabId = useAppStore.getState().terminalActiveTabId;
    if (tabId === currentActiveTabId) {
      return;
    }
    useAppStore.getState().terminalSelectTab(tabId);
    const tab = useAppStore.getState().terminalTabsById[tabId];
    if (!tab) {
      return;
    }
    const pane = activePaneOf(tab);
    if (pane) {
      void this.activatePane(tab.id, pane.id);
    }
  };

  handleCloseTab = (tabId: string): void => {
    const tab = useAppStore.getState().terminalTabsById[tabId];
    tab?.panes.forEach((pane) => this.teardownPane(pane.id, pane.sessionId, 'on tab close'));
    if (this.tabCwds.delete(tabId)) {
      this.persistTabCwds();
    }
    useAppStore.getState().terminalCloseTab(tabId);
  };

  handleCloseAllTabs = (workspaceId?: string): void => {
    const tabs = useAppStore.getState().terminalTabs;
    const tabsToClose = selectTerminalTabsToClose(tabs, workspaceId);
    tabsToClose.forEach((tab) => {
      this.tabCwds.delete(tab.id);
      tab.panes.forEach((pane) => this.teardownPane(pane.id, pane.sessionId, 'on close-all'));
    });
    this.persistTabCwds();
    useAppStore.getState().terminalCloseAllTabs(workspaceId);
  };
}

/** 应用级单例：所有终端 PTY 运行时状态与全局副作用的唯一归属。 */
export const terminalPtyRuntime = new TerminalPtyRuntime();
