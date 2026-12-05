import type { PluginSummary, PluginSurface } from '@shared/ipc/plugin';
import { useAppStore } from '@stores/slicedStore';
import { TooltipSimple } from '@components/Tooltip';
import { PluginLogo } from '@features/plugins/pluginLogo';
import { useTCopy } from '@i18n/useTCopy';

/** 稳定的空数组引用：无激活标签页时 selector 返回它，`Object.is` 才能短路避免重渲染。 */
const EMPTY: string[] = [];

/**
 * 浏览器工具栏的插件图标组（中心与右侧面板共用）。
 *
 * 只渲染「生命周期为 enabled 且在该宿主设为显示」的插件；灰底只表示**当前这个
 * 标签页**处于激活。两个宿主各自传自己的 `surface`，互不读取对方的状态。
 *
 * 无合格插件时返回 `null`（不是空片段）：调用方据此决定是否渲染前置分隔线。
 */
export function BrowserPluginBar({
  surface,
  activeTabId,
}: {
  surface: PluginSurface;
  activeTabId?: string;
}) {
  const { t } = useTCopy();
  // 选择器只返回 store 里的原始引用；激活列表按当前标签页切片，避免其他标签页
  // 切换时整表换引用导致本组件跟着重渲染。
  const plugins = useAppStore((s) => s.plugins);
  const visible = useAppStore((s) => s.pluginToolbarVisible);
  const activeIds = useAppStore((s) =>
    activeTabId ? (s.pluginTabActivation[activeTabId] ?? EMPTY) : EMPTY,
  );
  const toggle = useAppStore((s) => s.togglePluginTabActivation);

  const shown = plugins.filter(
    (plugin) => plugin.status === 'enabled' && (visible[plugin.id]?.[surface] ?? false),
  );
  if (shown.length === 0) {
    return null;
  }

  const labelFor = (plugin: PluginSummary, active: boolean) => {
    if (!plugin.consented) {
      return `${plugin.name} · ${t.pluginToolbarNeedConsent}`;
    }
    return `${plugin.name} · ${active ? t.pluginToolbarActivated : t.pluginToolbarDeactivated}`;
  };

  return (
    <>
      <span className="adl-tool-context__separator" aria-hidden="true" />
      {shown.map((plugin) => {
        const active = activeIds.includes(plugin.id);
        // 没有授权且未激活时点击只会被桥接拒绝（面板已提示需先授权），直接禁用；
        // 已激活的仍可点，用户才能把它关掉。
        const disabled = !activeTabId || (!plugin.consented && !active);
        return (
          <TooltipSimple key={plugin.id} content={labelFor(plugin, active)} placement="top">
            <button
              type="button"
              className={`adl-tool-context__iconbtn adl-browser-plugin-btn${active ? ' is-active' : ''}`}
              aria-label={labelFor(plugin, active)}
              aria-pressed={active ? 'true' : 'false'}
              aria-disabled={disabled ? 'true' : undefined}
              disabled={disabled}
              onClick={() => {
                if (!activeTabId) {
                  return;
                }
                // 失败由 store 的 captureError 统一报错（错误卡），这里不再重复提示；
                // catch 兜住桥接抛出的异常，避免未处理的 rejection。
                void toggle(plugin.id, activeTabId)
                  .then(() => {})
                  .catch(() => {});
              }}
            >
              <PluginLogo plugin={plugin} />
            </button>
          </TooltipSimple>
        );
      })}
    </>
  );
}
