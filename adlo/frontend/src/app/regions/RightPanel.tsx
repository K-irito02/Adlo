import React, { lazy, Suspense, useId, useCallback } from 'react';
import { useTCopy } from '../i18n/useTCopy';
import { ToolSwitcher } from './right-panel/ToolSwitcher';

const FilesPanel = lazy(() =>
  import('./right-panel/panels/FilesPanel').then((m) => ({ default: m.FilesPanel })),
);
const ChangesPanel = lazy(() =>
  import('./right-panel/panels/ChangesPanel').then((m) => ({ default: m.ChangesPanel })),
);
const BrowserPanel = lazy(() =>
  import('./right-panel/panels/BrowserPanel').then((m) => ({ default: m.BrowserPanel })),
);
const TerminalPanel = lazy(() =>
  import('../features/terminal').then((m) => ({ default: m.TerminalPanel })),
);
const PluginsPanel = lazy(() =>
  import('../features/plugins/PluginsPanel').then((m) => ({ default: m.PluginsPanel })),
);
const SettingsPanel = lazy(() =>
  import('../components/settings/SettingsPanel').then((m) => ({ default: m.SettingsPanel })),
);
import type {
  FilesPanelProps,
  ChangesPanelProps,
  BrowserPanelProps,
  SettingsPanelProps,
} from './right-panel/types';
import type { PatchDirection, PatchReviewFilter } from '../features/patch-review';
import type { EditorRef, DiffEditorRef } from '../stores/types';
import type { ToolId } from '../stores/types';
import { useRightPanelLayout } from './right-panel/hooks/useRightPanelLayout';
import { rightPanelRootClassName } from './right-panel/rightPanelLayout';
import { useRightPanelViewProps } from './right-panel/hooks/useRightPanelViewProps';
import { useFilesPanelProps } from './right-panel/hooks/useFilesPanelProps';
import { useChangesPanelProps } from './right-panel/hooks/useChangesPanelProps';
import { useBrowserPanelProps } from './right-panel/hooks/useBrowserPanelProps';

import { useSettingsPanelProps } from './right-panel/hooks/useSettingsPanelProps';
import { useAppStore } from '../stores/slicedStore';
import { useDividerStrip } from '../features/divider-strip/useDividerStrip';

export interface RightPanelProps {
  collapsed: boolean;
  standardEditorRef: React.MutableRefObject<EditorRef | null>;
  selectedPatchFilePath?: string;
  selectedPatchHunkId?: string;
  collapsedPatchHunkIds: string[];
  patchReviewFilter: PatchReviewFilter;
  onOpenFileAtLine: (relativePath: string, line: number) => void;
  onDiffMount: (editor: EditorRef | DiffEditorRef) => void;
  onSelectPatchFile: (
    relativePath: string,
    options?: { activateTool?: boolean; line?: number; hunkId?: string },
  ) => void;
  onSelectPatchHunk: (
    relativePath: string,
    hunkId: string,
    line: number,
    options?: { activateTool?: boolean },
  ) => void;
  onTogglePatchHunkCollapse: (hunkId: string) => void;
  onSetAllPatchHunksCollapsed: (collapsed: boolean, relativePath?: string) => void;
  onSetPatchReviewFilter: (filter: PatchReviewFilter) => void;
  onJumpPatchHunk: (direction: PatchDirection) => void;
}

interface ActiveToolPanelProps {
  activeTool: ToolId;
  idBase: string;
  collapsed: boolean;
  filesProps: FilesPanelProps;
  changesProps: ChangesPanelProps;
  browserProps: BrowserPanelProps;
  settingsProps: SettingsPanelProps;
}

function areActiveToolPanelPropsEqual(
  prevProps: ActiveToolPanelProps,
  nextProps: ActiveToolPanelProps,
) {
  return (
    prevProps.activeTool === nextProps.activeTool &&
    prevProps.idBase === nextProps.idBase &&
    prevProps.collapsed === nextProps.collapsed &&
    prevProps.filesProps === nextProps.filesProps &&
    prevProps.changesProps === nextProps.changesProps &&
    prevProps.browserProps === nextProps.browserProps &&
    prevProps.settingsProps === nextProps.settingsProps
  );
}

function PanelSkeleton() {
  return null;
}

const ActiveToolPanel = React.memo(function ActiveToolPanel({
  activeTool,
  idBase,
  collapsed,
  filesProps,
  changesProps,
  browserProps,
  settingsProps,
}: ActiveToolPanelProps) {
  const panelId = `${idBase}-${activeTool}-panel`;
  const tabId = `${idBase}-${activeTool}-tab`;
  return (
    <div
      id={panelId}
      role="tabpanel"
      aria-labelledby={tabId}
      tabIndex={0}
      className="adl-rightpanel__tool is-active"
    >
      <div hidden={activeTool !== 'files'} style={{ height: '100%', minHeight: 0 }}>
        <Suspense fallback={<PanelSkeleton />}>
          <FilesPanel {...filesProps} />
        </Suspense>
      </div>
      <div hidden={activeTool !== 'changes'} style={{ height: '100%', minHeight: 0 }}>
        <Suspense fallback={<PanelSkeleton />}>
          <ChangesPanel {...changesProps} />
        </Suspense>
      </div>
      <div hidden={activeTool !== 'browser'} style={{ height: '100%', minHeight: 0 }}>
        <Suspense fallback={<PanelSkeleton />}>
          <BrowserPanel {...browserProps} />
        </Suspense>
      </div>
      <div hidden={activeTool !== 'terminal'} style={{ height: '100%', minHeight: 0 }}>
        <Suspense fallback={<PanelSkeleton />}>
          <TerminalPanel visible={activeTool === 'terminal' && !collapsed} />
        </Suspense>
      </div>
      <div hidden={activeTool !== 'plugins'} style={{ height: '100%', minHeight: 0 }}>
        <Suspense fallback={<PanelSkeleton />}>
          <PluginsPanel active={activeTool === 'plugins'} />
        </Suspense>
      </div>
      <div hidden={activeTool !== 'settings'} style={{ height: '100%', minHeight: 0 }}>
        <Suspense fallback={<PanelSkeleton />}>
          <SettingsPanel
            settings={settingsProps.settings}
            onChangeSetting={settingsProps.onChangeSetting}
          />
        </Suspense>
      </div>
    </div>
  );
}, areActiveToolPanelPropsEqual);

const RightPanel = React.memo(function RightPanel(panelProps: RightPanelProps) {
  const { t } = useTCopy();
  const { collapsed } = panelProps;

  const { activeRightTool, setActiveRightTool, badges, diffSideBySide, onSetDiffLayout } =
    useRightPanelViewProps();
  // 变更/文件树的实时更新由后端 watcher → `/ws/workspace` → handleExternalBatch 驱动；
  // 不再保留“仅变更面板可见时 15s 轮询”的兜底（watcher 断点已修复，见 ADR/进度记录）。
  const {
    panelRef,
    handleResizeStart,
    rightPanelMode,
    rightPanelWidth,
    applyPanelGeometry,
    lastRestorableWidthRef,
    readLayoutMetrics,
    clampPanelWidthToShell,
    setRightPanelWidth,
    clearMaximized,
    finalizeDragWidth,
  } = useRightPanelLayout(collapsed);

  const leftCollapsed = useAppStore((s) => s.leftCollapsed);
  const toolbarCollapsed = useAppStore((s) => s.toolbarCollapsedByTool[activeRightTool]);
  useDividerStrip({
    panelRef,
    collapsed,
    activeRightTool,
    rightPanelWidth,
    rightPanelMode,
    leftCollapsed,
    layout: {
      applyPanelGeometry,
      clampPanelWidthToShell,
      setRightPanelWidth,
      clearMaximized,
      finalizeDragWidth,
    },
  });

  const filesProps = useFilesPanelProps(panelProps, diffSideBySide, onSetDiffLayout);
  const changesProps = useChangesPanelProps(panelProps, diffSideBySide, onSetDiffLayout);
  const browserProps = useBrowserPanelProps(
    panelProps,
    activeRightTool === 'browser' && !collapsed,
  );
  const settingsProps = useSettingsPanelProps(panelProps);

  const panelIdBase = useId();

  const handleToggleRightPanelExpanded = useCallback(() => {
    const metrics = readLayoutMetrics();
    if (rightPanelMode === 'overlay_full') {
      const restoredWidth = clampPanelWidthToShell(lastRestorableWidthRef.current);
      const { nextWidth } = applyPanelGeometry(restoredWidth, {
        commitRestorable: true,
        maximized: false,
      });
      setRightPanelWidth(nextWidth);
      return;
    }
    const entryWidth =
      rightPanelWidth >= metrics.overlayThreshold
        ? rightPanelWidth
        : clampPanelWidthToShell(rightPanelWidth);
    lastRestorableWidthRef.current = clampPanelWidthToShell(entryWidth);
    const { nextWidth } = applyPanelGeometry(metrics.rightMaxWidth, { maximized: true });
    setRightPanelWidth(nextWidth);
  }, [
    rightPanelMode,
    rightPanelWidth,
    readLayoutMetrics,
    clampPanelWidthToShell,
    applyPanelGeometry,
    setRightPanelWidth,
    lastRestorableWidthRef,
  ]);

  return (
    <aside
      ref={panelRef}
      className={rightPanelRootClassName(collapsed, toolbarCollapsed, rightPanelMode)}
      aria-label={t.toolPanel}
      aria-hidden={collapsed}
    >
      <div
        className="adl-rightpanel__resize-handle"
        onPointerDown={handleResizeStart}
        aria-hidden="true"
      />
      <div className="adl-rightpanel__content">
        <ToolSwitcher
          activeTool={activeRightTool}
          badges={badges}
          idBase={panelIdBase}
          // 面板内 tab 切换用非展开语义：面板可见时才可达，无需重复展开。
          onSelect={setActiveRightTool}
          rightPanelExpanded={rightPanelMode === 'overlay_full'}
          onToggleRightPanelExpanded={handleToggleRightPanelExpanded}
        />

        <ActiveToolPanel
          activeTool={activeRightTool}
          idBase={panelIdBase}
          collapsed={collapsed}
          filesProps={filesProps}
          changesProps={changesProps}
          browserProps={browserProps}
          settingsProps={settingsProps}
        />
      </div>
    </aside>
  );
});

export { RightPanel };
