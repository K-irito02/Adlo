// 面板 UI：只用 SDK 暴露的总线客户端与宿主通信。
// 宿主会给面板文档注入全局的 `AdloPluginSDK`（宿主适配层实现），第三方工程也可
// 直接 `import { createPluginBusClient } from '@adlo/plugin-sdk'`。
import { createPluginBusClient } from '../../../src/index.ts';

const bus = createPluginBusClient();
const note = document.getElementById('note');
const status = document.getElementById('status');
const KEY = 'note';

const setStatus = (text) => {
  status.textContent = text;
};

const load = async () => {
  try {
    const result = await bus.call('plugin.storage.get', { key: KEY });
    note.value = result?.value ?? '';
    setStatus('已读取');
  } catch (error) {
    setStatus(`读取失败：${error.code ?? 'UNKNOWN'}`);
  }
};

const save = async () => {
  try {
    await bus.call('plugin.storage.set', { key: KEY, value: note.value });
    setStatus('已保存');
  } catch (error) {
    setStatus(`保存失败：${error.code ?? 'UNKNOWN'}`);
  }
};

const clear = async () => {
  try {
    await bus.call('plugin.storage.delete', { key: KEY });
    note.value = '';
    setStatus('已清空');
  } catch (error) {
    setStatus(`清空失败：${error.code ?? 'UNKNOWN'}`);
  }
};

document.getElementById('save').addEventListener('click', save);
document.getElementById('clear').addEventListener('click', clear);

const info = await bus.hostInfo();
setStatus(`已连接 v${info.version}`);
await load();
