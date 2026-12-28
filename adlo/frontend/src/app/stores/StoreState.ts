/**
 * 完整的 StoreState 类型定义 — 领域分组总览
 *
 * 会话/聊天领域（session/agent/provider/command/compaction/sessionFork/
 * durable/partStream/自定义命令/权限）已随 dsh 剥离删除。
 */

import type { UISlice } from './slices/uiSlice';
import type { WorkspaceSlice } from './slices/workspaceSlice';
import type { GitSlice } from './slices/gitSlice';
import type { GitVisSlice } from './slices/gitVisSlice';
import type { EditorSlice } from './slices/editorSlice';
import type { PatchSlice } from './slices/patchSlice';
import type { SearchSlice } from './slices/searchSlice';
import type { DiagnosticSlice } from './slices/diagnosticSlice';
import type { ClipboardSlice } from './slices/clipboardSlice';
import type { DshSlice } from './slices/dshSlice';
import type { CopyDict } from '../i18n/types';
import type { EnvSlice } from './slices/envSlice';
import type { AppUpdateSlice } from './slices/appUpdateSlice';
import type { ClipboardHistorySlice } from './slices/clipboardHistorySlice';
import type { SystemMonitorSlice } from './slices/systemMonitorSlice';
import type { TerminalSlice } from './slices/terminalSlice';
import type { BrowserTabsSlice } from './slices/browserTabsSlice';
import type { BrowserBookmarkSlice } from './slices/browserBookmarkSlice';
import type { BrowserHistorySlice } from './slices/browserHistorySlice';
import type { BrowserBookmarkFoldersSlice } from './slices/browserFoldersSlice';
import type { BookmarkTransferSlice } from './slices/bookmarkTransferSlice';
import type { BrowserLandingSlice } from './slices/browserLandingSlice';
import type { BrowserSearchEnginesSlice } from './slices/browserSearchEnginesSlice';
import type { BrowserSlice } from './slices/browserSlice';
import type { ReferenceSlice } from './slices/referenceSlice';
import type { PluginSlice } from './slices/pluginSlice';
import type {
  PluginCategory,
  PluginCategorySlice,
  PluginStatusFilter,
} from './slices/pluginCategorySlice';
import type { PluginCategoryMove, PluginCategoryMoveError } from './slices/pluginCategoryOrder';
import type { PluginCategoryDeleteError } from './slices/pluginCategoryDelete';
import type {
  ActivationReport,
  IpcResult as PluginIpcResult,
  PluginSummary,
  PluginSurface,
} from '@shared/ipc/plugin';
import type { ToastSlice } from './slices/toastSlice';
import type { ErrorToastSlice } from './slices/errorToastSlice';
import type { NotificationSlice } from './slices/notificationSlice';
import type { FileOpNoticeSlice, FileConflictChoice } from './slices/fileOpNoticeSlice';
import type { BrowserDownloadsSlice } from './slices/browserDownloadsSlice';
import type { CenterTabsSlice } from './slices/centerTabsSlice';
import type { AppPreferencePatch } from '@shared/ipc-types.generated';
import type { WorkspaceID } from '../../shared/branded';
import type { OpenBrowserUrlRequest } from './actions/browserOpen';
import type {
  DshOpenResult,
  DshRestartResult,
  DshSourceConfig,
  DshTestResult,
} from '../../shared/ipc/dsh';
import type { EnvSourceMode } from '../../shared/ipc/env';

interface ReferenceConfig {
  name: string;
  source: 'local' | 'git';
  path: string;
  branch?: string | null;
  enabled: boolean;
}

type GitSwitchMode = 'local' | 'remote' | 'sync';

interface WorkspaceGitBranchSwitchInput {
  branchName: string;
  allowStash: boolean;
  mode?: GitSwitchMode;
}

interface WorkspaceGitBranchCreateInput {
  branchName: string;
  baseBranch?: string;
  allowStash: boolean;
}

interface WorkspaceWorktreeEnsureInput {
  branchName: string;
  allowStash: boolean;
  mode?: GitSwitchMode;
}

interface WorkspaceWorktreeRemoveInput {
  branchName: string;
  force: boolean;
}

type UnionToIntersection<U> = (U extends unknown ? (k: U) => void : never) extends (
  k: infer I,
) => void
  ? I
  : never;

interface StoreStateRootFields {
  loading: boolean;
  appReady: boolean;
  isFetching: Record<string, boolean>;
  isTauri: boolean;
  bootstrap: () => Promise<void>;
  /**
   * ad-server 可达性（浏览器预览）：`null` = 尚未探测；`true` = 已连通；
   * `false` = 不可达（部分域回退 mock/预览实现）。由 `useAppStartup` 订阅
   * `onAdServerReachabilityChange` 后写入；设置面板凭此显示离线标识。
   * Tauri 桌面壳恒为 `true`（bootstrap 成功即连通）。
   */
  adServerReachable: boolean | null;
  setAdServerReachable: (reachable: boolean) => void;
}

type AllSlices = [
  UISlice,
  WorkspaceSlice,
  GitSlice,
  GitVisSlice,
  EditorSlice,
  PatchSlice,
  SearchSlice,
  DiagnosticSlice,
  ClipboardSlice,
  DshSlice,
  ClipboardHistorySlice,
  EnvSlice,
  AppUpdateSlice,
  SystemMonitorSlice,
  TerminalSlice,
  BrowserTabsSlice,
  BrowserBookmarkSlice,
  BrowserHistorySlice,
  BrowserBookmarkFoldersSlice,
  BookmarkTransferSlice,
  BrowserLandingSlice,
  BrowserSearchEnginesSlice,
  BrowserSlice,
  ReferenceSlice,
  PluginSlice,
  PluginCategorySlice,
  ToastSlice,
  ErrorToastSlice,
  NotificationSlice,
  FileOpNoticeSlice,
  BrowserDownloadsSlice,
  CenterTabsSlice,
];

interface WorkspaceActions {
  openWorkspace: (
    workspacePath: string,
    options?: { create?: boolean },
  ) => Promise<{ ok: boolean; error?: string }>;
  clearWorkspaceContext: () => Promise<void>;
  pickWorkspaceDirectory: () => Promise<string | undefined>;
  removeWorkspaceFromSidebar: (workspaceId: WorkspaceID) => Promise<void>;
  revealWorkspaceInFileManager: (workspacePath: string) => Promise<void>;
  createWorkspaceFile: (
    relativePath: string,
    content?: string,
    workspacePath?: string,
  ) => Promise<string | undefined>;
  createWorkspaceFolder: (
    relativePath: string,
    workspacePath?: string,
  ) => Promise<string | undefined>;
  refreshWorkspaceTree: () => Promise<void>;
  loadWorkspaceTree: (workspaceId: WorkspaceID, workspacePath: string) => Promise<void>;
  /** 按需加载某工作区单个目录（空路径 = 根）的全部直接子项（无节点预算）。 */
  loadWorkspaceDir: (
    workspaceId: WorkspaceID,
    workspacePath: string,
    relativePath: string,
  ) => Promise<void>;
  /**
   * 按目标路径链逐级加载所需目录（不触发全量树扫描）；
   * 返回树上规范大小写路径，找不到或加载失败返回 null。
   */
  ensureWorkspacePathLoaded: (
    workspaceId: WorkspaceID,
    workspacePath: string,
    relPath: string,
    targetKind?: 'directory' | 'file' | 'any',
  ) => Promise<string | null>;
  /**
   * 只刷新指定目录集合（根用空串；未加载目录自动跳过）的懒加载刷新。
   * watcher 批次按受影响父目录调用，避免整树重扫。
   */
  refreshWorkspaceTreeDirs: (
    workspaceId: WorkspaceID,
    workspacePath: string,
    dirPaths: string[],
  ) => Promise<void>;
  /** 按持久化展开态逐级恢复已加载目录链（仅加载展开路径的目录子项）。 */
  restoreExpandedWorkspaceDirs: (workspaceId: WorkspaceID, workspacePath: string) => Promise<void>;
  refreshOneWorkspaceTree: (
    workspaceId: WorkspaceID,
    workspacePath: string,
    options?: { silent?: boolean },
  ) => Promise<void>;
  toggleWorkspaceTreeInFileNav: (workspaceId: WorkspaceID) => void;
  expandWorkspaceTreeInFileNav: (workspaceId: WorkspaceID, workspacePath: string) => Promise<void>;
  refreshAllWorkspaceTrees: () => Promise<void>;
  flushWorkspaceTreeFollow: () => void;
  cleanupRemovedWorkspaceTree: (workspaceId: WorkspaceID) => void;
  expandAllWorkspaceTreesInFileNav: () => Promise<void>;
  collapseAllWorkspaceTreesInFileNav: () => void;
  renameWorkspaceFile: (
    relativePath: string,
    newName: string,
    workspacePath?: string,
  ) => Promise<void>;
  carryExpandedPathsForRename: (workspaceId: string, oldPath: string, newPath: string) => void;
  dropExpandedPathsUnder: (workspaceId: string, removedPath: string) => void;
  carryChangesExpandedPathsForRename: (
    workspaceId: string,
    oldPath: string,
    newPath: string,
  ) => void;
  dropChangesExpandedPathsUnder: (workspaceId: string, removedPath: string) => void;
  moveWorkspaceFile: (
    relativePath: string,
    newPath: string,
    workspacePath?: string,
  ) => Promise<boolean>;
  deleteWorkspaceFile: (relativePath: string, workspacePath?: string) => Promise<void>;
  duplicateWorkspaceFile: (
    srcRelativePath: string,
    dstRelativePath: string,
    workspacePath?: string,
  ) => Promise<boolean>;
  /**
   * 跨工作区移动文件/目录；返回是否成功（剪贴板类调用方据此决定是否清空）。
   * 移动前先 flush 脏编辑器；成功后刷新源/目标两棵工作区树。
   */
  moveWorkspaceFileAcross: (input: {
    sourceWorkspacePath: string;
    sourceRelativePath: string;
    targetWorkspacePath: string;
    targetRelativePath: string;
  }) => Promise<boolean>;
  /** 跨工作区复制（保留源）；返回是否成功，供剪贴板决定是否清空。 */
  copyWorkspaceFileAcross: (input: {
    sourceWorkspacePath: string;
    sourceRelativePath: string;
    targetWorkspacePath: string;
    targetRelativePath: string;
  }) => Promise<boolean>;
  /** 重排侧栏非置顶工作区顺序（置顶区固定），所有右侧面板共用同一份 `recentWorkspaces`。 */
  reorderSidebarWorkspaces: (orderedIds: string[]) => Promise<void>;
}

interface EditorActions {
  openFile: (relativePath: string) => Promise<void>;
  openFileForWorkspace: (
    workspaceId: string,
    workspacePath: string,
    relativePath: string,
    options?: { silentError?: boolean },
  ) => Promise<void>;
  /**
   * 打开不属于任何侧栏工作区的绝对路径文件：用内存隐藏工作区（不登记侧栏、
   * 不落盘）承载文件所在目录，右侧文件面板照常读取/预览/保存。
   * @returns 路径可解析且已发起打开；false 表示无法解析（调用方决定是否提示）。
   */
  openFileOutsideWorkspaces: (absPath: string) => Promise<boolean>;
  rememberLastOpenedFile: (workspaceId: string, relativePath: string) => void;
  restoreLastOpenedFile: () => Promise<void>;
  openChangePreview: (relativePath: string) => Promise<void>;
  openChangePreviewForWorkspace: (workspacePath: string, relativePath: string) => Promise<void>;
  markExternalFileChange: (input: { path: string; lastModifiedAt: number }) => void;
  notifyEditorBufferDirty: (relativePath: string, isDirty: boolean, workspaceId?: string) => void;
  /**
   * 暂存编辑器未落盘文本（typing 缓冲；Ctrl+S / 自动保存消费）。
   * @see saveFile / saveDirtyEditors
   */
  noteEditorText: (relativePath: string, text: string, workspaceId?: string) => void;
  /**
   * 保存文件（Ctrl+S / 自动保存入口）。无待存内容即 no-op。
   * 写前比对：外部已改 + 本地有草稿时非 force 调用拦截并推冲突卡片。
   * @returns true=已保存或无须保存，false=失败或被冲突拦截（错误已进 errorToasts / 卡片）
   */
  saveFile: (
    relativePath?: string,
    workspacePath?: string,
    options?: { force?: boolean; workspaceId?: string },
  ) => Promise<boolean>;
  /**
   * 裁决右下角存盘冲突卡片：mine=force 落盘覆盖磁盘，disk=丢草稿读磁盘，
   * later=仅关卡片（下次保存再推）。
   */
  resolveFileConflict: (noticeId: string, choice: FileConflictChoice) => Promise<void>;
  /**
   * 依次保存全部暂存草稿（切换文件/分支/工作区前的 flush 点）。
   * @returns {saved, failed}（saved 仅计真正写盘成功的）。
   */
  saveDirtyEditors: () => Promise<{ saved: number; failed: number }>;
  /**
   * 对账当前选中文件与磁盘（绕过缓存重读）：内容变了就更新基线；
   * 文件没了且无未存草稿则清为空白内容（复用 fileOpenError 友好视图），
   * 有草稿则保留并警告。供刷新按钮/分支切换后调用。
   */
  reconcileSelectedFile: () => Promise<void>;
  /**
   * 工作区切换后对账选中文件（事项5）：源已不在则新上下文重读，
   * 缺失清空为空（无错误卡），命中归属新工作区；有草稿则不动。
   * 供 openWorkspace 在 bootstrap 后调用。
   */
  reconcileSelectedFileAfterWorkspaceSwitch: () => Promise<void>;
  /**
   * hover 意图预取变更预览（事项4）：只写缓存，不碰选择态/加载态。
   */
  prefetchChangePreviewForWorkspace: (workspacePath: string, relativePath: string) => Promise<void>;
}

interface GitActions {
  loadGitSnapshot: (workspaceId: string, workspacePath: string) => Promise<void>;
  refreshGitSnapshot: (
    workspaceId: string,
    workspacePath: string,
    options?: { silent?: boolean },
  ) => Promise<void>;
  /**
   * 在指定工作区根目录初始化**本地** Git 仓库（幂等，只创建 `.git`）。
   * @returns 是否初始化成功
   */
  initGitRepo: (workspaceId: string, workspacePath: string) => Promise<boolean>;
  expandWorkspaceChangesInFileNav: (workspaceId: string, workspacePath: string) => Promise<void>;
  collapseAllWorkspaceChanges: () => void;
  expandAllWorkspaceChanges: () => Promise<void>;
  /**
   * 静默刷新所有已添加且可用工作区的 Git 快照（与展开状态无关；跳过 5s 新鲜期）。
   * 供启动就绪与工作区集合变化时的批量补刷；watcher 批次与手动刷新走 `refreshGitSnapshot`。
   */
  refreshAllGitSnapshotsSilent: () => Promise<void>;
  fetchGitStatus: () => Promise<void>;
  fetchGitBranches: (options?: { silent?: boolean }) => Promise<void>;
  switchGitBranch: (input: WorkspaceGitBranchSwitchInput) => Promise<void>;
  createGitBranch: (input: WorkspaceGitBranchCreateInput) => Promise<void>;
  /**
   * 确保分支的 sibling worktree 并聚焦（openWorkspace 全量刷新双面板）。
   * @returns worktree 路径；失败返回 undefined（错误已进 errorToasts）。
   */
  ensureBranchWorktree: (
    input: WorkspaceWorktreeEnsureInput,
    workspacePath?: string,
  ) => Promise<string | undefined>;
  removeBranchWorktree: (
    input: WorkspaceWorktreeRemoveInput,
    workspacePath?: string,
  ) => Promise<void>;
  pruneWorktrees: (workspacePath?: string) => Promise<void>;
  stageWorkspaceFile: (relativePath: string, workspacePath?: string) => Promise<void>;
  unstageWorkspaceFile: (relativePath: string, workspacePath?: string) => Promise<void>;
  discardWorkspaceFile: (relativePath: string, workspacePath?: string) => Promise<void>;
  /** 「暂存全部」：`git add -A` 后刷新该工作区快照。 */
  stageAllWorkspaceChanges: (workspacePath?: string) => Promise<void>;
  /** 「取消暂存」：把索引恢复到 HEAD（无 HEAD 时清空索引）后刷新快照。 */
  unstageAllWorkspaceChanges: (workspacePath?: string) => Promise<void>;
  /** 「放弃全部」：restore + clean（不可恢复）后刷新快照。 */
  discardAllWorkspaceChanges: (workspacePath?: string) => Promise<void>;
  /**
   * 「提交」：提交已暂存内容；stageAll 为 true 时先暂存全部。
   * @returns 成功返回 undefined；失败返回可展示的错误文案（弹窗内展示）。
   */
  commitWorkspaceChanges: (
    message: string,
    options?: { stageAll?: boolean; workspacePath?: string },
  ) => Promise<string | undefined>;
  /** 「推送」：无 upstream 时自动建立跟踪。 */
  pushWorkspaceChanges: (
    workspacePath?: string,
    options?: { ahead?: number; hasUpstream?: boolean },
  ) => Promise<boolean>;
  /** 「拉取」：仅快进。 */
  pullWorkspaceChanges: (workspacePath?: string) => Promise<boolean>;
}

interface PatchActions {
  setHunkDecision: (
    patchSetId: string,
    hunkId: string,
    decision: 'pending' | 'accepted' | 'rejected',
  ) => Promise<void>;
  applyPatchSet: (patchSetId: string) => Promise<void>;
  rollbackPatchSet: (patchSetId: string) => Promise<void>;
  acceptAllHunks: () => Promise<void>;
  rejectAllHunks: () => Promise<void>;
}

interface SearchActions {
  searchFiles: (query: string) => Promise<void>;
  /** 追加一页命中（+SEARCH_PAGE_SIZE）并重跑当前检索 */
  loadMoreSearchResults: () => Promise<void>;
  /** 一次性把窗口提到安全阀上限并重跑当前检索 */
  showAllSearchResults: () => Promise<void>;
  /** 用当前窗口上限原位重跑当前检索（刷新全部在检索模式下调用） */
  refreshSearchResults: () => Promise<void>;
  markSearchHitStale: (path: string, line?: number, workspaceId?: string) => void;
  cancelPendingSearch: () => void;
  subscribeWorkspaceFilesChanged: () => () => void;
}

interface DataFetchActions {
  updatePreferences: (patch: AppPreferencePatch) => Promise<boolean>;
  fetchIndexStatus: () => Promise<void>;
  fetchRepoMap: () => Promise<void>;
}

interface ReferenceActions {
  fetchReferences: (dataDir: string) => Promise<void>;
  addReference: (dataDir: string, reference: ReferenceConfig) => Promise<void>;
  removeReference: (dataDir: string, name: string) => Promise<void>;
}

interface PluginActions {
  refreshPlugins: () => Promise<void>;
  importPlugin: (sourcePath: string) => Promise<PluginIpcResult<PluginSummary>>;
  setPluginStatus: (
    id: string,
    status: PluginSummary['status'],
  ) => Promise<PluginIpcResult<PluginSummary>>;
  setPluginGrants: (id: string, grants: string[]) => Promise<PluginIpcResult<PluginSummary>>;
  clearPluginData: (id: string) => Promise<PluginIpcResult<number>>;
  uninstallPlugin: (id: string) => Promise<PluginIpcResult<void>>;
  togglePluginCategoryExpanded: (categoryId: string) => void;
  setAllPluginCategoriesExpanded: (expanded: boolean) => void;
  movePluginCategoryNode: (move: PluginCategoryMove) => PluginCategoryMoveError | null;
  renamePluginCategory: (categoryId: string, name: string) => boolean;
  deletePluginCategoryNode: (categoryId: string) => PluginCategoryDeleteError | null;
  togglePluginStatusFilter: (filter: PluginStatusFilter) => void;
  setPluginSearchQuery: (query: string) => void;
  selectPluginCategory: (categoryId: string | null) => void;
  addPluginCategory: (name: string, explicitParentId?: string | null) => PluginCategory;
  assignPluginToCategory: (pluginId: string, categoryId: string) => void;
  /** 切换某宿主（中栏 / 右侧面板）的插件工具栏可见性（持久化）。 */
  setPluginToolbarVisible: (pluginId: string, surface: PluginSurface, visible: boolean) => void;
  /** 切换标签页对该插件的激活；桥接不支持时 captureError 后返回错误结果。 */
  togglePluginTabActivation: (
    pluginId: string,
    tabId: string,
  ) => Promise<PluginIpcResult<ActivationReport>>;
  /** 从后端重读某标签页的激活列表（挂起恢复后对齐用）。 */
  syncTabActivation: (tabId: string) => Promise<void>;
  /** 标签被销毁/关闭时丢弃其激活条目。 */
  pruneTabActivation: (tabId: string) => void;
  /** 拉取内置插件目录（含已卸载的墓碑）。 */
  refreshBuiltinPlugins: () => Promise<void>;
  /**
   * 并发拉取「插件登记表 + 内置目录」，合并成一次写入。
   *
   * 卸载 / 恢复会同时改动这两份数据；分两次 set 会在两次渲染之间露出中间态
   * （空树或同名两行），表现为左侧树闪烁。
   */
  refreshPluginLists: () => Promise<void>;
  /** 恢复被卸载的内置插件并刷新列表。 */
  restorePlugin: (id: string) => Promise<PluginIpcResult<PluginSummary>>;
}

interface UtilitiesActions {
  fetchClipboardHistory: (background?: boolean) => Promise<void>;
  removeClipboardItem: (id: string) => Promise<void>;
  clearAllClipboard: () => Promise<void>;
  writeClipboardItem: (id: string) => Promise<boolean>;
  updateClipboardItem: (id: string, content: string) => Promise<boolean>;
  fetchSystemSnapshot: () => Promise<void>;
}

interface DshActions {
  /**
   * 打开/聚焦 dsh 承载标签。`t` 只用于恢复中的 toast（缺省不提示）。
   * 3080 被占用时先弹全局确认框，用户取消返回 null。
   */
  openDsh: (options?: {
    centerTabId?: string;
    t?: Pick<CopyDict, 'dshRecovering' | 'dshStarting'>;
  }) => Promise<DshOpenResult | null>;
  /**
   * 只解析 dsh 真实入口 URL（不建/不聚焦标签），供欢迎页/地址栏/浏览器树等
   * 「就地打开」入口共用；同样包含端口占用确认与恢复提示。
   */
  ensureDshUrl: (
    t?: Pick<CopyDict, 'dshRecovering' | 'dshStarting'>,
  ) => Promise<DshOpenResult | null>;
  /** 端口占用确认框结果：accept=true 时后端以 force 结束占用进程并重启。 */
  resolveDshPortConflict: (accept: boolean) => void;
  /** 目标标签页已打开：收起「启动/恢复中」加载 toast。 */
  dismissDshRecoveryToast: () => void;
  restartDsh: () => Promise<DshRestartResult & { failed: boolean }>;
  /** 打开手动重启确认框；版本任务/重启/行内操作进行中时拒绝并返回 false。 */
  openDshRestartConfirm: () => boolean;
  closeDshRestartConfirm: () => void;
  fetchVersionTask: () => Promise<void>;
  cancelVersionTask: () => Promise<boolean>;
  fetchDshVersionStatus: (silent?: boolean) => Promise<boolean>;
  updateDsh: () => Promise<boolean>;
  revertDsh: (version: string) => Promise<boolean>;
  uninstallDsh: (version: string) => Promise<boolean>;
  reinstallDsh: () => Promise<boolean>;
  fetchVersionCatalog: (silent?: boolean) => Promise<boolean>;
  installDshVersion: (version: string, select?: boolean) => Promise<boolean>;
  fetchSourceStatus: (silent?: boolean, force?: boolean) => Promise<boolean>;
  fetchDshSettingsSnapshot: (silent?: boolean) => Promise<boolean>;
  fetchDshRunning: (silent?: boolean) => Promise<boolean>;
  saveSourceConfig: (config: DshSourceConfig, silent?: boolean) => Promise<boolean>;
  testSource: (url: string, silent?: boolean) => Promise<DshTestResult | null>;
  applyPendingVersionSource: () => Promise<boolean>;
  /**
   * 启动期把遗留的 DSH 浏览器标签刷新到新认证入口（裸根/旧 token）；
   * 无 DSH 标签、端口被占用或后端失败时静默跳过，不弹确认框/错误卡片。
   */
  recoverDshTabsOnStartup: () => Promise<boolean>;
}

interface BrowserOpenActions {
  /** 新建浏览器标签并按 location 路由：center → 中心标签条；panel（缺省）→ 右侧浏览器面板。 */
  openBrowserUrl: (request: OpenBrowserUrlRequest) => string;
}

interface CenterActions {
  clampPanelActiveTab: () => void;
  ensureCenterLauncher: () => void;
  centerBindTabToLauncher: (centerTabId: string, browserTabId: string) => boolean;
  centerShowBrowserTab: (browserTabId: string) => void;
  centerShowTerminalTab: (terminalTabId: string) => void;
  centerReturnToPanel: (centerTabId: string) => void;
  /**
   * 把中心「新建终端选择器 / 空白新建标签页」原地退回入口页（不新增中心标签）；
   * 空白浏览器标签从 store 移除并返回其 id，供调用方回收共享 WebView 池。
   */
  centerReturnToEntry: (centerTabId: string) => {
    closedBrowserTabId: string | null;
  };
}

interface EnvActions {
  fetchEnvStatus: (silent?: boolean) => Promise<boolean>;
  selectEnvSource: (dep: string, mode: EnvSourceMode) => Promise<boolean>;
  installEnvDep: (dep: string, version?: string) => Promise<boolean>;
  uninstallEnvDep: (dep: string, version?: string) => Promise<boolean>;
  setEnvCustomPath: (dep: string, path: string) => Promise<boolean>;
  recheckEnv: (deps?: string[]) => Promise<boolean>;
  pollEnvTaskWhileRunning: (options?: { suppressInitialError?: boolean }) => () => void;
}

type AllActions = [
  WorkspaceActions,
  EditorActions,
  GitActions,
  PatchActions,
  SearchActions,
  DataFetchActions,
  ReferenceActions,
  PluginActions,
  UtilitiesActions,
  DshActions,
  BrowserOpenActions,
  CenterActions,
  EnvActions,
];

export type StoreState = StoreStateRootFields &
  UnionToIntersection<AllSlices[number]> &
  UnionToIntersection<AllActions[number]>;
