/* 内容脚本：只在声明匹配的 origin 上执行，且由宿主决定注入时机。 */
(() => {
  const key = 'adl-example-tip';
  const existing = document.querySelector(`[data-adl-note='${key}']`);
  if (existing) {
    return;
  }
  const badge = document.createElement('div');
  badge.dataset.adlNote = key;
  badge.textContent = '本地页面便签已就绪';
  badge.style.cssText =
    'position:fixed;right:12px;bottom:12px;z-index:2147483647;padding:6px 10px;' +
    'border-radius:8px;background:#111;color:#fff;font:12px/1.4 system-ui;opacity:.85';
  document.body.appendChild(badge);
})();
