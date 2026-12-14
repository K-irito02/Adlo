import type { TerminalTabState } from '../slices/terminalSliceTypes';
import { persist } from './persist';

/**
 * 终端标签的落盘投影。
 *
 * `sessionId` 是进程内身份的投影，不是持久化真相：PTY 随进程退出全部失效，
 * 落盘它只会让重启后的 store 携带死会话（此前靠水合侧再擦一遍兜底）。
 * `status` 同理：重启后每个窗格都要由视图侧生命周期新建 shell（spec §10）。
 * 因此写盘前降为 idle 并剥离 sessionId，水合侧只做形状校验与 byId 重建。
 */
export function persistTerminalTabs(tabs: TerminalTabState[]): void {
  persist(
    'adl:terminal.tabs',
    tabs.map((tab) => ({
      ...tab,
      panes: tab.panes.map((pane) => {
        const { sessionId: _dead, ...rest } = pane;
        return { ...rest, status: 'idle' as const };
      }),
    })),
  );
}
