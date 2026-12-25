import type { TerminalProfile } from '@stores/types';
import { wslDistroNameFromProfile } from '@stores/slices/terminalSliceTypes';
import { useAppStore } from '@stores/slicedStore';
import { getAppCopy } from '@i18n/getAppCopy';
import { formatT } from '@i18n/formatT';

type WslProfileActionContext = 'select' | 'open';

async function readCopy() {
  return getAppCopy(useAppStore.getState().appInfo);
}

/**
 * 指向失效 WSL 时的共用出口：设置条目保留并标为失效、同步从三处终端入口移出
 * （`inMenus=false`），并在应用右下角弹出既有 ToastCard（ErrorToast 队列，warning 级）。
 * 不回到 PowerShell 打开终端。
 */
async function reportMissingWslProfile(
  name: string,
  context: WslProfileActionContext,
): Promise<void> {
  const store = useAppStore.getState();
  const entry = store.injectedWslProfiles.find((item) => item.name === name);
  const status =
    entry && entry.status !== 'active'
      ? entry.status
      : context === 'select'
        ? 'deleted'
        : 'invalid';
  store.markWslProfileUnavailable(name, status);

  const t = await readCopy();
  const reason = formatT(
    t,
    status === 'deleted' ? 'terminalWslReasonDeleted' : 'terminalWslReasonInvalid',
  );
  const title = formatT(
    t,
    context === 'select' ? 'terminalWslSelectGoneTitle' : 'terminalWslOpenGoneTitle',
    { name, reason },
  );
  const detail = formatT(
    t,
    context === 'select' ? 'terminalWslSelectGoneDetail' : 'terminalWslOpenGoneDetail',
    { name, reason },
  );
  useAppStore.getState().reportError('TERMINAL_WSL_UNAVAILABLE', detail, 'terminal', {
    level: 'warning',
    title,
    actions: [
      {
        label: t.terminalWslOpenSettingsAction,
        run: () => {
          const latest = useAppStore.getState();
          latest.setActiveSettingsGroup('terminal');
          latest.navigateRightTool('settings');
          return true;
        },
      },
    ],
  });
}

/**
 * 校验一个终端 profile 当前是否可用。内置类型直接通过；WSL profile 先看本地
 * 已知失效状态（不重复探测），再按需调用后端 `detectWsl` 验证发行版仍存在。
 * 仅在用户点选/打开时调用，不轮询、不自动检测。
 */
export async function ensureWslProfileUsable(
  profile: TerminalProfile,
  context: WslProfileActionContext,
): Promise<boolean> {
  const name = wslDistroNameFromProfile(profile);
  if (name === null) {
    return true;
  }
  const store = useAppStore.getState();
  const entry = store.injectedWslProfiles.find((item) => item.name === name);
  if (!entry || entry.status !== 'active') {
    await reportMissingWslProfile(name, context);
    return false;
  }
  const env = typeof window !== 'undefined' ? window.digitalLife?.env : undefined;
  if (!env?.detectWsl) {
    store.showToast((await readCopy()).terminalWslProbeFailed, 'error');
    return false;
  }
  try {
    const result = await env.detectWsl();
    if (!result.ok || !result.data.supported) {
      useAppStore.getState().showToast((await readCopy()).terminalWslProbeFailed, 'error');
      return false;
    }
    const latestEntry = useAppStore
      .getState()
      .injectedWslProfiles.find((item) => item.name === name);
    if (!latestEntry || latestEntry.status !== 'active') {
      return false;
    }
    if (!result.data.distros.some((distro) => distro.name === name)) {
      await reportMissingWslProfile(name, context);
      return false;
    }
    return true;
  } catch {
    useAppStore.getState().showToast((await readCopy()).terminalWslProbeFailed, 'error');
    return false;
  }
}
