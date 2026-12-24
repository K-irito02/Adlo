import React, { useState } from 'react';

interface NavigatorModePaneProps {
  /** 当前导航模式是否激活。 */
  active: boolean;
  children: React.ReactNode;
}

/**
 * 右侧面板导航模式内容容器：
 * 首次激活时挂载内容，之后仅通过样式切换显隐，不卸载重建。
 * 用于避免「文档大纲 ↔ 文件树」等模式切换反复挂载大树组件
 * （全量排序/节点索引/大量树行重新渲染）。
 */
export function NavigatorModePane({ active, children }: NavigatorModePaneProps) {
  const [mounted, setMounted] = useState(active);
  if (active && !mounted) {
    setMounted(true);
  }
  if (!mounted) {
    return null;
  }
  return (
    <div
      className="adl-tool-navigator__mode-pane"
      hidden={!active}
      style={{
        display: active ? 'flex' : 'none',
        flex: '1 1 auto',
        minWidth: 0,
        minHeight: 0,
        flexDirection: 'column',
      }}
    >
      {children}
    </div>
  );
}
