import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { IpcErrorCode } from '../../../../shared/ipc/shared';
import type { StoreState } from '../../StoreState';
import type { AppUpdateCheckResult, UpdateBridge } from '../../../../shared/ipc/update';
import type { NotificationSlice } from '../notificationSlice';
import { createNotificationSlice } from '../notificationSlice';
import { createAppUpdateSlice, DEFAULT_APP_UPDATE_PERSISTED } from '../appUpdateSlice';
import type { AppUpdateSlice } from '../appUpdateSlice';
import { createAppInfo } from '../../../../test-fixtures/appInfo';

type TestState = AppUpdateSlice & NotificationSlice & Pick<StoreState, 'appInfo'>;

/**
 * 最小 store 环境：切片只依赖 `set`/`get` 两个注入口，这里按同样的签名实现，
 * 不做类型擦除断言（store 层有 ratchet 守卫禁止新增）。
 */
function createHarness() {
  let state!: StoreState;
  const get = (): StoreState => state;
  const set = (partial: Partial<TestState> | ((current: StoreState) => Partial<TestState>)) => {
    const patch = typeof partial === 'function' ? partial(state) : partial;
    // 原地合并：切片方法拿到的 `get()` 引用必须与测试持有的对象是同一个。
    Object.assign(state, patch);
  };
  const seed = (initial: TestState) => {
    state = initial as StoreState;
  };
  return { get, set, seed };
}

function result(overrides: Partial<AppUpdateCheckResult> = {}): AppUpdateCheckResult {
  return {
    currentVersion: '0.1.0',
    available: true,
    version: '0.2.0',
    notes: '修复若干问题',
    publishedAt: '2026-11-18T00:00:00Z',
    source: 'https://gitee.com/example/latest.json',
    error: null,
    downloaded: false,
    ...overrides,
  };
}

function installBridge(overrides: Partial<UpdateBridge> = {}): {
  check: ReturnType<typeof vi.fn>;
  staged: ReturnType<typeof vi.fn>;
  download: ReturnType<typeof vi.fn>;
  install: ReturnType<typeof vi.fn>;
} {
  const check = (overrides.check ??
    vi.fn(async () => ({ ok: true as const, data: result() }))) as ReturnType<typeof vi.fn>;
  const staged = (overrides.staged ??
    vi.fn(async () => ({ ok: true as const, data: null }))) as ReturnType<typeof vi.fn>;
  const download = (overrides.download ??
    vi.fn(async () => ({ ok: true as const, data: undefined }))) as ReturnType<typeof vi.fn>;
  const install = (overrides.install ??
    vi.fn(async () => ({ ok: true as const, data: undefined }))) as ReturnType<typeof vi.fn>;
  const bridge: UpdateBridge = {
    supported: true,
    check: overrides.check ?? check,
    staged: overrides.staged ?? staged,
    download: overrides.download ?? download,
    install: overrides.install ?? install,
    onProgress: () => () => undefined,
    onInstalling: () => () => undefined,
    ...overrides,
  };
  Object.defineProperty(window, 'digitalLife', {
    value: { update: bridge },
    configurable: true,
    writable: true,
  });
  return { check, staged, download, install };
}

function setup(): TestState {
  const harness = createHarness();
  harness.seed({
    ...createAppUpdateSlice(harness.set, harness.get),
    ...createNotificationSlice(harness.set, harness.get),
    appInfo: undefined,
  });
  return harness.get();
}

const updateNotifications = (state: TestState) =>
  state.notifications.filter((notification) => notification.type === 'update');

describe('appUpdateSlice', () => {
  beforeEach(() => {
    vi.spyOn(Date, 'now').mockReturnValue(1_700_000_000_000);
    localStorage.clear();
  });

  afterEach(() => {
    vi.restoreAllMocks();
    Object.defineProperty(window, 'digitalLife', { value: undefined, configurable: true });
  });

  it('首次检查发现新版本：写入状态并生成一条更新通知', async () => {
    installBridge();
    const state = setup();

    await state.checkAppUpdate();

    expect(state.appUpdateStatus).toBe('available');
    expect(state.appUpdateVersion).toBe('0.2.0');
    expect(state.appUpdateNotes).toBe('修复若干问题');
    const cards = updateNotifications(state);
    expect(cards).toHaveLength(1);
    expect(cards[0]?.title).toBe('v0.2.0');
    expect(cards[0]?.type).toBe('update');
  });

  it('按界面语言请求对应语言的更新说明（英文界面 → en）', async () => {
    const bridge = installBridge();
    const state = setup();
    vi.spyOn(navigator, 'language', 'get').mockReturnValue('en-US');

    await state.checkAppUpdate();

    expect(bridge.check).toHaveBeenCalledWith('en');
  });

  it('按界面语言请求对应语言的更新说明（中文界面 → zh）', async () => {
    const bridge = installBridge();
    const state = setup();
    vi.spyOn(navigator, 'language', 'get').mockReturnValue('zh-CN');

    await state.checkAppUpdate();

    expect(bridge.check).toHaveBeenCalledWith('zh');
  });

  it('同版本重复检查不会重复生成更新卡片', async () => {
    installBridge();
    const state = setup();

    await state.checkAppUpdate();
    await state.checkAppUpdate();

    expect(updateNotifications(state)).toHaveLength(1);
  });

  it('已跳过的版本不再生成通知，但仍保留可下载状态', async () => {
    installBridge();
    const state = setup();
    state.appUpdatePersisted = { ...DEFAULT_APP_UPDATE_PERSISTED, skippedVersion: '0.2.0' };

    await state.checkAppUpdate();

    expect(state.appUpdateStatus).toBe('available');
    expect(updateNotifications(state)).toHaveLength(0);
  });

  it('跳过后再手动检查仍会补回卡片（自动检查不会）', async () => {
    installBridge();
    const state = setup();

    await state.checkAppUpdate();
    state.skipAppUpdateVersion();
    expect(updateNotifications(state)).toHaveLength(0);

    await state.checkAppUpdate();
    expect(updateNotifications(state)).toHaveLength(0);

    await state.checkAppUpdate({ manual: true });

    expect(updateNotifications(state)).toHaveLength(1);
  });

  it('下载失败进入 error，成功后进入 downloaded', async () => {
    const failing = vi.fn(async () => ({
      ok: false as const,
      error: { code: IpcErrorCode.NETWORK_ERROR, message: 'boom' },
    }));
    installBridge({ download: failing });
    const state = setup();
    state.appUpdateVersion = '0.2.0';

    await state.downloadAppUpdate();
    expect(state.appUpdateStatus).toBe('error');
    expect(state.appUpdateError).toBe('boom');

    installBridge();
    await state.downloadAppUpdate();
    expect(state.appUpdateStatus).toBe('downloaded');
    expect(state.appUpdateProgress).toBeNull();
  });

  it('跳过版本会同时清掉该版本卡片', async () => {
    installBridge();
    const state = setup();
    await state.checkAppUpdate();
    expect(updateNotifications(state)).toHaveLength(1);

    state.skipAppUpdateVersion();

    expect(state.appUpdatePersisted.skippedVersion).toBe('0.2.0');
    expect(state.appUpdateStatus).toBe('idle');
    expect(updateNotifications(state)).toHaveLength(0);
  });

  it('未跳过版本时自动检查会补回被删掉的卡片', async () => {
    installBridge();
    const state = setup();

    await state.checkAppUpdate();
    const [card] = updateNotifications(state);
    expect(card).toBeDefined();
    state.removeNotification(card.id);
    expect(updateNotifications(state)).toHaveLength(0);

    await state.checkAppUpdate();

    expect(updateNotifications(state)).toHaveLength(1);
  });

  it('所有来源都不可用时显示检查失败，而不是已是最新', async () => {
    installBridge({
      check: vi.fn(async () => ({
        ok: true as const,
        data: result({
          available: false,
          version: null,
          notes: null,
          source: null,
          error: 'gitee: timeout | github: timeout',
        }),
      })),
    });
    const state = setup();

    await state.checkAppUpdate({ manual: true });

    expect(state.appUpdateStatus).toBe('error');
    expect(state.appUpdateError).toContain('timeout');
    expect(state.appUpdateUpToDate).toBe(false);
  });

  it('检查结果变为「已是最新」时清掉旧的更新卡片', async () => {
    const check = vi
      .fn()
      .mockResolvedValueOnce({ ok: true as const, data: result() })
      .mockResolvedValueOnce({
        ok: true as const,
        data: result({ available: false, version: null, notes: null, source: null }),
      });
    installBridge({ check });
    const state = setup();

    await state.checkAppUpdate();
    expect(updateNotifications(state)).toHaveLength(1);

    await state.checkAppUpdate({ manual: true });
    expect(updateNotifications(state)).toHaveLength(0);
  });

  it('后台检查返回已下载时保持已下载状态并保留可安装卡片', async () => {
    installBridge({
      check: vi.fn(async () => ({
        ok: true as const,
        data: result({ downloaded: true }),
      })),
    });
    const state = setup();

    await state.checkAppUpdate();

    expect(state.appUpdateStatus).toBe('downloaded');
    expect(updateNotifications(state)).toHaveLength(1);
  });

  it('restoreAppUpdate 在启动时恢复已暂存更新并补回可安装卡片', async () => {
    const bridge = installBridge({
      staged: vi.fn(async () => ({
        ok: true as const,
        data: {
          version: '0.2.0',
          notes: '暂存的更新说明',
          publishedAt: '2026-11-18T00:00:00Z',
          source: 'https://gitee.com/example/latest.json',
          downloadedAt: 1_700_000_000_000,
        },
      })),
    });
    const state = setup();
    vi.spyOn(navigator, 'language', 'get').mockReturnValue('zh-CN');

    await state.restoreAppUpdate();

    expect(bridge.staged).toHaveBeenCalledWith('zh');
    expect(state.appUpdateStatus).toBe('downloaded');
    expect(state.appUpdateVersion).toBe('0.2.0');
    expect(state.appUpdateNotes).toBe('暂存的更新说明');
    const cards = updateNotifications(state);
    expect(cards).toHaveLength(1);
    expect(cards[0]?.title).toBe('v0.2.0');
  });

  it('已有可用更新状态时 restoreAppUpdate 不覆盖当前状态、不发起 staged 请求', async () => {
    const bridge = installBridge();
    const state = setup();
    state.appUpdateStatus = 'available';
    state.appUpdateVersion = '0.2.0';

    await state.restoreAppUpdate();

    expect(bridge.staged).not.toHaveBeenCalled();
    expect(bridge.check).not.toHaveBeenCalled();
    expect(state.appUpdateStatus).toBe('available');
  });

  it('restoreAppUpdate 按界面配置语言请求暂存说明（配置语言优先于系统语言）', async () => {
    const bridge = installBridge({
      staged: vi.fn(async () => ({
        ok: true as const,
        data: {
          version: '0.2.0',
          notes: 'English notes',
          publishedAt: null,
          source: 'https://gitee.com/example/latest.json',
          downloadedAt: 1,
        },
      })),
    });
    const state = setup();
    vi.spyOn(navigator, 'language', 'get').mockReturnValue('zh-CN');
    state.appInfo = createAppInfo({ config: { language: 'en-US' } });

    await state.restoreAppUpdate();

    expect(bridge.staged).toHaveBeenCalledWith('en');
  });

  it('安装启动失败且暂存包仍有效时恢复 downloaded 状态并保留提示', async () => {
    const bridge = installBridge({
      install: vi.fn(async () => ({
        ok: false as const,
        error: { code: IpcErrorCode.INTERNAL_ERROR, message: 'spawn failed' },
      })),
      staged: vi.fn(async () => ({
        ok: true as const,
        data: {
          version: '0.2.0',
          notes: '保留的说明',
          publishedAt: '2026-11-18T00:00:00Z',
          source: 'https://gitee.com/example/latest.json',
          downloadedAt: 1,
        },
      })),
    });
    const state = setup();
    state.appUpdateStatus = 'downloaded';
    state.appUpdateVersion = '0.2.0';
    state.appUpdateNotes = '旧说明';
    state.appUpdateSource = 'https://gitee.com/example/latest.json';
    vi.spyOn(navigator, 'language', 'get').mockReturnValue('zh-CN');

    await state.installAppUpdate();

    expect(bridge.staged).toHaveBeenCalledWith('zh');
    expect(state.appUpdateStatus).toBe('downloaded');
    expect(state.appUpdateVersion).toBe('0.2.0');
    expect(state.appUpdateNotes).toBe('保留的说明');
    expect(state.appUpdatePublishedAt).toBe('2026-11-18T00:00:00Z');
    expect(state.appUpdateError).toBe('spawn failed');
  });

  it('安装启动失败且暂存包已被清理时进入 error（后续走重新下载/检查）', async () => {
    installBridge({
      install: vi.fn(async () => ({
        ok: false as const,
        error: { code: IpcErrorCode.INTERNAL_ERROR, message: 'staged missing' },
      })),
      staged: vi.fn(async () => ({ ok: true as const, data: null })),
    });
    const state = setup();
    state.appUpdateStatus = 'downloaded';
    state.appUpdateVersion = '0.2.0';

    await state.installAppUpdate();

    expect(state.appUpdateStatus).toBe('error');
    expect(state.appUpdateError).toBe('staged missing');
  });

  it('restoreAppUpdate 对被跳过的版本不恢复卡片与状态', async () => {
    installBridge({
      staged: vi.fn(async () => ({
        ok: true as const,
        data: {
          version: '0.2.0',
          notes: '说明',
          publishedAt: null,
          source: 'https://gitee.com/example/latest.json',
          downloadedAt: 1,
        },
      })),
    });
    const state = setup();
    state.appUpdatePersisted = { ...DEFAULT_APP_UPDATE_PERSISTED, skippedVersion: '0.2.0' };

    await state.restoreAppUpdate();

    expect(state.appUpdateStatus).toBe('idle');
    expect(updateNotifications(state)).toHaveLength(0);
  });

  it('已下载状态下检查失败不会丢失已下载状态（可稍后重试安装）', async () => {
    installBridge({
      check: vi.fn(async () => ({
        ok: false as const,
        error: { code: IpcErrorCode.NETWORK_ERROR, message: 'offline' },
      })),
    });
    const state = setup();
    state.appUpdateStatus = 'downloaded';
    state.appUpdateVersion = '0.2.0';
    state.appUpdateNotes = '旧说明';

    await state.checkAppUpdate({ manual: true });

    expect(state.appUpdateStatus).toBe('downloaded');
    expect(state.appUpdateVersion).toBe('0.2.0');
    expect(state.appUpdateNotes).toBe('旧说明');
    expect(state.appUpdateError).toBe('offline');
  });

  it('浏览器模式的桥接不支持时不发请求、不改状态', async () => {
    const bridge = installBridge({ supported: false });
    const state = setup();

    await state.checkAppUpdate();

    expect(bridge.check).not.toHaveBeenCalled();
    expect(state.appUpdateStatus).toBe('idle');
  });

  it('检查完没有新版本时记录「已是最新」，而不是只留一个时间戳', async () => {
    installBridge({
      check: vi.fn(async () => ({
        ok: true as const,
        data: result({ available: false, version: null, notes: null, source: null }),
      })),
    });
    const state = setup();

    await state.checkAppUpdate();

    expect(state.appUpdateStatus).toBe('idle');
    expect(state.appUpdateUpToDate).toBe(true);
    expect(state.appUpdatePersisted.lastCheckedAt).not.toBeNull();
  });
});
