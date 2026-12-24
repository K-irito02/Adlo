# 双端抽检探针（发布态）

`adlo-release` 第 3 步「对照本次发布说明的新功能/修复抽检 1–2 项」用本文。浏览器与桌面共用同一份 `--eval-json-file` 脚本：一次调用内完成点击和断言，再把 `json` 结果在两端对照。

## 关键限制：spawn 模式每次新 profile

`ui-probe.mjs --url <URL>` 的 spawn 模式每次都会 `mkdtempSync("adl-ui-probe-")` 并传 `--user-data-dir` 启动新的临时浏览器 profile，点击、localStorage 等状态**不会跨调用保留**；多次单独 `--url` 探针只能读到冷启动页面。交互抽检必须放在一个 `--eval-json-file` 异步脚本里（`Runtime.evaluate` 支持 `awaitPromise`），桌面用同一脚本配 `--attach <CDP 端口>` 复用。

## 最小示例

把下面脚本写到 `$env:TEMP\opencode\probe-release.js`；按当前界面语言调整 `labels`：

```js
(async () => {
  const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
  const textOf = (el) => (el.innerText || el.textContent || '').trim();
  const labels = { openTerminal: '打开终端', files: '文件', changes: '变更' };

  // 1) 终端「活动窗口高亮」默认关闭
  const openTerm = Array.from(document.querySelectorAll('button')).find(
    (b) => textOf(b) === labels.openTerminal,
  );
  if (openTerm) openTerm.click();
  await sleep(1500);
  const activeFrames = document.querySelectorAll('.adl-terminal-active-frame').length;
  const terminalRoots = document.querySelectorAll('[class*="terminal"]').length;

  // 2) 右侧导航模式切换保持已挂载 pane 节点
  const clickTab = async (label) => {
    const btn = Array.from(document.querySelectorAll('#app .adl-rightpanel button')).find(
      (b) => textOf(b) === label,
    );
    if (!btn) return false;
    btn.click();
    await sleep(400);
    return true;
  };
  const clickedFile1 = await clickTab(labels.files);
  const panesAfterFile = document.querySelectorAll('.adl-tool-navigator__mode-pane').length;
  const firstPane = document.querySelector('.adl-tool-navigator__mode-pane');
  const clickedChanges = await clickTab(labels.changes);
  const panesAfterChanges = document.querySelectorAll('.adl-tool-navigator__mode-pane').length;
  const clickedFile2 = await clickTab(labels.files);
  const panesAfterFile2 = document.querySelectorAll('.adl-tool-navigator__mode-pane').length;
  const samePaneNode = firstPane ? document.contains(firstPane) : null;

  return {
    activeFrames,
    terminalRoots,
    clickedFile1,
    panesAfterFile,
    clickedChanges,
    panesAfterChanges,
    clickedFile2,
    panesAfterFile2,
    samePaneNode,
  };
})()
```

运行（浏览器 / 桌面）：

```powershell
# 浏览器：dev:preview 就绪后
node adlo/scripts/ui-probe.mjs --url http://127.0.0.1:5173 --wait-for "#app .adl-rightpanel" --selector "#app .adl-shell" --props display --eval-json-file "$env:TEMP\opencode\probe-release.js"
# 桌面：dev:tauri + dev:wait 就绪后（--attach 用 dev:wait 输出的 cdp 端口）
node adlo/scripts/ui-probe.mjs --attach <cdp 端口> --wait-for "#app .adl-rightpanel" --selector "#app .adl-shell" --props display --eval-json-file "$env:TEMP\opencode\probe-release.js"
```

示例覆盖两类常见抽检：

- 终端「活动窗口高亮」默认关闭：打开终端后 `.adl-terminal-active-frame` 数量为 0；
- 右侧导航模式保活：依次点「文件 → 变更 → 文件」后 `.adl-tool-navigator__mode-pane` 数量不变且仍是同一 DOM 节点。

其他发布条目按同样方式：在同一个异步脚本里触发交互，返回最小断言对象（布尔 / 计数 / 节点是否保持），两端各跑一次对比结果。
