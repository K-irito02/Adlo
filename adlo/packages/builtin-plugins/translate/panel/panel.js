// 宿主目前不会向插件面板注入 `AdloPluginSDK` 全局对象，所以这里按 SPEC §7
// 的 message-bus 协议手写收发；等宿主的 SDK 注入落地后，应改用 SDK 客户端替换本实现。
const KEY = '__adl.config';

function call(method, params) {
  return new Promise((resolve, reject) => {
    const id = `req-${Date.now()}-${Math.random().toString(16).slice(2)}`;
    const onMessage = (event) => {
      const data = event.data;
      if (!data || data.kind !== 'response' || data.id !== id) return;
      window.removeEventListener('message', onMessage);
      if (data.ok) resolve(data.data);
      else reject(Object.assign(new Error(data.error?.message ?? 'failed'), { code: data.error?.code }));
    };
    window.addEventListener('message', onMessage);
    window.parent.postMessage({ kind: 'request', id, method, params }, '*');
  });
}

const select = document.getElementById('target-lang');
const status = document.getElementById('status');

const setStatus = (text) => {
  status.textContent = text;
};

async function load() {
  try {
    const stored = await call('plugin.storage.get', { key: KEY });
    const config = stored?.value ? JSON.parse(stored.value) : null;
    if (config?.targetLang) select.value = config.targetLang;
    setStatus('设置已载入');
  } catch (error) {
    setStatus(`读取设置失败：${error.code ?? 'UNKNOWN'}`);
  }
}

select.addEventListener('change', async () => {
  try {
    await call('plugin.storage.set', {
      key: KEY,
      value: JSON.stringify({ targetLang: select.value }),
    });
    setStatus('已保存。已打开的页面会在下次点击工具栏图标时使用新语言。');
  } catch (error) {
    setStatus(`保存失败：${error.code ?? 'UNKNOWN'}`);
  }
});

void load();
