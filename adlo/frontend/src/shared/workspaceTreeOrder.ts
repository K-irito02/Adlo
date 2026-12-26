/**
 * 工作区文件树兄弟节点的默认顺序：目录在前，名称按 Unicode 码点序比较，
 * 与 Rust 后端 `list_tree_children` / `list_tree_complete` 的
 * `kind.cmp().then_with(|| name.cmp())` 对齐。
 * 文件树乐观插入、mock 树与预览服务的默认排序共用此比较器。
 */
export function compareTreeNameOrder(left: string, right: string): number {
  let leftIndex = 0;
  let rightIndex = 0;
  while (leftIndex < left.length && rightIndex < right.length) {
    const leftCode = left.codePointAt(leftIndex) as number;
    const rightCode = right.codePointAt(rightIndex) as number;
    if (leftCode !== rightCode) {
      return leftCode < rightCode ? -1 : 1;
    }
    leftIndex += leftCode > 0xffff ? 2 : 1;
    rightIndex += rightCode > 0xffff ? 2 : 1;
  }
  if (leftIndex < left.length) {
    return 1;
  }
  if (rightIndex < right.length) {
    return -1;
  }
  return 0;
}

/** 目录在前，其后按后端默认名称序比较（入参只需 kind/name，便于复用到各树实现）。 */
export function compareWorkspaceTreeNodes(
  left: { kind: string; name: string },
  right: { kind: string; name: string },
): number {
  if (left.kind !== right.kind) {
    return left.kind === 'directory' ? -1 : 1;
  }
  return compareTreeNameOrder(left.name, right.name);
}
