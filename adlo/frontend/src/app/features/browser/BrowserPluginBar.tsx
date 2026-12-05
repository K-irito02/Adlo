import type { PluginSummary, PluginSurface } from '@shared/ipc/plugin';
import { useAppStore } from '@stores/slicedStore';
import { TooltipSimple } from '@components/Tooltip';
import { PluginLogo } from '@features/plugins/pluginLogo';
import { useTCopy } from '@i18n/useTCopy';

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
  // 四个选择器都返回 store 里的原始引用（数组 / 对象 / action），不在选择器里派生新值，
  // 避免每次 refreshPlugins 造成额外重渲染；过滤放在 render 内按当前 props 计算。
  const plugins = useAppStore((s) => s.plugins);
  const visible = useAppStore((s) => s.pluginToolbarVisible);
  const activation = useAppStore((s) => s.pluginTabActivation);
  const toggle = useAppStore((s) => s.togglePluginTabActivation);
  const showToast = useAppStore((s) => s.showToast);

  const activeIds = (activeTabId ? activation[activeTabId] : undefined) ?? [];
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
        return (
          <TooltipSimple key={plugin.id} content={labelFor(plugin, active)} placement="top">
            <button
              type="button"
              className={`adl-tool-context__iconbtn adl-browser-plugin-btn${active ? ' is-active' : ''}`}
              aria-label={labelFor(plugin, active)}
              aria-pressed={active ? 'true' : 'false'}
              onClick={() => {
                if (!activeTabId) {
                  return;
                }
                // 桥接不支持（浏览器模式）或后端拒绝时提示用户，不让按钮静默失败。
                void toggle(plugin.id, activeTabId).then((result) => {
                  if (!result.ok) {
                    showToast(t.pluginToolbarToggleFailed, 'error');
                  }
                });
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
