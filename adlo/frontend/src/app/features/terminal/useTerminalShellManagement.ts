import { terminalSelectors } from '@stores/selectors';
import { terminalProfileLabel } from '@stores/slices/terminalSliceTypes';
import { useTerminalMenus } from './useTerminalMenus';
import type { TerminalProfile } from '@stores/types';

/**
 * 终端 Shell 管理 Hook：组合菜单逻辑与默认 profile 派生。
 *
 * 职责：
 * - 复合按钮的独立 shell profile 与当前 profile 标签派生
 * - 终端菜单 / Shell 菜单状态与项（委托 useTerminalMenus）
 * - 更多操作菜单（菜单项定义见 useTerminalMenus；目标由 useTerminalMenus 直读 store 派生，不经本层透传）
 */
export function useTerminalShellManagement() {
  const shellSelectorProfile = terminalSelectors.useShellSelectorProfile();

  const {
    terminalMenuOpen,
    setTerminalMenuOpen,
    shellMenuOpen,
    setShellMenuOpen,
    terminalMenuRef,
    shellMenuRef,
    terminalMenuItems,
    shellMenuItems,
    updateProfile,
  } = useTerminalMenus();

  const currentProfile: TerminalProfile = shellSelectorProfile;
  const currentProfileLabel = terminalProfileLabel(currentProfile);

  return {
    currentProfile,
    currentProfileLabel,
    terminalMenuOpen,
    setTerminalMenuOpen,
    shellMenuOpen,
    setShellMenuOpen,
    terminalMenuRef,
    shellMenuRef,
    terminalMenuItems,
    shellMenuItems,
    updateProfile,
  };
}
