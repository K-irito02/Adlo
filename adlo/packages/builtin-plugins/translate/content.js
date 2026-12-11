(function () {
  "use strict";

  // 同一文档的去重由宿主负责（wrap_for_eval 的 __adlPluginInjected）；停用后宿主会清掉
  // 那个标记并允许再次注入，所以这里不能自己加「只跑一次」的页面级开关。

  // 与 content.mjs 中的同名函数逐字一致（内容脚本不能 import）。
  // 一致性由 content.test.mjs 的文本断言锁住，改一处必须改另一处。
  function isTranslatableTag(tag) {
    const upper = String(tag).toUpperCase();
    return ![
      "SCRIPT",
      "STYLE",
      "NOSCRIPT",
      "CODE",
      "PRE",
      "TEXTAREA",
      "INPUT",
      "SVG",
      "CANVAS",
    ].includes(upper);
  }

  function hasSkippedAncestor(el) {
    const stop = el.ownerDocument ? el.ownerDocument.body : null;
    let current = el;
    while (current && current !== stop) {
      if (!isTranslatableTag(current.tagName)) return true;
      if (current.hasAttribute("data-adl-translated")) return true;
      // contenteditable="false" 是显式关闭，其余取值（空串 / "true" / "plaintext-only"）都可编辑。
      const editable = current.getAttribute("contenteditable");
      if (editable !== null && editable !== "false") return true;
      if (current.getAttribute("translate") === "no") return true;
      current = current.parentElement;
    }
    return false;
  }

  function splitIntoBatches(items, { maxNodes, maxChars, sizeOf }) {
    const measure = sizeOf || ((item) => (item.textContent ?? "").length);
    const batches = [];
    let current = [];
    let chars = 0;
    for (const item of items) {
      const size = measure(item);
      if (
        current.length >= maxNodes ||
        (chars + size > maxChars && current.length > 0)
      ) {
        batches.push(current);
        current = [];
        chars = 0;
      }
      current.push(item);
      chars += size;
    }
    if (current.length > 0) batches.push(current);
    return batches;
  }

  function splitTextIntoChunks(text, maxChars) {
    const limit = Math.max(1, Math.floor(maxChars));
    const chunks = [];
    let start = 0;
    while (start < text.length) {
      let end = Math.min(start + limit, text.length);
      if (end < text.length) {
        const floor = start + Math.max(1, Math.floor(limit / 2));
        let cut = -1;
        for (let i = end; i > floor; i -= 1) {
          if (".!?。！？；;".includes(text[i - 1])) {
            cut = i;
            break;
          }
        }
        if (cut < 0) {
          for (let i = end; i > floor; i -= 1) {
            const ch = text[i - 1];
            if (ch === "\n" || ch === " " || ch === "\t") {
              cut = i;
              break;
            }
          }
        }
        if (cut > start) end = cut;
        const code = text.charCodeAt(end - 1);
        if (code >= 0xd800 && code <= 0xdbff) end -= 1;
        if (end <= start) end = Math.min(start + limit, text.length);
      }
      chunks.push(text.slice(start, end));
      start = end;
    }
    return chunks;
  }

  const PLUGIN_ID = "adlo.builtin.translate";
  const STATUS_ATTR = "data-adl-translate-status";
  const MARK = "data-adl-translated";
  /** 内置插件当前只有一份单向模型：英文 → 简体中文。 */
  const DEFAULT_TARGET_LANG = "zh-Hans";

  // 每次 apply 领一个编号；restore 递增编号让在途翻译立刻失效，避免还原后
  // 还在跑的 await 把译文写回页面。
  let runId = 0;
  let activeTranslator = null;

  // 单个文本节点超过这个长度就切片翻译并流式回填。模型上下文窗口是 128 token
  // （`fxtranslate::segment::CONTEXT_WINDOW`），按英文约 4 字符/token 估算，400 字符
  // 多数切片能落在窗口内；超窗句子由引擎内部硬换行。该值同时远低于宿主单段上限
  // （8000 字符），页面不再有可见的字符上限。
  const MAX_CHUNK_CHARS = 400;
  // 宿主批量上限：条数与字符数（与宿主 /translate/run 的上限留足余量）。
  const HOST_BATCH_ITEMS = 200;
  const HOST_BATCH_CHARS = 20000;
  // 端侧 API 回退：模型上下文更小，批也更小。
  const FALLBACK_BATCH_ITEMS = 20;
  const FALLBACK_BATCH_CHARS = 4000;

  // ── 宿主语言 / 主题 ────────────────────────────────────────────
  //
  // 宿主在注入包装里下发 `window.__adlPluginHostEnv = { language, theme }`，两者都可能是
  // `'system'`，由这里按浏览器偏好解析（与宿主 `resolveLanguage` 同一套规则）。
  // 页面内 UI（下面的角标）因此跟随应用设置，而不是写死中文 + 深色。
  const DEFAULT_HOST_ENV = { language: "system", theme: "system" };

  function readHostEnv() {
    const raw = window.__adlPluginHostEnv;
    return raw && typeof raw === "object" ? raw : DEFAULT_HOST_ENV;
  }

  function resolveLocale(language) {
    const normalized = typeof language === "string" ? language.trim().toLowerCase() : "";
    if (normalized === "en-us") return "en-US";
    if (normalized === "zh-cn") return "zh-CN";
    const nav = (navigator.language || "").toLowerCase();
    return nav.indexOf("zh") === 0 ? "zh-CN" : "en-US";
  }

  function resolveTheme(theme) {
    if (theme === "light" || theme === "dark") return theme;
    try {
      return window.matchMedia("(prefers-color-scheme: dark)").matches ? "dark" : "light";
    } catch (error) {
      return "dark";
    }
  }

  /** 角标文案表：与宿主 i18n 同口径（zh-CN / en-US 两套）。 */
  const STATUS_COPY = {
    "zh-CN": {
      translating: () => "翻译中…",
      translatingProgress: (done, total) => "翻译中… " + done + "/" + total,
      done: () => "翻译完成",
      noText: () => "没有需要翻译的文本",
      alreadyTarget: () => "页面已经是目标语言",
      hostFailed: (message) => "宿主翻译失败：" + message,
      modelMissing: () =>
        "翻译模型尚未安装：请在右侧插件面板点「下载模型」后再试",
      insecure: () => "当前页面不支持端侧翻译（需要 https 或 localhost）",
      noApi: () => "当前浏览器内核不支持端侧翻译（需要 WebView2 148+）",
      unavailable: (error) => "翻译不可用：" + error,
      noModel: () =>
        "当前浏览器内核没有可用的端侧翻译模型，暂时无法翻译。" +
        "可在右侧插件面板确认模型已下载，或换用支持端侧翻译的浏览器内核。",
      downloadingPack: () => "正在下载语言包…",
      downloadingPackPct: (pct) => "正在下载语言包… " + pct + "%",
      createFailed: (error) => "无法创建翻译会话：" + error,
      failed: (error) => "翻译失败：" + error,
    },
    "en-US": {
      translating: () => "Translating…",
      translatingProgress: (done, total) => "Translating… " + done + "/" + total,
      done: () => "Translation complete",
      noText: () => "Nothing to translate on this page",
      alreadyTarget: () => "This page is already in the target language",
      hostFailed: (message) => "Host translation failed: " + message,
      modelMissing: () =>
        "Translation model isn't installed. Download it from the Translate plugin in the right-side panel, then try again.",
      insecure: () => "This page can't be translated locally (needs https or localhost)",
      noApi: () => "This runtime has no on-device translation support (needs WebView2 148+)",
      unavailable: (error) => "Translation unavailable: " + error,
      noModel: () =>
        "This runtime has no on-device translation model available right now.",
      downloadingPack: () => "Downloading language pack…",
      downloadingPackPct: (pct) => "Downloading language pack… " + pct + "%",
      createFailed: (error) => "Couldn't start a translation session: " + error,
      failed: (error) => "Translation failed: " + error,
    },
  };

  function copyFor() {
    return STATUS_COPY[resolveLocale(readHostEnv().language)];
  }

  function readConfig() {
    // 配置按插件 id 分槽（宿主编排把配置写进 hooks[id].config）。
    // 全局 window.__adlPluginConfig 是同批注入的共享便利通道，不可靠（会被别的插件覆盖）。
    const hooks = window.__adlPluginHooks;
    const mine = hooks && hooks[PLUGIN_ID];
    const cfg = mine && mine.config;
    if (cfg && typeof cfg.targetLang === "string" && cfg.targetLang) return cfg;
    // 当前只有一份语言对（en → zh-Hans），面板不再有语言选择，配置可能从未写过。
    // 缺省按这一份语言对翻译，而不是拒绝服务。
    return { targetLang: DEFAULT_TARGET_LANG };
  }

  /** 角标配色：四角直角、统一蓝底（亮暗两套蓝），不使用白/黑填充。 */
  const BADGE_THEME = {
    light: { info: "#2563eb", error: "#b91c1c", color: "#ffffff" },
    dark: { info: "#1d4ed8", error: "#991b1b", color: "#ffffff" },
  };

  /** 最近一次角标内容：语言/主题变化时就地重绘，不用等下一次操作。 */
  let lastStatus = null;

  function paintStatus(el, tone) {
    const palette = BADGE_THEME[resolveTheme(readHostEnv().theme)];
    el.style.background = tone === "error" ? palette.error : palette.info;
    el.style.color = palette.color;
  }

  function showStatus(build, tone, stayMs) {
    const copy = copyFor();
    lastStatus = { build, tone };
    let el = document.querySelector(`[${STATUS_ATTR}]`);
    if (!el) {
      el = document.createElement("div");
      el.setAttribute(STATUS_ATTR, "1");
      // 角标本身不该进翻译队列：translate="no" 会被 collectTextNodes 的过滤跳过。
      el.setAttribute("translate", "no");
      el.setAttribute("role", "status");
      el.style.cssText =
        "position:fixed;right:12px;bottom:12px;z-index:2147483647;padding:6px 10px;" +
        // 四角完全直角：不用圆角。
        "border-radius:0;font:12px/1.4 system-ui;opacity:.94;pointer-events:none;";
      (document.body || document.documentElement).appendChild(el);
    }
    el.textContent = build(copy);
    paintStatus(el, tone);
    // 错误默认常驻（除非显式给时长）：用户需要读完说明才知道下一步做什么。
    if (tone === "done") {
      setTimeout(() => el.remove(), 3000);
    } else if (tone === "error" && stayMs) {
      setTimeout(() => el.remove(), stayMs);
    }
  }

  /** 宿主推送新语言/主题（`adl:plugin-host-env`）或系统配色变化时就地重绘角标。 */
  function repaintStatus() {
    const el = document.querySelector(`[${STATUS_ATTR}]`);
    if (!el || !lastStatus) return;
    el.textContent = lastStatus.build(copyFor());
    paintStatus(el, lastStatus.tone);
  }

  window.addEventListener("adl:plugin-host-env", repaintStatus);
  try {
    window.matchMedia("(prefers-color-scheme: dark)").addEventListener("change", repaintStatus);
  } catch (error) {
    /* 旧内核没有 addEventListener：角标只在下一次刷新时跟随主题 */
  }

  function insecureContext() {
    return (
      location.protocol !== "https:" &&
      location.hostname !== "localhost" &&
      location.hostname !== "127.0.0.1" &&
      // IPv6 回环地址在 URL 里带方括号，也属于安全上下文。
      location.hostname !== "[::1]"
    );
  }

  function collectTextNodes() {
    const walker = document.createTreeWalker(
      document.body || document.documentElement,
      NodeFilter.SHOW_TEXT,
    );
    const nodes = [];
    let node = walker.nextNode();
    while (node) {
      const parent = node.parentElement;
      // 与 content.mjs 的 chunkNodes 行为一致：父元素自身或任一祖先命中可编辑区 /
      // translate="no" / 代码类标签 / 已翻译标记时整体跳过；纯空白节点在
      // buildWorkItems 展开工作项时跳过。
      if (parent && !hasSkippedAncestor(parent)) nodes.push(node);
      node = walker.nextNode();
    }
    return nodes;
  }

  function detectSourceLanguage(nodes) {
    // 源语言：先用 LanguageDetector 探测前 500 字符。页面语言可能是日文/法文，
    // 写死 'en' 会让非英文页面全部落到 unavailable。探测不可用 / 抛错 / 置信度
    // 不足时才回退 'en'。
    //
    // **实测（2026-12-06，WebView2 158）**：`LanguageDetector.create()` 在本机
    // 可能永久不返回（既 resolve 也不 reject）。所以这里不走 Promise 链，
    // 而是把探测包进「谁先到用谁」的竞速：探测或 1.5 秒计时器。
    // 探测慢不该拖住整页翻译——源语言退回 'en' 仍能尝试翻译。
    if (typeof LanguageDetector === "undefined") return Promise.resolve("en");
    const sample = nodes
      .slice(0, 20)
      .map((n) => n.textContent ?? "")
      .join(" ")
      .slice(0, 500);
    if (!sample.trim()) return Promise.resolve("en");

    const probe = (async () => {
      let detector = null;
      try {
        detector = await LanguageDetector.create();
        const results = await detector.detect(sample);
        const top = results && results[0];
        if (
          top &&
          top.detectedLanguage &&
          top.detectedLanguage !== "und" &&
          (top.confidence ?? 0) >= 0.5
        ) {
          return top.detectedLanguage;
        }
      } catch (error) {
        trace("language detection failed", String(error));
      } finally {
        try {
          detector?.destroy?.();
        } catch {
          /* 忽略销毁失败 */
        }
      }
      return "en";
    })();

    // 竞速：探测挂死时 1.5 秒后按 'en' 继续；挂死的 Promise 留在后台，不阻塞翻译。
    return Promise.race([
      probe,
      new Promise((resolve) => setTimeout(() => resolve("en"), 1500)),
    ]);
  }

  /** 段落是否已含汉字：含中英混排的整段原样保留，不送进单向模型。 */
  function containsHan(text) {
    // 内置模型只有 en→zh-Hans 单向：英文源词表不含汉字，已是中文的段落会被切成
    // <0xNN> byte piece，模型把它们复制到译文后就成了可见的字面量。
    return /[\u3400-\u4DBF\u4E00-\u9FFF\uF900-\uFAFF]/.test(text);
  }

  /**
   * 把待翻译文本节点展开成工作项：短节点整条翻译；长节点按 `MAX_CHUNK_CHARS`
   * 切片，切片按顺序送回同一个节点（流式回填）。
   *
   * `states` 只记录被切片的节点：`original` 在收集时快照，后续切片应用时用
   * `translated + original.slice(consumed)` 拼回「已译部分 + 未处理原文」。
   */
  function buildWorkItems(nodes) {
    const items = [];
    const states = new Map();
    for (const node of nodes) {
      const text = node.textContent ?? "";
      // 纯空白节点没有翻译价值；端侧 API 对空串的容错不可依赖，直接跳过。
      if (!text.trim()) continue;
      if (containsHan(text)) continue;
      if (text.length <= MAX_CHUNK_CHARS) {
        items.push({ node, text, kind: "whole" });
        continue;
      }
      states.set(node, { original: text, consumed: 0, translated: "" });
      for (const chunk of splitTextIntoChunks(text, MAX_CHUNK_CHARS)) {
        items.push({ node, text: chunk, kind: "chunk" });
      }
    }
    return { items, states };
  }

  function applyWholeItem(node, out) {
    if (typeof out !== "string" || !out) return;
    if (node.__adlOriginal === undefined) node.__adlOriginal = node.textContent ?? "";
    node.textContent = out;
    node.parentElement?.setAttribute(MARK, "1");
  }

  function applyChunkItem(item, out, states) {
    const state = states.get(item.node);
    if (!state) return;
    // 纯空白切片的译文为空：保留原文，避免把原文吞掉。
    state.translated += typeof out === "string" && out.trim() ? out : item.text;
    state.consumed += item.text.length;
    if (item.node.__adlOriginal === undefined) {
      item.node.__adlOriginal = state.original;
    }
    // 已翻译部分 + 尚未处理的原文：边翻边替换，页面不会先空后长。
    item.node.textContent = state.translated + state.original.slice(state.consumed);
    item.node.parentElement?.setAttribute(MARK, "1");
  }

  function applyItems(items, translated, states, token) {
    for (let i = 0; i < items.length; i += 1) {
      if (token !== runId) return;
      if (items[i].kind === "chunk") {
        applyChunkItem(items[i], translated[i], states);
      } else {
        applyWholeItem(items[i].node, translated[i]);
      }
    }
  }

  function trace(...args) {
    // [DBG-TR] 前缀便于在日志里单 grep 定位「卡在哪一步」。
    console.log("[DBG-TR]", ...args);
    // 页面 console 只在 DevTools 可见；经宿主通道转发一份，日志文件里也能查到。
    try {
      const message = args
        .map((value) => (typeof value === "string" ? value : JSON.stringify(value)))
        .join(" ");
      if (
        typeof chrome !== "undefined" &&
        chrome.webview &&
        chrome.webview.postMessage
      ) {
        // 必须序列化成字符串：宿主用 TryGetWebMessageAsString 读取，直接发对象会
        // 得到 E_INVALIDARG 被静默丢弃（init_script.js 同此约定）。
        chrome.webview.postMessage(
          JSON.stringify({ type: "dl-log", level: "info", msg: "[DBG-TR] " + message }),
        );
      }
    } catch {
      /* 通道不可用时只保留 console 输出 */
    }
  }

  /** 给任意 Promise 加超时，避免端侧 API 不返回时界面永久停在「翻译中…」。 */
  function withTimeout(promise, ms, label) {
    return new Promise((resolve, reject) => {
      const timer = setTimeout(() => {
        reject(new Error(`${label} 超时（${ms}ms 未返回）`));
      }, ms);
      promise.then(
        (value) => {
          clearTimeout(timer);
          resolve(value);
        },
        (error) => {
          clearTimeout(timer);
          reject(error);
        },
      );
    });
  }

  // ───────────────────────── 宿主翻译引擎桥 ─────────────────────────
  //
  // 网页里不跑推理：第三方页面普遍有 CSP，`unsafe-eval` 常被禁，WASM 在上游页面
  // 根本编译不了（实测 github.com 即如此）。真实模型在宿主进程里跑，页面只经
  // `chrome.webview.postMessage` 请求、由宿主回填结果（见 crates/browser/src/
  // webview2_postmessage.rs 的请求/响应通道）。
  //
  // 宿主不可用（浏览器预览等）时 `hostTranslate` 返回 null，调用方退回端侧
  // `Translator` API。两条路都没有时给出可读说明。

  var HOST_REQUEST_TIMEOUT_MS = 120000;
  var hostRequestSeq = 0;
  var hostPending = Object.create(null);

  function canUseHost() {
    try {
      return (
        typeof chrome !== "undefined" &&
        !!chrome.webview &&
        typeof chrome.webview.postMessage === "function"
      );
    } catch (error) {
      return false;
    }
  }

  function onHostReply(event) {
    try {
      var data = typeof event.data === "string" ? JSON.parse(event.data) : event.data;
      if (!data || data.type !== "adl-translate-reply") return;
      var pending = hostPending[data.requestId];
      if (!pending) return;
      delete hostPending[data.requestId];
      clearTimeout(pending.timer);
      if (data.ok) pending.resolve(data.texts || []);
      else pending.reject(new Error(data.error || "宿主翻译失败"));
    } catch (error) {
      /* 非本协议消息，忽略 */
    }
  }

  if (canUseHost() && typeof chrome.webview.addEventListener === "function") {
    chrome.webview.addEventListener("message", onHostReply);
  }
  // 回填脚本用 CustomEvent 派发（宿主侧 reply_script），这里同时监听，
  // 两条路都被覆盖：宿主既可以 postMessage 回，也可以 eval 一个事件。
  window.addEventListener("adl-translate-reply", function (event) {
    onHostReply({ data: event.detail });
  });

  /**
   * 经宿主批量翻译；宿主不可用时返回 null（由调用方退回端侧 API）。
   * 宿主明确报「未安装模型」时抛错——那需要用户去装模型，不该静默换路。
   */
  async function hostTranslate(texts) {
    if (!canUseHost()) return null;
    var requestId = "tr-" + ++hostRequestSeq + "-" + Date.now();
    var config = readConfig();
    return new Promise(function (resolve, reject) {
      var timer = setTimeout(function () {
        delete hostPending[requestId];
        reject(new Error("宿主翻译超时（" + Math.round(HOST_REQUEST_TIMEOUT_MS / 1000) + " 秒未返回）"));
      }, HOST_REQUEST_TIMEOUT_MS);
      hostPending[requestId] = { resolve: resolve, reject: reject, timer: timer };
      try {
        // 必须序列化成字符串：宿主用 TryGetWebMessageAsString 读取，发对象会被
        // 静默丢弃（E_INVALIDARG），表现为请求石沉大海。
        chrome.webview.postMessage(
          JSON.stringify({
            type: "adl-translate",
            requestId: requestId,
            pluginId: PLUGIN_ID,
            source: "en",
            target: config ? config.targetLang : "zh-Hans",
            texts: texts,
          }),
        );
      } catch (error) {
        clearTimeout(timer);
        delete hostPending[requestId];
        reject(error);
      }
    });
  }

  /**
   * 用宿主引擎翻译一批工作项。
   *
   * 返回 `"ok"`（已回填）/ `"unavailable"`（宿主传输层在调用期间变为不可用，
   * 调用方可转端侧回退）/ `"error"`（宿主调用失败，调用方停止后续批次，避免偏移错位）。
   */
  async function applyViaHost(items, states, token) {
    var texts = items.map(function (item) {
      return item.text;
    });
    var translated;
    try {
      translated = await hostTranslate(texts);
    } catch (error) {
      if (token !== runId) return "ok";
      trace("host translate failed", String(error));
      // 宿主有引擎但模型没装：这类错误必须说清楚下一步（去面板装模型），
      // 不能退回端侧 API 掩盖成「内核不支持」。
      var message = String(error && error.message ? error.message : error);
      if (message.indexOf("尚未安装") !== -1 || message.indexOf("NOT_FOUND") !== -1) {
        showStatus((copy) => copy.modelMissing(), "error", 12000);
      } else {
        showStatus((copy) => copy.hostFailed(message), "error", 12000);
      }
      return "error";
    }
    if (translated === null) return "unavailable";
    if (token !== runId) return "ok";
    applyItems(items, translated, states, token);
    return "ok";
  }

  async function apply() {
    const token = ++runId;
    // 当前只有一份语言对，配置缺失不再是错误：按缺省目标语言翻译。
    const config = readConfig();
    const nodes = collectTextNodes();
    if (nodes.length === 0) {
      showStatus((copy) => copy.noText(), "done");
      return;
    }
    showStatus((copy) => copy.translating());
    // 长节点切片：页面上不再有字符上限，切片结果按顺序流式回填。
    const work = buildWorkItems(nodes);
    // 收集到的节点可能全是纯空白（工作项被跳过）：这属于「没有可翻译文本」，
    // 不能落到端侧回退去误报「内核不支持」。
    if (work.items.length === 0) {
      showStatus((copy) => copy.noText(), "done");
      return;
    }
    trace("apply start", {
      target: config.targetLang,
      nodes: nodes.length,
      items: work.items.length,
    });

    // 首选宿主引擎：它是真正能用的那条路（真实模型、AVIF/多线程、离线）。
    if (canUseHost()) {
      // 分批送：一次几百个工作项会让单条消息过大，也让进度无从体现。
      const batches = splitIntoBatches(work.items, {
        maxNodes: HOST_BATCH_ITEMS,
        maxChars: HOST_BATCH_CHARS,
        sizeOf: (item) => item.text.length,
      });
      let index = 0;
      for (const batch of batches) {
        if (token !== runId) return;
        const handled = await applyViaHost(batch, work.states, token);
        if (token !== runId) return;
        // 宿主传输层在调用期间变为不可用（防御分支；浏览器预览在外层就已跳过宿主路径）：
        // 跳出，走下面的端侧 API 路径。
        if (handled === "unavailable") break;
        // 宿主调用失败：失败批次的切片从未回填，继续处理后续批次会让它们按旧偏移
        // 写回，造成原文重复 / 译文错位。错误提示已由 applyViaHost 给出，这里直接停。
        if (handled === "error") return;
        index += batch.length;
        showStatus((copy) => copy.translatingProgress(index, work.items.length));
      }
      if (token !== runId) return;
      if (index > 0) {
        showStatus((copy) => copy.done(), "done");
        return;
      }
    }

    // 兜底：WebView2 自带的端侧 API。实测多数环境模型不可用，但 API 存在时
    // 仍值得一试（用户的机器可能已装模型）。
    if (insecureContext()) {
      showStatus((copy) => copy.insecure(), "error");
      return;
    }
    if (typeof Translator === "undefined") {
      showStatus((copy) => copy.noApi(), "error");
      return;
    }
    showStatus((copy) => copy.translating());

    const sourceLanguage = await withTimeout(detectSourceLanguage(nodes), 5000, "语言探测");
    if (token !== runId) return;
    trace("detected source", sourceLanguage);

    // 源语言已经是目标语言：没有再翻译的意义，直接提示并结束。
    if (
      sourceLanguage === config.targetLang ||
      sourceLanguage.toLowerCase() === config.targetLang.toLowerCase()
    ) {
      showStatus((copy) => copy.alreadyTarget(), "done");
      return;
    }

    const options = { sourceLanguage, targetLanguage: config.targetLang };
    // 源语言未知时逐个语言对探测代价太高；用可用性探测兜底，失败再提示。
    let availability = "unavailable";
    try {
      availability = await withTimeout(Translator.availability(options), 10000, "availability");
      trace("availability", availability, options);
    } catch (error) {
      if (token !== runId) return;
      trace("availability failed", String(error));
      showStatus((copy) => copy.unavailable(String(error)), "error");
      return;
    }
    if (token !== runId) return;
    if (availability === "unavailable") {
      // 实测（2026-12-06，WebView2 158）：本机探测的 14 个目标语言对均返回
      // unavailable，即端侧翻译模型不可用。文案必须说明「当前设备用不了端侧翻译」，
      // 而不是让用户以为选错了语言。
      trace("availability unavailable", JSON.stringify(options));
      showStatus((copy) => copy.noModel(), "error", 12000);
      return;
    }
    if (availability === "downloadable" || availability === "downloading") {
      showStatus((copy) => copy.downloadingPack());
    }

    let translator;
    try {
      // `create` 在语言包需要下载时会一直等到下载完成（可能几分钟）。
      // 给一个较长的上限：超时后提示「下载未完成」，而不是让界面永久停在「翻译中…」。
      translator = await withTimeout(
        Translator.create({
          ...options,
          monitor(m) {
            m.addEventListener("downloadprogress", (event) => {
              const pct = Math.round((event.loaded ?? 0) * 100);
              trace("download progress", pct);
              showStatus((copy) => copy.downloadingPackPct(pct));
            });
          },
        }),
        120000,
        "创建翻译会话",
      );
      trace("translator created");
    } catch (error) {
      if (token !== runId) return;
      trace("create failed", String(error));
      showStatus((copy) => copy.createFailed(String(error)), "error");
      return;
    }
    if (token !== runId) {
      translator.destroy?.();
      return;
    }
    activeTranslator = translator;

    try {
      for (const batch of splitIntoBatches(work.items, {
        maxNodes: FALLBACK_BATCH_ITEMS,
        maxChars: FALLBACK_BATCH_CHARS,
        sizeOf: (item) => item.text.length,
      })) {
        if (token !== runId) break;
        for (const item of batch) {
          if (token !== runId) break;
          const out = await translator.translate(item.text);
          if (token !== runId) break;
          if (item.kind === "chunk") applyChunkItem(item, out, work.states);
          else applyWholeItem(item.node, out);
        }
      }
      if (token === runId) showStatus((copy) => copy.done(), "done");
    } catch (error) {
      if (token === runId) showStatus((copy) => copy.failed(String(error)), "error");
    } finally {
      if (activeTranslator === translator) activeTranslator = null;
      try {
        translator.destroy?.();
      } catch {
        /* restore 可能已经销毁过该会话 */
      }
    }
  }

  function restore() {
    // 递增编号让在途翻译失效；可重复调用（第二次没有可还原内容，直接清角标）。
    runId += 1;
    if (activeTranslator) {
      try {
        activeTranslator.destroy?.();
      } catch {
        /* 忽略销毁失败 */
      }
      activeTranslator = null;
    }

    document
      .querySelectorAll(`[${MARK}]`)
      .forEach((el) => el.removeAttribute(MARK));

    const root = document.body || document.documentElement;
    if (root) {
      const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT);
      let node = walker.nextNode();
      while (node) {
        if (node.__adlOriginal !== undefined) {
          node.textContent = node.__adlOriginal;
          delete node.__adlOriginal;
        }
        node = walker.nextNode();
      }
    }

    document.querySelector(`[${STATUS_ATTR}]`)?.remove();
  }

  // 还原钩子按插件 id 分槽注册：宿主的 restore_script 只调用本插件的 restore，
  // 不会在多插件同页时误调别人的还原函数。
  const hooks = window.__adlPluginHooks || (window.__adlPluginHooks = {});

  // 停用后宿主会 delete __adlPluginInjected[id]，再次激活会重新注入一个新的 IIFE。
  // 旧实例的监听器和 runId 闭包不清掉会累积：多个监听同时响应配置推送、两套 runId
  // 交错写页面。这里先回收上一代实例，再注册本代监听。
  const previous = hooks[PLUGIN_ID];
  if (previous && typeof previous.dispose === "function") {
    try {
      previous.dispose();
    } catch {
      /* 上一代实例回收失败不应阻断新实例 */
    }
  }

  function dispose() {
    // 让本代在途翻译失效，销毁会话，并摘掉配置监听。
    runId += 1;
    if (activeTranslator) {
      try {
        activeTranslator.destroy?.();
      } catch {
        /* 忽略销毁失败 */
      }
      activeTranslator = null;
    }
    window.removeEventListener("adl:plugin-config", onConfig);
    if (hooks[PLUGIN_ID] && hooks[PLUGIN_ID].dispose === dispose) {
      delete hooks[PLUGIN_ID].dispose;
    }
  }

  function onConfig(event) {
    // 只响应本插件的配置推送：宿主会向页面广播，同页可能有多个插件的监听。
    const pluginId = event?.detail?.pluginId;
    if (pluginId && pluginId !== PLUGIN_ID) return;
    // 配置推送脚本已经写好 hooks[id].config，这里先还原再按新配置重译。
    restore();
    void apply();
  }

  hooks[PLUGIN_ID] = Object.assign(hooks[PLUGIN_ID] || {}, {
    restore,
    dispose,
  });

  window.addEventListener("adl:plugin-config", onConfig);

  void apply();
})();
