import { createUnsupportedUpdateBridge } from '../shared/ipc/unsupported';
import type { UpdateBridge } from '../shared/ipc/update';

/**
 * 浏览器模式的更新桥接：没有可替换的安装体，因此 check/staged/download/install 全部走
 * 不支持回落，`supported: false` 让 UI 直接渲染「随宿主构建更新」的说明，而不是报错。
 */
export function createMockUpdateBridge(): UpdateBridge {
  return createUnsupportedUpdateBridge();
}
