/**
 * 重型预览确认记忆（跨面板共享）。
 *
 * 为什么独立成 shared 模块：差异查看（features/diff-viewer）与文件预览
 * （regions/right-panel）都要读写同一份「这个文件已经确认打开」的记忆；
 * 放在任一侧会让另一侧反向依赖。key 含工作区，同相对路径在不同工作区
 * 是不同文件（rev3 复审 N2）。
 */
const confirmedHeavyPaths = new Set<string>();

/** 确认集上限：路径短字符串，会话内累积可忽略，设万级兜底防无限增长。 */
const CONFIRMED_PATHS_LIMIT = 10000;

export function heavyConfirmKey(workspaceId: string | undefined, path: string): string {
  return `${workspaceId ?? ''}:${path}`;
}

export function isHeavyPreviewConfirmed(workspaceId: string | undefined, path: string): boolean {
  return confirmedHeavyPaths.has(heavyConfirmKey(workspaceId, path));
}

export function confirmHeavyPreview(workspaceId: string | undefined, path: string): void {
  if (confirmedHeavyPaths.size >= CONFIRMED_PATHS_LIMIT) {
    // Set 保留插入顺序：淘汰最早确认的一条，避免一夜之间把整个工作区的确认记忆清空。
    const oldest = confirmedHeavyPaths.values().next().value;
    if (oldest !== undefined) {
      confirmedHeavyPaths.delete(oldest);
    }
  }
  confirmedHeavyPaths.add(heavyConfirmKey(workspaceId, path));
}
