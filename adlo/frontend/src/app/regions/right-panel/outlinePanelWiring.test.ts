// @vitest-environment node
import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';

describe('outline panel wiring', () => {
  const fileNavigatorShellSource = readFileSync(
    new URL('./FileNavigatorShell.tsx', import.meta.url),
    'utf8',
  );
  const fileNavigatorToolbarSource = readFileSync(
    new URL('./FileNavigatorToolbar.tsx', import.meta.url),
    'utf8',
  );
  const editorSurfaceShellSource = readFileSync(
    new URL('./EditorSurfaceShell.tsx', import.meta.url),
    'utf8',
  );
  const changesPanelStateSource = readFileSync(
    new URL('./panels/ChangesPanel/useChangesPanelState.tsx', import.meta.url),
    'utf8',
  );
  const changesFiltersSource = readFileSync(
    new URL('./panels/ChangesPanel/useChangesFilters.ts', import.meta.url),
    'utf8',
  );
  const changesTreePanelSource = readFileSync(
    new URL('./panels/ChangesTreePanel.tsx', import.meta.url),
    'utf8',
  );
  const previewWorkspaceServiceSource = readFileSync(
    new URL('../../../../dev/previewWorkspaceService/files.ts', import.meta.url),
    'utf8',
  );
  const outlineTreeSource = readFileSync(
    new URL('../../features/outline/OutlineTree.tsx', import.meta.url),
    'utf8',
  );
  const fileTreeSource = readFileSync(
    new URL('../../features/file-tree/fileTree.tsx', import.meta.url),
    'utf8',
  );
  const treeNodeRowSource = readFileSync(
    new URL('../../features/file-tree/TreeNodeRow.tsx', import.meta.url),
    'utf8',
  );
  const browserNavigatorSource = readFileSync(
    new URL('../../features/browser/BrowserNavigator.tsx', import.meta.url),
    'utf8',
  );
  const pluginsPanelSource = readFileSync(
    new URL('../../features/plugins/PluginsPanel.tsx', import.meta.url),
    'utf8',
  );

  it('uses the shared outline tree in the files panel', () => {
    expect(fileNavigatorShellSource).toContain('OutlineTree');
    expect(editorSurfaceShellSource).toContain('useStickyContext');
    expect(editorSurfaceShellSource).toContain('StickyContext');
    expect(fileNavigatorToolbarSource).toContain("onSetNavigatorMode('tree')");
    expect(fileNavigatorShellSource).toContain('handleToggleAllOutlineItems');
    expect(fileNavigatorShellSource).toContain('expandedIds={expandedOutlineIds}');
  });

  it('uses the shared outline tree and outline mode in the changes panel', () => {
    expect(changesTreePanelSource).toContain('MultiWorkspaceChangesTree');
    expect(changesFiltersSource).toContain('outlineForChangePreview(');
    expect(changesPanelStateSource).toContain('handleRevealOutlineLine');
    expect(changesPanelStateSource).toContain('handleToggleAllOutlineItems');
  });

  it('flashes outline reveals only inside the search-mode outline sub-mode', () => {
    expect(fileNavigatorShellSource).toContain('onNavigateLine(line, { flash: true })');
  });

  it('marks outline empty hints as region-filling in both panels', () => {
    // 空态在剩余高度里垂直居中依赖 `adl-empty-hint--fill`；
    // 只锁 CSS 规则无法发现 JSX 漏挂该类，这里锁两处接线。
    expect(fileNavigatorShellSource).toContain('className="adl-empty-hint adl-empty-hint--fill"');
    expect(changesTreePanelSource).toContain('className="adl-empty-hint adl-empty-hint--fill"');
  });

  it('uses the shared outline parser in preview workspace mode', () => {
    expect(previewWorkspaceServiceSource).toContain("from '../../src/shared/outline'");
    expect(previewWorkspaceServiceSource).toContain('return buildOutlineFromContent(');
  });

  it('wraps both trees in a dedicated scroll container', () => {
    expect(outlineTreeSource).toContain('CustomScrollArea');
    expect(outlineTreeSource).toContain('shellClassName="adl-outline-tree-shell"');
    expect(fileTreeSource).toContain('CustomScrollArea');
    expect(fileTreeSource).toContain('shellClassName="adl-filetree-shell"');
  });

  it('uses the shared tree row chrome for outline and file trees', () => {
    expect(outlineTreeSource).toContain('TreeNodeRow');
    expect(fileTreeSource).toContain('TreeNodeRow');
    expect(treeNodeRowSource).toContain('adl-tree-node__row');
    expect(treeNodeRowSource).toContain('adl-tree-node__toggle');
  });

  it('tracks active file tree path directly from external props', () => {
    expect(fileTreeSource).toContain('const activePath = selectedFilePath;');
    expect(fileTreeSource).toContain('isActive={isSelected}');
  });

  it('keeps every navigator mode pane mounted across mode switches', () => {
    const paneCount = (source: string) => source.split('<NavigatorModePane').length - 1;

    expect(paneCount(fileNavigatorShellSource)).toBe(3);
    expect(fileNavigatorShellSource).toContain("active={navigatorMode === 'tree'}");
    expect(fileNavigatorShellSource).toContain("active={navigatorMode === 'search'}");
    expect(fileNavigatorShellSource).toContain("active={navigatorMode === 'outline'}");
    expect(fileNavigatorShellSource.indexOf("active={navigatorMode === 'search'}")).toBeLessThan(
      fileNavigatorShellSource.indexOf('className="adl-search-panel"'),
    );

    expect(paneCount(changesTreePanelSource)).toBe(2);
    expect(changesTreePanelSource).toContain("active={changesNavigatorMode === 'outline'}");
    expect(changesTreePanelSource).toContain("active={changesNavigatorMode !== 'outline'}");

    expect(paneCount(browserNavigatorSource)).toBe(4);
    expect(browserNavigatorSource).toContain("active={navigatorMode === 'open'}");
    expect(browserNavigatorSource).toContain("active={navigatorMode === 'tree'}");
    expect(browserNavigatorSource).toContain("active={navigatorMode === 'list'}");
    expect(browserNavigatorSource).toContain("active={navigatorMode === 'search'}");

    expect(paneCount(pluginsPanelSource)).toBe(3);
    expect(pluginsPanelSource).toContain("active={navigatorMode === 'search'}");
    expect(pluginsPanelSource).toContain("active={navigatorMode === 'tree'}");
    expect(pluginsPanelSource).toContain("active={navigatorMode === 'list'}");
  });
});
