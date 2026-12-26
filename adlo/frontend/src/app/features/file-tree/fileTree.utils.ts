import type React from 'react';

export interface FileTreeRenderableNode {
  path: string;
  name: string;
  kind: 'directory' | 'file';
  children: FileTreeRenderableNode[];
}

export type FileTreeContextMenuItem<T extends FileTreeRenderableNode> =
  | {
      id: string;
      label?: string;
      icon?: React.ReactNode;
      badge?: string;
      disabled?: boolean;
      danger?: boolean;
      hasHint?: boolean;
      hint?: string;
      separator?: true;
      action?: (node: T, multiSelectedNodes: T[]) => void;
    }
  | {
      id: string;
      label: string;
      icon?: React.ReactNode;
      badge?: string;
      disabled?: boolean;
      danger?: boolean;
      hasHint?: boolean;
      hint?: string;
      separator?: false;
      action?: (node: T, multiSelectedNodes: T[]) => void;
    };

export interface FileTreeProps<T extends FileTreeRenderableNode> {
  nodes: T[];
  selectedFilePath?: string;
  selectedFileWorkspaceId?: string;
  extraSelectedPath?: string;
  /**
   * 弱选中模式：为 true 时 selectedFilePath 表示“编辑器当前打开的文件”，
   * 以弱选中态渲染（跟随编辑器保持），强选中仅来自 extraSelectedPath（点击选中）。
   * 缺省为 false 时保持旧行为：selectedFilePath 以强选中态渲染（GitHub/浏览器/变更树等）。
   */
  activePathIsWeak?: boolean;
  expandedPaths: Record<string, boolean>;
  /** 正在加载直接子项的目录路径集（行内显示圆圈旋转 Spinner）。 */
  loadingPaths?: ReadonlySet<string>;
  /** 按目录路径记录的加载错误消息（行内显示错误标记）。 */
  errorPaths?: Readonly<Record<string, string | undefined>>;
  dirtyPaths?: Set<string>;
  externalChangePath?: string;
  onToggle: (path: string) => void;
  onOpenFile: (relativePath: string) => void;
  /**
   * 目录行被激活（点击行本体）时回调，先于 `onToggle`。
   *
   * 插件目录树用它把「点击分类」当作选中分类。注意：点击目录行本体**仍会**切换
   * 展开（`fileTree.tsx` 的 `handleActivate` 先调本回调再调 `onToggle`），
   * 与改造前的分类头语义一致；其它树不传即无行为。
   */
  onActivateDirectory?: (path: string) => void;
  /**
   * 文件悬停通知（事项4 hover 预取用）：悬停落到文件节点时触发，
   * 目录不触发。缺省不传则无任何行为（文件面板等不启用预取）。
   */
  onHoverFile?: (relativePath: string) => void;
  renderMeta?: (node: T) => React.ReactNode;
  renderCount?: (node: T) => React.ReactNode;
  renderIconBefore?: (node: T) => React.ReactNode;
  getNodeClassName?: (node: T) => string | undefined;
  getNodeTitle?: (node: T) => string | undefined;
  /**
   * 透传到行 `<li>` 上的额外 data 属性。
   *
   * 拖拽落点判定（`closest('[data-plugin-dnd]')` / `elementFromPoint`）要求属性
   * 落在行元素本身；插件目录树用它标记 `category:<id>` / `plugin:<id>`。
   */
  getNodeDataAttributes?: (node: T) => Record<`data-${string}`, string> | undefined;
  /**
   * 自定义右键处理：提供时 FileTree 不再自建菜单，改由调用方在点击坐标处打开。
   * 插件面板用它把右键直接交给面板级的生命周期菜单（菜单项与列表模式同源）。
   */
  onNodeContextMenu?: (event: React.MouseEvent<HTMLDivElement>, node: T) => void;
  getContextMenuItems?: (node: T, multiSelectedNodes: T[]) => FileTreeContextMenuItem<T>[];
  contextMenuPersistRef?: React.MutableRefObject<boolean>;
  clearMenuHighlightRef?: React.MutableRefObject<(() => void) | undefined>;
  expandLabel?: string;
  collapseLabel?: string;
  flat?: boolean;
  flipAnimation?: boolean;
}

export function collectDirectoryPaths<T extends FileTreeRenderableNode>(nodes: T[]): string[] {
  const paths: string[] = [];
  const visit = (items: T[]) => {
    items.forEach((item) => {
      if (item.kind === 'directory') {
        paths.push(item.path);
        if (item.children.length > 0) {
          visit(item.children as T[]);
        }
      }
    });
  };
  visit(nodes);
  return paths;
}

export interface FlattenedTreeNode<T extends FileTreeRenderableNode> {
  node: T;
  depth: number;
}

export function flattenVisibleNodes<T extends FileTreeRenderableNode>(
  nodes: T[],
  expandedPaths: Record<string, boolean>,
): FlattenedTreeNode<T>[] {
  const result: FlattenedTreeNode<T>[] = [];
  const visit = (items: T[], depth: number) => {
    for (const item of items) {
      result.push({ node: item, depth });
      if (item.kind === 'directory' && expandedPaths[item.path] && item.children.length > 0) {
        visit(item.children as T[], depth + 1);
      }
    }
  };
  visit(nodes, 0);
  return result;
}
