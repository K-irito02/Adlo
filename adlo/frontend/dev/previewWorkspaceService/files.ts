import fsSync from 'node:fs';
import fs from 'node:fs/promises';
import os from 'node:os';
import path from 'node:path';
import { spawn } from 'node:child_process';
import { buildOutlineFromContent } from '../../src/shared/outline';
import { compareWorkspaceTreeNodes } from '../../src/shared/workspaceTreeOrder';
import { captureGitSnapshot } from './git';

export const DEFAULT_MAX_FILE_BYTES = 1024 * 1024;
export const DEFAULT_MAX_TEXT_FILE_BYTES = 8 * 1024 * 1024;

/**
 * 携带 IPC 错误码的服务错误（收尾 F-05）：dev-server 顶层 catch 透传其 code，
 * 使浏览器预览与 Rust（INVALID_INPUT 等）错误码对齐，前端错误视图双端一致。
 */
export class PreviewServiceError extends Error {
  readonly code: string;

  constructor(message: string, code = 'INVALID_INPUT') {
    super(message);
    this.name = 'PreviewServiceError';
    this.code = code;
  }
}
export const MAX_TREE_DEPTH = 64;
export const MAX_COLLECTED_FILES = 50_000;
// 仅 retrieval snapshot 的批量收集保留通用构建目录预过滤；文件树（listTree）不隐藏任何
// 目录，检索（collectTextFiles）由内置保护 + `.gitignore`/手动名单决定（与 Rust 对齐）。
export const RETRIEVAL_IGNORED_DIRS = new Set([
  '.git',
  'target',
  'node_modules',
  'dist',
  'build',
  '.next',
  '.cache',
]);
export const ROOT_MARKERS = [
  '.git',
  'Cargo.toml',
  'package.json',
  'pyproject.toml',
  'go.mod',
  'pom.xml',
];
const CACHE_TTL_MS = 10_000;

interface RetrievalCacheEntry {
  snapshot: import('../src/kernel/index').RetrievalSnapshot;
  capturedAt: number;
}

const retrievalCache = new Map<string, RetrievalCacheEntry>();

export function normalizePath(value: string): string {
  return value.replace(/\\/g, '/');
}

export function nowMs(): number {
  return Date.now();
}

export async function pathExists(targetPath: string): Promise<boolean> {
  try {
    await fs.access(targetPath);
    return true;
  } catch {
    return false;
  }
}

export function relativePath(rootPath: string, targetPath: string): string {
  return normalizePath(path.relative(rootPath, targetPath));
}

export function resolveWorkspacePath(rootPath: string, relativeTarget: string): string {
  const resolved = path.resolve(rootPath, relativeTarget);
  const normalizedRoot = `${path.resolve(rootPath)}${path.sep}`;
  const normalizedResolved = path.resolve(resolved);
  if (
    normalizedResolved !== path.resolve(rootPath) &&
    !normalizedResolved.startsWith(normalizedRoot)
  ) {
    throw new Error(`path escapes workspace: ${relativeTarget}`);
  }
  return normalizedResolved;
}

export async function detectWorkspaceRoot(inputPath: string): Promise<string> {
  const resolved = await fs.realpath(path.resolve(inputPath));
  const stats = await fs.stat(resolved);
  let current = stats.isFile() ? path.dirname(resolved) : resolved;
  for (;;) {
    for (const marker of ROOT_MARKERS) {
      if (await pathExists(path.join(current, marker))) {
        return current;
      }
    }
    const parent = path.dirname(current);
    if (parent === current) {
      return resolved;
    }
    current = parent;
  }
}

export async function inferWorkspaceType(
  rootPath: string,
): Promise<import('../src/kernel/index').WorkspaceType> {
  const markers: Array<[string, import('../src/kernel/index').WorkspaceType]> = [
    ['Cargo.toml', 'rust'],
    ['package.json', 'node'],
    ['pyproject.toml', 'python'],
    ['requirements.txt', 'python'],
    ['go.mod', 'go'],
    ['pom.xml', 'java'],
    ['build.gradle', 'java'],
  ];
  for (const [marker, workspaceType] of markers) {
    if (await pathExists(path.join(rootPath, marker))) {
      return workspaceType;
    }
  }
  return 'unknown';
}

export function createWorkspaceId(rootPath: string): string {
  const normalized = normalizePath(rootPath).toLowerCase();
  let hash = 0;
  for (let index = 0; index < normalized.length; index += 1) {
    hash = ((hash << 5) - hash + normalized.charCodeAt(index)) | 0;
  }
  return `workspace_${Math.abs(hash).toString(16).padStart(8, '0')}`;
}

interface PendingTreeDir {
  dirPath: string;
  currentReal: string;
  depth: number;
  parent: number | null;
  ancestors: Set<string>;
}

interface TreeArenaNode {
  path: string;
  name: string;
  kind: 'directory' | 'file';
  children: number[];
}

/**
 * 按相对目录路径列出该目录的全部直接子项（无节点预算；惰性文件树主路径）。
 * 与 Rust `list_tree_children` 对齐：排序、符号链接/junction 规则、循环与 `node_modules` 链接防护。
 */
export async function listTreeChildren(
  rootPath: string,
  relativeDir = '',
): Promise<import('../src/kernel/index').WorkspaceTreeNode[]> {
  const trimmed = relativeDir.trim();
  let normalizedRelative = '';
  if (trimmed !== '') {
    if (path.isAbsolute(trimmed) || /^[A-Za-z]:/.test(trimmed)) {
      throw new Error(`path escapes workspace boundary: ${relativeDir}`);
    }
    const segments: string[] = [];
    for (const raw of trimmed.replace(/\\/g, '/').split('/')) {
      if (raw === '' || raw === '.') continue;
      if (raw === '..') {
        throw new Error(`path escapes workspace boundary: ${relativeDir}`);
      }
      segments.push(raw);
    }
    normalizedRelative = segments.join('/');
  }
  const resolvedRoot = path.resolve(rootPath);
  resolveWorkspacePath(rootPath, normalizedRelative);
  let currentReal: string;
  try {
    currentReal = await fs.realpath(resolvedRoot);
  } catch {
    currentReal = resolvedRoot;
  }
  const ancestors = new Set<string>([currentReal]);
  let currentDir = resolvedRoot;
  let currentRelative = '';
  const segments = normalizedRelative === '' ? [] : normalizedRelative.split('/');
  for (const segment of segments) {
    const nextDir = path.join(currentDir, segment);
    let lstat;
    try {
      lstat = await fs.lstat(nextDir);
    } catch {
      throw new Error(`directory not found: ${relativeDir}`);
    }
    const isSymlink = lstat.isSymbolicLink();
    if (isSymlink) {
      let target;
      try {
        target = await fs.stat(nextDir);
      } catch {
        throw new Error(`directory not found: ${relativeDir}`);
      }
      if (!target.isDirectory()) {
        throw new Error(`not a directory: ${relativeDir}`);
      }
    } else if (!lstat.isDirectory()) {
      throw new Error(`not a directory: ${relativeDir}`);
    }
    currentRelative = currentRelative === '' ? segment : `${currentRelative}/${segment}`;
    // node_modules 内符号链接目录只展示节点不展开副本（与 Rust `should_skip_symlink_expansion` 对齐）。
    if (isSymlink && currentRelative.split('/').includes('node_modules')) {
      return [];
    }
    let nextReal = path.join(currentReal, segment);
    if (isSymlink) {
      try {
        nextReal = await fs.realpath(nextDir);
      } catch {
        // 保持父级拼接的降级路径。
      }
    }
    if (ancestors.has(nextReal)) {
      return [];
    }
    ancestors.add(nextReal);
    currentDir = nextDir;
    currentReal = nextReal;
  }

  const entries = (await fs.readdir(currentDir, {
    withFileTypes: true,
  })) as import('node:fs').Dirent[];
  const children: import('../src/kernel/index').WorkspaceTreeNode[] = [];
  for (const entry of entries) {
    const entryPath = path.join(currentDir, entry.name);
    const nodePath = relativePath(resolvedRoot, entryPath);
    let isDirectory = entry.isDirectory();
    let isFile = entry.isFile();
    if (entry.isSymbolicLink()) {
      try {
        const target = await fs.stat(entryPath);
        isDirectory = target.isDirectory();
        isFile = target.isFile();
      } catch {
        continue;
      }
    }
    if (!isDirectory && !isFile) continue;
    children.push({
      path: nodePath,
      name: entry.name,
      kind: isDirectory ? 'directory' : 'file',
      children: [],
    });
  }
  children.sort(compareWorkspaceTreeNodes);
  return children;
}

/**
 * 兼容全量树接口：广度优先展开完整工作区文件树，不按节点数截断
 *（与 Rust `list_tree` 对齐；新的懒加载主路径请用 `listTreeChildren`）。
 */
export async function listTree(
  rootPath: string,
): Promise<import('../src/kernel/index').WorkspaceTreeNode[]> {
  let rootReal: string;
  try {
    rootReal = await fs.realpath(rootPath);
  } catch {
    rootReal = rootPath;
  }
  const pending: PendingTreeDir[] = [
    {
      dirPath: rootPath,
      currentReal: rootReal,
      depth: 0,
      parent: null,
      ancestors: new Set([rootReal]),
    },
  ];
  const arena: TreeArenaNode[] = [];
  const rootChildren: number[] = [];

  for (let head = 0; head < pending.length; head += 1) {
    const task = pending[head];
    let entries;
    try {
      entries = await fs.readdir(task.dirPath, { withFileTypes: true });
    } catch {
      continue;
    }
    for (const entry of entries) {
      const entryPath = path.join(task.dirPath, entry.name);
      const nodePath = relativePath(rootPath, entryPath);
      let isDirectory = entry.isDirectory();
      let isFile = entry.isFile();
      if (entry.isSymbolicLink()) {
        try {
          const target = await fs.stat(entryPath);
          isDirectory = target.isDirectory();
          isFile = target.isFile();
        } catch {
          continue;
        }
      }
      if (!isDirectory && !isFile) continue;
      const nodeIndex = arena.length;
      if (isDirectory) {
        // node_modules 内的符号链接目录（pnpm 链接农场）只展示节点不展开：数千个指向
        // `.pnpm` 的别名会把树膨胀到数十万节点（与 Rust `should_skip_symlink_expansion` 对齐）。
        const skipSymlinkExpansion =
          entry.isSymbolicLink() && nodePath.split('/').includes('node_modules');
        arena.push({ path: nodePath, name: entry.name, kind: 'directory', children: [] });
        const childDepth = task.depth + 1;
        if (childDepth <= MAX_TREE_DEPTH && !skipSymlinkExpansion) {
          // 普通目录的真实路径可由父级拼接得到，避免每目录一次 realpath 调用；
          // 仅符号链接才真实解析目标（与 Rust `list_tree` 对齐）。
          let childReal = path.join(task.currentReal, entry.name);
          if (entry.isSymbolicLink()) {
            try {
              childReal = await fs.realpath(entryPath);
            } catch {
              // 保持父级拼接的降级路径。
            }
          }
          // 祖先链循环防护：当前路径栈已出现同一真实目录则停止展开（节点本身保留、children 为空）。
          if (!task.ancestors.has(childReal)) {
            const ancestors = new Set(task.ancestors);
            ancestors.add(childReal);
            pending.push({
              dirPath: entryPath,
              currentReal: childReal,
              depth: childDepth,
              parent: nodeIndex,
              ancestors,
            });
          }
        }
      } else {
        arena.push({ path: nodePath, name: entry.name, kind: 'file', children: [] });
      }
      if (task.parent === null) {
        rootChildren.push(nodeIndex);
      } else {
        arena[task.parent].children.push(nodeIndex);
      }
    }
  }

  const nodes = rootChildren.map((index) => materializeTreeNode(index, arena));
  nodes.sort(compareWorkspaceTreeNodes);
  return nodes;
}

function materializeTreeNode(
  index: number,
  arena: TreeArenaNode[],
): import('../src/kernel/index').WorkspaceTreeNode {
  const node = arena[index];
  const children = node.children
    .slice()
    .sort((left, right) => compareWorkspaceTreeNodes(arena[left], arena[right]))
    .map((child) => materializeTreeNode(child, arena));
  return { path: node.path, name: node.name, kind: node.kind, children };
}

export async function readFile(
  rootPath: string,
  relativeTarget: string,
): Promise<import('../src/kernel/index').WorkspaceFileDocument> {
  const absolutePath = resolveWorkspacePath(rootPath, relativeTarget);
  const stats = await fs.stat(absolutePath);
  // 与 Rust read_file 对齐：开文件文本上限 8MB（树扫描/检索另走 1MB 常量）；
  // 超 1MB 内容由前端重型门先提示、确认后才渲染。
  if (!stats.isFile()) {
    throw new PreviewServiceError(`not a file: ${relativeTarget}`);
  }
  if (stats.size > DEFAULT_MAX_TEXT_FILE_BYTES) {
    throw new PreviewServiceError(`file too large: ${relativeTarget}`);
  }
  const buffer = await fs.readFile(absolutePath);
  // 与 Rust looks_binary 对齐：二进制走文本通道时拒绝，避免双端行为分叉
  //（桌面端报 InvalidInput 友好错误，浏览器端此前直接 mojibake）。
  if (buffer.subarray(0, 4096).includes(0)) {
    throw new PreviewServiceError(`binary files are not readable as context: ${relativeTarget}`);
  }
  const content = buffer.toString('utf8');
  return {
    path: normalizePath(relativeTarget),
    content,
    lastModifiedAt: stats.mtimeMs,
  };
}

export function guessMediaMime(relativeTarget: string): string {
  // 与 Rust guess_media_mime 对齐：先归一化反斜杠再取扩展名。
  const fileName = relativeTarget.replace(/\\/g, '/').split('/').pop() ?? relativeTarget;
  const dot = fileName.lastIndexOf('.');
  const ext = (dot > 0 ? fileName.slice(dot + 1) : '').toLowerCase();
  switch (ext) {
    case 'png':
      return 'image/png';
    case 'jpg':
    case 'jpeg':
      return 'image/jpeg';
    case 'gif':
      return 'image/gif';
    case 'bmp':
      return 'image/bmp';
    case 'ico':
      return 'image/x-icon';
    case 'webp':
      return 'image/webp';
    case 'avif':
      return 'image/avif';
    case 'apng':
      return 'image/apng';
    case 'svg':
      return 'image/svg+xml';
    case 'tif':
    case 'tiff':
      return 'image/tiff';
    case 'heic':
      return 'image/heic';
    case 'heif':
      return 'image/heif';
    case 'mp3':
      return 'audio/mpeg';
    case 'wav':
      return 'audio/wav';
    case 'ogg':
    case 'oga':
      return 'audio/ogg';
    case 'm4a':
      return 'audio/mp4';
    case 'flac':
      return 'audio/flac';
    case 'aac':
      return 'audio/aac';
    case 'opus':
      return 'audio/opus';
    case 'weba':
      return 'audio/webm';
    case 'wma':
      return 'audio/x-ms-wma';
    case 'aiff':
    case 'aif':
      return 'audio/aiff';
    case 'mid':
    case 'midi':
      return 'audio/midi';
    case 'mp4':
    case 'm4v':
      return 'video/mp4';
    case 'webm':
      return 'video/webm';
    case 'mov':
      return 'video/quicktime';
    case 'mkv':
      return 'video/x-matroska';
    case 'avi':
      return 'video/x-msvideo';
    case 'ogv':
      return 'video/ogg';
    case 'wmv':
      return 'video/x-ms-wmv';
    case 'flv':
    case 'f4v':
      return 'video/x-flv';
    case 'mpg':
    case 'mpeg':
      return 'video/mpeg';
    case '3gp':
      return 'video/3gpp';
    case '3g2':
      return 'video/3gpp2';
    case 'pdf':
      return 'application/pdf';
    case 'csv':
      return 'text/csv';
    case 'docx':
    case 'docm':
    case 'dotx':
    case 'dotm':
      return 'application/vnd.openxmlformats-officedocument.wordprocessingml.document';
    case 'doc':
    case 'dot':
      return 'application/msword';
    case 'xlsx':
    case 'xlsm':
      return 'application/vnd.openxmlformats-officedocument.spreadsheetml.sheet';
    case 'xls':
    case 'xlsb':
      return 'application/vnd.ms-excel';
    case 'ods':
      return 'application/vnd.oasis.opendocument.spreadsheet';
    case 'pptx':
      return 'application/vnd.openxmlformats-officedocument.presentationml.presentation';
    case 'ppsx':
      return 'application/vnd.openxmlformats-officedocument.presentationml.slideshow';
    case 'ppt':
      return 'application/vnd.ms-powerpoint';
    case 'odp':
      return 'application/vnd.oasis.opendocument.presentation';
    default:
      return 'application/octet-stream';
  }
}

export async function createFile(
  rootPath: string,
  relativeTarget: string,
  content = '',
): Promise<import('../src/kernel/index').WorkspaceFileDocument> {
  const absolutePath = resolveWorkspacePath(rootPath, relativeTarget);
  let stats;
  try {
    stats = await fs.stat(absolutePath);
  } catch {
    stats = undefined;
  }
  if (stats?.isDirectory()) throw new Error(`directory already exists: ${relativeTarget}`);
  if (stats?.isFile()) throw new Error(`file already exists: ${relativeTarget}`);
  await fs.mkdir(path.dirname(absolutePath), { recursive: true });
  await fs.writeFile(absolutePath, content, 'utf8');
  return readFile(rootPath, relativeTarget);
}

export async function updateFileContent(
  rootPath: string,
  relativeTarget: string,
  content: string,
): Promise<import('../src/kernel/index').WorkspaceFileDocument> {
  const absolutePath = resolveWorkspacePath(rootPath, relativeTarget);
  let stats;
  try {
    stats = await fs.stat(absolutePath);
  } catch {
    stats = undefined;
  }
  // P4 D2：与 Rust `AppError::NotFound` / mock `NOT_FOUND` 同码。
  if (!stats) throw new PreviewServiceError(`file not found: ${relativeTarget}`, 'NOT_FOUND');
  if (!stats.isFile())
    throw new PreviewServiceError(`not a file: ${relativeTarget}`, 'INVALID_INPUT');
  if (Buffer.byteLength(content, 'utf8') > DEFAULT_MAX_TEXT_FILE_BYTES) {
    throw new Error(`file exceeds configured write limit: ${relativeTarget}`);
  }
  await fs.writeFile(absolutePath, content, 'utf8');
  return readFile(rootPath, relativeTarget);
}

export async function createFolder(rootPath: string, relativeTarget: string): Promise<boolean> {
  const absolutePath = resolveWorkspacePath(rootPath, relativeTarget);
  let stats;
  try {
    stats = await fs.stat(absolutePath);
  } catch {
    stats = undefined;
  }
  if (stats?.isFile()) throw new Error(`file already exists at: ${relativeTarget}`);
  if (stats?.isDirectory()) throw new Error(`directory already exists: ${relativeTarget}`);
  await fs.mkdir(absolutePath, { recursive: true });
  return true;
}

export async function renameFile(
  rootPath: string,
  relativePath: string,
  newName: string,
): Promise<boolean> {
  const src = resolveWorkspacePath(rootPath, relativePath);
  if (!fsSync.existsSync(src)) throw new Error(`path not found: ${relativePath}`);
  const parent = path.dirname(src);
  const dst = path.join(parent, newName);
  if (fsSync.existsSync(dst)) throw new Error(`target already exists: ${newName}`);
  await fs.rename(src, dst);
  return true;
}

export async function deleteFileEntry(rootPath: string, relativePath: string): Promise<boolean> {
  const target = resolveWorkspacePath(rootPath, relativePath);
  if (!fsSync.existsSync(target)) throw new Error(`path not found: ${relativePath}`);
  if (process.platform === 'win32') {
    const psPath = target.replace(/'/g, "''");
    const isDir = fsSync.statSync(target).isDirectory();
    const method = isDir ? 'DeleteDirectory' : 'DeleteFile';
    const args = `'${psPath}','OnlyErrorDialogs','SendToRecycleBin'`;
    await new Promise<void>((resolve, reject) => {
      const child = spawn(
        'powershell',
        [
          '-NoProfile',
          '-Command',
          `Add-Type -AssemblyName Microsoft.VisualBasic; [Microsoft.VisualBasic.FileIO.FileSystem]::${method}(${args})`,
        ],
        { windowsHide: true },
      );
      child.on('error', reject);
      child.on('close', (code) => {
        if (code === 0) resolve();
        else reject(new Error(`PowerShell exit code ${code}`));
      });
    });
  } else {
    if (fsSync.statSync(target).isDirectory()) {
      await fs.rm(target, { recursive: true, force: true });
    } else {
      await fs.unlink(target);
    }
  }
  return true;
}

export async function duplicateFile(
  rootPath: string,
  srcRelativePath: string,
  dstRelativePath: string,
): Promise<boolean> {
  const src = resolveWorkspacePath(rootPath, srcRelativePath);
  if (!fsSync.existsSync(src)) throw new Error(`source not found: ${srcRelativePath}`);
  let dst = path.resolve(rootPath, dstRelativePath);
  if (fsSync.existsSync(dst)) {
    const ext = path.extname(dst);
    const dir = path.dirname(dst);
    const base = path.basename(dst, ext);
    let i = 1;
    while (fsSync.existsSync(dst)) {
      dst = path.join(dir, `${base}-copy${i}${ext}`);
      i += 1;
      if (i > 100) throw new Error('too many conflict attempts');
    }
  }
  const dstParent = path.dirname(dst);
  await fs.mkdir(dstParent, { recursive: true });
  if (fsSync.statSync(src).isDirectory()) {
    await fs.cp(src, dst, { recursive: true });
  } else {
    await fs.copyFile(src, dst);
  }
  return true;
}

export async function moveFile(
  rootPath: string,
  relativePath: string,
  newPath: string,
): Promise<boolean> {
  const src = resolveWorkspacePath(rootPath, relativePath);
  if (!fsSync.existsSync(src)) throw new Error(`source not found: ${relativePath}`);
  const dst = resolveWorkspacePath(rootPath, newPath);
  if (fsSync.existsSync(dst)) throw new Error(`target already exists: ${newPath}`);
  const dstParent = path.dirname(dst);
  await fs.mkdir(dstParent, { recursive: true });
  await fs.rename(src, dst);
  return true;
}

/** 跨工作区移动：同盘 rename，跨盘复制后删除源；删除失败回滚目标副本。 */
export async function moveFileAcross(
  sourceRootPath: string,
  sourceRelativePath: string,
  targetRootPath: string,
  targetRelativePath: string,
): Promise<boolean> {
  const src = resolveWorkspacePath(sourceRootPath, sourceRelativePath);
  if (!fsSync.existsSync(src)) throw new Error(`source not found: ${sourceRelativePath}`);
  const dst = resolveWorkspacePath(targetRootPath, targetRelativePath);
  if (fsSync.existsSync(dst)) throw new Error(`target already exists: ${targetRelativePath}`);
  await fs.mkdir(path.dirname(dst), { recursive: true });

  const removeEntry = async (target: string) => {
    if (fsSync.statSync(target).isDirectory()) {
      await fs.rm(target, { recursive: true, force: true });
    } else {
      await fs.unlink(target);
    }
  };

  try {
    await fs.rename(src, dst);
    return true;
  } catch {
    try {
      if (fsSync.statSync(src).isDirectory()) {
        await fs.cp(src, dst, { recursive: true });
      } else {
        await fs.copyFile(src, dst);
      }
      await removeEntry(src);
      return true;
    } catch (err) {
      // 复制成功但删源失败：撤掉目标副本，避免同一份内容留在两处。
      await removeEntry(dst).catch(() => {});
      throw err;
    }
  }
}

/** 跨工作区复制：保留源，目标已存在即拒绝。 */
export async function copyFileAcross(
  sourceRootPath: string,
  sourceRelativePath: string,
  targetRootPath: string,
  targetRelativePath: string,
): Promise<boolean> {
  const src = resolveWorkspacePath(sourceRootPath, sourceRelativePath);
  if (!fsSync.existsSync(src)) throw new Error(`source not found: ${sourceRelativePath}`);
  const dst = resolveWorkspacePath(targetRootPath, targetRelativePath);
  if (fsSync.existsSync(dst)) throw new Error(`target already exists: ${targetRelativePath}`);
  await fs.mkdir(path.dirname(dst), { recursive: true });
  if (fsSync.statSync(src).isDirectory()) {
    await fs.cp(src, dst, { recursive: true });
  } else {
    await fs.copyFile(src, dst);
  }
  return true;
}

export async function getAbsolutePath(rootPath: string, relativeTarget: string): Promise<string> {
  const resolved = resolveWorkspacePath(rootPath, relativeTarget);
  return normalizePath(resolved);
}

export async function outline(
  rootPath: string,
  relativeTarget: string,
): Promise<import('../src/kernel/index').FileOutlineItem[]> {
  // 与 Rust outline() 对齐锁定 1MB（dev readFile 是 8MB，大纲不跟随放宽）。
  const absolutePath = resolveWorkspacePath(rootPath, relativeTarget);
  const stats = await fs.stat(absolutePath);
  if (stats.size > DEFAULT_MAX_FILE_BYTES) {
    throw new PreviewServiceError(`outline too large: ${relativeTarget}`);
  }
  const document = await readFile(rootPath, relativeTarget);
  return buildOutlineFromContent(document.content, normalizePath(relativeTarget));
}

export async function collectTextFiles(
  rootPath: string,
  currentPath: string,
  results: string[],
  allow: (relative: string, isDir: boolean) => boolean,
): Promise<void> {
  // ripgrep-style C（仅检索调用）：不设总大小上限、不预读内容探可读性；
  // 体积/二进制判定下沉到扫描期（NUL 即停）与单行护栏。遍历期应用 allow 谓词
  // （内置保护 + 手动忽略 + .gitignore 均由调用方传入；目录命中即整棵剪枝）。
  let entries;
  try {
    entries = await fs.readdir(currentPath, { withFileTypes: true });
  } catch {
    return;
  }
  for (const entry of entries) {
    if (results.length >= MAX_COLLECTED_FILES) return;
    if (entry.isSymbolicLink()) continue;
    const entryPath = path.join(currentPath, entry.name);
    const relative = relativePath(rootPath, entryPath);
    if (entry.isDirectory()) {
      if (!allow(relative, true)) continue;
      await collectTextFiles(rootPath, entryPath, results, allow);
      continue;
    }
    if (!entry.isFile()) continue;
    if (!allow(relative, false)) continue;
    results.push(entryPath);
  }
}

interface CollectResult {
  files: string[];
  tree: import('../src/kernel/index').WorkspaceTreeNode[];
}

async function collectFilesAndBuildTree(rootPath: string): Promise<CollectResult> {
  const files: string[] = [];
  const entries: import('../src/kernel/index').WorkspaceTreeNode[] = [];
  const remaining = { files: MAX_COLLECTED_FILES };

  await collectInner(rootPath, rootPath, 0, files, entries, remaining);

  entries.sort(compareWorkspaceTreeNodes);

  return { files, tree: entries };
}

async function collectInner(
  rootPath: string,
  currentPath: string,
  depth: number,
  files: string[],
  nodes: import('../src/kernel/index').WorkspaceTreeNode[],
  remaining: { files: number },
): Promise<void> {
  if (depth > MAX_TREE_DEPTH) return;

  let entries;
  try {
    entries = await fs.readdir(currentPath, { withFileTypes: true });
  } catch {
    return;
  }

  for (const entry of entries) {
    if (RETRIEVAL_IGNORED_DIRS.has(entry.name) || entry.isSymbolicLink()) continue;
    const entryPath = path.join(currentPath, entry.name);
    const nodePath = relativePath(rootPath, entryPath);

    if (entry.isDirectory()) {
      const childNodes: import('../src/kernel/index').WorkspaceTreeNode[] = [];
      await collectInner(rootPath, entryPath, depth + 1, files, childNodes, remaining);
      childNodes.sort(compareWorkspaceTreeNodes);
      nodes.push({ path: nodePath, name: entry.name, kind: 'directory', children: childNodes });
      continue;
    }

    if (!entry.isFile()) continue;

    nodes.push({ path: nodePath, name: entry.name, kind: 'file', children: [] });

    if (remaining.files === 0) continue;
    let stats;
    try {
      stats = await fs.stat(entryPath);
    } catch {
      continue;
    }
    if (stats.size > DEFAULT_MAX_FILE_BYTES) continue;

    try {
      const fd = await fs.open(entryPath, 'r');
      await fd.close();
      files.push(entryPath);
      remaining.files -= 1;
    } catch {
      // 不可读文件跳过，不阻塞检索快照构建。
    }
  }
}

export async function buildRetrievalSnapshot(
  workspaceId: string,
  rootPath: string,
): Promise<import('../src/kernel/index').RetrievalSnapshot> {
  const now = nowMs();
  const cached = retrievalCache.get(workspaceId);
  if (cached && now - cached.capturedAt < CACHE_TTL_MS) {
    return cached.snapshot;
  }
  const snapshot = await buildRetrievalSnapshotInner(workspaceId, rootPath);
  retrievalCache.set(workspaceId, { snapshot, capturedAt: now });
  return snapshot;
}

async function buildRetrievalSnapshotInner(
  workspaceId: string,
  rootPath: string,
): Promise<import('../src/kernel/index').RetrievalSnapshot> {
  const { files, tree } = await collectFilesAndBuildTree(rootPath);

  const extensionCounts = new Map<string, number>();
  for (const filePath of files) {
    const extension = path.extname(filePath) || '[none]';
    extensionCounts.set(extension, (extensionCounts.get(extension) ?? 0) + 1);
  }
  const topExtensions: import('../src/kernel/index').RetrievalFileTypeCount[] = Array.from(
    extensionCounts.entries(),
  )
    .map(([extension, count]) => ({ extension, count }))
    .sort((left, right) => right.count - left.count)
    .slice(0, 12);

  const flattenTree = (
    nodes: import('../src/kernel/index').WorkspaceTreeNode[],
    repoMap: import('../src/kernel/index').RepoMapEntry[],
  ) => {
    for (const node of nodes) {
      repoMap.push({ path: node.path, type: node.kind });
      if (node.children.length > 0) {
        flattenTree(node.children, repoMap);
      }
    }
  };
  const repoMap: import('../src/kernel/index').RepoMapEntry[] = [];
  flattenTree(tree, repoMap);

  return {
    workspaceId,
    rootPath,
    status: 'completed',
    scannedFiles: files.length,
    indexedTextFiles: files.length,
    startedAt: nowMs(),
    updatedAt: nowMs(),
    completedAt: nowMs(),
    lastError: undefined,
    topExtensions,
    repoMap,
  };
}

export function previewDefaultWorkspaceRoot(): string {
  // 桌面使用 `dirs::document_dir()`；预览服务在 Node 侧取 `<home>/Documents` 近似。
  // Windows 上若文档目录被 OneDrive 重定向，两者可能指向不同位置。
  return path.join(os.homedir(), 'Documents', 'Adlo Workspaces');
}

/**
 * 解析「创建/打开工作区」的目标目录（create 分支与桌面 `ensure_workspace_dir`
 * 同口径；默认根的取值见 [`previewDefaultWorkspaceRoot`]）：
 * - 绝对路径直接使用；
 * - 相对路径只接受单段名称，落到默认根；
 * - `create` 为真时递归创建，否则不存在即报错；
 * - `create` 时为已存在的文件报错；open 模式保留文件路径，由 `detectWorkspaceRoot`
 *   取所在目录（与桌面 `open_workspace` 对文件的处理一致）。
 */
export function resolveWorkspaceTarget(
  input: string,
  create: boolean,
  defaultRoot: string = previewDefaultWorkspaceRoot(),
): string {
  const trimmed = input.trim();
  if (!trimmed) {
    throw new PreviewServiceError('workspacePath is required');
  }
  let target: string;
  if (path.isAbsolute(trimmed)) {
    target = trimmed;
  } else {
    if (trimmed === '.' || trimmed === '..' || /[\\/]/.test(trimmed)) {
      throw new PreviewServiceError(
        'workspace name must be a single folder name or an absolute path',
      );
    }
    target = path.join(defaultRoot, trimmed);
  }

  if (fsSync.existsSync(target)) {
    if (create && !fsSync.statSync(target).isDirectory()) {
      throw new PreviewServiceError(`path is not a directory: ${target}`);
    }
  } else if (create) {
    fsSync.mkdirSync(target, { recursive: true });
  } else {
    throw new PreviewServiceError(`path does not exist: ${target}`, 'NOT_FOUND');
  }

  return target;
}

export async function openWorkspace(
  workspacePath: string,
  create = false,
): Promise<{
  meta: import('../src/kernel/index').WorkspaceMeta;
  recent: import('../src/kernel/index').RecentWorkspaceEntry;
  retrieval: import('../src/kernel/index').RetrievalSnapshot;
}> {
  const target = resolveWorkspaceTarget(workspacePath, create);
  const rootPath = await detectWorkspaceRoot(target);
  const name = path.basename(rootPath) || rootPath;
  const id = createWorkspaceId(rootPath);
  const currentTime = nowMs();
  const gitSnapshot = await captureGitSnapshot(rootPath);
  const meta: import('../src/kernel/index').WorkspaceMeta = {
    id,
    path: rootPath,
    rootPath,
    name,
    type: await inferWorkspaceType(rootPath),
    status: 'ready',
    gitSnapshot,
    createdAt: currentTime,
    updatedAt: currentTime,
    lastOpenedAt: currentTime,
  };
  const recent: import('../src/kernel/index').RecentWorkspaceEntry = {
    id,
    path: rootPath,
    rootPath,
    name,
    lastOpenedAt: currentTime,
    isPinned: false,
    pinnedOrder: 0,
    unpinnedOrder: 0,
    removedFromSidebar: false,
    available: true,
  };
  const retrieval = await buildRetrievalSnapshot(id, rootPath);
  return { meta, recent, retrieval };
}
