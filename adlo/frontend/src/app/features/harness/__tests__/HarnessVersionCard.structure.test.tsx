import { describe, it, expect, afterEach, vi } from 'vitest';
import { render, cleanup, fireEvent, screen, within, act } from '@testing-library/react';
import type { CopyDict } from '@i18n';
import { TCopyProvider } from '@i18n/TCopyContext';
import { useAppStore } from '@stores/slicedStore';
import { HarnessVersionCard } from '../HarnessVersionCard';
import type {
  HarnessVersionBridge,
  HarnessVersionResult,
  HarnessVersionSnapshot,
  HarnessVersionStatus,
} from '../harnessVersionBridge';
import { DshVersionReadout } from '@features/dsh/DshVersionReadout';

/**
 * 旧 DSH 版本管理块的结构契约（基线 `2ea69fd7` 的 `DshVersionManagement` + `dsh-version.css`）：
 * 单张 `adl-settings-card`、行顺序 source → current → check/update → stable → prerelease →
 * official-links、行内 channel picker 菜单、行内单值读数与卸载提示。
 * 通用卡片改用中性前缀 `adl-harness-version__*` 复刻这套结构；手动版本行、
 * 系统安装位置行、未安装提示行与已安装版本独立卡均已删除，两组结构一致。
 */

const mockT = new Proxy({} as Record<string, string>, {
  get: (_, key) => (typeof key === 'string' ? key : ''),
}) as unknown as CopyDict;

function status(overrides: Partial<HarnessVersionStatus> = {}): HarnessVersionStatus {
  return {
    currentSelected: '1.1.0',
    installed: ['1.1.0', '1.0.0'],
    latestAvailable: '1.2.0',
    hasUpdate: true,
    prereleaseAvailable: '2.0.0-rc.2',
    hasPrereleaseUpdate: false,
    prereleaseUnknown: false,
    ...overrides,
  };
}

const CATALOG = {
  stable: [
    { version: '1.2.0', publishedAt: '2026-01-02T03:04:00Z' },
    { version: '1.1.0', publishedAt: '2026-01-01T00:00:00Z' },
    { version: '1.0.0', publishedAt: null },
  ],
  prerelease: [
    { version: '2.0.0-rc.2', publishedAt: '2026-02-02T03:04:00Z' },
    { version: '2.0.0-rc.1', publishedAt: null },
  ],
  latestStable: '1.2.0',
  latestPrerelease: '2.0.0-rc.2',
};

function snapshot(overrides: Partial<HarnessVersionSnapshot> = {}): HarnessVersionSnapshot {
  return {
    status: status(),
    catalog: CATALOG,
    source: { mode: 'auto', ready: true },
    failed: false,
    ...overrides,
  };
}

const OK: HarnessVersionResult = { ok: true };

/** DSH 形态：双通道选择器 + 卸载确认 + 只检查更新 + 官方术语标签（旧行结构）。 */
function dshBridge(
  overrides: Partial<HarnessVersionBridge<unknown>> & { initial?: HarnessVersionSnapshot } = {},
): HarnessVersionBridge<unknown> {
  const { initial = snapshot(), ...rest } = overrides;
  return {
    toolName: 'settingsDsh',
    available: true,
    capabilities: {
      uninstallConfirm: true,
      updateAction: 'check',
      taskCounts: true,
      sourceManaged: true,
      resetSourceAction: false,
    },
    labels: {
      stable: 'dshOfficialStable',
      prerelease: 'dshPrereleaseTitle',
      uninstallCurrentHint: 'dshUninstallCurrentHint',
    },
    load: vi.fn(async () => initial),
    getTask: vi.fn(async () => null),
    install: vi.fn(async () => OK),
    update: vi.fn(async () => OK),
    checkUpdate: vi.fn(async () => OK),
    revert: vi.fn(async () => OK),
    uninstall: vi.fn(async () => OK),
    reinstall: vi.fn(async () => OK),
    cancel: vi.fn(async () => OK),
    saveSourceMode: vi.fn(async () => OK),
    resetSourceMode: vi.fn(async () => OK),
    notify: vi.fn(),
    ...rest,
  };
}

/** 捕获 ResizeObserver 实例，供「面板恢复宽度后重测」类用例驱动。 */
class CapturingResizeObserver {
  static all: CapturingResizeObserver[] = [];
  readonly observed: Element[] = [];
  constructor(private readonly callback: ResizeObserverCallback) {
    CapturingResizeObserver.all.push(this);
  }
  observe(target: Element): void {
    this.observed.push(target);
  }
  unobserve(): void {}
  disconnect(): void {}
  takeRecords(): ResizeObserverEntry[] {
    return [];
  }
  trigger(): void {
    this.callback([], this as unknown as ResizeObserver);
  }
  /** 装回原实现（用例结束必须调用）。 */
  static install(): () => void {
    const original = globalThis.ResizeObserver;
    CapturingResizeObserver.all = [];
    vi.stubGlobal('ResizeObserver', CapturingResizeObserver as unknown as typeof ResizeObserver);
    return () => {
      vi.stubGlobal('ResizeObserver', original);
      CapturingResizeObserver.all = [];
    };
  }
}

/** 造一个真实的设置面板容器：锚点回退分支依赖 `.adl-settings-panel` 祖先。 */
function settingsPanel(): HTMLElement {
  const panel = document.createElement('div');
  panel.className = 'adl-settings-panel';
  document.body.appendChild(panel);
  return panel;
}

function renderDshCard(
  bridge: HarnessVersionBridge<unknown>,
  options?: { container?: HTMLElement },
) {
  return render(
    <TCopyProvider t={mockT} locale="en-US">
      <HarnessVersionCard
        bridge={bridge}
        slots={{
          hideHeader: true,
          sourceHint: 'dshVersionSourceHint',
          sourceOptions: [
            { value: 'auto', label: 'dshVersionSourceAuto' },
            { value: 'system', label: 'dshVersionSourceSystem' },
            { value: 'host', label: 'dshVersionSourceHost' },
          ],
          sourceNote: (
            <>
              <small className="adl-harness-version__row-warn">dshSystemManagedNote</small>
            </>
          ),
          currentHint: 'dshCurrentVersionHint',
          stableHint: 'dshOfficialStableHint',
          prereleaseHint: 'dshPrereleaseHint',
          runtimeReadout: <span className="adl-harness-version__readout-value">1.1.0</span>,
          footer: (
            <div className="adl-settings-row" data-settings-row="dshOfficialLinksLabel">
              <div className="adl-settings-row__label">
                <div className="adl-settings-row__label-text">
                  <span>dshOfficialLinksLabel</span>
                </div>
              </div>
            </div>
          ),
        }}
      />
    </TCopyProvider>,
    options,
  );
}

function mainCard(container: HTMLElement): HTMLElement {
  const cards = container.querySelectorAll('.adl-harness-version .adl-settings-card');
  expect(cards).toHaveLength(1);
  return cards[0] as HTMLElement;
}

function rowMarkers(card: HTMLElement): (string | null)[] {
  return Array.from(card.querySelectorAll(':scope > .adl-settings-row')).map((row) =>
    row.getAttribute('data-settings-row'),
  );
}

afterEach(() => {
  cleanup();
  vi.useRealTimers();
  useAppStore.setState({
    sourceStatus: null,
    versionStatus: null,
    versionCatalog: null,
    settingsSnapshotFailed: false,
    dshVersionSourcePending: null,
  });
});

describe('HarnessVersionCard old-DSH structure', () => {
  it('renders exactly one settings card with the old six-row order', async () => {
    const bridge = dshBridge();
    const { container } = renderDshCard(bridge);
    // 首屏快照落定后断言（`load` 被调用不等于快照已应用；picker 按钮只在落定后出现）。
    await screen.findByRole('button', { name: '1.1.0' });

    const card = mainCard(container);
    expect(rowMarkers(card)).toEqual([
      'harnessVersionSourceTitle',
      'harnessVersionCurrent',
      'harnessVersionUpdate',
      'dshOfficialStable',
      'dshPrereleaseTitle',
      'dshOfficialLinksLabel',
    ]);
  });

  it('renders the source row first with a select and the warn-note slot', async () => {
    const bridge = dshBridge();
    const { container } = renderDshCard(bridge);
    // 首屏快照落定后断言（`load` 被调用不等于快照已应用；picker 按钮只在落定后出现）。
    await screen.findByRole('button', { name: '1.1.0' });

    const card = mainCard(container);
    const sourceRow = card.querySelector(
      ':scope > .adl-settings-row[data-settings-row="harnessVersionSourceTitle"]',
    ) as HTMLElement;
    expect(sourceRow).not.toBeNull();
    // OpenCode 组不在 settings.css 的组级居中名单内（通用 .adl-settings-controls /
    // 浏览器 / DSH 三组），本行靠 `--center` 与 DSH 组对齐；窄档会被堆叠规则覆盖回 stretch。
    expect(sourceRow.classList.contains('adl-settings-row--center')).toBe(true);
    // 旧实现是自定义下拉（SettingsSelect），不是原生 select。
    expect(sourceRow.querySelector('select')).toBeNull();
    expect(
      within(sourceRow).getByRole('button', { name: 'harnessVersionSourceTitle' }),
    ).not.toBeNull();
    expect(sourceRow.querySelector('.adl-harness-version__row-warn')?.textContent).toBe(
      'dshSystemManagedNote',
    );
  });

  it('keeps the current row readout inline and vertically centered', async () => {
    const bridge = dshBridge();
    const { container } = renderDshCard(bridge);
    // 首屏快照落定后断言（`load` 被调用不等于快照已应用；picker 按钮只在落定后出现）。
    await screen.findByRole('button', { name: '1.1.0' });

    const card = mainCard(container);
    const currentRow = card.querySelector(
      ':scope > .adl-settings-row[data-settings-row="harnessVersionCurrent"]',
    ) as HTMLElement;
    expect(currentRow).not.toBeNull();
    const readout = currentRow.querySelector('.adl-harness-version__readout');
    expect(readout).not.toBeNull();
    expect(readout?.querySelector('.adl-harness-version__readout-value')).not.toBeNull();
    // 当前版本行只承载版本号：更新徽章 / 最新版本 / 来源副行都不在这一行。
    expect(readout?.children).toHaveLength(1);
    expect(readout?.textContent).not.toContain('harnessVersionHasUpdate');
    expect(readout?.textContent).not.toContain('harnessVersionNoUpdate');
    // 单值行纵向居中；通道行保持与版本选择器同行对齐（不加居中修饰类）。
    expect(currentRow.className).toContain('adl-harness-version__row--center');
    const updateRow = card.querySelector(
      ':scope > .adl-settings-row[data-settings-row="harnessVersionUpdate"]',
    ) as HTMLElement;
    expect(updateRow.className).toContain('adl-harness-version__row--center');
    const stableRow = card.querySelector(
      ':scope > .adl-settings-row[data-settings-row="dshOfficialStable"]',
    ) as HTMLElement;
    expect(stableRow.className).not.toContain('adl-harness-version__row--center');
  });

  it('面板宽度恢复后重测：ResizeObserver 触发时把实测宽度写回下拉框', async () => {
    // 回归：面板先窄/未布局（量不到），恢复宽度后必须重测——删掉 ResizeObserver 重测
    // 逻辑时本用例变红（下拉框会一直保持无宽度 / 旧宽度）。
    const restore = CapturingResizeObserver.install();
    try {
      const panel = settingsPanel();
      const { container } = renderDshCard(dshBridge(), { container: panel });
      await screen.findByRole('button', { name: '1.1.0' });

      // 观测锚点必须是设置面板本身：删掉 observe(anchor) 时本断言变红。
      // （「撤销锚点回退」由下一个用例保护——本用例 fixture 含稳定尺子，退回 stable-only 仍绿。）
      const observedPanel = CapturingResizeObserver.all.some((observer) =>
        observer.observed.some((el) => el === panel),
      );
      expect(observedPanel).toBe(true);

      const realPickers = [
        ...container.querySelectorAll<HTMLElement>('.adl-harness-version__version-picker'),
      ].filter((el) => el.closest('.adl-harness-version__version-sizer') === null);
      expect(realPickers.length).toBeGreaterThan(0);
      for (const picker of realPickers) {
        expect(picker.style.width).toBe('');
      }

      // 模拟面板恢复宽度：测量尺此时读得到内容宽度（200px）。
      for (const el of container.querySelectorAll<HTMLElement>(
        '.adl-harness-version__version-sizer > *',
      )) {
        Object.defineProperty(el, 'scrollWidth', { configurable: true, value: 200 });
      }
      act(() => {
        for (const observer of CapturingResizeObserver.all) {
          observer.trigger();
        }
      });
      for (const picker of realPickers) {
        expect(picker.style.width).toBe('208px');
      }
    } finally {
      restore();
    }
  });

  it('只有预发布版本时，重测锚点仍落在设置面板上', async () => {
    // 回归：锚点回退必须覆盖「稳定通道为空、只有预发布尺子」的形态，否则该形态
    // 只能退回 documentElement，面板宽度恢复不会触发重测。
    const restore = CapturingResizeObserver.install();
    try {
      const panel = settingsPanel();
      renderDshCard(
        dshBridge({
          initial: snapshot({
            // 稳定通道真的为空（无已装、无当前、无最新）：否则已装版本会被并入稳定通道，
            // 稳定尺子仍然存在，测不到预发布回退分支。
            status: status({
              currentSelected: null,
              installed: [],
              latestAvailable: null,
              hasUpdate: false,
              prereleaseAvailable: '2.0.0-rc.2',
              hasPrereleaseUpdate: false,
            }),
            catalog: {
              stable: [],
              prerelease: [{ version: '2.0.0-rc.2', publishedAt: null }],
              latestStable: null,
              latestPrerelease: '2.0.0-rc.2',
            },
          }),
        }),
        { container: panel },
      );
      await screen.findByRole('button', { name: '2.0.0-rc.2' });

      const observedPanel = CapturingResizeObserver.all.some((observer) =>
        observer.observed.some((el) => el === panel),
      );
      expect(observedPanel).toBe(true);
    } finally {
      restore();
    }
  });

  it('不把「量不到宽度」的读数写成 inline width（灰底残缺回归）', async () => {
    const bridge = dshBridge();
    const { container } = renderDshCard(bridge);
    await screen.findByRole('button', { name: '1.1.0' });

    const pickers = container.querySelectorAll<HTMLElement>('.adl-harness-version__version-picker');
    expect(pickers.length).toBeGreaterThan(0);
    for (const picker of pickers) {
      // 本用例环境（jsdom）下 scrollWidth 读数为 0，等价于面板未布局。旧实现会写成 8px，
      // 于是灰底只剩一小条、版本号/徽章溢出到框外；现在必须保持无 inline width。
      expect(picker.style.width).toBe('');
    }
  });

  it('opens the channel picker menu with version/time/badges/check-slot and aria wiring', async () => {
    const bridge = dshBridge();
    const { container } = renderDshCard(bridge);
    // 首屏快照落定后断言（`load` 被调用不等于快照已应用；picker 按钮只在落定后出现）。
    await screen.findByRole('button', { name: '1.1.0' });

    const card = mainCard(container);
    const stableRow = card.querySelector(
      ':scope > .adl-settings-row[data-settings-row="dshOfficialStable"]',
    ) as HTMLElement;
    const picker = within(stableRow).getByRole('button', { name: '1.1.0' });
    expect(picker.className).toContain('adl-harness-version__version-picker');
    expect(picker).toHaveAttribute('aria-haspopup', 'listbox');
    expect(picker).toHaveAttribute('aria-expanded', 'false');

    fireEvent.click(picker);
    expect(picker).toHaveAttribute('aria-expanded', 'true');
    const menu = screen.getByRole('listbox');
    expect(menu.className).toContain('adl-harness-version__version-menu');
    const options = within(menu).getAllByRole('option');
    expect(options).toHaveLength(3);
    for (const option of options) {
      expect(option.className).toContain('adl-harness-version__version-menu-item');
      expect(option).toHaveAttribute('aria-selected');
      expect(
        option.querySelector('.adl-harness-version__version-menu-item-version'),
      ).not.toBeNull();
      expect(option.querySelector('.adl-harness-version__version-menu-item-badges')).not.toBeNull();
      // 勾号槽位常驻：徽章不因勾号出现而位移。
      expect(option.querySelectorAll('.adl-harness-version__version-menu-item-check')).toHaveLength(
        1,
      );
    }
    const current = options.find((o) => o.textContent?.includes('1.1.0'))!;
    expect(current.getAttribute('aria-selected')).toBe('true');
    expect(current.textContent).toContain('harnessVersionCurrentBadge');
    expect(current.textContent).not.toContain('harnessVersionInstalled');
  });

  it('has no new-prefix remnants without an old counterpart', async () => {
    const bridge = dshBridge();
    const { container } = renderDshCard(bridge);
    // 首屏快照落定后断言（`load` 被调用不等于快照已应用；picker 按钮只在落定后出现）。
    await screen.findByRole('button', { name: '1.1.0' });

    mainCard(container);
    for (const cls of [
      'adl-harness-version__value',
      'adl-harness-version__hint',
      'adl-harness-version__note',
      'adl-harness-version__channel',
      'adl-harness-version__channel-time',
      'adl-harness-version__actions',
      'adl-harness-version__progress',
      'adl-harness-version__menu-item-action',
      'adl-harness-version__picker-check',
      'adl-harness-version__dialog-message',
    ]) {
      expect(container.getElementsByClassName(cls).length, cls).toBe(0);
    }
  });

  it('renders no separate installed-versions card', async () => {
    const bridge = dshBridge();
    const { container } = renderDshCard(bridge);
    // 首屏快照落定后断言（`load` 被调用不等于快照已应用；picker 按钮只在落定后出现）。
    await screen.findByRole('button', { name: '1.1.0' });

    mainCard(container);
    expect(container.querySelector('[data-settings-row="harnessVersionInstalled"]')).toBeNull();
    expect(container.querySelectorAll('.adl-settings-card')).toHaveLength(1);
  });

  it('系统安装生效时连「当前版本」行一起隐藏（宿主选中版本不冒充在用版本）', async () => {
    const bridge = dshBridge({
      initial: snapshot({
        source: { mode: 'system', ready: true, managed: false, systemManaged: true },
      }),
    });
    const { container } = renderDshCard(bridge);
    await screen.findByRole('button', { name: 'harnessVersionSourceTitle' });

    const card = mainCard(container);
    // 来源行（含托管说明）+ 官方链接，其余全部隐藏：没有可管理的版本。
    expect(rowMarkers(card)).toEqual(['harnessVersionSourceTitle', 'dshOfficialLinksLabel']);
    expect(card.querySelector('.adl-harness-version__readout')).toBeNull();
  });

  it('来源未就绪时只隐藏管理行，保留当前版本行（避免首帧跳动）', async () => {
    const bridge = dshBridge({
      initial: snapshot({ source: { mode: 'auto', ready: false, managed: false } }),
    });
    const { container } = renderDshCard(bridge);
    await screen.findByRole('button', { name: 'harnessVersionSourceTitle' });

    const card = mainCard(container);
    expect(rowMarkers(card)).toEqual([
      'harnessVersionSourceTitle',
      'harnessVersionCurrent',
      'dshOfficialLinksLabel',
    ]);
  });

  it('仅「非托管」不足以隐藏当前版本行（下次启动生效 / 系统副本缺失）', async () => {
    const bridge = dshBridge({
      initial: snapshot({
        // managed=false 但 systemManaged 未置位：本次会话仍在用原来源。
        source: { mode: 'auto', ready: true, managed: false, systemManaged: false },
      }),
    });
    const { container } = renderDshCard(bridge);
    await screen.findByRole('button', { name: 'harnessVersionSourceTitle' });

    const card = mainCard(container);
    expect(rowMarkers(card)).toEqual([
      'harnessVersionSourceTitle',
      'harnessVersionCurrent',
      'dshOfficialLinksLabel',
    ]);
  });
});

describe('DshVersionReadout old-DSH readout structure', () => {
  function seedStore() {
    useAppStore.setState({
      sourceStatus: {
        system: null,
        running: null,
        versionSource: {
          mode: 'auto',
          effective: 'host',
          resolvedByMode: { auto: 'host', host: 'host', system: 'none' },
          hostVersion: '1.1.0',
        },
        config: {
          npm_registry: 'https://registry.npmjs.org',
          dsh_mirror: null,
          source_mode: 'manual',
          version_source: 'auto',
          proxy: { mode: 'auto', http_proxy: null, https_proxy: null, no_proxy: null },
        },
      },
      versionStatus: status(),
      settingsSnapshotFailed: false,
      dshRestarting: false,
      dshVersionSourcePending: null,
    });
  }

  it('renders the readout fragment without its own readout wrapper', () => {
    seedStore();
    const { container } = render(
      <TCopyProvider t={mockT} locale="en-US">
        <div className="adl-harness-version__readout">
          <DshVersionReadout busy={false} />
        </div>
      </TCopyProvider>,
    );
    const readout = container.querySelector('.adl-harness-version__readout')!;
    // 读数容器由卡片提供，插槽只渲染片段：容器内没有嵌套的第二层 readout。
    expect(readout.querySelector('.adl-harness-version__readout')).toBeNull();
    expect(readout.querySelector('.adl-harness-version__readout-value')).not.toBeNull();
    // 当前版本行只回答「用的是什么版本」：不渲染更新结论，也不渲染来源副行。
    expect(readout.children).toHaveLength(1);
    expect(readout.textContent).not.toContain('harnessVersionHasUpdate');
    expect(readout.textContent).not.toContain('harnessVersionNoUpdate');
  });

  it('renders the skeleton with role=status while busy', () => {
    seedStore();
    const { container } = render(
      <TCopyProvider t={mockT} locale="en-US">
        <div className="adl-harness-version__readout">
          <DshVersionReadout busy />
        </div>
      </TCopyProvider>,
    );
    const loading = container.querySelector('.adl-harness-version__readout-loading');
    expect(loading).not.toBeNull();
    expect(loading?.getAttribute('role')).toBe('status');
  });

  it('renders the empty value with is-empty when nothing is installed', () => {
    useAppStore.setState({
      sourceStatus: {
        system: null,
        running: null,
        versionSource: {
          mode: 'host',
          effective: 'none',
          resolvedByMode: { auto: 'none', host: 'none', system: 'none' },
          hostVersion: null,
        },
        config: {
          npm_registry: 'https://registry.npmjs.org',
          dsh_mirror: null,
          source_mode: 'manual',
          version_source: 'host',
          proxy: { mode: 'auto', http_proxy: null, https_proxy: null, no_proxy: null },
        },
      },
      versionStatus: status({ currentSelected: null, installed: [] }),
      dshVersionSourcePending: null,
    });
    const { container } = render(
      <TCopyProvider t={mockT} locale="en-US">
        <div className="adl-harness-version__readout">
          <DshVersionReadout busy={false} />
        </div>
      </TCopyProvider>,
    );
    const value = container.querySelector('.adl-harness-version__readout-value');
    expect(value?.className).toContain('is-empty');
  });
});

describe('HarnessVersionCard old-DSH row descriptions and footer', () => {
  function renderDshCardWithDescs(bridge: HarnessVersionBridge<unknown>) {
    return render(
      <TCopyProvider t={mockT} locale="en-US">
        <HarnessVersionCard
          bridge={bridge}
          slots={{
            hideHeader: true,
            sourceHint: 'dshVersionSourceHint',
            currentHint: 'dshCurrentVersionHint',
            descCurrent: 'dshCurrentVersionDesc',
            checkHint: 'dshCheckUpdateHint',
            descCheck: 'dshCheckUpdateDesc',
            stableHint: 'dshOfficialStableHint',
            descStable: 'dshOfficialStableDesc',
            prereleaseHint: 'dshPrereleaseHint',
            descPrerelease: 'dshPrereleaseDesc',
            runtimeReadout: <span className="adl-harness-version__readout-value">1.1.0</span>,
            footer: (
              <div className="adl-settings-row" data-settings-row="dshOfficialLinksLabel">
                <div className="adl-settings-row__label">
                  <div className="adl-settings-row__label-text">
                    <span>dshOfficialLinksLabel</span>
                  </div>
                </div>
              </div>
            ),
          }}
        />
      </TCopyProvider>,
    );
  }

  it('renders desc smalls under current/check/stable/prerelease rows (old DSH row copy)', async () => {
    const { container } = renderDshCardWithDescs(dshBridge());
    await screen.findByRole('button', { name: '1.1.0' });

    const card = mainCard(container);
    const descs: [string, string][] = [
      ['harnessVersionCurrent', 'dshCurrentVersionDesc'],
      ['harnessVersionUpdate', 'dshCheckUpdateDesc'],
      ['dshOfficialStable', 'dshOfficialStableDesc'],
      ['dshPrereleaseTitle', 'dshPrereleaseDesc'],
    ];
    for (const [marker, desc] of descs) {
      const row = card.querySelector(
        `:scope > .adl-settings-row[data-settings-row="${marker}"]`,
      ) as HTMLElement;
      expect(row, marker).not.toBeNull();
      // 描述小字长在 label 内、label-text 之后（旧 DOM 位置）。
      const small = row.querySelector(
        ':scope > .adl-settings-row__label > small:not(.adl-harness-version__row-warn)',
      );
      expect(small?.textContent, marker).toBe(desc);
    }
  });

  it('renders the check row hint button (old ? icon)', async () => {
    const { container } = renderDshCardWithDescs(dshBridge());
    await screen.findByRole('button', { name: '1.1.0' });

    const card = mainCard(container);
    const checkRow = card.querySelector(
      ':scope > .adl-settings-row[data-settings-row="harnessVersionUpdate"]',
    ) as HTMLElement;
    expect(checkRow).not.toBeNull();
    // 旧行：标签旁 ? 按钮（hint）+ 右侧检查更新按钮，共两个。
    const buttons = within(checkRow).getAllByRole('button');
    expect(buttons).toHaveLength(2);
    expect(within(checkRow).getByRole('button', { name: 'harnessVersionUpdate' })).not.toBeNull();
  });

  it('keeps the official-links footer row as the last child of the main card', async () => {
    const { container } = renderDshCardWithDescs(dshBridge());
    await screen.findByRole('button', { name: '1.1.0' });

    const card = mainCard(container);
    // 行律契约：末行必须是链接行本身（测量尺挂卡外，不参与 `:last-child`）。
    expect(card.lastElementChild?.getAttribute('data-settings-row')).toBe('dshOfficialLinksLabel');
    expect(card.querySelector('.adl-harness-version__version-sizer')).toBeNull();
  });
});
