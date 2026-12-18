const OVERLAY_SELECTORS = [
  '.adl-sidebar-menu',
  '.adl-multitree-entry__menu',
  '.adl-menu__dropdown',
  '.adl-search-engine-popover',
  '.adl-download-menu',
  '.adl-confirm-overlay',
  '.adl-about-dialog-overlay',
  '.adl-fr-overlay',
  '.adl-fr-report-overlay',
  '.adl-hamburger__dropdown',
  '.adl-hamburger__submenu',
  '.hint-card',
  '.adl-prompt-modal',
  '.adl-clipboard-viewer',
  '.adl-toast',
  '.toast-card',
  '.adl-conflict-modal-overlay',
  '.adl-notif-dropdown',
] as const;
// 注意：项目自定义 Tooltip（`.tooltip`）故意不纳入 —— hover 提示出现时不隐藏 WebView2，
// 否则鼠标划过工具栏就会导致页面闪烁消失（2026-09-30 用户需求）。
// 注意：`.toast-card-region` 故意不纳入 —— 它是常驻挂载的空 flex 容器（`gap:8px` 在两个
// 空分组之间撑出一条 400x8 的条带，`pointer-events:none`），会被误判为永久遮挡导致
// WebView 永不恢复；真实 toast 由 `.toast-card` / `.adl-toast`（有内容才挂载）覆盖
//（2026-09-30 日志定位：`manager overlap=TRUE by toast-card-region`）。

export const WEBVIEW_OVERLAY_SELECTOR = OVERLAY_SELECTORS.join(', ');

/**
 * WebView2 隐藏坐标：移出画面而不卸载页面（保留 SPA 状态）。
 * `32767` 为 `Int16.MAX_VALUE` —— WebView2 视为"远在屏外"的安全值。
 * 浏览器面板与 DSH 中心共用，改动时两侧同步生效。
 */
export const HIDDEN_WEBVIEW_OFFSCREEN_COORD = 32767;

type SubscriberCallback = (isOverlapped: boolean) => void;

/**
 * 判断命中的浮层元素是否需要隐藏 WebView。以下元素不计入：
 * - 零面积 / `display:none` / `visibility:hidden` / `opacity≈0`（常驻空容器、
 *   退出动画残留），否则 WebView 会被误隐藏后永不恢复；
 * - `pointer-events:none` —— WebView2 是 OS 级渲染表面永远盖在 DOM 之上，
 *   不能接收指针事件的元素既不会被交互、视觉上也被 WebView 覆盖，无需隐藏。
 *
 * 仅检查元素自身（不查祖先链）：`display:none`/`visibility:hidden` 祖先会使
 * 后代 rect 归零或继承隐藏而被兜住；唯独祖先 `opacity:0`（子自身 opacity 仍为 1）
 * 不在覆盖范围 —— 当前选择器命中遮罩/弹层的最外层容器（挂载方式不同：部分
 * Portal 到 body，部分内联），已核对范围内不存在祖先 `opacity:0` 的模式；
 * 新增选择器时须复核该假设。
 */
function isVisibleOverlay(el: Element): boolean {
  const rect = el.getBoundingClientRect();
  if (rect.width <= 0 || rect.height <= 0) {
    return false;
  }
  const style = window.getComputedStyle(el);
  if (style.display === 'none' || style.visibility === 'hidden') {
    return false;
  }
  // 阈值而非精确 '0'：覆盖渐隐过渡中间帧（如 '0.02'）与序列化差异（如 '0.0'）。
  // 空串视为可见：真实浏览器恒返回解析后的数字串，空串只出现在无样式引擎的环境。
  if (style.opacity !== '' && Number(style.opacity) <= 0.01) {
    return false;
  }
  if (style.pointerEvents === 'none') {
    return false;
  }
  return true;
}

interface OverlayRect {
  left: number;
  top: number;
  right: number;
  bottom: number;
}

interface Subscriber {
  container: HTMLElement;
  callback: SubscriberCallback;
}

const IGNORED_SUBTREE_SELECTOR = '.tooltip';

class OverlayManagerClass {
  private observer: MutationObserver | null = null;
  private rafId: number | null = null;
  private subscribers: Set<Subscriber> = new Set();
  private selector = WEBVIEW_OVERLAY_SELECTOR;

  subscribe(container: HTMLElement, callback: SubscriberCallback): () => void {
    const sub: Subscriber = { container, callback };
    this.subscribers.add(sub);

    if (this.subscribers.size === 1) {
      this.startObserver();
    }

    const overlaps = this.checkOverlap(container);
    callback(overlaps);

    return () => {
      this.subscribers.delete(sub);
      if (this.subscribers.size === 0) {
        this.stopObserver();
      }
    };
  }

  /** 读取当前可见浮层的矩形（单次全文档查询，供同一批次的所有订阅者共享）。 */
  private visibleOverlayRects(): OverlayRect[] {
    const overlays = document.querySelectorAll(this.selector);
    if (overlays.length === 0) {
      return [];
    }
    const rects: OverlayRect[] = [];
    for (const el of overlays) {
      if (!isVisibleOverlay(el)) {
        continue;
      }
      const rect = el.getBoundingClientRect();
      rects.push({
        left: rect.left,
        top: rect.top,
        right: rect.right,
        bottom: rect.bottom,
      });
    }
    return rects;
  }

  private overlapsRects(container: HTMLElement, rects: OverlayRect[]): boolean {
    if (rects.length === 0) {
      return false;
    }
    const containerRect = container.getBoundingClientRect();
    for (const rect of rects) {
      if (
        rect.left < containerRect.right &&
        rect.right > containerRect.left &&
        rect.top < containerRect.bottom &&
        rect.bottom > containerRect.top
      ) {
        return true;
      }
    }
    return false;
  }

  checkOverlap(container: HTMLElement): boolean {
    return this.overlapsRects(container, this.visibleOverlayRects());
  }

  /** 元素自身或子树是否可能是浮层候选；用于过滤与浮层无关的 DOM 变更。 */
  private isOverlayCandidate(el: Element): boolean {
    if (el.matches(this.selector)) {
      return true;
    }
    return el.querySelector(this.selector) !== null;
  }

  private isIgnoredSubtree(node: Node): boolean {
    const el = node.nodeType === Node.ELEMENT_NODE ? (node as Element) : node.parentElement;
    return el !== null && el.closest(IGNORED_SUBTREE_SELECTOR) !== null;
  }

  private mutationIsRelevant(record: MutationRecord): boolean {
    if (this.isIgnoredSubtree(record.target)) {
      return false;
    }
    if (record.type === 'childList') {
      const targetEl =
        record.target.nodeType === Node.ELEMENT_NODE
          ? (record.target as Element)
          : record.target.parentElement;
      if (targetEl?.closest(this.selector) !== null) {
        return true;
      }
      for (const node of [...record.addedNodes, ...record.removedNodes]) {
        if (node.nodeType !== Node.ELEMENT_NODE) {
          continue;
        }
        const el = node as Element;
        if (el.closest(IGNORED_SUBTREE_SELECTOR) !== null) {
          continue;
        }
        if (this.isOverlayCandidate(el)) {
          return true;
        }
      }
      return false;
    }
    // attributes：浮层自身 / 浮层内部 / 包含浮层的容器 / body/doc 根变更才可能影响遮挡。
    const target = record.target;
    if (target === document.body || target === document.documentElement) {
      return true;
    }
    if (target.nodeType !== Node.ELEMENT_NODE) {
      return false;
    }
    const el = target as Element;
    if (el.closest(this.selector) !== null) {
      return true;
    }
    return this.isOverlayCandidate(el);
  }

  private handleMutations = (records: MutationRecord[]) => {
    if (!records.some((record) => this.mutationIsRelevant(record))) {
      return;
    }
    this.scheduleCheck();
  };

  private scheduleCheck = () => {
    if (this.rafId !== null) {
      return;
    }
    this.rafId = requestAnimationFrame(() => {
      this.rafId = null;
      this.notifySubscribers();
    });
  };

  private notifySubscribers() {
    const overlays = this.visibleOverlayRects();
    for (const sub of this.subscribers) {
      sub.callback(this.overlapsRects(sub.container, overlays));
    }
  }

  private startObserver() {
    if (this.observer) {
      return;
    }
    this.observer = new MutationObserver(this.handleMutations);
    // childList 捕获浮层的挂载/卸载；attributes 捕获不经 DOM 增删的显隐切换
    //（class/style 翻转，如退出动画中的 opacity 0 但仍在 DOM 中的元素）。
    // hidden/open/data-state/aria-hidden：一并监听 `<dialog>`、Radix 类组件等
    // 靠属性（而非 class/style）切换显隐的浮层；已有 rAF 合批，成本可接受。
    // 回调里先过滤与浮层无关的变更（尤其 hover tooltip 的 style/data-state），
    // 避免每次 hover 都做全文档 query + 逐订阅者强制布局。
    this.observer.observe(document.body, {
      childList: true,
      subtree: true,
      attributes: true,
      attributeFilter: ['class', 'style', 'hidden', 'open', 'data-state', 'aria-hidden'],
    });
    this.notifySubscribers();
  }

  private stopObserver() {
    if (this.observer) {
      this.observer.disconnect();
      this.observer = null;
    }
    if (this.rafId !== null) {
      cancelAnimationFrame(this.rafId);
      this.rafId = null;
    }
  }
}

let instance: OverlayManagerClass | null = null;

export function getOverlayManager(): OverlayManagerClass {
  if (!instance) {
    instance = new OverlayManagerClass();
  }
  return instance;
}
