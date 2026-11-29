import { describe, expect, it, vi } from 'vitest';
import { render } from '@testing-library/react';
import { BranchSubCard } from '../BranchSubCard';

const { mockState } = vi.hoisted(() => ({
  mockState: {
    gitBranches: [
      {
        name: 'feature/ahead',
        isCurrent: false,
        local: true,
        remote: true,
        hasStash: true,
        stashCount: 3,
        ahead: 2,
        behind: 0,
        divergeStatus: 'ahead',
        worktreePath: '/wt/feature',
      },
      {
        name: 'main',
        isCurrent: true,
        local: true,
        remote: true,
        hasStash: false,
        divergeStatus: 'synced',
      },
    ],
    gitSnapshot: { branch: 'main', staged: [], unstaged: [], untracked: [] },
    ensureBranchWorktree: vi.fn(),
    fetchGitBranches: vi.fn(),
    errorToasts: [],
  },
}));

vi.mock('@stores/slicedStore', () => ({
  useAppStore: Object.assign(
    (selector: (state: Record<string, unknown>) => unknown) => selector(mockState),
    { getState: () => mockState },
  ),
}));

const tMap: Record<string, string> = {
  changesBranchHelpTitle: '切换分支说明',
  changesBranchHelpSearchTitle: '找分支',
  changesBranchHelpSearchBody: '搜索说明',
  changesBranchHelpModeTitle: '三种切法',
  changesBranchHelpModeBody: '模式说明',
  changesBranchHelpDivergeTitle: '图标含义',
  changesBranchHelpDivergeBody: '图标说明',
  changesBranchHelpSafeTitle: '变更处理',
  changesBranchHelpSafeBody: '安全说明',
  changesBranchSwitch: '切换分支',
  close: '关闭',
  changesBranchSearch: '搜索分支…',
  changesBranchLocal: '本地',
  changesBranchRemote: '远程',
  changesBranchInitRepo: '请先初始化为 Git 仓库',
  changesBranchNoOther: '暂无其它分支',
  changesBranchSearchNone: '搜索分支不存在',
  changesBranchAhead: '本地超前',
  changesBranchBehind: '远程超前',
  changesBranchDiverged: '本地与远程已分叉',
  changesBranchSynced: '与远程同步',
  changesBranchStashCount: '自动暂存 ×{count}',
  changesPendingCommit: '有未提交的更改',
  changesBranchWorktree: '已检出 worktree',
  changesBranchSwitching: '正在切换到 {branch}…',
  fileCopyBranchName: '复制分支名',
  copySuccessClipboard: '已复制到剪贴板',
};

vi.mock('@i18n/useTCopy', () => ({
  useTCopy: () => ({
    t: new Proxy({}, { get: (_, key) => tMap[String(key)] ?? String(key) }),
    locale: 'zh-CN',
    formatT: vi.fn((_key: string, params: { branch?: string }) => params.branch ?? ''),
  }),
}));

describe('BranchSubCard 弹窗提示', () => {
  it('所有提示使用原生 title，不渲染自定义 Tooltip', () => {
    // 弹窗经 createPortal 挂到 document.body，不能从 render 的 container 查询。
    render(<BranchSubCard isOpen onOpenChange={vi.fn()} isRepo />);
    const body = document.body;

    expect(body.querySelectorAll('.tooltip-trigger')).toHaveLength(0);

    const diverge = body.querySelector('.adl-changes-branch-diverge') as HTMLElement;
    expect(diverge.getAttribute('title')).toBe('本地超前 ↑2');

    const pending = body.querySelector('.adl-icon-pending-commit') as HTMLElement;
    expect(pending.getAttribute('title')).toBe('自动暂存 ×3');

    const worktree = body.querySelector('.adl-changes-branch-badge--worktree') as HTMLElement;
    expect(worktree.getAttribute('title')).toBe('已检出 worktree');

    const copy = body.querySelector('.adl-copy-btn') as HTMLElement;
    expect(copy.getAttribute('title')).toBe('复制分支名');
  });
});
