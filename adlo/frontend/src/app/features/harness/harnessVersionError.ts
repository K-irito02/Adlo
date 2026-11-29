import type { CopyDict } from '@i18n/types';

/** 行内错误原因展示的最大字符数（原始错误可能带 npm stderr 长尾）。 */
const DETAIL_LIMIT = 400;

const NETWORK_PATTERN =
  /ECONN|ENOTFOUND|ETIMEDOUT|EAI_AGAIN|network|timed? ?out|socket|proxy|连接|网络/i; // cjk-source-allow: 匹配外部进程（npm/系统）原始错误文本，非 UI 文案
const NOT_FOUND_PATTERN = /404|ETARGET|not found|not published|暂无|不存在/i; // cjk-source-allow: 同上，识别上游/镜像原始错误
const BUSY_PATTERN = /another version task/i;
const IO_PATTERN = /EPERM|EBUSY|EACCES|ENOSPC|access is denied|拒绝访问|被占用|磁盘|空间不足/i; // cjk-source-allow: 同上，识别文件占用/权限错误

function truncate(value: string): string {
  const text = value.trim();
  return text.length > DETAIL_LIMIT ? `${text.slice(0, DETAIL_LIMIT)}…` : text;
}

/**
 * 把版本操作的错误码/原始详情翻译成一句可读原因。
 *
 * 判定顺序：先看原始详情的可识别特征（npm 404/网络/文件占用），再看错误码，
 * 最后回退原始详情或通用失败文案。返回值直接作为对应设置行的红色小字。
 */
export function describeHarnessVersionError(
  t: CopyDict,
  code: string | undefined,
  detail: string | undefined,
): string {
  const raw = detail?.trim() ?? '';
  if (BUSY_PATTERN.test(raw)) {
    return t.harnessVersionErrorBusy;
  }
  if (NOT_FOUND_PATTERN.test(raw)) {
    return t.harnessVersionErrorNotFound;
  }
  if (NETWORK_PATTERN.test(raw)) {
    return t.harnessVersionErrorNetwork;
  }
  if (IO_PATTERN.test(raw)) {
    return t.harnessVersionErrorIo;
  }
  switch (code) {
    case 'NETWORK_ERROR':
      return t.harnessVersionErrorNetwork;
    case 'NOT_FOUND':
      return t.harnessVersionErrorNotFound;
    case 'IO_ERROR':
    case 'STORAGE_ERROR':
      return t.harnessVersionErrorIo;
    case 'INVALID_INPUT':
      return t.harnessVersionErrorInvalid;
    case 'CANCELLED':
      return t.harnessVersionCancelled;
    default:
      return raw ? truncate(raw) : t.harnessVersionOpFailed;
  }
}
