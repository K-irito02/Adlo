/**
 * 工作区作用域状态的信封与校验（前端侧单一 schema）。
 *
 * 形态固定为 `{ workspaces: Record<workspaceId, T> }`：按工作区分桶，子字段归属
 * 工作区，不保留「无主名字」。分支标签的颜色/顺序是第一个用户；以后新增
 * per-workspace 偏好时，只需要提供单桶校验器，信封与丢弃规则不再各写一份。
 *
 * 剪枝的真相源在 Rust（`git_vis_branch_label_state::prune_inactive`）：读取与写入
 * 读取与写入路径按 `workspaces` 表剪枝，空表跳过。前端这里只收敛「读进来的形状」，
 * 不替代服务端的生命周期清理。
 */
export interface WorkspaceBucketMap<T> {
  workspaces: Record<string, T>;
}

export function isPlainObject(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null && !Array.isArray(value);
}

/**
 * 把未知输入收敛成 `{ workspaces }`；单桶校验器返回 `undefined` 的条目被丢弃。
 * 顶层形状非法时返回空状态（调用方若需要区分「损坏」与「空」，先自行判形状）。
 */
export function sanitizeWorkspaceBuckets<T>(
  raw: unknown,
  sanitizeBucket: (value: unknown) => T | undefined,
): WorkspaceBucketMap<T> {
  if (!isPlainObject(raw) || !isPlainObject(raw.workspaces)) {
    return { workspaces: {} };
  }
  const workspaces: Record<string, T> = {};
  for (const [workspaceId, value] of Object.entries(raw.workspaces)) {
    const bucket = sanitizeBucket(value);
    if (bucket !== undefined) {
      workspaces[workspaceId] = bucket;
    }
  }
  return { workspaces };
}
